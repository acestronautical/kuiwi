//! Full-text search.
//!
//! `find_text` walks every laid-out chunk's line entries and returns one hit
//! per match, sorted and optionally filtered by direction from the reader's
//! position. It needs the whole book laid out (see `ensure_layout_complete`).

use crate::support::hyperlinks::is_word_char;
use super::xpointer;
use crate::*;
use anyhow::bail;

impl Document {
    pub fn find_text(&self, query: &str) -> Result<Vec<SearchHit>> {
        self.find_text_with(query, false, false, None)
    }

    pub fn find_text_with(
        &self,
        query: &str,
        case_insensitive: bool,
        pattern_is_regex: bool,
        max_hits: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        self.find_text_with_search_flags(query, case_insensitive, pattern_is_regex, 0, max_hits)
    }

    pub fn find_text_with_search_flags(
        &self,
        query: &str,
        case_insensitive: bool,
        pattern_is_regex: bool,
        search_flags: i32,
        max_hits: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        if max_hits.is_some_and(|max_hits| max_hits == 0) {
            return Ok(Vec::new());
        }
        self.find_text_matches(
            query,
            case_insensitive,
            pattern_is_regex,
            search_flags,
            None,
            max_hits,
            None,
        )
    }

    pub fn find_text_with_direction(
        &self,
        query: &str,
        case_insensitive: bool,
        pattern_is_regex: bool,
        origin: i32,
        reverse: bool,
        max_hits: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        self.find_text_with_direction_flags(
            query,
            case_insensitive,
            pattern_is_regex,
            origin,
            reverse,
            0,
            max_hits,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn find_text_with_direction_flags(
        &self,
        query: &str,
        case_insensitive: bool,
        pattern_is_regex: bool,
        origin: i32,
        reverse: bool,
        search_flags: i32,
        max_hits: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        if max_hits.is_some_and(|max_hits| max_hits == 0) {
            return Ok(Vec::new());
        }
        self.find_text_matches(
            query,
            case_insensitive,
            pattern_is_regex,
            search_flags,
            Some((origin, reverse)),
            max_hits,
            None,
        )
    }

    /// The same as `find_text_with`, in one chunk only, and whatever the capitals. Only that one is laid out, if it is not yet.
    pub fn find_text_in_chunk(&mut self, chunk: usize, query: &str, max_hits: usize) -> Result<Vec<SearchHit>> {
        if self.page_table.needs_layout(chunk) {
            self.ensure_page_layout(self.page_table.first_page(chunk))?;
        }
        self.find_text_matches(query, true, false, 0, None, Some(max_hits), Some(chunk))
    }

    /// The lines of a page for searching. A word broken across two pages is
    /// whole on the first of them, and blanked out on the second.
    fn searchable_lines(&self, page: usize) -> Result<Vec<crate::SnapshotLine>> {
        let mut lines = self.page_snapshot_boxes(page)?;
        let Some(meta) = self.page_table.page_at(page.saturating_sub(1)) else {
            return Ok(lines);
        };
        let chunk_index = meta.chunk();
        let line_base = self.page_table.line_base(chunk_index);
        let rest_of_word = |text: &str| text.find(|c| !is_word_char(c)).unwrap_or(text.len());
        self.with_active_chunk(chunk_index, |active| {
            if let Some(first) = lines.first_mut()
                && let Some(local) = first.global_line.checked_sub(line_base + 1)
                && active.lines.get(local).is_some_and(|line| line.hyphenated)
            {
                let end = rest_of_word(&first.text);
                first.text.replace_range(..end, &" ".repeat(end));
            }
            if let Some(last) = lines.last_mut()
                && last.hyphenated
                && let Some(line) = last
                    .global_line
                    .checked_sub(line_base)
                    .and_then(|local| active.lines.get(local))
                && let Some(text) = active.doc.node(line.node_id).inline_text()
                && let Some(rest) = text.get(line.text_end..)
            {
                last.text.push_str(&rest[..rest_of_word(rest)]);
            }
            Ok(())
        })?;
        Ok(lines)
    }

    /// The text of a page as searching sees it.
    pub fn searchable_text(&self, page: usize) -> Result<String> {
        let mut text = String::new();
        let mut in_word = false;
        for line in self.searchable_lines(page)? {
            let joined = std::mem::replace(&mut in_word, line.hyphenated);
            if !text.is_empty() && !joined {
                text.push('\n');
            }
            text.push_str(&line.text);
        }
        Ok(text)
    }

    #[allow(clippy::too_many_arguments)]
    fn find_text_matches(
        &self,
        query: &str,
        case_insensitive: bool,
        pattern_is_regex: bool,
        search_flags: i32,
        direction: Option<(i32, bool)>,
        max_hits: Option<usize>,
        only: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        if query.is_empty() {
            bail!("search query must not be empty");
        }
        if only.is_none() && !self.page_table.all_fresh() {
            // A lazily opened book (or one whose background pass is still
            // running) has no lines for its unlaid chunks, and skipping them
            // would silently hide matches.
            bail!("full-text search needs every chunk laid out; call ensure_layout_complete()");
        }

        let literal = !pattern_is_regex || (search_flags & SEARCH_FLAGS_LITERAL) != 0;
        let pattern = if literal {
            // Any space, as a phrase can go on in the next line.
            regex::escape(query).replace(' ', r"\s+")
        } else if (search_flags & SEARCH_FLAGS_COMMENTS) != 0 {
            format!("(?x){query}")
        } else {
            query.to_string()
        };
        let mut builder = regex::RegexBuilder::new(&pattern);
        builder.case_insensitive(
            case_insensitive || (search_flags & SEARCH_FLAGS_CASE_INSENSITIVE) != 0,
        );
        if (search_flags & SEARCH_FLAGS_DOTALL) != 0 {
            builder.dot_matches_new_line(true);
        }
        if (search_flags & SEARCH_FLAGS_MULTILINE) != 0 {
            builder.multi_line(true);
        }
        let re = builder.build()?;

        let mut hits = Vec::new();
        // The direction filter only depends on the current page, so it can run
        // while pages are walked in reading order instead of over the whole
        // book's hits afterwards. A forward search can then stop once it has
        // the requested number of hits, and a reverse one keeps only the
        // window that survives the final truncation.
        let current_page = self.current_page();
        let reverse = direction.is_some_and(|(_, reverse)| reverse);
        let keep = max_hits.unwrap_or(usize::MAX);
        // Iterate the page list itself rather than indexing it by
        // `page_count()`: the count floors at one so the reader always has a
        // page, while a document with no chunks (supported by the layout via
        // its `count == 0` branches) has an empty list and would index out of
        // bounds here. There is nothing to search in that case.
        for (page_index, meta) in self.page_table.pages_iter().enumerate() {
            let page = page_index + 1;
            if only.is_some_and(|only| only != meta.chunk()) {
                continue;
            }
            if let Some((origin, _)) = direction {
                let before_origin = if origin == -1 {
                    page <= current_page
                } else {
                    page >= current_page
                };
                let keep_page = if reverse {
                    !before_origin
                } else {
                    before_origin
                };
                if !keep_page {
                    // Pages only move forward in reading order, so a page past
                    // the origin that the filter drops ends the scan.
                    if page > current_page {
                        break;
                    }
                    continue;
                }
            }
            let chunk_index = meta.chunk();
            let line_base = self.page_table.line_base(chunk_index);
            let snapshot = self.searchable_lines(page)?;
            let mut page_text = String::new();
            let mut spans = Vec::with_capacity(snapshot.len());
            let mut in_word = false;
            for line in &snapshot {
                let joined = std::mem::replace(&mut in_word, line.hyphenated);
                if !page_text.is_empty() && !joined {
                    page_text.push('\n');
                }
                let start = page_text.len();
                page_text.push_str(&line.text);
                spans.push((
                    line.global_line,
                    start,
                    page_text.len(),
                    TextBox {
                        text: line.text.clone(),
                        page,
                        x: line.x,
                        y: line.y,
                        width: line.width,
                        height: line.height,
                    },
                ));
            }

            for mat in re.find_iter(&page_text) {
                let start = mat.start();
                let end = mat.end();
                if start == end {
                    continue;
                }

                let Some(start_index) = spans.iter().position(|(_, span_start, span_end, _)| {
                    start >= *span_start && start < *span_end
                }) else {
                    continue;
                };
                let last = end - 1;
                let Some(end_index) = spans.iter().position(|(_, span_start, span_end, _)| {
                    last >= *span_start && last < *span_end
                }) else {
                    continue;
                };

                let (start_line_index, start_span, _, _) = &spans[start_index];
                let (end_line_index, end_span, _, end_box) = &spans[end_index];
                let local_start = start - start_span;
                let local_end = (end - end_span).min(end_box.text.len());
                let Some(local_start_line) = start_line_index.checked_sub(line_base) else {
                    continue;
                };
                let Some(local_end_line) = end_line_index.checked_sub(line_base) else {
                    continue;
                };

                let Ok((start_position, end_position)) =
                    self.with_active_chunk(chunk_index, |active| {
                        let start_position = xpointer::position_for_line_offset(
                            &active.doc,
                            &active.layout_maps,
                            &active.lines[local_start_line],
                            local_start,
                        )?;
                        let end_position = xpointer::position_for_line_offset(
                            &active.doc,
                            &active.layout_maps,
                            &active.lines[local_end_line],
                            local_end,
                        )
                        .ok();
                        Ok((start_position, end_position))
                    })
                else {
                    continue;
                };

                let hit = SearchHit {
                    page,
                    xpointer_range: XPointerRange {
                        start: start_position,
                        end: end_position,
                        id: None,
                    },
                    rects: spans[start_index..=end_index]
                        .iter()
                        .map(|(_, _, _, text_box)| text_box.clone())
                        .collect(),
                };
                if reverse {
                    // Keep the last `keep` hits of reading order: reversing
                    // them puts exactly what truncating the full result kept.
                    hits.push(hit);
                    if hits.len() > keep {
                        hits.remove(0);
                    }
                } else {
                    hits.push(hit);
                    if hits.len() >= keep {
                        return Ok(hits);
                    }
                }
            }
        }
        if reverse {
            hits.reverse();
        }
        Ok(hits)
    }
}
