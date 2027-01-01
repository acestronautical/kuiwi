//! Document lifecycle.

use super::*;
use crate::reading::xpointer::rendered_text_nodes;

impl Document {
    /// Opens a big book with only its first chunk laid out.
    ///
    /// The full open-time pass costs one layout per chunk before the first page
    /// is shown, which is most of the "opening" a reader waits for on a large
    /// book. Here the opening chunk is laid out (its DOM stays active, so the
    /// first page draws without parsing it again), every other chunk stands in
    /// with a page estimate, and the background worker lays them out in reading
    /// order. The reader's position is restored by XPointer, which
    /// [`Self::ensure_xpointer_layout`] turns into "lay out that one chunk", so
    /// the content is right immediately; the page numbers are estimates until
    /// the pass ends (cre-lua reports that through `hasPendingRerendering`, and
    /// KOReader's plugin refreshes page totals and the TOC then).
    fn begin_lazy_open(&mut self) -> Result<()> {
        self.begin_lazy_open_body()
    }

    /// Lays out the part of the book that holds an XPointer, or the beginning, and leaves the rest to the background.
    pub fn start_at(&mut self, xpointer: Option<&str>) -> Result<()> {
        self.start_at_with(xpointer, None)
    }

    /// [`Self::start_at`], with what [`Self::layouts`] gave before. Only chunks that are not in there are laid out.
    pub fn start_at_with(&mut self, xpointer: Option<&str>, kept: Option<&[u8]>) -> Result<()> {
        // The map from sections to chunks comes from the markup, so it is there before any layout.
        self.page_table.reset(self.sources.len());
        self.rebuild_view();
        let chunk = xpointer
            .and_then(|xpointer| parse_text_position(xpointer).ok())
            .and_then(|position| self.spine_to_chunk.get(&position.spine_index).copied());
        self.begin_lazy_open_at(chunk.unwrap_or(0), kept)
    }

    fn begin_lazy_open_body(&mut self) -> Result<()> {
        self.begin_lazy_open_at(0, None)
    }

    fn begin_lazy_open_at(&mut self, opening: usize, kept: Option<&[u8]>) -> Result<()> {
        self.phase = LayoutPhase::Complete;
        let count = self.sources.len();
        self.page_table.reset(count);
        if count == 0 {
            self.rebuild_view();
            return Ok(());
        }
        let (layout, doc, lines, page_starts) = self.layout_chunk(opening)?;
        let opening_pages = layout.pages.len();
        self.page_table.install(opening, layout);
        self.estimate_provisional_pages(opening, opening_pages);
        if let Some(kept) = kept {
            self.install_kept(kept);
        }
        self.rebuild_view();
        trim_memory();
        self.install_active(opening, doc, lines, page_starts);
        self.current_page = self.page_table.first_page(opening);
        self.start_background_layout();
        Ok(())
    }

    /// Fills in the page count assumed for every chunk that has no layout yet,
    /// from the pages the opening chunk really got.
    ///
    /// Pages are roughly proportional to the HTML a chunk holds, so the opening
    /// chunk's bytes-per-page scales the rest; a pre-paginated chunk is always
    /// one page. The number only has to be close: it decides the page index, the
    /// total and the progress bar until the worker replaces it, and the reader
    /// is positioned by XPointer, not by page number.
    fn estimate_provisional_pages(&mut self, opening: usize, opening_pages: usize) {
        let bytes_per_page = if opening_pages > 0 {
            self.sources[opening].text_len as f32 / opening_pages as f32
        } else {
            0.0
        };
        // Under a few hundred bytes per page the opening chunk is nearly empty
        // (a cover, a single image): too little to scale a whole book from.
        let bytes_per_page = if bytes_per_page >= 256.0 {
            bytes_per_page
        } else {
            2048.0
        };
        for index in 0..self.page_table.len() {
            if self.page_table.layout(index).is_some() {
                continue;
            }
            let pages = if self
                .fixed_layouts
                .get(index)
                .and_then(|fixed| *fixed)
                .is_some()
            {
                1
            } else {
                let pages = self.sources[index].text_len as f32 / bytes_per_page;
                pages.round().max(1.0) as usize
            };
            self.page_table.set_provisional(index, pages);
        }
    }

