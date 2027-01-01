//! Places in a book, and the words at them. A place is text that stays valid when the page layout changes.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use anyhow::Result;
use cre_lib::{PagePosition, TextBox};

use crate::flow::Flow;

/// Some words, from one place to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub start: String,
    pub end: String,
    pub text: String,
}

/// The pages of places that were looked for.
#[derive(Default)]
pub(crate) struct Places {
    /// How many parts and pages were counted then.
    counted: (usize, usize),
    pages: HashMap<String, Option<usize>>,
}

/// Part of a page, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub(crate) fn has(&self, x: f32, y: f32) -> bool {
        (self.x..=self.x + self.w).contains(&x) && (self.y..=self.y + self.h).contains(&y)
    }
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
    /// When it was found. Later, `Book::hit_page` knows better.
    pub page: usize,
    /// The part of the book it is in, and how many pages into that.
    pub(crate) part: (usize, usize),
    pub start: String,
    pub end: String,
    pub before: String,
    pub found: String,
    pub after: String,
}

/// A search that goes through a book part by part.
#[derive(Clone, Debug, Default)]
pub struct Search {
    pub(crate) query: String,
    pub(crate) part: usize,
    pub(crate) parts: usize,
    pub(crate) found: usize,
}

impl Search {
    /// Nobody looks through more, and a short word can be in a long book hundreds of thousands of times.
    pub const MOST: usize = 1000;

    pub fn new(query: &str) -> Self {
        Self { query: tidy(query), ..Self::default() }
    }

    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        self.part as f32 / self.parts.max(1) as f32
    }
}

/// What comes after a tag or a comment. A value in quotes can have a `>` too.
fn after_tag(tag: &str) -> &str {
    if tag.starts_with("!--") {
        return tag.find("-->").map_or("", |end| &tag[end + 3..]);
    }
    let mut quote = None;
    for (at, c) in tag.char_indices() {
        match (c, quote) {
            ('>', None) => return &tag[at + 1..],
            ('"' | '\'', None) => quote = Some(c),
            (c, Some(open)) if c == open => quote = None,
            _ => {}
        }
    }
    ""
}

/// Whether words may be in some HTML. It can be wrong when they are not, but never when they are. Spaces do not count, as a line or
/// a paragraph can end anywhere.
fn may_have(html: &str, query: &str) -> bool {
    let plain = |text: &mut String, c: char| {
        // Soft hyphens and the like cannot be seen.
        if !c.is_whitespace() && !matches!(c, '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}') {
            text.extend(c.to_lowercase());
        }
    };
    let mut wanted = String::new();
    query.chars().for_each(|c| plain(&mut wanted, c));
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '<' => rest = after_tag(rest),
            '&' => {
                let Some(end) = rest.find(';').filter(|end| *end <= 10) else {
                    plain(&mut text, c);
                    continue;
                };
                let name = &rest[..end];
                let number = name.strip_prefix('#').and_then(|number| match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => number.parse().ok(),
                });
                let sign = number.and_then(char::from_u32).or(match name {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" | "shy" => Some(' '),
                    _ => None,
                });
                // One this does not know could be anything.
                let Some(sign) = sign else { return true };
                plain(&mut text, sign);
                rest = &rest[end + 1..];
            }
            c => plain(&mut text, c),
        }
    }
    text.contains(&wanted)
}

/// Letters of context before and after what a search found.
const BEFORE: usize = 45;
const AFTER: usize = 240;

