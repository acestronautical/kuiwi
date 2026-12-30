//! Keeps the layouts of a book, so that opening it again does not have to work them out.
//!
//! Each chunk is known by its own HTML. When a book comes back with more chapters, only what is new is laid out.

use std::collections::HashMap;

use crate::pagination::chunk::{ChunkLayout, ChunkSource, LineEntry, LocalPage};
use crate::pagination::windows::PageWindow;
use crate::*;

const HEAD: &[u8; 8] = b"layouts2";

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn number(&mut self, mut number: u64) {
        while number >= 0x80 {
            self.0.push(number as u8 | 0x80);
            number >>= 7;
        }
        self.0.push(number as u8);
    }

    fn signed(&mut self, number: i64) {
        self.number((number << 1 ^ number >> 63) as u64);
    }

    fn text(&mut self, text: &str) {
        self.number(text.len() as u64);
        self.0.extend_from_slice(text.as_bytes());
    }

    /// A text that may be missing.
    fn option(&mut self, text: Option<&str>) {
        self.number(u64::from(text.is_some()));
        if let Some(text) = text {
            self.text(text);
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn number(&mut self) -> Option<u64> {
        let mut number = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.take(1)?[0];
            number |= u64::from(byte & 0x7F) << shift;
            if byte < 0x80 {
                return Some(number);
            }
        }
        None
    }

    /// How many of something follow. Each takes a byte at least, so more than that is damage.
    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.number()?).ok().filter(|count| *count <= self.0.len())
    }

    fn signed(&mut self) -> Option<i64> {
        let number = self.number()?;
        Some((number >> 1) as i64 ^ -((number & 1) as i64))
    }

    fn float(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<String> {
        let length = self.count()?;
        String::from_utf8(self.take(length)?.to_vec()).ok()
    }

    fn option(&mut self) -> Option<Option<String>> {
        if self.number()? == 0 { Some(None) } else { Some(Some(self.text()?)) }
    }
}

