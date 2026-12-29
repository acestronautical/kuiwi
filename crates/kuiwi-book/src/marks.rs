//! Places in a book, and the words at them. A place is text that stays valid when the page layout changes.

use anyhow::Result;
use cre_lib::{PagePosition, TextBox};

use crate::Book;

/// Some words, from one place to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub start: String,
    pub end: String,
    pub text: String,
}

/// Part of a page, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl From<&TextBox> for Area {
    fn from(b: &TextBox) -> Self {
        // The engine's box is as tall as the line, but starts at the top of the letters.
        Self { x: b.x, y: b.y - b.height * 0.16, w: b.width, h: b.height }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub page: usize,
    pub text: String,
    /// What it points to, when it is a footnote.
    pub note: Option<String>,
}

/// Whether a link looks like the mark of a footnote: "12", "[3]" or "*".
fn is_mark(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.chars().count() <= 6 && text.chars().filter(|c| c.is_alphabetic()).count() <= 1
}

/// Something a search found, with the text around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub page: usize,
    pub start: String,
    pub end: String,
    pub before: String,
    pub found: String,
    pub after: String,
}

/// Letters of context before and after what a search found.
const BEFORE: usize = 45;
const AFTER: usize = 240;

fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `nth` place `query` appears in `text`, with what is around it, cut at whole words.
fn context(text: &str, query: &str, nth: usize) -> Option<(String, String, String)> {
    let lower = |c: &char| c.to_lowercase().next().unwrap_or(*c);
    let letters: Vec<char> = text.chars().collect();
    let wanted: Vec<char> = query.chars().map(|c| lower(&c)).collect();
    let at = letters
        .windows(wanted.len().max(1))
        .enumerate()
        .filter(|(_, window)| window.iter().map(lower).eq(wanted.iter().copied()))
        .nth(nth)?
        .0;
    let end = at + wanted.len();
    let mut from = at.saturating_sub(BEFORE);
    while from > 0 && from < at && !letters[from - 1].is_whitespace() {
        from += 1;
    }
    let to = (end + AFTER).min(letters.len());
    let part = |range: std::ops::Range<usize>| letters[range].iter().collect::<String>();
    Some((part(from..at), part(at..end), part(end..to)))
}

/// Only the letters and digits of some HTML or text, so that the same words match however they are set.
fn letters(html: &str) -> String {
    let mut letters = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(c) = rest.chars().next() {
        // Tags, and names of signs such as "&nbsp;".
        let skip = match c {
            '<' => rest.find('>').map(|end| end + 1),
            '&' => rest.bytes().take(10).position(|b| b == b';').map(|end| end + 1),
            _ => None,
        };
        if skip.is_none() && c.is_alphanumeric() {
            letters.extend(c.to_lowercase());
        }
        rest = &rest[skip.unwrap_or(c.len_utf8())..];
    }
    letters
}

/// Letters that are enough to tell one passage of a book from every other.
const PASSAGE: usize = 60;

impl Book {
    /// The page where the text of a page from another copy of this book is.
    pub fn page_like(&mut self, text: &str) -> Result<Option<usize>> {
        let text: Vec<char> = letters(text).chars().collect();
        // The first words may be spelled or split differently there, so later ones do too.
        let passages: Vec<String> = text.as_chunks::<PASSAGE>().0.iter().map(|passage| passage.iter().collect()).collect();
        let Some((first, count)) = self.doc.find_chunk(|html| {
            let html = letters(html);
            passages.iter().any(|passage| html.contains(passage))
        })?
        else {
            return Ok(None);
        };
        let (mut part, mut ends) = (String::new(), Vec::new());
        for page in first..first + count {
            part.push_str(&letters(&self.doc.searchable_text(page)?));
            ends.push(part.len());
        }
        let at = passages.iter().find_map(|passage| part.find(passage));
        Ok(at.map(|at| first + ends.partition_point(|end| *end <= at)))
    }

    /// The place at the top of a page.
    pub fn place(&self, page: usize) -> Result<String> {
        self.doc.xpointer_from_page(page)
    }

    /// The page that holds a place, laying out that part of the book if it has to.
    pub fn page_of(&mut self, place: &str) -> Result<usize> {
        self.doc.ensure_xpointer_layout(place)?;
        self.doc.page_from_xpointer(place)
    }

    /// The same, going only by what is laid out already.
    pub fn page_now(&self, place: &str) -> Option<usize> {
        self.doc.page_from_xpointer(place).ok()
    }

    /// The word at a point.
    pub fn word(&self, page: usize, x: f32, y: f32) -> Result<Option<Span>> {
        let word = self.doc.word_at(PagePosition { page, x, y })?;
        Ok(word.filter(|word| !word.text.trim().is_empty()).map(|word| {
            let start = word.xpointer_range.start.to_xpointer();
            let end = word.xpointer_range.end.as_ref().map_or_else(|| start.clone(), |end| end.to_xpointer());
            Span { start, end, text: tidy(&word.text) }
        }))
    }

