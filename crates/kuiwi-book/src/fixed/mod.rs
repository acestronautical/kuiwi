//! Books whose pages are fixed, as on paper: comics and PDFs. A screen shows a whole page, or a part of it that fills its width.

mod comic;
mod pdf;
mod text;

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use image::{GrayImage, imageops};

use crate::marks::{Area, Hit, Link, Search, Span, context, tidy};
use crate::{Chapter, Page, PageStyle};
use comic::Comic;
use pdf::Pdf;
use text::Text;

pub(crate) use comic::{details as comic_details, first_pictures, is_comic};
pub(crate) use pdf::{details as pdf_details, first_page, is_pdf};

enum Source {
    Comic(Box<Comic>),
    Pdf(Pdf),
}

/// Where something is in a book. Pages count from 0 here, and from 1 when written down.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// One of so many screens that a page is shown on.
    Piece(usize, usize),
    /// A word, counted from the start of the page.
    Word(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    page: usize,
    at: At,
}

impl Place {
    fn read(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix("page:")?.split(':');
        let page = parts.next()?.parse::<usize>().ok()?.checked_sub(1)?;
        let at = parts.next().unwrap_or("0/1");
        let at = match at.strip_prefix('w') {
            Some(word) => At::Word(word.parse().ok()?),
            None => {
                let (piece, of) = at.split_once('/')?;
                At::Piece(piece.parse().ok()?, of.parse::<usize>().ok()?.max(1))
            }
        };
        Some(Self { page, at })
    }

    fn write(self) -> String {
        match self.at {
            At::Piece(piece, of) => format!("page:{}:{piece}/{of}", self.page + 1),
            At::Word(word) => format!("page:{}:w{word}", self.page + 1),
        }
    }

    /// For telling which of two words comes first.
    fn order(self) -> (usize, usize) {
        (self.page, if let At::Word(word) = self.at { word } else { 0 })
    }
}

/// What one screen shows.
#[derive(Clone, Copy, Debug)]
struct View {
    /// In the units of the page.
    part: Area,
    /// Pixels for each of those.
    scale: f32,
    /// Where it goes on the screen.
    left: f32,
    top: f32,
}

/// A closer look at what a screen shows.
#[derive(Clone, Copy, Debug)]
struct Zoom {
    page: usize,
    piece: usize,
    /// How many times larger.
    by: f32,
    /// What is in the middle, in the units of the page.
    x: f32,
    y: f32,
}

/// More only shows dots.
const CLOSEST: f32 = 8.0;

pub(crate) struct Fixed {
    source: Source,
    style: PageStyle,
    /// The first screen of each page, counting from 0, and then how many screens there are.
    starts: Vec<usize>,
    /// What is printed on a page, without the margins around it.
    insides: RefCell<HashMap<usize, Area>>,
    /// What is usual for that on left and right pages, so that pages do not change their size all the time.
    usual: Cell<Option<[Area; 2]>>,
    /// Of the pages that were needed last.
    texts: RefCell<VecDeque<(usize, Rc<Text>)>>,
    zoom: Option<Zoom>,
}

