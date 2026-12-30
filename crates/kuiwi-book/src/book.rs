//! A book of either kind: one whose text flows into pages, or one with pages of its own.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::fixed::Fixed;
use crate::flow::Flow;
use crate::marks::{Area, Hit, Link, Search, Span};
use crate::{Chapter, Page, PageStyle};

pub struct Book(Kind);

enum Kind {
    Flow(Box<Flow>),
    Fixed(Box<Fixed>),
}

/// The same question for either kind.
macro_rules! ask {
    ($book:expr, $flow:ident => $a:expr, $fixed:ident => $b:expr) => {
        match $book {
            Kind::Flow($flow) => $a,
            Kind::Fixed($fixed) => $b,
        }
    };
}

impl Book {
    /// Opens a book at a place, or at the beginning. `fonts` holds the files of the reading font, regular first.
    pub fn open(path: &Path, style: PageStyle, fonts: &[PathBuf], place: Option<&str>) -> Result<Self> {
        Self::open_with(path, style, fonts, place, None)
    }

    /// The same, with what `layouts` gave for this style before, so that not all pages have to be counted again.
    pub fn open_with(path: &Path, style: PageStyle, fonts: &[PathBuf], place: Option<&str>, kept: Option<&[u8]>) -> Result<Self> {
        if Fixed::is_for(path) {
            return Ok(Self(Kind::Fixed(Box::new(Fixed::open(path, style)?))));
        }
        Ok(Self(Kind::Flow(Box::new(Flow::open_with(path, style, fonts, place, kept)?))))
    }

    /// Whether its pages are as they are, with no text that could be set in another way.
    pub fn is_fixed(&self) -> bool {
        matches!(&self.0, Kind::Fixed(_))
    }

    pub fn is_comic(&self) -> bool {
        matches!(&self.0, Kind::Fixed(fixed) if fixed.is_comic())
    }

    /// Whether the book itself says that it is read from right to left.
    pub fn is_backwards(&self) -> bool {
        matches!(&self.0, Kind::Fixed(fixed) if fixed.is_backwards())
    }

    /// Changes how pages look. Returns the page that now holds `place`, which is on `page`.
    pub fn restyle(&mut self, style: PageStyle, fonts: &[PathBuf], page: usize, place: &str) -> Result<usize> {
        ask!(&mut self.0, book => book.restyle(style, fonts, page, place), book => {
            book.restyle(style);
            book.page_of(place)
        })
    }

    /// The book's own font that the text around a page is in, whether or not it is replaced now. Nothing if most of that is in the
    /// reader's font anyway.
    pub fn own_font(&self, page: usize) -> Option<String> {
        ask!(&self.0, book => book.own_font(page), _book => None)
    }

    /// The same for the book as a whole, going by its middle, as it may begin with a cover and a few titles.
    pub fn main_font(&self) -> Option<String> {
        ask!(&self.0, book => book.main_font(), _book => None)
    }

    /// The file of one of the book's own fonts, for showing what it looks like with some words. Nothing if it cannot write those, as
    /// books often leave out letters they do not use.
    pub fn font_file(&self, family: &str, words: &str) -> Option<Vec<u8>> {
        ask!(&self.0, book => book.font_file(family, words), _book => None)
    }

    #[cfg(test)]
    pub(crate) fn set_language(&mut self, language: &str) {
        if let Kind::Flow(book) = &mut self.0 {
            book.language = Some(language.into());
        }
    }

    pub fn style(&self) -> &PageStyle {
        ask!(&self.0, book => book.style(), book => book.style())
    }

    /// An estimate until the whole book has been laid out.
    pub fn pages(&self) -> usize {
        ask!(&self.0, book => book.pages(), book => book.pages())
    }

    /// What a page is called. Where a page of paper takes several screens, all of those have the same number.
    pub fn number(&self, page: usize) -> usize {
        ask!(&self.0, _book => page, book => book.number(page))
    }

    /// The last of those numbers.
    pub fn numbers(&self) -> usize {
        ask!(&self.0, book => book.pages(), book => book.numbers())
    }