/// What tells a chunk from any other.
fn name(source: &ChunkSource) -> u64 {
    let step = |hash: u64, word: u64| (hash.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    let (words, rest) = source.compressed.as_chunks::<8>();
    let hash = words.iter().fold(source.text_len as u64, |hash, word| step(hash, u64::from_le_bytes(*word)));
    rest.iter().fold(hash, |hash, byte| step(hash, u64::from(*byte)))
}

fn floats(page: &LocalPage) -> [f32; 8] {
    let PageWindow { origin, own_top, own_bottom, paint_top, paint_bottom, clip_top, clip_bottom } = page.window;
    [origin, own_top, own_bottom, paint_top, paint_bottom, clip_top, clip_bottom, page.render_height]
}

fn write(out: &mut Writer, layout: &ChunkLayout) {
    out.number(layout.pages.len() as u64);
    for page in &layout.pages {
        floats(page).iter().for_each(|number| out.0.extend_from_slice(&number.to_le_bytes()));
        out.signed(page.page_flow);
    }
    out.number(layout.xpointers.len() as u64);
    layout.xpointers.iter().for_each(|xpointer| out.option(xpointer.as_deref()));
    out.number(layout.href_pages.len() as u64);
    for ((resource, fragment), page) in &layout.href_pages {
        out.text(resource);
        out.option(fragment.as_deref());
        out.number(*page as u64);
    }
    out.number(layout.lines.len() as u64);
    let (mut block, mut page) = (0, 0);
    for line in &layout.lines {
        // Mostly the same as for the line before, or a little more.
        let (next_block, next_page) = (line.block.as_raw() as i64, line.page as i64);
        out.signed(next_block.wrapping_sub(block));
        out.number(u64::from(line.offset));
        out.signed(next_page - page);
        (block, page) = (next_block, next_page);
    }
    out.number(layout.line_count as u64);
    out.signed(layout.max_flow);
}

fn read(from: &mut Reader) -> Option<ChunkLayout> {
    let pages = (0..from.count()?).map(|_| {
        let mut number = || from.float();
        let window = PageWindow {
            origin: number()?,
            own_top: number()?,
            own_bottom: number()?,
            paint_top: number()?,
            paint_bottom: number()?,
            clip_top: number()?,
            clip_bottom: number()?,
        };
        Some(LocalPage { window, render_height: number()?, page_flow: from.signed()? })
    });
    let pages = pages.collect::<Option<Vec<_>>>()?;
    let xpointers = (0..from.count()?).map(|_| from.option()).collect::<Option<Vec<_>>>()?;
    let mut href_pages = HashMap::new();
    for _ in 0..from.count()? {
        let key = (from.text()?, from.option()?);
        href_pages.insert(key, usize::try_from(from.number()?).ok().filter(|page| *page < pages.len().max(1))?);
    }
    let count = from.count()?;
    let mut lines = Vec::with_capacity(count);
    let (mut block, mut page) = (0i64, 0i64);
    for _ in 0..count {
        block = block.wrapping_add(from.signed()?);
        let offset = u32::try_from(from.number()?).ok()?;
        page = page.checked_add(from.signed()?)?;
        let page = usize::try_from(page).ok().filter(|page| *page < pages.len())?;
        lines.push(LineEntry { block: NodeKey::from_raw(block as u64), offset, page });
    }
    let line_count = usize::try_from(from.number()?).ok()?;
    let max_flow = from.signed()?;
    Some(ChunkLayout { pages, lines, xpointers, href_pages, line_count, max_flow })
}

fn read_all(kept: &[u8]) -> Option<HashMap<u64, ChunkLayout>> {
    let bytes = lz4_flex::decompress_size_prepended(kept.strip_prefix(HEAD)?).ok()?;
    let mut from = Reader(&bytes);
    let mut layouts = HashMap::new();
    while !from.0.is_empty() {
        let name = u64::from_le_bytes(from.take(8)?.try_into().ok()?);
        layouts.insert(name, read(&mut from)?);
    }
    Some(layouts)
}

fn is_same(one: &ChunkLayout, other: &ChunkLayout) -> bool {
    let bits = |layout: &ChunkLayout| layout.pages.iter().map(|page| floats(page).map(f32::to_bits)).collect::<Vec<_>>();
    one.line_count == other.line_count && one.xpointers == other.xpointers && bits(one) == bits(other)
}

impl Document {
    /// Every layout there is for the settings in force, to be given to [`Document::start_at_with`] or
    /// [`Document::use_layouts`] another time.
    pub fn layouts(&self) -> Vec<u8> {
        let mut out = Writer::default();
        for (index, source) in self.sources.iter().enumerate() {
            if let Some(layout) = self.page_table.layout(index).filter(|_| !self.page_table.needs_layout(index)) {
                out.0.extend_from_slice(&name(source).to_le_bytes());
                write(&mut out, layout);
            }
        }
        [HEAD.as_slice(), &lz4_flex::compress_prepend_size(&out.0)].concat()
    }

    /// How many chunks are laid out, and which part of the book's text that is.
    pub fn laid_out(&self) -> (usize, f32) {
        let done = (0..self.sources.len()).filter(|index| !self.page_table.needs_layout(*index));
        let (count, text) = done.fold((0, 0), |(count, text), index| (count + 1, text + self.sources[index].text_len));
        let all: usize = self.sources.iter().map(|source| source.text_len).sum();
        (count, text as f32 / all.max(1) as f32)
    }

    /// Takes in layouts from before. They have to be for the same settings: whatever is laid out already is compared, and if
    /// that differs, none are used. The page list has to be rebuilt after this. Returns how many there were.
    pub(super) fn install_kept(&mut self, kept: &[u8]) -> usize {
        let Some(mut layouts) = read_all(kept) else { return 0 };
        let names: Vec<u64> = self.sources.iter().map(name).collect();
        let is_wrong = |(index, name): (usize, &u64)| {
            !self.page_table.needs_layout(index)
                && self.page_table.layout(index).zip(layouts.get(name)).is_some_and(|(now, before)| !is_same(now, before))
        };
        if names.iter().enumerate().any(is_wrong) {
            return 0;
        }
        let mut count = 0;
        for (index, name) in names.iter().enumerate() {
            if self.page_table.needs_layout(index)
                && let Some(layout) = layouts.remove(name)
            {
                self.page_table.install(index, layout);
                count += 1;
            }
        }
        count
    }

    /// The same for a book that is open. What is still missing is laid out in the background.
    pub fn use_layouts(&mut self, kept: &[u8]) -> bool {
        let anchor = self.page_table.page_at(self.current_page.saturating_sub(1)).map(PageMeta::chunk);
        let local = anchor.map_or(0, |chunk| self.current_page.saturating_sub(self.page_table.first_page(chunk)));
        if self.install_kept(kept) == 0 {
            return false;
        }
        self.rebuild_view();
        if let Some(chunk) = anchor {
            let last = self.page_table.pages_in_chunk(chunk).saturating_sub(1);
            self.current_page = self.page_table.first_page(chunk) + local.min(last);
        }
        self.stop_background_layout();
        self.start_background_layout();
        true
    }
}