    /// Everything from one span to another, whichever comes first.
    pub fn join(&self, a: &Span, b: &Span) -> Result<Span> {
        // Positive when the second comes later.
        let a_first = self.doc.compare_xpointers(&a.start, &b.start)? >= 0;
        let (start, end) = if a_first { (&a.start, &b.end) } else { (&b.start, &a.end) };
        let text = tidy(&self.doc.text_between_xpointers(start, end)?);
        Ok(Span { start: start.clone(), end: end.clone(), text })
    }

    /// Whether two spans share any words.
    pub fn overlap(&self, a: (&str, &str), b: (&str, &str)) -> Result<bool> {
        Ok(self.doc.compare_xpointers(a.0, b.1)? > 0 && self.doc.compare_xpointers(b.0, a.1)? > 0)
    }

    /// Where a span appears on a page, one area for each line.
    pub fn areas(&self, page: usize, start: &str, end: &str) -> Result<Vec<Area>> {
        let first = self.doc.page_from_xpointer(start)?;
        let last = self.doc.page_from_xpointer(end)?;
        if !(first..=last).contains(&page) {
            return Ok(Vec::new());
        }
        let boxes = self.doc.boxes_between_xpointers(start, end)?;
        Ok(boxes.iter().filter(|b| b.page == page && b.width > 0.5).map(Area::from).collect())
    }

    /// Finds text anywhere in the book, ignoring case.
    pub fn search(&mut self, query: &str) -> Result<Vec<Hit>> {
        let query = tidy(query);
        if query.is_empty() {
            return Ok(Vec::new());
        }
        self.doc.ensure_layout_complete()?;
        let mut hits: Vec<Hit> = Vec::new();
        let mut page_text = (0, String::new());
        let mut nth = 0;
        for hit in self.doc.find_text_with(&query, true, false, None)? {
            if hit.page != page_text.0 {
                page_text = (hit.page, tidy(&self.doc.searchable_text(hit.page)?));
                nth = 0;
            }
            let (before, found, after) =
                context(&page_text.1, &query, nth).unwrap_or_else(|| (String::new(), query.clone(), String::new()));
            nth += 1;
            let start = hit.xpointer_range.start.to_xpointer();
            let end = hit.xpointer_range.end.as_ref().map_or_else(|| start.clone(), |end| end.to_xpointer());
            hits.push(Hit { page: hit.page, start, end, before, found, after });
        }
        Ok(hits)
    }

    /// Where a link at this point, or close to it, leads, and its words.
    fn near_link(&self, page: usize, x: f32, y: f32) -> Result<Option<(String, String)>> {
        // Links can be a single raised number, and fingers are wide. The small steps are for a thin "1".
        let reach = self.style.dpi as f32 / 300.0 * 26.0;
        for (dx, dy) in [(0.0, 0.0), (-0.35, 0.0), (0.35, 0.0), (-0.9, 0.0), (0.9, 0.0), (0.0, 0.8), (0.0, -0.8)] {
            let (x, y) = (x + dx * reach, y + dy * reach);
            let Some(link) = self.doc.link_at(PagePosition { page, x, y })? else {
                continue;
            };
            // Beside a line, the engine answers with the nearest word on it, which may be far away.
            let Some(word) = self.word(page, x, y)? else {
                continue;
            };
            let areas = self.areas(page, &word.start, &word.end)?;
            if areas.iter().any(|a| x >= a.x - reach && x <= a.x + a.w + reach && y >= a.y - reach && y <= a.y + a.h + reach) {
                return Ok(Some(link));
            }
        }
        Ok(None)
    }

    /// The link at a point.
    pub fn link(&mut self, page: usize, x: f32, y: f32) -> Result<Option<Link>> {
        let Some((href, text)) = self.near_link(page, x, y)? else {
            return Ok(None);
        };
        self.doc.ensure_layout_complete()?;
        let Ok(to) = self.doc.page_from_href(&href) else {
            return Ok(None);
        };
        // Notes come after what they are about, so a number that points back is the way out of one.
        let note = if is_mark(&text) && to >= page { self.doc.text_at_href(&href)? } else { None };
        Ok(Some(Link { page: to, text: tidy(&text), note }))
    }
}

#[cfg(test)]
mod tests {
    use super::{context, is_mark};

    #[test]
    fn footnote_marks_are_told_from_other_links() {
        assert!(["12", "[3]", "*", "†", "a", " 101 "].into_iter().all(is_mark));
        assert!(!["", "Chapter 1", "here", "1234567"].into_iter().any(is_mark));
    }

    #[test]
    fn search_results_show_the_right_occurrence() {
        let text = "Alice was tired. The Rabbit ran past alice, and ALICE followed.";
        let (before, found, after) = context(text, "alice", 1).unwrap();
        assert_eq!((before.as_str(), found.as_str()), ("Alice was tired. The Rabbit ran past ", "alice"));
        assert!(after.starts_with(", and"));
        assert_eq!(context(text, "alice", 2).unwrap().1, "ALICE");
        assert_eq!(context(text, "alice", 3), None);
    }

    #[test]
    fn context_starts_at_a_whole_word() {
        let text = "extraordinarily long introductions precede the interesting word needle here";
        assert_eq!(context(text, "needle", 0).unwrap().0, "introductions precede the interesting word ");
    }
}