    /// The first page with a number.
    pub fn numbered(&self, number: usize) -> usize {
        ask!(&self.0, _book => number, book => book.screen_of(number))
    }

    pub fn finish_layout(&mut self) -> Result<()> {
        ask!(&mut self.0, book => book.finish_layout(), _book => Ok(()))
    }

    /// Where every page counted so far begins and ends.
    pub fn layouts(&self) -> Vec<u8> {
        ask!(&self.0, book => book.layouts(), _book => Vec::new())
    }

    /// Takes in what `layouts` gave for this style before. Returns whether that was of any use.
    pub fn use_layouts(&mut self, kept: &[u8]) -> bool {
        ask!(&mut self.0, book => book.use_layouts(kept), _book => false)
    }

    /// How many parts of the book are counted, and how much of its text that is, from 0 to 1.
    pub fn laid_out(&self) -> (usize, f32) {
        ask!(&self.0, book => book.laid_out(), _book => (0, 1.0))
    }

    pub fn is_laid_out(&self) -> bool {
        ask!(&self.0, book => book.is_laid_out(), _book => true)
    }

    /// Takes in pages laid out in the background. If any were, returns where `page` has moved to.
    pub fn catch_up(&mut self, page: usize) -> Result<Option<usize>> {
        ask!(&mut self.0, book => book.catch_up(page), _book => Ok(None))
    }

    /// Gets the part of the book after this page ready. Returns whether there was anything to do.
    pub fn prepare_after(&self, page: usize) -> Result<bool> {
        ask!(&self.0, book => book.prepare_after(page), _book => Ok(false))
    }

    pub fn chapters(&self) -> Vec<Chapter> {
        ask!(&self.0, book => book.chapters(), book => book.chapters())
    }

    /// A page the way someone looks at it, which may be closer. Pages count from 1.
    pub fn draw_closer(&mut self, page: usize) -> Result<Page> {
        ask!(&mut self.0, book => book.draw(page), book => Ok(book.draw_closer(page)))
    }

    pub fn is_zoomed(&self, page: usize) -> bool {
        ask!(&self.0, _book => false, book => book.is_zoomed(page))
    }

    /// Looks closer at a fixed page: what was at `from` is then at `to`. Returns whether that changed anything.
    pub fn zoom(&mut self, page: usize, by: f32, from: (f32, f32), to: (f32, f32)) -> bool {
        ask!(&mut self.0, _book => false, book => book.zoom(page, by, from, to))
    }

    /// Moves along a page that is shown closer. Returns whether there was anything left to see there.
    pub fn pan(&mut self, page: usize, x: f32, y: f32) -> bool {
        ask!(&mut self.0, _book => false, book => book.pan(page, x, y))
    }

    /// The same up or down, by nearly as much as is on the screen.
    pub fn pan_on(&mut self, page: usize, forward: bool) -> bool {
        ask!(&mut self.0, _book => false, book => {
            let step = book.step();
            book.pan(page, 0.0, if forward { step } else { -step })
        })
    }

    /// Shows another page as close as this one.
    pub fn zoom_on(&mut self, page: usize, to: usize, at_end: bool) {
        ask!(&mut self.0, _book => (), book => book.zoom_on(page, to, at_end));
    }

    pub fn zoom_out(&mut self) {
        ask!(&mut self.0, _book => (), book => book.zoom_out());
    }

    /// Pages count from 1.
    pub fn draw(&mut self, page: usize) -> Result<Page> {
        ask!(&mut self.0, book => book.draw(page), book => Ok(book.draw(page)))
    }

    pub fn text(&self, page: usize) -> Result<String> {
        ask!(&self.0, book => book.text(page), book => Ok(book.text(page)))
    }

    /// The page where the text of a page from another copy of this book is.
    pub fn page_like(&mut self, text: &str) -> Result<Option<usize>> {
        ask!(&mut self.0, book => book.page_like(text), _book => Ok(None))
    }

    /// How much of the book comes before a page, from 0 to 1. It is about the same in every format and style.
    pub fn share(&self, page: usize) -> f32 {
        ask!(&self.0, book => book.share(page), book => (page.max(1) as f32 - 0.9) / book.pages().max(1) as f32)
    }