    /// Lays out `chunk_index` and keeps its DOM active, ready to draw.
    fn lay_out_chunk_now(&mut self, chunk_index: usize) -> Result<()> {
        let (layout, doc, lines, page_starts) = self.layout_chunk(chunk_index)?;
        self.page_table.install(chunk_index, layout);
        let mut image_nodes = Vec::new();
        collect_image_nodes(&doc, &mut image_nodes);
        self.retire_active();
        self.spare.borrow_mut().retain(|chunk| chunk.index != chunk_index);
        *self.active.borrow_mut() = Some(ActiveChunk {
            index: chunk_index,
            image_nodes,
            rendered_text_nodes: rendered_text_nodes(&doc, &lines),
            doc,
            lines,
            page_starts,
            layout_maps: crate::reading::xpointer::TextMapCache::default(),
        });
        *self.page_boxes_cache.borrow_mut() = None;
        self.clear_page_image_cache();
        Ok(())
    }

    /// Applies new layout settings without re-parsing the document.
    ///
    /// Only the chunk holding the current position is laid out now; every other
    /// chunk keeps its previous pages as a provisional page list and is laid out
    /// again the first time it is needed (see [`Self::ensure_page_layout`]).
    /// That turns a font change on a large book from "lay out the whole book"
    /// into "lay out the chapter being read", which is what crengine's partial
    /// rerendering does. Returns `false` when the change needs a reopen.
    pub fn relayout(&mut self, options: &DocumentOptions) -> Result<bool> {
        if !self.can_relayout_with(options) {
            return Ok(false);
        }
        // The chunk being read is laid out again straight away, so the page the
        // reader is on is exact; everything else stays provisional.
        let anchor = self
            .current_page
            .saturating_sub(1)
            .min(self.page_table.page_count().saturating_sub(1));
        let (anchor_chunk, anchor_local) = match self.page_table.page_at(anchor) {
            Some(page) => (
                page.chunk(),
                anchor + 1 - self.page_table.first_page(page.chunk()),
            ),
            None => (0, 0),
        };
        self.apply_options(options);
        // Every chunk has to be laid out for the new settings. A chunk that
        // already has a layout keeps it as a provisional page list until it is
        // laid out again; a chunk that never had one keeps its estimate.
        self.page_table.mark_all_stale();
        *self.page_boxes_cache.borrow_mut() = None;
        self.clear_page_image_cache();
        let old_anchor_pages = self
            .page_table
            .layout(anchor_chunk)
            .map(|layout| layout.pages.len())
            .unwrap_or(0);
        self.lay_out_chunk_now(anchor_chunk)?;
        // The chunk that was laid out says what the new settings do to a page
        // count; apply that ratio to the chunks that keep their old pages, so the
        // total the reader is shown is close to the truth until it settles.
        if old_anchor_pages > 0 {
            let new_anchor_pages = self
                .page_table
                .layout(anchor_chunk)
                .map(|layout| layout.pages.len())
                .unwrap_or(0);
            if new_anchor_pages > 0 {
                let ratio = new_anchor_pages as f32 / old_anchor_pages as f32;
                if (ratio - 1.0).abs() > 0.02 {
                    self.page_table.resample_stale(ratio);
                }
            }
        }
        self.rebuild_view();
        let first_page = self.page_table.first_page(anchor_chunk);
        let page_count = self
            .page_table
            .layout(anchor_chunk)
            .map(|layout| layout.pages.len())
            .unwrap_or(1);
        self.current_page = first_page + anchor_local.min(page_count.saturating_sub(1));
        // `can_relayout_with` guarantees a pass has started, so this is the
        // live one (Complete or Completing) and ends up Complete, cancelling a
        // worker that still belongs to the old settings.
        self.stop_background_layout();
        trim_memory();
        // The current chunk is laid out, so the page under the reader is
        // usable; the rest are laid out in the background, in reading order,
        // and installed as they finish. Not at once, as that would slow down
        // drawing the page, and people often try a few settings in a row.
        self.start_background_layout_after(std::time::Duration::from_millis(800));
        Ok(true)
    }

    /// Lays the remaining stale chunks out on a worker thread, in reading
    /// order, and hands each layout back over a channel.
    ///
    /// The worker owns a [`ChunkLayoutPass`] (sources, fonts, net, resources,
    /// settings and the memory safeguards), so the document can keep rendering
    /// pages; `Document` itself is not `Send` and is never touched by the
    /// worker.
    pub(super) fn start_background_layout(&mut self) {
        self.start_background_layout_after(std::time::Duration::ZERO);
    }

