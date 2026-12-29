//! The library: every book, as covers or as a list.

use std::{cmp::Ordering, collections::HashMap, path::PathBuf};

use kuiwi_book::Page;

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::keyboard::{Key, Keyboard};
use crate::state::{Settings, Shelf, Sort};
use crate::widgets::{self, List, Scroll};
use crate::{BookInfo, Host, Input, Status, Way, icons};

/// The gray of a book without a cover, and of the line around one with a cover.
const BLANK: u8 = 204;
const EDGE: u8 = 96;
const SORTS: [(Sort, &str); 4] =
    [(Sort::Recent, "Most recent"), (Sort::Title, "Title"), (Sort::Author, "Author (surname)"), (Sort::Published, "Publication date")];
/// Covers kept in memory. A Kindle has little to spare.
const COVERS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panel {
    None,
    Menu,
    Sort,
    Filters,
    /// What can be done with a book.
    Book(usize),
    About(usize),
    Delete(usize),
    /// Typing what to look for.
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Nothing,
    Show(Panel),
    Read(usize),
    Finish(usize),
    Delete(usize),
    Scroll(Scroll),
    Sort(Sort),
    Descending(bool),
    Grid(bool),
    OnlyRead(bool),
    OnlyDocuments(bool),
    ClearFilters,
    Key(Key),
    Recent(usize),
    ForgetSearches,
    LeaveSearch,
    LookAgain,
    Quick,
    Settings,
}

/// What the library asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Nothing,
    Redraw,
    Read(usize),
    Finish(usize),
    Delete(usize),
    LookAgain,
    Quick,
    Settings,
}

pub struct Library {
    pub books: Vec<BookInfo>,
    covers: HashMap<PathBuf, Option<Page>>,
    /// The largest cover, in pixels.
    cover_size: (u32, u32),
    /// Those on the screen, for loading their covers.
    visible: Vec<usize>,
    /// The book that is about to open.
    pub opening: Option<usize>,
    panel: Panel,
    touch: Vec<(Rect, Action)>,
    list: List,
    keyboard: Keyboard,
    query: String,
    /// Showing only what matches the query.
    found: bool,
}

/// How names are ordered: without a leading article.
fn sort_title(title: &str) -> String {
    let title = title.to_lowercase();
    ["the ", "a ", "an "].iter().find_map(|article| title.strip_prefix(article)).unwrap_or(&title).to_string()
}

fn surname(author: &str) -> String {
    let first = author.split(['&', ';']).next().unwrap_or("").trim();
    let name = match first.split_once(',') {
        Some((surname, rest)) if !surname.trim().contains(' ') || rest.trim().split(' ').count() <= 2 => surname,
        _ => first.rsplit(' ').next().unwrap_or(first),
    };
    name.trim().to_lowercase()
}

/// Whether every word of the query starts a word of the title or author.
fn matches(book: &BookInfo, query: &str) -> bool {
    let text = format!("{} {}", book.title, book.author).to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .all(|wanted| wanted.is_empty() || words.iter().any(|word| word.starts_with(wanted)))
}

impl Library {
    pub fn new(books: Vec<BookInfo>) -> Self {
        Self {
            books,
            covers: HashMap::new(),
            cover_size: (1, 1),
            visible: Vec::new(),
            opening: None,
            panel: Panel::None,
            touch: Vec::new(),
            list: List::default(),
            keyboard: Keyboard::default(),
            query: String::new(),
            found: false,
        }
    }

    /// The last book that was opened.
    fn current(&self) -> Option<usize> {
        (0..self.books.len()).filter(|index| self.books[*index].opened > 0).max_by_key(|index| self.books[*index].opened)
    }