    /// The page that `share` gives this for.
    pub fn page_at(&mut self, share: f32) -> Result<usize> {
        ask!(&mut self.0, book => book.page_at(share), book => Ok(((book.pages() as f32 * share) as usize + 1).clamp(1, book.pages())))
    }

    /// Where another program left off: at a link into the book or a position in its file if there is one, or else after a share of its
    /// text.
    pub fn page_left(&mut self, share: f32, link: Option<&str>, position: Option<u32>) -> Result<usize> {
        ask!(&mut self.0, book => book.page_left(share, link, position), book => Ok(((book.pages() as f32 * share).ceil() as usize).clamp(1, book.pages())))
    }

    /// The place at the top of a page.
    pub fn place(&self, page: usize) -> Result<String> {
        ask!(&self.0, book => book.place(page), book => Ok(book.place(page)))
    }

    /// The page that holds a place, laying out that part of the book if it has to.
    pub fn page_of(&mut self, place: &str) -> Result<usize> {
        ask!(&mut self.0, book => book.page_of(place), book => book.page_of(place))
    }

    /// The same, going only by the pages that are counted already. The first time for each place can take a while, as its part of the
    /// book has to be laid out to find it.
    pub fn page_now(&self, place: &str) -> Option<usize> {
        ask!(&self.0, book => book.page_now(place), book => book.page_of(place).ok())
    }

    /// Whether a place is on a page, without looking further than the part of the book that page is in.
    pub fn is_on(&self, page: usize, place: &str) -> bool {
        ask!(&self.0, book => book.is_on(page, place), book => book.page_of(place).is_ok_and(|there| there == page))
    }

    /// Whether `page_now` can say at once where a place is.
    pub fn knows(&self, place: &str) -> bool {
        ask!(&self.0, book => book.knows(place), _book => true)
    }

    /// The word at a point.
    pub fn word(&self, page: usize, x: f32, y: f32) -> Result<Option<Span>> {
        ask!(&self.0, book => book.word(page, x, y), book => Ok(book.word(page, x, y)))
    }

    /// Everything from one span to another, whichever comes first.
    pub fn join(&self, a: &Span, b: &Span) -> Result<Span> {
        ask!(&self.0, book => book.join(a, b), book => book.join(a, b))
    }

    /// Whether two spans share any words.
    pub fn overlap(&self, a: (&str, &str), b: (&str, &str)) -> Result<bool> {
        ask!(&self.0, book => book.overlap(a, b), book => book.overlap(a, b))
    }

    /// Where a span appears on a page, one area for each line.
    pub fn areas(&self, page: usize, start: &str, end: &str) -> Result<Vec<Area>> {
        ask!(&self.0, book => book.areas(page, start, end), book => Ok(book.areas(page, start, end)))
    }

    /// Everything a search finds, all at once.
    pub fn search(&mut self, query: &str) -> Result<Vec<Hit>> {
        self.finish_layout()?;
        let (mut search, mut hits, mut page) = (Search::new(query), Vec::new(), 1);
        while let Some(more) = self.search_on(&mut search, &mut page)? {
            hits.extend(more);
        }
        Ok(hits)
    }

    /// The page of something that was found, which moves while pages are still being counted.
    pub fn hit_page(&self, hit: &Hit) -> usize {
        ask!(&self.0, book => book.hit_page(hit), book => book.page_of(&hit.start).unwrap_or(1))
    }

    /// Goes on with a search for a moment, and returns what that found, or nothing at the end. `page` is the one being read, which
    /// can move.
    pub fn search_on(&mut self, search: &mut Search, page: &mut usize) -> Result<Option<Vec<Hit>>> {
        ask!(&mut self.0, book => book.search_on(search, page), book => Ok(book.search_on(search)))
    }

    /// The link at a point.
    pub fn link(&mut self, page: usize, x: f32, y: f32) -> Result<Option<Link>> {
        ask!(&mut self.0, book => book.link(page, x, y), book => Ok(book.link(page, x, y)))
    }
}