    fn start_background_layout_after(&mut self, wait: std::time::Duration) {
        // Testing knob: keep the old behaviour (only the chunk under the reader
        // is laid out) so the two can be compared on a device.
        if std::env::var_os("CRE_NO_BACKGROUND_LAYOUT").is_some() {
            return;
        }
        let mut indices: Vec<usize> = self.page_table.pending();
        if indices.is_empty() {
            return;
        }
        // From where the reader is to the end, and then what comes before.
        if let Some(page) = self.page_table.page_at(self.current_page.saturating_sub(1)) {
            let behind = indices.partition_point(|index| *index < page.chunk());
            indices.rotate_left(behind);
        }
        // A pass that is still running belongs to the settings that were in
        // force when it started, so it goes now. `stop` leaves the book
        // `Complete`; the new pass replaces that below.
        self.phase.stop();
        let cancel = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let cancel_source = Arc::clone(&cancel);
        // The pass owns everything the worker needs; `Document` itself is not
        // `Send`, and both memory safeguards travel with the pass.
        let pass = ChunkLayoutPass::new(self.layout_context(self.sources.len()));
        let total = indices.len();
        let (sender, receiver) = std::sync::mpsc::channel();
        // Without threads, `drain_background_layouts` does a chunk each time it is asked.
        #[cfg(target_family = "wasm")]
        let work: Option<Box<dyn FnMut() -> bool>> = {
            let _ = (cancel_source, wait);
            let mut indices = indices.into_iter();
            Some(Box::new(move || {
                let layout = indices.next().and_then(|index| Some((index, pass.layout_pages(index).ok()?)));
                layout.is_some_and(|layout| sender.send(layout).is_ok())
            }))
        };
        #[cfg(not(target_family = "wasm"))]
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            for &index in &indices {
                if cancel_source.load(std::sync::atomic::Ordering::SeqCst) != 0 {
                    break;
                }
                let Ok(layout) = pass.layout_pages(index) else {
                    break;
                };
                if sender.send((index, layout)).is_err() {
                    break;
                }
            }
        });
        self.phase = LayoutPhase::Completing(BackgroundLayout {
            total,
            done: 0,
            receiver,
            cancel,
            #[cfg(target_family = "wasm")]
            work,
        });
    }

    /// Installs the layouts the background worker has finished.
    ///
    /// The reader's position is kept on the same chunk and local page, so the
    /// page numbers can move under it without the content jumping. Returns
    /// whether the page table changed.
    pub fn drain_background_layouts(&mut self) -> bool {
        let mut received = Vec::new();
        let mut finished = false;
        let none_left;
        {
            let LayoutPhase::Completing(job) = &mut self.phase else {
                return false;
            };
            #[cfg(target_family = "wasm")]
            if job.work.as_mut().is_some_and(|work| !work()) {
                job.work = None;
            }
            loop {
                match job.receiver.try_recv() {
                    Ok(item) => received.push(item),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
            none_left = finished || job.done >= job.total;
        }
        // Remember where the reader is by (chunk, local page): the page numbers
        // of the earlier chunks change as their layouts are installed.
        let anchor = self
            .page_table
            .page_at(self.current_page.saturating_sub(1))
            .map(|page| {
                (
                    page.chunk(),
                    self.current_page
                        .saturating_sub(self.page_table.first_page(page.chunk())),
                )
            });
        let mut installed = 0usize;
        for (index, layout) in received {
            if !self.page_table.needs_layout(index) {
                continue;
            }
            self.page_table.install(index, layout);
            installed += 1;
        }
        if installed == 0 {
            if none_left {
                self.phase = LayoutPhase::Complete;
            }
            return false;
        }
        self.rebuild_view();
        if let Some((chunk, local)) = anchor {
            let first = self.page_table.first_page(chunk);
            let count = self
                .page_table
                .layout(chunk)
                .map(|layout| layout.pages.len())
                .unwrap_or(1);
            self.current_page = first + local.min(count.saturating_sub(1));
        }
        // KOReader polls this to notice that page numbers changed and to put
        // the reader back on its XPointer (ReaderRolling:handlePartialRerendering).
        self.background_installs = self.background_installs.saturating_add(installed as i64);
        let mut stop = false;
        if let LayoutPhase::Completing(job) = &mut self.phase {
            job.done += installed;
            stop = finished || job.done >= job.total;
        }
        if stop {
            self.phase = LayoutPhase::Complete;
        }
        true
    }

    /// Lays out `page`'s chunk if it still holds a provisional page list.
    ///
    /// Returns the page index to use: a chunk whose page count changes moves the
    /// pages after it, including the requested page.
    pub fn ensure_page_layout(&mut self, page: usize) -> Result<usize> {
        let Some(index) = page.checked_sub(1) else {
            return Ok(page);
        };
        let Some(snapshot) = self.page_table.page_at(index) else {
            return Ok(page);
        };
        let chunk = snapshot.chunk();
        if !self.page_table.needs_layout(chunk) {
            return Ok(page);
        }
        let old_head = self.page_table.first_page(chunk);
        let old_count = self
            .page_table
            .layout(chunk)
            .map(|layout| layout.pages.len())
            .unwrap_or(0);
        let local = page.saturating_sub(old_head);
        self.lay_out_chunk_now(chunk)?;
        self.rebuild_view();
        let new_count = self
            .page_table
            .layout(chunk)
            .map(|layout| layout.pages.len())
            .unwrap_or(1);
        self.rebase_pages(chunk, old_count, new_count);
        Ok(old_head + local.min(new_count.saturating_sub(1)))
    }

    /// Lays out the chunk an XPointer points into, if it is still provisional.
    ///
    /// Every XPointer names its `DocFragment` (spine item), and a spine item
    /// belongs to exactly one chunk, so the target chunk is known without the
    /// page list.
    pub fn ensure_xpointer_layout(&mut self, xpointer: &str) -> Result<()> {
        let Ok(position) = parse_text_position(xpointer) else {
            return Ok(());
        };
        let Some(chunk) = self.spine_to_chunk.get(&position.spine_index).copied() else {
            return Ok(());
        };
        if self.page_table.needs_layout(chunk) {
            let head = self.page_table.first_page(chunk);
            let _ = self.ensure_page_layout(head)?;
        }
        Ok(())
    }

    /// The first chunk whose HTML passes a test, as the page it starts on and how many pages it has. Only that one is laid
    /// out.
    pub fn find_chunk(&mut self, test: impl Fn(&str) -> bool) -> Result<Option<(usize, usize)>> {
        for index in 0..self.sources.len() {
            if !test(&self.sources[index].text()?) {
                continue;
            }
            if self.page_table.needs_layout(index) {
                let head = self.page_table.first_page(index);
                self.ensure_page_layout(head)?;
            }
            return Ok(Some((self.page_table.first_page(index), self.page_table.pages_in_chunk(index))));
        }
        Ok(None)
    }

    /// The page a link leads to, laying out only the part of the book it is in. `None` when there is no such place.
    pub fn page_at_href(&mut self, href: &str) -> Result<Option<usize>> {
        const MOST: usize = 12;
        let key = href_key(href);
        let start = self.href_first_page.get(&key.0).and_then(|page| self.chunk_of_page(*page));
        let Some(start) = start else { return Ok(None) };
        // A long file is in several chunks.
        for chunk in start..(start + MOST).min(self.sources.len()) {
            let head = self.page_table.first_page(chunk);
            if chunk > start && self.href_first_page.iter().any(|(path, page)| *page == head && *path != key.0) {
                break;
            }
            self.ensure_page_layout(head)?;
            if let Some(page) = self.href_pages.get(&key) {
                return Ok(Some(*page));
            }
        }
        Ok(None)
    }

    /// The page after a share of the text, from 0 to 1, laying out only the part of the book it is in.
    pub fn page_at_share(&mut self, share: f32) -> Result<usize> {
        let all: usize = self.sources.iter().map(|source| source.text_len).sum();
        let mut left = (share.clamp(0.0, 1.0) as f64 * all as f64) as usize;
        for chunk in 0..self.sources.len() {
            let length = self.sources[chunk].text_len;
            if left < length {
                self.ensure_page_layout(self.page_table.first_page(chunk))?;
                let pages = self.page_table.pages_in_chunk(chunk);
                return Ok(self.page_table.first_page(chunk) + (left * pages / length).min(pages.saturating_sub(1)));
            }
            left -= length;
        }
        // At 100% the loop never selects a chunk. Its estimated last page
        // cannot be used to resolve a reading position.
        self.ensure_page_layout(self.page_count())?;
        Ok(self.page_count())
    }

    /// How much of the text comes before each chunk, from 0 to 1, and 1 at the end.
    pub fn chunk_shares(&self) -> Vec<f64> {
        let all: usize = self.sources.iter().map(|source| source.text_len).sum();
        let mut before = 0;
        let starts = self.sources.iter().map(|source| {
            let start = before as f64 / all.max(1) as f64;
            before += source.text_len;
            start
        });
        starts.collect::<Vec<_>>().into_iter().chain([1.0]).collect()
    }

    /// How many chunks there are.
    pub fn chunks(&self) -> usize {
        self.sources.len()
    }

    /// The page a chunk starts on, as far as is known now.
    pub fn chunk_starts_on(&self, index: usize) -> usize {
        self.page_table.first_page(index)
    }

    /// The chunk a page is in, and the one a place is in. Neither needs anything to be laid out.
    pub fn chunk_of_page(&self, page: usize) -> Option<usize> {
        self.page_table.page_at(page.checked_sub(1)?).map(|page| page.chunk())
    }

    pub fn chunk_of_xpointer(&self, xpointer: &str) -> Option<usize> {
        self.spine_to_chunk.get(&parse_text_position(xpointer.trim()).ok()?.spine_index).copied()
    }

    /// Whether the HTML of a chunk passes a test, without laying it out.
    pub fn chunk_passes(&self, index: usize, test: impl Fn(&str) -> bool) -> Result<bool> {
        Ok(test(&self.sources[index].text()?))
    }

    /// Lays out every chunk that still lacks a layout for the current settings,
    /// synchronously.
    ///
    /// Whole-book queries that cannot work from estimates call this: full-text
    /// search walks every page. It is exactly the background pass's work, so it
    /// is only worth calling when the answer has to be complete right now.
    pub fn ensure_layout_complete(&mut self) -> Result<()> {
        let missing: Vec<usize> = self.page_table.pending();
        if missing.is_empty() {
            return Ok(());
        }
        let anchor = self.current_anchor();
        let pass = ChunkLayoutPass::new(self.layout_context(self.sources.len()));
        for index in missing {
            // Only the page metadata is needed here; the DOM of the chunk that
            // is on screen stays the active one.
            let layout = pass.layout_pages(index)?;
            self.page_table.install(index, layout);
        }
        self.rebuild_view();
        if let Some(anchor) = anchor {
            self.restore_anchor(anchor);
        }
        Ok(())
    }

    /// Lays out the book, building the page list, TOC page numbers and page
    /// map. Cheap to call more than once.
    ///
    /// This is where the open decides between the full pass and the lazy one:
    /// the reader parses on `loadDocument` and lays out on `renderDocument`
    /// (cre-lua's deferred open), so a decision taken in the constructor would
    /// never run there.
    pub fn ensure_layout(&mut self) -> Result<()> {
        self.ensure_layout_body()
    }

    fn ensure_layout_body(&mut self) -> Result<()> {
        if self.phase.started() {
            return Ok(());
        }
        if self.prefers_lazy_open() {
            return self.begin_lazy_open();
        }
        self.phase = LayoutPhase::Complete;
        self.page_table.reset(self.sources.len());
        let count = self.sources.len();
        if count == 0 {
            self.rebuild_view();
            return Ok(());
        }
        // Chunk 0 is the page the reader opens on, and it is laid out last so
        // its DOM becomes the first active chunk without being parsed twice.
        // Page numbering only depends on chunk indices, so the order the chunks
        // are laid out in is free.
        //
        // The last chunk goes first, as a probe: how much memory one chunk's
        // layout costs is only known once one has run, and that decides how
        // many chunks can be laid out at once on this device.
        // The probe is the chunk that looks most expensive to lay out: the one
        // with the most embedded images, then the largest HTML. That chunk has
        // to be laid out anyway, so measuring it costs nothing, and it keeps
        // the worker count from being decided by a cheap text chunk while an
        // image-heavy one waits behind it.
        // Chunk 0 is never the probe: when the pass runs on one thread its DOM
        // is kept from here to the first page, and laying the other chunks out
        // next to it would add a whole chunk's layout to the peak for nothing.
        let probe_index = (1..count)
            .max_by_key(|&index| {
                let source = &self.sources[index];
                (source.images, source.text_len)
            })
            .unwrap_or(0);
        // Everything the pass needs, resolved once: options, margins, page
        // heights and the two memory safeguards.
        let pass = ChunkLayoutPass::new(self.layout_context(count));
        let pass_started = std::time::Instant::now();
        let rss_before = resident_bytes();
        let (probe_layout, doc, lines, page_starts) = pass.layout(probe_index)?;
        // Measured before the DOM is released: this is what one chunk's layout
        // costs while it is resident.
        let rss_after = resident_bytes();
        self.page_table.install(probe_index, probe_layout);
        // When the probe is the opening chunk (a cover, usually the most
        // image-heavy chunk of all) its DOM is what the first page needs, so
        // keep it instead of dropping it and parsing it again.
        let mut opening = if probe_index == 0 {
            Some((doc, lines, page_starts))
        } else {
            drop(doc);
            drop(lines);
            drop(page_starts);
            None
        };
        trim_memory();
        let workers = layout_worker_count(
            &self.memory,
            count.saturating_sub(2),
            self.sources
                .iter()
                .map(|source| source.text_len)
                .max()
                .unwrap_or(0),
            rss_before,
            rss_after,
        );
        if std::env::var_os("CRE_LAYOUT_PROFILE").is_some() {
            eprintln!(
                "profile workers={workers} probe_chunk={probe_index} rss_before={}MB rss_after={}MB",
                rss_before.map(|bytes| bytes / (1024 * 1024)).unwrap_or(0),
                rss_after.map(|bytes| bytes / (1024 * 1024)).unwrap_or(0)
            );
        }
        if workers > 1 {
            // Several chunks at once: the per-chunk work is independent, so
            // this is what the open-time pass otherwise leaves on the table.
            // Options are cheap to build here because `Document` itself is not
            // `Send` (it holds `RefCell` caches), so the workers only get the
            // pieces they need.
            let results: std::sync::Mutex<Vec<Option<ChunkLayout>>> =
                std::sync::Mutex::new((0..count).map(|_| None).collect());
            let failure: std::sync::Mutex<Option<anyhow::Error>> = std::sync::Mutex::new(None);
            let stop = std::sync::atomic::AtomicBool::new(false);
            // Workers take every chunk except the probe and the opening one.
            let next = std::sync::atomic::AtomicUsize::new(1);
            let work = ChunkLayoutWork {
                pass: &pass,
                results: &results,
                failure: &failure,
                stop: &stop,
                next: &next,
                probe_index,
                count,
            };
            std::thread::scope(|scope| {
                for _ in 1..workers {
                    scope.spawn(|| work.run());
                }
                work.run();
            });
            // The workers' chunks are gone, but glibc keeps their arenas. Trim
            // before the opening chunk is laid out, so that memory is returned
            // to the kernel instead of being pinned by the DOM we must keep.
            trim_memory();
            // The opening chunk is laid out afterwards, on this thread: its DOM
            // stays resident for the first page, so laying it out while the
            // workers are still running would hold it next to theirs.
            let opening = match opening.take() {
                Some(active) => active,
                None => {
                    let (layout, doc, lines, page_starts) = pass.layout(0)?;
                    self.page_table.install(0, layout);
                    (doc, lines, page_starts)
                }
            };
            if let Some(error) = failure.into_inner().unwrap() {
                return Err(error);
            }
            for (index, layout) in results.into_inner().unwrap().into_iter().enumerate() {
                if let Some(layout) = layout {
                    self.page_table.install(index, layout);
                }
            }
            let (doc, lines, page_starts) = opening;
            self.rebuild_view();
            trim_memory();
            self.install_active(0, doc, lines, page_starts);
            if std::env::var_os("CRE_LAYOUT_PROFILE").is_some() {
                eprintln!(
                    "profile layout pass: {:.1}ms chunks={count}",
                    pass_started.elapsed().as_secs_f64() * 1000.0
                );
            }
            return Ok(());
        }
        for chunk_index in 1..count {
            if chunk_index == probe_index {
                continue;
            }
            // Lays the chunk out and releases its DOM; the page metadata is all
            // the page list needs.
            let layout = pass.layout_pages(chunk_index)?;
            self.page_table.install(chunk_index, layout);
        }
        let (doc, lines, page_starts) = match opening.take() {
            Some(active) => active,
            None => {
                let (layout, doc, lines, page_starts) = pass.layout(0)?;
                self.page_table.install(0, layout);
                (doc, lines, page_starts)
            }
        };
        self.rebuild_view();
        trim_memory();
        self.install_active(0, doc, lines, page_starts);
        if std::env::var_os("CRE_LAYOUT_PROFILE").is_some() {
            eprintln!(
                "profile layout pass: {:.1}ms chunks={count}",
                pass_started.elapsed().as_secs_f64() * 1000.0
            );
        }
        Ok(())
    }
}