    /// The books to show, in order.
    fn order(&self, shelf: &Shelf) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.books.len())
            .filter(|index| {
                let book = &self.books[*index];
                if self.found {
                    return matches(book, &self.query);
                }
                shelf.read.is_none_or(|read| read == book.finished) && shelf.documents.is_none_or(|only| only == book.document)
            })
            .collect();
        let compare = |a: &BookInfo, b: &BookInfo| -> Ordering {
            let recent = |book: &BookInfo| book.opened.max(book.added);
            match shelf.sort {
                Sort::Recent => recent(a).cmp(&recent(b)),
                Sort::Title => sort_title(&a.title).cmp(&sort_title(&b.title)),
                Sort::Author => surname(&a.author).cmp(&surname(&b.author)).then_with(|| sort_title(&a.title).cmp(&sort_title(&b.title))),
                Sort::Published => a.published.cmp(&b.published),
            }
        };
        order.sort_by(|a, b| {
            let (a, b) = (&self.books[*a], &self.books[*b]);
            let way = if shelf.descending { compare(b, a) } else { compare(a, b) };
            way.then_with(|| a.path.cmp(&b.path))
        });
        order
    }

    /// Goes back to how the library looks when it is opened.
    pub fn reset(&mut self) {
        self.panel = Panel::None;
        self.found = false;
        self.query.clear();
        self.list.top = 0;
    }

    /// Work for quiet moments: looking into new books, then loading covers. Returns whether to draw again.
    pub fn idle(&mut self, host: &mut impl Host) -> bool {
        if let Some(index) = self.books.iter().position(|book| !book.known) {
            self.books[index] = host.look_into(&self.books[index]);
            // Not for each one, as every redraw makes an e-ink screen flicker.
            return index % 12 == 11 || self.books.iter().all(|book| book.known);
        }
        let next = self.visible.iter().find(|index| self.books.get(**index).is_some_and(|book| !self.covers.contains_key(&book.path)));
        let Some(index) = next.copied() else {
            return false;
        };
        let book = &self.books[index];
        if self.covers.len() >= COVERS {
            let keep: Vec<&PathBuf> = self.visible.iter().filter_map(|index| Some(&self.books.get(*index)?.path)).collect();
            self.covers.retain(|path, _| keep.contains(&path));
        }
        let cover = host.cover(book, self.cover_size.0, self.cover_size.1);
        self.covers.insert(book.path.clone(), cover);
        self.settled()
    }

    /// Whether everything on the screen has its cover.
    pub fn settled(&self) -> bool {
        self.books.iter().all(|book| book.known)
            && self.visible.iter().filter_map(|index| self.books.get(*index)).all(|book| self.covers.contains_key(&book.path))
    }

    pub fn input(&mut self, c: &Canvas, settings: &mut Settings, input: Input) -> Wish {
        let s = c.scale();
        match input {
            Input::Tap { x, y } => {
                let (x, y) = (x / s, y / s);
                match widgets::hit(&self.touch, x, y) {
                    Some(action) => self.act(settings, action, y),
                    None if matches!(self.panel, Panel::None | Panel::Search) => Wish::Nothing,
                    None => self.act(settings, Action::Show(Panel::None), y),
                }
            }
            Input::Hold { x, y } if self.panel == Panel::None => match widgets::hit(&self.touch, x / s, y / s) {
                Some(Action::Read(index)) => self.act(settings, Action::Show(Panel::Book(index)), 0.0),
                _ => Wish::Nothing,
            },
            Input::Swipe { way, from, to } => {
                let bar = widgets::hit(&self.touch, from.0 / s, from.1 / s);
                match (self.panel, way) {
                    (Panel::None, _) if matches!(bar, Some(Action::Scroll(Scroll::To(..)))) => {
                        self.act(settings, bar.unwrap_or(Action::Nothing), to.1 / s)
                    }
                    (Panel::None, Way::Down) if from.1 / s < 200.0 => Wish::Quick,
                    (Panel::None, _) => self.act(settings, Action::Scroll(Scroll::Page(matches!(way, Way::Up | Way::Left))), 0.0),
                    (Panel::Sort | Panel::Filters, Way::Down) => self.act(settings, Action::Show(Panel::None), 0.0),
                    _ => Wish::Nothing,
                }
            }
            Input::Forward | Input::Back | Input::Scroll(_) if self.panel == Panel::None => {
                let on = matches!(input, Input::Forward | Input::Scroll(true));
                self.act(settings, Action::Scroll(Scroll::Page(on)), 0.0)
            }
            Input::Key(key) if self.panel == Panel::Search => self.act(settings, Action::Key(key), 0.0),
            _ => Wish::Nothing,
        }
    }

    fn start_over(&mut self) {
        self.list.top = 0;
    }

    fn act(&mut self, settings: &mut Settings, action: Action, y: f32) -> Wish {
        let shelf = &mut settings.shelf;
        let toggle = |now: Option<bool>, to: bool| if now == Some(to) { None } else { Some(to) };
        match action {
            Action::Nothing => return Wish::Nothing,
            Action::Show(panel) => {
                if panel == Panel::Search {
                    self.keyboard = Keyboard::default();
                }
                self.panel = panel;
            }
            Action::Read(index) => {
                self.panel = Panel::None;
                self.opening = Some(index);
                return Wish::Read(index);
            }
            Action::Finish(index) => {
                self.panel = Panel::None;
                return Wish::Finish(index);
            }
            Action::Delete(index) => {
                self.panel = Panel::None;
                return Wish::Delete(index);
            }
            Action::Scroll(scroll) => return if self.list.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
            Action::Sort(sort) => {
                // Names start from A, and dates from the latest.
                shelf.descending = matches!(sort, Sort::Recent | Sort::Published);
                shelf.sort = sort;
                self.start_over();
            }
            Action::Descending(descending) => {
                shelf.descending = descending;
                self.start_over();
            }
            Action::Grid(grid) => {
                shelf.grid = grid;
                self.start_over();
            }
            Action::OnlyRead(read) => {
                shelf.read = toggle(shelf.read, read);
                self.start_over();
            }
            Action::OnlyDocuments(documents) => {
                shelf.documents = toggle(shelf.documents, documents);
                self.start_over();
            }
            Action::ClearFilters => {
                (shelf.read, shelf.documents) = (None, None);
                self.start_over();
            }
            Action::Key(key) => {
                if self.keyboard.press(key, &mut self.query) && !self.query.trim().is_empty() {
                    settings.remember_search(&self.query);
                    self.found = true;
                    self.panel = Panel::None;
                    self.start_over();
                }
            }
            Action::Recent(index) => {
                if let Some(search) = settings.searches.get(index) {
                    self.query.clone_from(search);
                }
            }
            Action::ForgetSearches => settings.searches.clear(),
            Action::LeaveSearch => self.reset(),
            Action::LookAgain => {
                self.panel = Panel::None;
                return Wish::LookAgain;
            }
            Action::Quick => return Wish::Quick,
            Action::Settings => {
                self.panel = Panel::None;
                return Wish::Settings;
            }
        }
        Wish::Redraw
    }

    pub fn draw(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        self.touch.clear();
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        if self.panel == Panel::Search {
            self.draw_search(c, settings, status);
            return;
        }

        // Books first, so that whatever overlaps them hides them.
        let order = self.order(&settings.shelf);
        let area = Rect::new(0.0, if self.found { 247.0 } else { 320.0 }, w, 0.0);
        let area = Rect { h: h - 111.0 - area.y, ..area };
        self.visible.clear();
        if order.is_empty() {
            self.draw_empty(c, area);
        } else if settings.shelf.grid || self.found {
            self.draw_grid(c, &order, area);
        } else {
            self.draw_list(c, &order, area);
        }
        self.draw_bottom(c);
        c.fill(Rect::new(0.0, 0.0, w, area.y), WHITE);

        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        if self.found {
            let (field, _, close) = widgets::search_field(c, &self.query, "Search", false);
            self.touch.push((field, Action::Show(Panel::Search)));
            self.touch.push((close, Action::LeaveSearch));
            c.fill(Rect::new(0.0, area.y - 4.0, w, 4.0), LIGHT);
        } else {
            self.draw_tools(c, &settings.shelf);
        }

        match self.panel {
            Panel::None | Panel::Search => {}
            Panel::Menu => {
                let (r, places) = widgets::menu(c, w - 37.0, 222.0, &["Check for New Books", "Settings"]);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip([Action::LookAgain, Action::Settings]));
            }
            Panel::Sort => self.draw_sort(c, &settings.shelf),
            Panel::Filters => self.draw_filters(c, &settings.shelf),
            Panel::Book(index) => self.draw_book_menu(c, index),
            Panel::About(index) => {
                let about = widgets::about(c, &self.books[index]);
                self.cover_all(c, about.frame);
                self.touch.push((about.close, Action::Show(Panel::None)));
            }
            Panel::Delete(index) => {
                let title = self.books[index].title.clone();
                let text = "This deletes the file. Your highlights and notes are kept, and come back if you add the book again.";
                let (r, places) = widgets::dialog(c, &format!("Delete {title}?"), text, &["CANCEL", "DELETE"]);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip([Action::Show(Panel::None), Action::Delete(index)]));
            }
        }
    }

    /// Touches outside a window close it, and touches on its empty parts do nothing.
    fn cover_all(&mut self, c: &Canvas, window: Rect) {
        self.touch.push((Rect::new(0.0, 0.0, c.width(), c.height()), Action::Show(Panel::None)));
        self.touch.push((window, Action::Nothing));
    }

    fn draw_tools(&mut self, c: &mut Canvas, shelf: &Shelf) {
        let w = c.width();
        let field = Rect::new(37.0, 109.0, w - 160.0, 99.0);
        c.panel(field, 49.0, 2.0, BLACK, WHITE);
        icons::search(c, 113.0, 158.0, 40.0);
        c.text(162.0, 171.0, "Search", bold(36.0), Align::Left);
        self.touch.push((field, Action::Show(Panel::Search)));
        icons::dots(c, w - 58.0, 158.0);
        self.touch.push((Rect::new(w - 120.0, 95.0, 120.0, 118.0), Action::Show(Panel::Menu)));

        icons::filters(c, 58.0, 266.0);
        let mut wide = 0.0;
        let only: Vec<&str> = [
            shelf.read.map(|read| if read { "Read" } else { "Unread" }),
            shelf.documents.map(|documents| if documents { "Documents" } else { "Books" }),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !only.is_empty() {
            wide = c.text(100.0, 277.0, &only.join(", "), bold(29.0), Align::Left);
        }
        self.touch.push((Rect::new(0.0, 213.0, 130.0 + wide, 105.0), Action::Show(Panel::Filters)));
        icons::sort(c, w - 58.0, 266.0);
        self.touch.push((Rect::new(w - 130.0, 213.0, 130.0, 105.0), Action::Show(Panel::Sort)));
        c.fill(Rect::new(0.0, 317.0, w, 3.0), LIGHT);
    }

    fn draw_empty(&self, c: &mut Canvas, area: Rect) {
        let (first, second) = if self.found {
            (format!("Nothing found for “{}”.", self.query), "")
        } else if self.books.is_empty() {
            ("There are no books yet.".into(), "Connect to a computer and add some, with Calibre or by hand.")
        } else {
            ("No books match these filters.".into(), "")
        };
        let y = area.y + area.h * 0.35;
        c.text(area.w / 2.0, y, &first, plain(38.0), Align::Center);
        c.text(area.w / 2.0, y + 60.0, second, plain(29.0), Align::Center);
    }

    fn draw_grid(&mut self, c: &mut Canvas, order: &[usize], area: Rect) {
        let (gap, columns) = (29.0, 3);
        let wide = ((area.w - 235.0) / columns as f32).floor();
        let tall = (wide * 1.542).round();
        let s = c.scale();
        let size = ((wide * s) as u32, (tall * s) as u32);
        if size != self.cover_size {
            self.covers.clear();
            self.cover_size = size;
        }
        let rows = ((area.h - 28.0 + gap) / (tall + gap)).max(1.0) as usize;
        self.list.begin(rows, order.len().div_ceil(columns));
        // One more row peeks out below.
        for row in self.list.top..(self.list.top + rows + 1).min(self.list.total) {
            for column in 0..columns {
                let Some(index) = order.get(row * columns + column).copied() else {
                    break;
                };
                let x = 57.0 + column as f32 * (wide + gap);
                let y = area.y + 28.0 + (row - self.list.top) as f32 * (tall + gap);
                self.visible.push(index);
                let r = self.draw_cover(c, index, Rect::new(x, y, wide, tall));
                self.draw_badge(c, &self.books[index], r);
                icons::dots_on_cover(c, r.x + r.w - 23.0, r.y + r.h - 38.0);
                self.touch.push((Rect::new(x, y, wide, tall), Action::Read(index)));
                self.touch.push((Rect::new(r.x + r.w - 80.0, r.y + r.h - 110.0, 95.0, 125.0), Action::Show(Panel::Book(index))));
                if self.opening == Some(index) {
                    c.fill(Rect::new(r.x, r.y + r.h - 66.0, r.w, 66.0), BLACK);
                    c.text(r.x + r.w / 2.0, r.y + r.h - 23.0, "Opening", Type { gray: WHITE, ..plain(29.0) }, Align::Center);
                }
            }
        }
        self.bar(c, area);
    }

    fn bar(&mut self, c: &mut Canvas, area: Rect) {
        let bar = self.list.bar(c, c.width() - 58.0, area.y + 40.0, area.h - 80.0);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
    }

    /// Draws a cover, or something in its place. Returns where it ended up, as covers have different shapes.
    fn draw_cover(&self, c: &mut Canvas, index: usize, r: Rect) -> Rect {
        let book = &self.books[index];
        if let Some(Some(cover)) = self.covers.get(&book.path) {
            let s = c.scale();
            let (cover_w, cover_h) = (cover.width as f32 / s, cover.height as f32 / s);
            let shrink = (r.w / cover_w).min(r.h / cover_h).min(1.0);
            let (w, h) = (cover_w * shrink, cover_h * shrink);
            let place = Rect::new(r.x + (r.w - w) / 2.0, r.y + r.h - h, w, h);
            if shrink < 0.99 {
                c.picture(&Canvas::shrink(cover, ((w * s) as usize).max(1), ((h * s) as usize).max(1)), place.x, place.y);
            } else {
                c.picture(cover, place.x, place.y);
            }
            for edge in [
                Rect::new(place.x, place.y, place.w, 2.0),
                Rect::new(place.x, place.y + place.h - 2.0, place.w, 2.0),
                Rect::new(place.x, place.y, 2.0, place.h),
                Rect::new(place.x + place.w - 2.0, place.y, 2.0, place.h),
            ] {
                c.fill(edge, EDGE);
            }
            return place;
        }
        let k = r.w / 343.0;
        c.fill(r, EDGE);
        c.fill(Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0), BLANK);
        let icon = if book.document { icons::document } else { icons::book };
        // Too small for words.
        if k > 0.2 && k < 0.45 {
            icon(c, r.x + r.w / 2.0, r.y + r.h / 2.0, 42.0);
            return r;
        }
        c.fill(Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, 156.0 * k), WHITE);
        icon(c, r.x + 48.0 * k, r.y + 78.0 * k, 52.0 * k);
        let (left, inside) = (r.x + 22.0 * k, r.w - 40.0 * k);
        let gap = 42.0 * k;
        let (lines, _) = c.paragraph(left, r.y + 208.0 * k, inside, gap, 4, &book.title, bold(33.0 * k), None);
        let y = r.y + 206.0 * k + lines.max(1) as f32 * gap;
        c.paragraph(left, y, inside, 38.0 * k, 2, &book.author, plain(29.0 * k), None);
        r
    }

    /// How far a book has been read, across the corner of its cover.
    fn draw_badge(&self, c: &mut Canvas, book: &BookInfo, r: Rect) {
        let right = r.x + r.w;
        if book.finished || book.opened == 0 {
            let edge = |inset: f32| {
                [(right - 142.0 + inset, r.y), (right - 83.0 - inset, r.y), (right, r.y + 83.0 + inset), (right, r.y + 142.0 - inset)]
            };
            c.shape(&edge(0.0), EDGE);
            c.shape(&edge(2.0), BLACK);
            let word = if book.finished { "Read" } else { "New" };
            c.slanted_text(right - 57.0, r.y + 57.0, word, Type { gray: WHITE, ..bold(26.0) });
            return;
        }
        let (left, middle) = (right - 81.0, right - 48.0);
        c.shape(&[(left, r.y), (left + 66.0, r.y), (left + 66.0, r.y + 47.0), (middle, r.y + 65.0), (left, r.y + 47.0)], EDGE);
        c.shape(&[(left + 1.5, r.y), (left + 64.5, r.y), (left + 64.5, r.y + 46.0), (middle, r.y + 63.0), (left + 1.5, r.y + 46.0)], BLACK);
        c.text(middle, r.y + 33.0, &format!("{}%", book.percent), Type { gray: WHITE, ..bold(22.0) }, Align::Center);
    }

    fn draw_list(&mut self, c: &mut Canvas, order: &[usize], area: Rect) {
        const ROW: f32 = 244.0;
        let rows = ((area.h - 8.0) / ROW).max(1.0) as usize;
        self.list.begin(rows, order.len());
        let right = area.w - 113.0;
        for row in self.list.top..(self.list.top + rows + 1).min(self.list.total) {
            let index = order[row];
            let y = area.y + 8.0 + (row - self.list.top) as f32 * ROW;
            self.visible.push(index);
            self.draw_cover(c, index, Rect::new(36.0, y + 15.0, 143.0, 215.0));
            let book = self.books[index].clone();
            let inside = right - 100.0 - 208.0;
            let title = c.fit(&book.title, bold(33.0), inside);
            c.text(208.0, y + 47.0, &title, bold(33.0), Align::Left);
            let author = c.fit(&book.author, plain(29.0), inside);
            c.text(208.0, y + 92.0, &author, plain(29.0), Align::Left);
            if self.opening == Some(index) {
                c.text(208.0, y + 142.0, "Opening…", plain(29.0), Align::Left);
            } else if book.finished || book.opened == 0 {
                let word = if book.finished { "Read" } else { "New" };
                let wide = c.text_width(word, bold(29.0)) + 26.0;
                c.panel(Rect::new(208.0, y + 108.0, wide, 44.0), 4.0, 4.0, BLACK, BLACK);
                c.text(208.0 + wide / 2.0, y + 141.0, word, Type { gray: WHITE, ..bold(29.0) }, Align::Center);
            } else {
                let bar = Rect::new(208.0, y + 131.0, 207.0, 11.0);
                c.panel(bar, 5.0, 5.0, 220, 220);
                let done = (bar.w * book.percent as f32 / 100.0).max(11.0);
                c.panel(Rect { w: done, ..bar }, 5.0, 5.0, 64, 64);
                c.text(430.0, y + 146.0, &format!("{}% Read", book.percent), plain(29.0), Align::Left);
            }
            icons::dots(c, right - 51.0, y + 58.0);
            c.fill(Rect::new(36.0, y + ROW - 1.0, right - 36.0, 2.0), BLACK);
            self.touch.push((Rect::new(0.0, y, right, ROW), Action::Read(index)));
            self.touch.push((Rect::new(right - 120.0, y, 140.0, 130.0), Action::Show(Panel::Book(index))));
        }
        self.bar(c, area);
    }

    /// Where a Kindle has Home and Library: the way back into the book being read.
    fn draw_bottom(&mut self, c: &mut Canvas) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, h - 111.0, w, 111.0), WHITE);
        c.fill(Rect::new(0.0, h - 111.0, w, 5.0), BLACK);
        let Some(index) = self.current() else {
            let count = self.books.len();
            let says = format!("{count} book{}", if count == 1 { "" } else { "s" });
            c.text(w / 2.0, h - 42.0, &says, plain(34.0), Align::Center);
            return;
        };
        self.visible.push(index);
        // The cover stands out over the line.
        c.fill(Rect::new(36.0, h - 158.0, 106.0, 158.0), WHITE);
        let r = self.draw_cover(c, index, Rect::new(42.0, h - 157.0, 94.0, 130.0));
        for (x, y, wide, tall) in [(r.x, r.y, r.w, 2.0), (r.x, r.y + r.h - 2.0, r.w, 2.0), (r.x, r.y, 2.0, r.h), (r.x + r.w - 2.0, r.y, 2.0, r.h)] {
            c.fill(Rect::new(x, y, wide, tall), BLACK);
        }
        let book = self.books[index].clone();
        let more = if self.opening == Some(index) {
            "Opening…".into()
        } else if book.finished {
            "Read".into()
        } else {
            format!("{}% read", book.percent)
        };
        let title = c.fit(&book.title, bold(34.0), w - 163.0 - 110.0);
        c.text(163.0, h - 60.0, &title, bold(34.0), Align::Left);
        c.text(163.0, h - 22.0, &more, plain(27.0), Align::Left);
        icons::chevron(c, w - 58.0, h - 54.0, 20.0);
        self.touch.push((Rect::new(0.0, h - 111.0, w, 111.0), Action::Read(index)));
        self.touch.push((Rect::new(30.0, h - 160.0, 118.0, 160.0), Action::Read(index)));
    }

    fn heading(c: &mut Canvas, y: f32, text: &str) {
        c.text(93.0, y, text, bold(36.0), Align::Left);
        c.fill(Rect::new(36.0, y + 36.0, c.width() - 72.0, 4.0), BLACK);
    }

    fn draw_sort(&mut self, c: &mut Canvas, shelf: &Shelf) {
        let w = c.width();
        let top = widgets::sheet(c, 762.0);
        self.cover_all(c, Rect::new(0.0, top, w, 762.0));
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        Self::heading(c, top + 146.0, "Sort by");
        let mut row = |c: &mut Canvas, y: f32, pills: &[(&str, Option<icons::Icon>, bool, Action)]| {
            let mut x = 93.0;
            // Tighter on narrow screens, where they would not all fit.
            let words: f32 = pills.iter().map(|(name, ..)| c.text_width(name, plain(33.0))).sum();
            let pad = if words + pills.len() as f32 * 85.0 > w - x - 20.0 { 16.0 } else { 35.0 };
            for (name, icon, on, action) in pills {
                let r = widgets::pill(c, x, y, pad, name, *icon, *on, true);
                self.touch.push((r, *action));
                x += r.w + 15.0;
            }
        };
        let sorts: Vec<_> = SORTS.into_iter().map(|(sort, name)| (name, None, sort == shelf.sort, Action::Sort(sort))).collect();
        row(c, top + 216.0, &sorts);
        c.fill(Rect::new(72.0, top + 315.0, w - 144.0, 2.0), GRAY + 20);
        row(c, top + 346.0, &[
            ("Ascending", None, !shelf.descending, Action::Descending(false)),
            ("Descending", None, shelf.descending, Action::Descending(true)),
        ]);
        Self::heading(c, top + 547.0, "View options");
        row(c, top + 616.0, &[
            ("Grid", Some(icons::grid as icons::Icon), shelf.grid, Action::Grid(true)),
            ("List", Some(icons::list as icons::Icon), !shelf.grid, Action::Grid(false)),
        ]);
    }

    fn draw_filters(&mut self, c: &mut Canvas, shelf: &Shelf) {
        let w = c.width();
        let height = 625.0;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.touch.push((Rect::new(0.0, top, w, 95.0), Action::Show(Panel::None)));
        c.text(58.0, top + 147.0, "Filters", bold(42.0), Align::Left);
        let wide = c.text(w - 33.0, top + 145.0, "Clear all", plain(32.0), Align::Right);
        c.fill(Rect::new(w - 33.0 - wide, top + 151.0, wide, 3.0), BLACK);
        self.touch.push((Rect::new(w - 90.0 - wide, top + 95.0, wide + 90.0, 85.0), Action::ClearFilters));
        c.fill(Rect::new(0.0, top + 182.0, w, 4.0), BLACK);
        let count = |test: &dyn Fn(&BookInfo) -> bool| self.books.iter().filter(|book| test(book)).count();
        let rows = [
            ("Status", 243.0, [
                ("Unread", count(&|book| !book.finished), shelf.read == Some(false), Action::OnlyRead(false)),
                ("Read", count(&|book| book.finished), shelf.read == Some(true), Action::OnlyRead(true)),
            ]),
            ("Type", 442.0, [
                ("Books", count(&|book| !book.document), shelf.documents == Some(false), Action::OnlyDocuments(false)),
                ("Documents", count(&|book| book.document), shelf.documents == Some(true), Action::OnlyDocuments(true)),
            ]),
        ];
        for (name, y, pills) in rows {
            c.text(58.0, top + y, name, bold(34.0), Align::Left);
            let mut x = 58.0;
            for (name, count, on, action) in pills {
                let r = widgets::pill(c, x, top + y + 41.0, 35.0, &format!("{name} ({count})"), None, on, count > 0);
                // One that is on can always be turned off.
                self.touch.push((r, if count > 0 || on { action } else { Action::Nothing }));
                x += r.w + 15.0;
            }
        }
        c.fill(Rect::new(36.0, top + 385.0, w - 72.0, 2.0), GRAY + 20);
    }

    fn draw_book_menu(&mut self, c: &mut Canvas, index: usize) {
        let (w, h) = (c.width(), c.height());
        let dots = self.touch.iter().find(|(_, action)| *action == Action::Show(Panel::Book(index))).map(|(place, _)| *place);
        let dots = dots.unwrap_or(Rect::new(w - 200.0, h / 2.0, 0.0, 0.0));
        let read = if self.books[index].finished { "Mark as Unread" } else { "Mark as Read" };
        let items = ["About This Book", read, "Delete"];
        let height = 105.0 * items.len() as f32 + 46.0;
        // Beside the dots, and wholly on the screen.
        let right = (dots.x + 40.0).clamp(500.0, w - 37.0);
        let top = if dots.y + height > h - 130.0 { dots.y - height + 60.0 } else { dots.y + 20.0 };
        let (r, places) = widgets::menu(c, right, top, &items);
        self.cover_all(c, r);
        let actions = [Action::Show(Panel::About(index)), Action::Finish(index), Action::Show(Panel::Delete(index))];
        self.touch.extend(places.into_iter().zip(actions));
    }

    fn draw_search(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        let (_, go, close) = widgets::search_field(c, &self.query, "Search", true);
        self.touch.push((close, Action::LeaveSearch));
        if self.query.trim().is_empty() {
            if !settings.searches.is_empty() {
                let (forget, places) = widgets::recent_searches(c, &settings.searches);
                self.touch.push((forget, Action::ForgetSearches));
                self.touch.extend(places.into_iter().enumerate().map(|(n, place)| (place, Action::Recent(n))));
            }
        } else {
            self.touch.push((go, Action::Key(Key::Enter)));
            let mut found: Vec<usize> = (0..self.books.len()).filter(|index| matches(&self.books[*index], &self.query)).collect();
            found.sort_by_key(|index| std::cmp::Reverse(self.books[*index].opened.max(self.books[*index].added)));
            let most = ((h - crate::keyboard::HEIGHT - 260.0) / 117.0) as usize;
            for (row, index) in found.iter().take(most).enumerate() {
                let y = 256.0 + row as f32 * 117.0;
                let book = self.books[*index].clone();
                icons::open_book(c, 88.0, y + 57.0, BLACK);
                let title = c.fit(&book.title, bold(36.0), w - 330.0);
                c.text(139.0, y + 54.0, &title, bold(36.0), Align::Left);
                let author = c.fit(&book.author, plain(25.0), w - 330.0);
                c.text(139.0, y + 90.0, &author, plain(25.0), Align::Left);
                icons::chevron(c, w - 145.0, y + 57.0, 20.0);
                c.fill(Rect::new(38.0, y + 116.0, w - 133.0, 2.0), LIGHT);
                self.touch.push((Rect::new(0.0, y, w, 117.0), Action::Read(*index)));
            }
            if found.is_empty() {
                c.text(w / 2.0, 420.0, &format!("Nothing found for “{}”.", self.query), plain(38.0), Align::Center);
            }
        }
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(place, key)| (place, Action::Key(key))));
    }
}