fn joined(a: Area, b: Area) -> Area {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Area { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

/// How many screens' worth of a page fit on so many, as each repeats the last line of the one before.
fn covered(screens: usize) -> f32 {
    1.0 + (screens - 1) as f32 * 0.96
}

/// What is not paper in a picture, in pixels. Nothing if it is empty.
fn printed(picture: &GrayImage) -> Option<Area> {
    const INK: u8 = 190;
    let (w, h) = (picture.width() as usize, picture.height() as usize);
    let (mut across, mut down) = (vec![0u32; w], vec![0u32; h]);
    for (row, ink) in picture.as_raw().chunks_exact(w.max(1)).zip(&mut down) {
        for (gray, column) in row.iter().zip(&mut across) {
            let is_ink = u32::from(*gray < INK);
            *column += is_ink;
            *ink += is_ink;
        }
    }
    // A single dot is dirt on the scanner.
    let ends = |counts: &[u32]| Some((counts.iter().position(|n| *n > 1)?, counts.iter().rposition(|n| *n > 1)? + 1));
    let ((left, right), (top, bottom)) = (ends(&across)?, ends(&down)?);
    Some(Area { x: left as f32, y: top as f32, w: (right - left) as f32, h: (bottom - top) as f32 })
}

impl Fixed {
    pub fn is_for(path: &Path) -> bool {
        is_comic(path) || is_pdf(path)
    }

    pub fn open(path: &Path, style: PageStyle) -> Result<Self> {
        let source = if is_pdf(path) { Source::Pdf(Pdf::open(path)?) } else { Source::Comic(Box::new(Comic::open(path)?)) };
        let mut book = Self { source, style, starts: Vec::new(), insides: RefCell::default(), usual: Cell::new(None), texts: RefCell::default(), zoom: None };
        if book.count() == 0 {
            bail!("there are no pages in it");
        }
        book.arrange();
        Ok(book)
    }

    fn count(&self) -> usize {
        match &self.source {
            Source::Comic(comic) => comic.count(),
            Source::Pdf(pdf) => pdf.count(),
        }
    }

    pub fn is_comic(&self) -> bool {
        matches!(self.source, Source::Comic(_))
    }

    /// Whether the book itself says that it is read from right to left.
    pub fn is_backwards(&self) -> bool {
        matches!(&self.source, Source::Comic(comic) if comic.is_backwards)
    }

    /// The part of the screen for the page: its left and top edge, width and height.
    fn room(&self) -> Area {
        let (w, h) = (self.style.width as f32, self.style.height as f32);
        if self.is_comic() {
            return Area { x: 0.0, y: 0.0, w, h };
        }
        let s = self.style.dpi as f32 / 300.0;
        // Below it is the page number.
        let (side, top, bottom) = (30.0 * s, 30.0 * s, 66.0 * s);
        Area { x: side, y: top, w: w - 2.0 * side, h: h - top - bottom }
    }

    /// Whether a page fills the width of the screen and goes on below, instead of being shown whole.
    fn is_wide(&self) -> bool {
        self.style.columns || self.style.width > self.style.height
    }

    fn strips(&self) -> usize {
        if self.style.columns { 2 } else { 1 }
    }

    /// Works out how many screens each page takes.
    fn arrange(&mut self) {
        let room = self.room();
        let strips = self.strips();
        // What there is on a page only shows once it is drawn, so this goes by what is usual.
        let usual = match &self.source {
            Source::Pdf(pdf) if self.is_wide() && self.style.trim => Some(self.usual(pdf)),
            _ => None,
        };
        let pieces = |page: usize| {
            if !self.is_wide() {
                return 1;
            }
            let (w, h) = self.size(page);
            let (w, h) = match usual.map(|usual| usual[page % 2]) {
                Some(usual) if usual.w > 0.0 && usual.w <= w && usual.h <= h => (usual.w, usual.h),
                _ => (w, h),
            };
            let screens = h * room.w / (w / strips as f32) / room.h;
            // A little smaller is better than another screen with hardly anything new on it.
            strips * (1..12).find(|n| screens <= covered(*n) * 1.12).unwrap_or(12)
        };
        let mut next = 0;
        let mut starts: Vec<usize> = (0..self.count())
            .map(|page| {
                let start = next;
                next += pieces(page);
                start
            })
            .collect();
        starts.push(next);
        self.starts = starts;
    }

    pub fn restyle(&mut self, style: PageStyle) {
        if style.trim != self.style.trim {
            self.insides.borrow_mut().clear();
        }
        self.style = style;
        self.zoom = None;
        self.arrange();
    }

    pub fn style(&self) -> &PageStyle {
        &self.style
    }

    pub fn pages(&self) -> usize {
        self.starts.last().copied().unwrap_or(1)
    }

    /// The page that a screen shows some of, and which of its screens that is.
    fn locate(&self, screen: usize) -> (usize, usize) {
        let screen = screen.saturating_sub(1).min(self.pages() - 1);
        let page = self.starts.partition_point(|start| *start <= screen) - 1;
        (page, screen - self.starts[page])
    }

    fn pieces(&self, page: usize) -> usize {
        self.starts[page + 1] - self.starts[page]
    }

    /// The page as it is numbered, counting from 1.
    pub fn number(&self, screen: usize) -> usize {
        self.locate(screen).0 + 1
    }

    pub fn numbers(&self) -> usize {
        self.count()
    }

    pub fn screen_of(&self, number: usize) -> usize {
        self.starts[number.clamp(1, self.count()) - 1] + 1
    }

    fn size(&self, page: usize) -> (f32, f32) {
        match &self.source {
            Source::Comic(comic) => comic.size(page),
            Source::Pdf(pdf) => pdf.size(page),
        }
    }

    /// What there is of a page to show.
    fn inside(&self, page: usize) -> Area {
        if let Some(inside) = self.insides.borrow().get(&page) {
            return *inside;
        }
        let inside = match &self.source {
            // Its size is only sure once it is open.
            Source::Comic(comic) => {
                let picture = comic.picture(page);
                let whole = Area { x: 0.0, y: 0.0, w: picture.width() as f32, h: picture.height() as f32 };
                if self.style.trim { cut(whole, printed(&picture), 0.12) } else { whole }
            }
            Source::Pdf(pdf) => {
                let (w, h) = pdf.size(page);
                let whole = Area { x: 0.0, y: 0.0, w, h };
                if self.style.trim { self.trimmed(pdf, page, whole) } else { whole }
            }
        };
        self.insides.borrow_mut().insert(page, inside);
        inside
    }

    fn trimmed(&self, pdf: &Pdf, page: usize, whole: Area) -> Area {
        let usual = self.usual(pdf)[page % 2];
        let here = pdf.printed(page);
        let inside = here.map_or(usual, |here| joined(usual, here));
        let fits = usual.w > 0.0 && inside.x + inside.w <= whole.w + 1.0 && inside.y + inside.h <= whole.h + 1.0;
        // Pages of another size are on their own.
        cut(whole, if fits { Some(inside) } else { here }, 0.2)
    }

    /// What a few pages from all over the book have in common, for left pages and right ones.
    fn usual(&self, pdf: &Pdf) -> [Area; 2] {
        if let Some(usual) = self.usual.get() {
            return usual;
        }
        let count = self.count();
        let usual = [0, 1].map(|side| {
            let some = [1, 2, 3].map(|n| (count * n / 4) & !1 | side);
            let found = some.into_iter().filter(|page| *page < count).filter_map(|page| pdf.printed(page));
            found.reduce(joined).unwrap_or(Area { x: 0.0, y: 0.0, w: 0.0, h: 0.0 })
        });
        self.usual.set(Some(usual));
        usual
    }

    /// What a screen shows when nobody looks closer.
    fn whole_view(&self, page: usize, piece: usize) -> View {
        let (room, inside) = (self.room(), self.inside(page));
        let strips = self.strips();
        let each = (self.pieces(page) / strips).max(1);
        let (strip, nth) = (piece / each, piece % each);
        let strip = Area { x: inside.x + inside.w / strips as f32 * strip as f32, w: inside.w / strips as f32, ..inside };
        let scale = (room.w / strip.w.max(1.0)).min(covered(each) * room.h / strip.h.max(1.0));
        let tall = (room.h / scale).min(strip.h);
        let y = if each > 1 { (strip.h - tall) * nth as f32 / (each - 1) as f32 } else { 0.0 };
        let part = Area { y: strip.y + y, h: tall, ..strip };
        // Pieces of a page keep to its order from the top, and a whole page is in the middle.
        View { part, scale, left: room.x + (room.w - part.w * scale) / 2.0, top: room.y + (room.h - part.h * scale) / 2.0 }
    }

    fn view(&self, page: usize, piece: usize) -> View {
        let view = self.whole_view(page, piece);
        let Some(zoom) = self.zoom.filter(|zoom| (zoom.page, zoom.piece) == (page, piece)) else { return view };
        // All of the page can be reached, whatever part of it this was.
        let (room, inside, scale) = (self.room(), self.inside(page), view.scale * zoom.by);
        let (w, h) = ((room.w / scale).min(inside.w), (room.h / scale).min(inside.h));
        let x = (zoom.x - w / 2.0).clamp(inside.x, inside.x + inside.w - w);
        let y = (zoom.y - h / 2.0).clamp(inside.y, inside.y + inside.h - h);
        View { part: Area { x, y, w, h }, scale, left: room.x + (room.w - w * scale) / 2.0, top: room.y + (room.h - h * scale) / 2.0 }
    }

    /// Whether this screen shows something closer.
    pub fn is_zoomed(&self, screen: usize) -> bool {
        self.zoom.is_some_and(|zoom| (zoom.page, zoom.piece) == self.locate(screen))
    }

    /// Looks closer, or from further away. What was at `from` on the screen is then at `to`. Returns whether that changed anything.
    pub fn zoom(&mut self, screen: usize, by: f32, from: (f32, f32), to: (f32, f32)) -> bool {
        let was = if self.is_zoomed(screen) { self.zoom } else { None };
        let by = (was.map_or(1.0, |zoom| zoom.by) * by).clamp(1.0, CLOSEST);
        if by < 1.08 {
            self.zoom = None;
            return was.is_some();
        }
        let (page, x, y, _) = self.on_page(screen, from.0, from.1);
        let piece = self.locate(screen).1;
        let (room, scale) = (self.room(), self.whole_view(page, piece).scale * by);
        let (x, y) = (x + (room.x + room.w / 2.0 - to.0) / scale, y + (room.y + room.h / 2.0 - to.1) / scale);
        self.look_at(Zoom { page, piece, by, x, y });
        true
    }

    /// Notes what is really in the middle, as a page ends somewhere.
    fn look_at(&mut self, zoom: Zoom) {
        self.zoom = Some(zoom);
        let part = self.view(zoom.page, zoom.piece).part;
        self.zoom = Some(Zoom { x: part.x + part.w / 2.0, y: part.y + part.h / 2.0, ..zoom });
    }

    /// Moves along a page that is shown closer, by this much of the screen. Returns whether there was anything left to see there.
    pub fn pan(&mut self, screen: usize, x: f32, y: f32) -> bool {
        let Some(zoom) = self.zoom.filter(|_| self.is_zoomed(screen)) else { return false };
        let before = self.view(zoom.page, zoom.piece);
        self.look_at(Zoom { x: zoom.x + x / before.scale, y: zoom.y + y / before.scale, ..zoom });
        let after = self.view(zoom.page, zoom.piece);
        ((after.part.x - before.part.x).abs() + (after.part.y - before.part.y).abs()) * after.scale > 4.0
    }

    /// Shows another page as close as this one, at the same distance from its side, from the top or at the end.
    pub fn zoom_on(&mut self, screen: usize, to: usize, at_end: bool) {
        let Some(zoom) = self.zoom.filter(|_| self.is_zoomed(screen)) else { return };
        let along = |area: Area| (zoom.x - area.x) / area.w.max(1.0);
        let along = along(self.inside(zoom.page));
        let (page, piece) = self.locate(to);
        let inside = self.inside(page);
        let y = if at_end { inside.y + inside.h } else { inside.y };
        self.look_at(Zoom { page, piece, x: inside.x + along * inside.w, y, ..zoom });
    }

    pub fn zoom_out(&mut self) {
        self.zoom = None;
    }

    /// How much of the page is seen at once, for going on by nearly that.
    pub fn step(&self) -> f32 {
        self.room().h * 0.9
    }

    /// The whole of what belongs on a screen.
    pub fn draw(&self, screen: usize) -> Page {
        let (page, piece) = self.locate(screen);
        self.draw_view(page, self.whole_view(page, piece))
    }

    /// The same, or what someone looks at more closely.
    pub fn draw_closer(&self, screen: usize) -> Page {
        let (page, piece) = self.locate(screen);
        self.draw_view(page, self.view(page, piece))
    }

    fn draw_view(&self, page: usize, view: View) -> Page {
        let (width, height) = (self.style.width, self.style.height);
        let (w, h) = (((view.part.w * view.scale).round() as u32).clamp(1, width), ((view.part.h * view.scale).round() as u32).clamp(1, height));
        let mut drawn = match &self.source {
            Source::Comic(comic) => resized(&comic.picture(page), view.part, w, h),
            Source::Pdf(pdf) => pdf.draw(page, view.part, view.scale, w, h),
        };
        let power = 1.0 + 0.4 * self.style.dark as f32;
        // Paper that is nearly white gets a visible edge where it ends.
        let shade = |gray: u8| if gray >= 250 { 255 } else { ((f32::from(gray) / 255.0).powf(power) * 255.0).round() as u8 };
        let shades: Vec<u8> = (0..=255).map(shade).collect();
        drawn.iter_mut().for_each(|gray| *gray = shades[*gray as usize]);
        let mut whole = GrayImage::from_pixel(width, height, image::Luma([255]));
        imageops::replace(&mut whole, &drawn, view.left.round() as i64, view.top.round() as i64);
        Page { width, height, gray: whole.into_raw(), cover: self.is_comic() }
    }

    pub fn chapters(&self) -> Vec<Chapter> {
        let chapters = match &self.source {
            Source::Comic(comic) => comic.chapters(),
            Source::Pdf(pdf) => pdf.chapters(),
        };
        chapters.into_iter().map(|(title, depth, page)| Chapter { title, depth, page: page.map(|page| self.starts[page.min(self.count() - 1)] + 1) }).collect()
    }

    fn words(&self, page: usize) -> Rc<Text> {
        const KEPT: usize = 6;
        let mut texts = self.texts.borrow_mut();
        if let Some((_, text)) = texts.iter().find(|(known, _)| *known == page) {
            return text.clone();
        }
        let text = Rc::new(if let Source::Pdf(pdf) = &self.source { pdf.text(page) } else { Text::default() });
        if texts.len() == KEPT {
            texts.pop_front();
        }
        texts.push_back((page, text.clone()));
        text
    }

    pub fn text(&self, screen: usize) -> String {
        let (page, piece) = self.locate(screen);
        let text = self.words(page);
        if self.pieces(page) == 1 || text.words.is_empty() {
            return text.between(0, text.words.len());
        }
        let part = self.whole_view(page, piece).part;
        let here = |at: &Area| {
            let (x, y) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
            x >= part.x && x <= part.x + part.w && y >= part.y && y <= part.y + part.h
        };
        let shown = text.words.iter().filter(|word| here(&word.at)).map(|word| word.text.as_str());
        shown.collect::<Vec<_>>().join(" ")
    }

    pub fn place(&self, screen: usize) -> String {
        let (page, piece) = self.locate(screen);
        Place { page, at: At::Piece(piece, self.pieces(page)) }.write()
    }

    pub fn page_of(&self, place: &str) -> Result<usize> {
        let place = Place::read(place).filter(|place| place.page < self.count()).context("there is no such place")?;
        let pieces = self.pieces(place.page);
        let piece = match place.at {
            _ if pieces == 1 => 0,
            At::Piece(piece, of) => (piece * pieces / of).min(pieces - 1),
            At::Word(word) => {
                let text = self.words(place.page);
                text.words.get(word).and_then(|word| (0..pieces).find(|piece| self.whole_view(place.page, *piece).part.has(word.at.x + word.at.w / 2.0, word.at.y + word.at.h / 2.0))).unwrap_or(0)
            }
        };
        Ok(self.starts[place.page] + piece + 1)
    }

    /// A point on the screen, on the page.
    fn on_page(&self, screen: usize, x: f32, y: f32) -> (usize, f32, f32, f32) {
        let (page, piece) = self.locate(screen);
        let view = self.view(page, piece);
        (page, view.part.x + (x - view.left) / view.scale, view.part.y + (y - view.top) / view.scale, view.scale)
    }

    fn span(&self, page: usize, from: usize, to: usize) -> Span {
        let at = |word| Place { page, at: At::Word(word) }.write();
        Span { start: at(from), end: at(to), text: self.words(page).between(from, to) }
    }

    pub fn word(&self, screen: usize, x: f32, y: f32) -> Option<Span> {
        let (page, x, y, scale) = self.on_page(screen, x, y);
        let reach = 14.0 * self.style.dpi as f32 / 300.0 / scale;
        let words = self.words(page);
        let (from, to) = words.whole(words.near(x, y, reach)?);
        Some(self.span(page, from, to))
    }

    pub fn join(&self, a: &Span, b: &Span) -> Result<Span> {
        let read = |place: &str| Place::read(place).context("there is no such place");
        let (first, last) = if read(&a.start)?.order() <= read(&b.start)?.order() { (a, b) } else { (b, a) };
        let (from, to) = (read(&first.start)?, read(&last.end)?);
        let mut text = Vec::new();
        for page in from.page..=to.page.min(self.count() - 1) {
            let words = self.words(page);
            let start = if page == from.page { from.order().1 } else { 0 };
            let end = if page == to.page { to.order().1 } else { words.words.len() };
            text.push(words.between(start, end));
        }
        Ok(Span { start: first.start.clone(), end: last.end.clone(), text: tidy(&text.join(" ")) })
    }

    pub fn overlap(&self, a: (&str, &str), b: (&str, &str)) -> Result<bool> {
        let order = |place: &str| Place::read(place).map(Place::order).context("there is no such place");
        Ok(order(a.0)? < order(b.1)? && order(b.0)? < order(a.1)?)
    }

    pub fn areas(&self, screen: usize, start: &str, end: &str) -> Vec<Area> {
        let (page, piece) = self.locate(screen);
        let (Some(from), Some(to)) = (Place::read(start), Place::read(end)) else { return Vec::new() };
        if !(from.page..=to.page).contains(&page) {
            return Vec::new();
        }
        let view = self.view(page, piece);
        let words = self.words(page);
        let from = if page == from.page { from.order().1 } else { 0 };
        let to = if page == to.page { to.order().1 } else { words.words.len() };
        let on_screen = words.lines(from, to).into_iter().filter_map(|line| {
            let (left, right) = (line.x.max(view.part.x), (line.x + line.w).min(view.part.x + view.part.w));
            let middle = line.y + line.h / 2.0;
            (right > left && middle >= view.part.y && middle <= view.part.y + view.part.h).then_some(Area {
                x: view.left + (left - view.part.x) * view.scale,
                y: view.top + (line.y - view.part.y) * view.scale,
                w: (right - left) * view.scale,
                h: line.h * view.scale,
            })
        });
        on_screen.collect()
    }

    pub fn search_on(&self, search: &mut Search) -> Option<Vec<Hit>> {
        const MOMENT: Duration = Duration::from_millis(30);
        let began = Instant::now();
        search.parts = if self.is_comic() { 0 } else { self.count() };
        while search.part < search.parts && search.found < Search::MOST && !search.query.is_empty() {
            let page = search.part;
            search.part += 1;
            let hits = self.search_page(page, &search.query, Search::MOST - search.found);
            search.found += hits.len();
            if !hits.is_empty() || began.elapsed() > MOMENT {
                return Some(hits);
            }
        }
        None
    }

    fn search_page(&self, page: usize, query: &str, most: usize) -> Vec<Hit> {
        let words = self.words(page);
        let all = words.between(0, words.words.len());
        let hits = words.find(query).into_iter().take(most).enumerate().map(|(nth, (from, to))| {
            let (before, found, after) = context(&all, query, nth).unwrap_or_else(|| (String::new(), query.to_string(), String::new()));
            let Span { start, end, .. } = self.span(page, from, to);
            Hit { page: self.page_of(&start).unwrap_or(1), part: (page, 0), start, end, before, found, after }
        });
        hits.collect()
    }

    pub fn link(&self, screen: usize, x: f32, y: f32) -> Option<Link> {
        let (page, x, y, scale) = self.on_page(screen, x, y);
        let Source::Pdf(pdf) = &self.source else { return None };
        let reach = 20.0 * self.style.dpi as f32 / 300.0 / scale;
        let (area, to) = pdf.links(page).into_iter().find(|(area, _)| Area { x: area.x - reach, y: area.y - reach, w: area.w + 2.0 * reach, h: area.h + 2.0 * reach }.has(x, y))?;
        let words = self.words(page);
        let text = words.words.iter().filter(|word| area.has(word.at.x + word.at.w / 2.0, word.at.y + word.at.h / 2.0)).map(|word| word.text.as_str());
        Some(Link { page: self.starts[to.min(self.count() - 1)] + 1, text: text.collect::<Vec<_>>().join(" "), note: None })
    }
}

/// `whole` without what is empty around `printed`, but never more than this share of each side.
fn cut(whole: Area, printed: Option<Area>, most: f32) -> Area {
    let Some(printed) = printed else { return whole };
    let left = printed.x.min(whole.w * most);
    let top = printed.y.min(whole.h * most);
    let right = (whole.w - printed.x - printed.w).clamp(0.0, whole.w * most);
    let bottom = (whole.h - printed.y - printed.h).clamp(0.0, whole.h * most);
    Area { x: left, y: top, w: whole.w - left - right, h: whole.h - top - bottom }
}

/// For each pixel of a new row, where it begins in the old one, and the shares of those it is made of.
fn shares(from: f32, length: f32, old: usize, new: usize) -> Vec<(usize, Vec<f32>)> {
    let step = length / new as f32;
    let share = |n: usize| {
        // Larger ones flow into each other, and smaller ones are the mean of what they cover.
        let middle = from + (n as f32 + 0.5) * step;
        let reach = step.max(1.0);
        let first = ((middle - reach - 0.5).ceil().max(0.0) as usize).min(old - 1);
        let last = ((middle + reach - 0.5).floor().max(0.0) as usize).clamp(first, old - 1);
        let mut weights: Vec<f32> = (first..=last).map(|at| (1.0 - (at as f32 + 0.5 - middle).abs() / reach).max(0.0)).collect();
        let sum: f32 = weights.iter().sum();
        if sum > 0.0 { weights.iter_mut().for_each(|weight| *weight /= sum) } else { weights = vec![1.0] }
        (first, weights)
    };
    (0..new).map(share).collect()
}

/// A part of a picture in another size.
fn resized(picture: &GrayImage, part: Area, w: u32, h: u32) -> GrayImage {
    let (old_w, old_h) = (picture.width() as usize, picture.height() as usize);
    let (across, down) = (shares(part.x, part.w, old_w, w as usize), shares(part.y, part.h, old_h, h as usize));
    let (first, last) = (down.first().map_or(0, |(at, _)| *at), down.last().map_or(0, |(at, weights)| at + weights.len()));
    let w = w as usize;
    let mut rows = vec![0f32; (last - first) * w];
    for (row, out) in rows.chunks_exact_mut(w).enumerate() {
        let line = &picture.as_raw()[(first + row) * old_w..(first + row + 1) * old_w];
        for (out, (at, weights)) in out.iter_mut().zip(&across) {
            *out = line[*at..].iter().zip(weights).map(|(gray, weight)| f32::from(*gray) * weight).sum();
        }
    }
    let mut gray = Vec::with_capacity(w * h as usize);
    let mut sums = vec![0f32; w];
    for (at, weights) in &down {
        sums.fill(0.0);
        for (row, weight) in rows[(at - first) * w..].chunks_exact(w).zip(weights) {
            sums.iter_mut().zip(row).for_each(|(sum, gray)| *sum += gray * weight);
        }
        gray.extend(sums.iter().map(|sum| (sum + 0.5) as u8));
    }
    GrayImage::from_raw(w as u32, h, gray).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::{Area, At, Fixed, Place, PageStyle, cut};

    /// A PDF with a few lines on each page, all in the same place.
    fn pdf(name: &str, pages: &[&str]) -> std::path::PathBuf {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /Outlines << /First << /Title (Second) /Dest [6 0 R /Fit] >> >> >>".to_string(),
            format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), (0..pages.len()).map(|n| format!("{} 0 R ", 4 + n * 2)).collect::<String>()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        for (n, text) in pages.iter().enumerate() {
            let link = "/Annots [<< /Subtype /Link /Rect [100 690 200 712] /A << /S /GoTo /D [4 0 R /Fit] >> >>]";
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Resources << /Font << /F 3 0 R >> >> /Contents {} 0 R {link} >>", 5 + n * 2));
            let drawn = format!("BT /F 20 Tf 100 700 Td ({text}) Tj 0 -600 Td (The last line) Tj ET");
            objects.push(format!("<< /Length {} >>\nstream\n{drawn}\nendstream", drawn.len()));
        }
        let (mut file, mut starts) = (b"%PDF-1.4\n".to_vec(), Vec::new());
        for (n, object) in objects.iter().enumerate() {
            starts.push(file.len());
            write!(file, "{} 0 obj\n{object}\nendobj\n", n + 1).unwrap();
        }
        let table = file.len();
        write!(file, "xref\n0 {}\n0000000000 65535 f \n", starts.len() + 1).unwrap();
        starts.iter().for_each(|start| writeln!(file, "{start:010} 00000 n ").unwrap());
        write!(file, "trailer << /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF", starts.len() + 1).unwrap();
        let path = std::env::temp_dir().join(format!("kuiwi-{name}-{}.pdf", std::process::id()));
        std::fs::write(&path, file).unwrap();
        path
    }

    #[test]
    fn a_pdf_has_words_links_and_chapters() {
        let path = pdf("words", &["Call me Ishmael", "Some years ago", "never mind how long"]);
        let book = Fixed::open(&path, PageStyle::new(600, 800, 150)).unwrap();
        assert_eq!(book.pages(), 3);
        assert_eq!(book.text(1), "Call me Ishmael The last line");
        assert_eq!(book.chapters().iter().map(|chapter| (chapter.title.as_str(), chapter.page)).collect::<Vec<_>>(), [("Second", Some(2))]);
        // Where a word is on the screen, there it is found.
        let at = book.search_page(2, "HOW long", 9).remove(0);
        assert_eq!((at.page, at.found.as_str()), (3, "how long"));
        let area = book.areas(3, &at.start, &at.end)[0];
        let word = book.word(3, area.x + area.w - 4.0, area.y + area.h / 2.0).unwrap();
        assert_eq!(word.text, "long");
        let first = book.word(3, area.x + 4.0, area.y + area.h / 2.0).unwrap();
        assert_eq!(book.join(&word, &first).unwrap().text, "how long");
        assert!(book.areas(2, &at.start, &at.end).is_empty());
        let area = book.areas(1, "page:1:w0", "page:1:w1")[0];
        assert_eq!(book.link(1, area.x + 5.0, area.y + 5.0).unwrap().page, 1);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_page_on_several_screens_keeps_its_places() {
        let path = pdf("screens", &["One", "Two", "Three"]);
        let mut book = Fixed::open(&path, PageStyle::new(800, 600, 150)).unwrap();
        let each = book.pages() / 3;
        assert!(each > 1);
        let last = each * 2;
        assert_eq!((book.number(last), book.numbers(), book.screen_of(2)), (2, 3, each + 1));
        let (place, word) = (book.place(last), "page:2:w3");
        assert_eq!((book.page_of(&place).unwrap(), book.page_of(word).unwrap()), (last, last));
        assert!(book.text(last).contains("last") && !book.text(last).contains("Two"));
        book.restyle(PageStyle::new(600, 800, 150));
        assert_eq!((book.pages(), book.page_of(&place).unwrap(), book.page_of(word).unwrap()), (3, 2, 2));
        assert!(book.page_of("page:9:0/1").is_err() && book.page_of("somewhere else").is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_closer_look_keeps_what_is_under_the_fingers_and_ends_at_the_edges() {
        let path = pdf("closer", &["One", "Two"]);
        let mut book = Fixed::open(&path, PageStyle::new(600, 800, 150)).unwrap();
        let word = |book: &Fixed| book.areas(1, "page:1:w0", "page:1:w1")[0];
        let (before, plain) = (word(&book), book.draw(1).gray);
        let at = (before.x + before.w / 2.0, before.y + before.h / 2.0);
        assert!(book.zoom(1, 2.0, at, (300.0, 400.0)) && book.is_zoomed(1) && !book.is_zoomed(2));
        let after = word(&book);
        assert!((after.h / before.h - 2.0).abs() < 0.05, "{before:?} {after:?}");
        // As close to the middle as the edge of the page allows.
        assert!(after.x + after.w / 2.0 <= 301.0 && after.y + after.h / 2.0 <= 401.0);
        assert!(book.word(1, after.x + after.w / 2.0, after.y + after.h / 2.0).is_some_and(|word| word.text.contains("One")));
        assert!(book.draw_closer(1).gray != plain && book.draw(1).gray == plain, "the page itself stays as it is");
        assert!(book.pan(1, 0.0, 5000.0) && !book.pan(1, 0.0, 100.0), "it ends somewhere");
        book.zoom_on(1, 2, false);
        assert!(book.is_zoomed(2) && !book.is_zoomed(1) && !book.pan(2, 0.0, -50.0), "it begins at the top");
        assert!(book.zoom(2, 0.3, at, at) && !book.is_zoomed(2));
        assert!(!book.zoom(2, 0.5, at, at));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_comic_is_its_pictures_in_order() {
        let path = std::env::temp_dir().join(format!("kuiwi-comic-{}.cbz", std::process::id()));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, gray) in [("p10.png", 200), ("p2.png", 90)] {
            let mut file = std::io::Cursor::new(Vec::new());
            image::GrayImage::from_pixel(60, 80, image::Luma([gray])).write_to(&mut file, image::ImageFormat::Png).unwrap();
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(file.get_ref()).unwrap();
        }
        zip.start_file("ComicInfo.xml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"<ComicInfo><Manga>YesAndRightToLeft</Manga></ComicInfo>").unwrap();
        zip.finish().unwrap();
        let book = Fixed::open(&path, PageStyle::new(600, 800, 150)).unwrap();
        assert!(book.is_comic() && book.is_backwards());
        let middle = |book: &Fixed, page: usize| book.draw(page).gray[400 * 600 + 300];
        assert_eq!((book.pages(), middle(&book, 1), middle(&book, 2)), (2, 90, 200));

        // The same as a TAR.
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let other = path.with_extension("cbt");
        let mut tar = tar::Builder::new(std::fs::File::create(&other).unwrap());
        for n in 0..zip.len() {
            let mut file = zip.by_index(n).unwrap();
            let mut head = tar::Header::new_ustar();
            head.set_size(file.size());
            head.set_mode(0o644);
            let name = file.name().unwrap().to_string();
            tar.append_data(&mut head, name, &mut file).unwrap();
        }
        tar.finish().unwrap();
        let book = Fixed::open(&other, PageStyle::new(600, 800, 150)).unwrap();
        assert_eq!((book.is_backwards(), book.pages(), middle(&book, 1), middle(&book, 2)), (true, 2, 90, 200));
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(other).unwrap();
    }

    #[test]
    fn places_and_margins() {
        for place in [Place { page: 11, at: At::Piece(1, 4) }, Place { page: 0, at: At::Word(345) }] {
            assert_eq!(Place::read(&place.write()), Some(place));
        }
        let whole = Area { x: 0.0, y: 0.0, w: 100.0, h: 200.0 };
        // Never more than some of it, as one with a single line on it would get huge.
        let one_line = Area { x: 5.0, y: 100.0, w: 90.0, h: 10.0 };
        assert_eq!(cut(whole, Some(one_line), 0.1), Area { x: 5.0, y: 20.0, w: 90.0, h: 160.0 });
        assert_eq!(cut(whole, None, 0.1), whole);
    }
}
