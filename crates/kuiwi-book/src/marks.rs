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

impl Book {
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
                page_text = (hit.page, tidy(&self.doc.page_text(hit.page)?));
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

    /// The page a link at this point goes to.
    pub fn link(&mut self, page: usize, x: f32, y: f32) -> Result<Option<usize>> {
        let links = self.doc.page_links(page, true)?;
        // Links can be a single raised number, so a near miss counts.
        let near = |area: &TextBox| {
            x >= area.x - 14.0 && x <= area.x + area.width + 14.0 && y >= area.y - 10.0 && y <= area.y + area.height + 10.0
        };
        let Some(link) = links.iter().find(|link| link.rects.iter().any(near)) else {
            return Ok(None);
        };
        self.doc.ensure_layout_complete()?;
        Ok(self.doc.page_from_href(&link.href).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::context;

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