pub(crate) fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `nth` place `query` appears in `text`, with what is around it, cut at whole words.
pub(crate) fn context(text: &str, query: &str, nth: usize) -> Option<(String, String, String)> {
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

impl Flow {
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

    /// The letters on each page of a chunk, with the page it starts on. Pictures and gaps make pages a poor measure.
    fn letters(&self, chunk: usize) -> (usize, Vec<usize>) {
        let first = self.doc.chunk_starts_on(chunk);
        let end = if chunk + 1 < self.doc.chunks() { self.doc.chunk_starts_on(chunk + 1) } else { self.pages() + 1 };
        let count = |page| self.text(page).map_or(0, |text| text.chars().filter(|c| c.is_alphanumeric()).count());
        (first, (first..end.max(first + 1)).map(count).collect())
    }

    pub fn share(&self, page: usize) -> f32 {
        let shares = self.doc.chunk_shares();
        let chunk = (0..self.doc.chunks()).rev().find(|chunk| self.doc.chunk_starts_on(*chunk) <= page).unwrap_or(0);
        let (first, letters) = self.letters(chunk);
        let before: usize = letters.iter().take(page.saturating_sub(first)).sum();
        // A little into the page, so that it does not come out as the end of the one before.
        let into = (before as f64 + 0.5) / letters.iter().sum::<usize>().max(1) as f64;
        (shares[chunk] + (shares[chunk + 1] - shares[chunk]) * into.min(1.0)) as f32
    }

    pub fn page_at(&mut self, share: f32) -> Result<usize> {
        // This has that part of the book laid out.
        self.doc.page_at_share(share)?;
        let (shares, share) = (self.doc.chunk_shares(), f64::from(share));
        let chunk = (0..self.doc.chunks()).rev().find(|chunk| shares[*chunk] <= share).unwrap_or(0);
        let (first, letters) = self.letters(chunk);
        let into = (share - shares[chunk]) / (shares[chunk + 1] - shares[chunk]).max(f64::EPSILON) * letters.iter().sum::<usize>() as f64;
        let mut before = 0.0;
        for (n, count) in letters.iter().enumerate() {
            before += *count as f64;
            if into < before {
                return Ok(first + n);
            }
        }
        Ok((first + letters.len() - 1).clamp(1, self.pages().max(1)))
    }

    /// Where another program left off: at a link into the book or a position in its file if there is one, or else after a share of its
    /// text.
    pub fn page_left(&mut self, share: f32, link: Option<&str>, position: Option<u32>) -> Result<usize> {
        if let Some(link) = link
            && let Some(page) = self.doc.page_at_href(link)?
        {
            return Ok(page);
        }
        // The engine changes the text of such files, so what counts is the words there.
        if let Some(text) = position.and_then(|position| crate::details::text_at(&self.path, position))
            && let Some(page) = self.page_like(&text)?
        {
            return Ok(page);
        }
        // It is not exact, and reading a page again is better than missing one.
        let page = self.doc.page_at_share(share)?;
        if page > 1 && let Some(chunk) = self.doc.chunk_of_page(page)
            && self.doc.chunk_starts_on(chunk) == page
        {
            // The preceding chapter may still have an estimated page count.
            self.doc.ensure_page_layout(page - 1)?;
            return Ok(self.doc.chunk_starts_on(chunk).saturating_sub(1).max(1));
        }
        Ok(page.saturating_sub(1).max(1))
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

    /// The same, going only by the pages that are counted already. The first time for each place can take a while, as its part of the
    /// book has to be laid out to find it.
    pub fn page_now(&self, place: &str) -> Option<usize> {
        let mut known = self.known_places();
        if let Some(page) = known.pages.get(place) {
            return *page;
        }
        let page = self.doc.page_from_xpointer(place).ok();
        known.pages.insert(place.into(), page);
        page
    }

    /// Whether a place is on a page, without looking further than the part of the book that page is in.
    pub fn is_on(&self, page: usize, place: &str) -> bool {
        self.doc.chunk_of_xpointer(place) == self.doc.chunk_of_page(page) && self.page_now(place) == Some(page)
    }

    /// Whether `page_now` can say at once where a place is.
    pub fn knows(&self, place: &str) -> bool {
        self.known_places().pages.contains_key(place)
    }

    /// Without those from before pages were counted further, which can have moved.
    fn known_places(&self) -> std::cell::RefMut<'_, Places> {
        let mut known = self.places.borrow_mut();
        let counted = (self.doc.laid_out().0, self.pages());
        if known.counted != counted {
            *known = Places { counted, pages: HashMap::new() };
        }
        known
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
        // Finding the exact page of one in another part of the book would take long, for each of them on every page.
        let part = |place: &str| self.doc.chunk_of_xpointer(place);
        if let (Some(first), Some(here), Some(last)) = (part(start), self.doc.chunk_of_page(page), part(end))
            && !(first..=last).contains(&here)
        {
            return Ok(Vec::new());
        }
        let first = self.doc.page_from_xpointer(start)?;
        let last = self.doc.page_from_xpointer(end)?;
        if !(first..=last).contains(&page) {
            return Ok(Vec::new());
        }
        let boxes = self.doc.boxes_between_xpointers(start, end)?;
        Ok(boxes.iter().filter(|b| b.page == page && b.width > 0.5).map(Area::from).collect())
    }

    /// The page of something that was found, which moves while pages are still being counted.
    pub fn hit_page(&self, hit: &Hit) -> usize {
        self.doc.chunk_starts_on(hit.part.0) + hit.part.1
    }

    /// Goes on with a search for a moment, and returns what that found, or nothing at the end. `page` is the one being read, which
    /// can move.
    pub fn search_on(&mut self, search: &mut Search, page: &mut usize) -> Result<Option<Vec<Hit>>> {
        const MOMENT: Duration = Duration::from_millis(30);
        let (began, parts) = (Instant::now(), self.doc.chunks());
        search.parts = parts;
        while search.part < parts && search.found < Search::MOST && !search.query.is_empty() {
            let part = search.part;
            search.part += 1;
            // Laying a part out takes much longer than looking whether it has the words.
            if self.doc.chunk_passes(part, |html| may_have(html, &search.query))? {
                self.doc.go_to_page(*page)?;
                let hits = self.search_part(part, &search.query, Search::MOST - search.found)?;
                *page = self.doc.current_page();
                search.found += hits.len();
                return Ok(Some(hits));
            }
            if began.elapsed() > MOMENT {
                return Ok(Some(Vec::new()));
            }
        }
        Ok(None)
    }

    fn search_part(&mut self, part: usize, query: &str, most: usize) -> Result<Vec<Hit>> {
        let mut hits: Vec<Hit> = Vec::new();
        let mut page_text = (0, String::new());
        let mut nth = 0;
        let found = self.doc.find_text_in_chunk(part, query, most)?;
        let first = self.doc.chunk_starts_on(part);
        for hit in found {
            if hit.page != page_text.0 {
                page_text = (hit.page, tidy(&self.doc.searchable_text(hit.page)?));
                nth = 0;
            }
            let (before, found, after) =
                context(&page_text.1, query, nth).unwrap_or_else(|| (String::new(), query.to_string(), String::new()));
            nth += 1;
            let start = hit.xpointer_range.start.to_xpointer();
            let end = hit.xpointer_range.end.as_ref().map_or_else(|| start.clone(), |end| end.to_xpointer());
            hits.push(Hit { page: hit.page, part: (part, hit.page.saturating_sub(first)), start, end, before, found, after });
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
    use super::{context, is_mark, may_have};

    #[test]
    fn footnote_marks_are_told_from_other_links() {
        assert!(["12", "[3]", "*", "†", "a", " 101 "].into_iter().all(is_mark));
        assert!(!["", "Chapter 1", "here", "1234567"].into_iter().any(is_mark));
    }

    #[test]
    fn a_part_is_only_left_out_when_it_cannot_have_the_words() {
        for html in ["<p>Whis<i>key</i>\njack</p>", "WHISKEY&nbsp;JACK", "whis\u{ad}key&#32;jack", "<p>whiskey</p><p title='>'>jack</p>", "<!-- don't > -->whiskeyjack", "caf&eacute;", "&#x57;hiskeyjack"] {
            assert!(may_have(html, "Whiskey jack"), "{html}");
        }
        assert!(may_have("Q&amp;A, R & D", "q&a") && may_have("R & D", "r & d"));
        for html in ["", "<p class='whiskeyjack'>Kruppe</p>", "whiskey and jack", "caf&#233;"] {
            assert!(!may_have(html, "Whiskeyjack"), "{html}");
        }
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