#[cfg(test)]
mod tests {
    use super::{Library, matches, surname};
    use crate::BookInfo;
    use crate::state::{Shelf, Sort};

    fn book(title: &str, author: &str, opened: u64) -> BookInfo {
        BookInfo { path: title.into(), title: title.into(), author: author.into(), opened, added: 5, ..BookInfo::default() }
    }

    fn titles(library: &Library, shelf: &Shelf) -> Vec<String> {
        library.order(shelf).into_iter().map(|index| library.books[index].title.clone()).collect()
    }

    #[test]
    fn books_sort_as_people_expect() {
        let library = Library::new(vec![
            book("The Whale", "Herman Melville", 0),
            book("Alice", "Carroll, Lewis", 9),
            book("Emma", "Jane Austen", 7),
        ]);
        assert_eq!(titles(&library, &Shelf::default()), ["Alice", "Emma", "The Whale"], "the current book comes first");
        let shelf = |sort| Shelf { sort, descending: false, ..Shelf::default() };
        assert_eq!(titles(&library, &shelf(Sort::Title)), ["Alice", "Emma", "The Whale"]);
        assert_eq!(titles(&library, &shelf(Sort::Author)), ["Emma", "Alice", "The Whale"]);
        assert_eq!(library.current(), Some(1));
    }

    #[test]
    fn surnames_come_from_either_order() {
        assert_eq!(surname("Lewis Carroll"), "carroll");
        assert_eq!(surname("Carroll, Lewis"), "carroll");
        assert_eq!(surname("Terry Pratchett & Neil Gaiman"), "pratchett");
    }

    #[test]
    fn searching_matches_the_starts_of_words() {
        let alice = book("Alice’s Adventures in Wonderland", "Lewis Carroll", 0);
        for query in ["ali", "carroll won", "WONDER"] {
            assert!(matches(&alice, query), "{query}");
        }
        assert!(!matches(&alice, "lice"));
    }

    #[test]
    fn filters_leave_out_the_rest() {
        let mut library = Library::new(vec![book("A", "", 1), book("B", "", 0)]);
        library.books[0].finished = true;
        let shelf = Shelf { read: Some(false), ..Shelf::default() };
        assert_eq!(titles(&library, &shelf), ["B"]);
    }
}
