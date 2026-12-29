//! The library: every book, as covers or as a list.

use std::{
    cmp::{Ordering, Reverse},
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use kuiwi_book::Page;

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::keyboard::{Key, Keyboard};
use crate::state::{Settings, Shelf, Sort};
use crate::update::{self, Update};
use crate::widgets::{self, List, Scroll};
use crate::{BookInfo, Host, Input, Offer, Status, Way, icons};

const SORTS: [(Sort, &str); 5] = [
    (Sort::Recent, "Most recent"),
    (Sort::Title, "Title"),
    (Sort::Author, "Author"),
    (Sort::Series, "Series"),
    (Sort::Published, "Publication date"),
];
/// Files of the same book.
#[derive(Default)]
struct Copies {
    books: Vec<usize>,
    /// Someone said so.
    joined: bool,
}

/// Covers kept in memory. A Kindle has little to spare.
const COVERS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panel {
    None,
    Menu,
    Sort,
    Filters,
    /// What a book is, and what can be done with it.
    Book(usize),
    Delete(usize),
    /// The kinds of file there are of a book.
    Formats(usize),
    DeleteFormat(usize),
    /// Which other book this one is too.
    Join(usize),
    /// Finding a cover and details for a book.
    Update,
    /// Typing what to look for.
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Nothing,
    Show(Panel),
    Read(usize),
    Finish(usize, bool),
    Delete(usize),
    DeleteFormat(usize),
    /// These two are the same book.
    Join(usize, usize),
    Separate(usize),
    Series(usize),
    Update(usize),
    Scroll(Scroll),
    ScrollAbout(Scroll),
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
    Quick,
    Settings,
    Web,
    Help,
}

/// What the library asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Nothing,
    Redraw,
    Read(usize),
    Finish(usize, bool),
    Delete(usize),
    /// Only this file, and none of its copies.
    DeleteFormat(usize),
    /// Two books are the same one, or a book and what it was joined with are not.
    Join(usize, usize),
    Separate(usize),
    /// Look for covers inside the book, or for everything online.
    FindDetails(usize, bool),
    /// Use these, or the book's own.
    ChangeDetails(usize, Option<Offer>),
    Quick,
    Settings,
    Web,
    Help,
}

pub struct Library {
    pub books: Vec<BookInfo>,
    covers: HashMap<PathBuf, Option<Page>>,
    /// The largest cover, in pixels.
    cover_size: (u32, u32),
    update: Option<Update>,
    /// Those on the screen, for loading their covers.
    visible: Vec<usize>,
    /// The book that is about to open.
    pub opening: Option<usize>,
    panel: Panel,
    touch: Vec<(Rect, Action)>,
    list: List,
    /// The description of the book that is open in the pane.
    about: List,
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

/// Which kind of file to show, of a book there are several of.
fn rank(book: &BookInfo) -> usize {
    let kind = book.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    ["epub", "azw3", "azw", "mobi", "prc", "fb2"].iter().position(|known| *known == kind).unwrap_or(9)
}

fn size(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB", bytes.div_ceil(1000)) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}

/// The folder a book is in, as someone looking at the drive on a computer sees it.
fn folder(book: &BookInfo) -> String {
    let parts: Vec<_> = book.path.parent().into_iter().flatten().map(|part| part.to_string_lossy()).collect();
    let from = parts.iter().position(|part| part == "documents").unwrap_or(parts.len().saturating_sub(1));
    parts[from..].join("/")
}

/// Whether every word of the query starts a word of the title or author.
fn matches(book: &BookInfo, query: &str) -> bool {
    let text = format!("{} {} {}", book.title, book.author, book.series).to_lowercase();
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
            update: None,
            visible: Vec::new(),
            opening: None,
            panel: Panel::None,
            touch: Vec::new(),
            list: List::default(),
            about: List::default(),
            keyboard: Keyboard::default(),
            query: String::new(),
            found: false,
        }
    }

    /// The last book that was opened.
    pub fn current(&self) -> Option<usize> {
        (0..self.books.len()).filter(|index| self.books[*index].opened > 0).max_by_key(|index| self.books[*index].opened)
    }

    /// Books that are here more than once: as another kind of file, by title and author, or joined by someone.
    fn copies(&self) -> Vec<Copies> {
        let words = |text: &str| text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
        let mut groups: Vec<Copies> = Vec::new();
        let (mut named, mut joined): (HashMap<_, usize>, HashMap<&str, usize>) = Default::default();
        for (index, book) in self.books.iter().enumerate() {
            let name = (!book.author.is_empty()).then(|| (words(&book.title), words(&book.author)));
            let by_name = name.as_ref().and_then(|name| named.get(name)).copied();
            let by_hand = joined.get(book.joined.as_str()).copied().filter(|_| !book.joined.is_empty());
            let at = by_name.or(by_hand).unwrap_or(groups.len());
            if at == groups.len() {
                groups.push(Copies::default());
            }
            groups[at].books.push(index);
            groups[at].joined |= !book.joined.is_empty();
            // This one shows that two groups are the same book.
            if let Some(other) = by_hand.filter(|other| *other != at) {
                let moved = std::mem::take(&mut groups[other]);
                groups[at].books.extend(moved.books);
                named.values_mut().chain(joined.values_mut()).filter(|group| **group == other).for_each(|group| *group = at);
            }
            if let Some(name) = name {
                named.insert(name, at);
            }
            if !book.joined.is_empty() {
                joined.insert(&book.joined, at);
            }
        }
        // Several of the same kind are editions, and stay.
        groups.retain(|same| same.books.len() > 1 && (same.joined || same.books.iter().any(|index| rank(&self.books[*index]) != rank(&self.books[same.books[0]]))));
        groups
    }

    fn copies_of(&self, index: usize) -> Option<Copies> {
        self.copies().into_iter().find(|same| same.books.contains(&index))
    }

    /// Those left out because the same book is shown already: the kind being read, or else the best one.
    fn hidden(&self) -> HashSet<usize> {
        let mut hidden = HashSet::new();
        for same in self.copies() {
            let best = same.books.iter().copied().min_by_key(|index| (Reverse(self.books[*index].opened), rank(&self.books[*index]), *index));
            let Some(best) = best else { continue };
            let shown = |index: usize| if same.joined { index == best } else { rank(&self.books[index]) == rank(&self.books[best]) };
            hidden.extend(same.books.iter().copied().filter(|index| !shown(*index)));
        }
        hidden
    }

    /// The series each book is in, and which one it is. A copy may know what the others do not.
    fn series(&self) -> Vec<Option<(String, f32)>> {
        let own = |book: &BookInfo| (!book.series.is_empty()).then(|| (book.series.clone(), book.number));
        let mut series: Vec<_> = self.books.iter().map(own).collect();
        for same in self.copies() {
            if let Some(known) = same.books.iter().find_map(|index| series[*index].clone()) {
                for index in same.books {
                    series[index].get_or_insert_with(|| known.clone());
                }
            }
        }
        series
    }

    /// Other books that may be this one under another name, the likeliest first.
    fn like(&self, index: usize) -> Vec<usize> {
        let words = |text: &str| -> HashSet<String> {
            text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| word.chars().count() > 2 && !["the", "and"].contains(word)).map(str::to_string).collect()
        };
        let (book, hidden, own) = (&self.books[index], self.hidden(), self.with_copies(index));
        let (title, author) = (words(&book.title), words(&book.author));
        let score = |other: &BookInfo| words(&other.title).intersection(&title).count() * 3 + words(&other.author).intersection(&author).count();
        let mut like: Vec<(usize, usize)> = (0..self.books.len())
            .filter(|other| !hidden.contains(other) && !own.contains(other))
            .map(|other| (score(&self.books[other]), other))
            .filter(|(score, _)| *score > 0)
            .collect();
        like.sort_by_key(|(score, other)| (Reverse(*score), *other));
        like.into_iter().map(|(_, other)| other).collect()
    }

    /// A book and all that are hidden behind it.
    pub fn with_copies(&self, index: usize) -> Vec<usize> {
        let hidden = self.hidden();
        let same = self.copies_of(index).unwrap_or_default().books;
        std::iter::once(index).chain(same.into_iter().filter(|other| *other != index && hidden.contains(other))).collect()
    }

    /// The copy that is shown while this one is hidden.
    pub fn shown_for(&self, index: usize) -> Option<usize> {
        let hidden = self.hidden();
        if !hidden.contains(&index) {
            return None;
        }
        let same = self.copies_of(index)?.books;
        same.into_iter().filter(|other| !hidden.contains(other)).max_by_key(|other| self.books[*other].opened)
    }

    /// The copy that will be shown once this one is gone, if none is yet.
    pub fn next_format(&self, index: usize) -> Option<usize> {
        let hidden = self.hidden();
        let same = self.copies_of(index)?.books;
        let mut others = same.into_iter().filter(|other| *other != index);
        if others.clone().any(|other| !hidden.contains(&other)) { None } else { others.by_ref().min_by_key(|other| rank(&self.books[*other])) }
    }

    /// A book and its copies, the best kinds first.
    fn formats(&self, index: usize) -> Vec<usize> {
        let mut formats = self.with_copies(index);
        formats.sort_by_key(|index| rank(&self.books[*index]));
        formats
    }

    fn is_opening(&self, index: usize) -> bool {
        self.opening.is_some_and(|opening| self.with_copies(index).contains(&opening))
    }

    /// The books to show, in order.
    fn order(&self, shelf: &Shelf) -> Vec<usize> {
        let hidden = self.hidden();
        let series = self.series();
        let query = self.query.trim().to_lowercase();
        // Looking for a series by its name shows that and nothing else.
        let only = self.found && series.iter().flatten().any(|(name, _)| name.to_lowercase() == query);
        let mut order: Vec<usize> = (0..self.books.len())
            .filter(|index| !hidden.contains(index))
            .filter(|index| {
                let book = &self.books[*index];
                if only {
                    return series[*index].as_ref().is_some_and(|(name, _)| name.to_lowercase() == query);
                }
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
                // Below, as copies can know it.
                Sort::Series => Ordering::Equal,
            }
        };
        let place = |index: usize| series[index].as_ref().map(|(name, number)| (sort_title(name), *number));
        order.sort_by(|a, b| {
            if only || shelf.sort == Sort::Series {
                let way = match (place(*a), place(*b)) {
                    // Numbers always go up inside a series.
                    (Some(a), Some(b)) => (if shelf.descending && !only { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) }).then(a.1.total_cmp(&b.1)),
                    // Books on their own come last.
                    (a, b) => b.is_some().cmp(&a.is_some()),
                };
                return way.then_with(|| sort_title(&self.books[*a].title).cmp(&sort_title(&self.books[*b].title)));
            }
            let (a, b) = (&self.books[*a], &self.books[*b]);
            let way = if shelf.descending { compare(b, a) } else { compare(a, b) };
            way.then_with(|| a.path.cmp(&b.path))
        });
        order
    }

    /// Takes in the end of a search for covers and details.
    pub fn show_offers(&mut self, found: anyhow::Result<Vec<Offer>>) {
        if let Some(update) = &mut self.update {
            update.show(found, self.cover_size);
        }
    }

    pub fn is_searching(&self) -> bool {
        self.update.as_ref().is_some_and(Update::is_looking)
    }

    /// Whether something is open that counts on the books staying in their order.
    pub fn is_busy(&self) -> bool {
        matches!(self.panel, Panel::Book(_) | Panel::Delete(_) | Panel::Formats(_) | Panel::Join(_) | Panel::DeleteFormat(_) | Panel::Update)
    }

    /// Its pictures take up memory.
    fn close_update(&mut self) {
        (self.panel, self.update) = (Panel::None, None);
    }

    /// Loads a book's cover again.
    pub fn forget_cover(&mut self, index: usize) {
        self.covers.remove(&self.books[index].path);
    }

    /// Goes back to how the library looks when it is opened.
    pub fn reset(&mut self) {
        self.panel = Panel::None;
        self.found = false;
        self.query.clear();
        self.list.top = 0;
    }

    /// Lends a cover to the reader.
    pub fn cover_of(&self, index: usize) -> Option<Page> {
        self.cover(&self.books[index]).cloned()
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
        if let (Panel::Update, Some(update)) = (self.panel, &mut self.update) {
            let index = update.index;
            return match update.input(c, &self.books[index], input) {
                update::Wish::Nothing => Wish::Nothing,
                update::Wish::Redraw => Wish::Redraw,
                update::Wish::Close => {
                    self.close_update();
                    Wish::Redraw
                }
                update::Wish::Search { online } => Wish::FindDetails(index, online),
                update::Wish::Change(new) => {
                    self.close_update();
                    Wish::ChangeDetails(index, new)
                }
            };
        }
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
            Input::Move { from, to } if self.panel == Panel::None => match widgets::hit(&self.touch, from.0 / s, from.1 / s) {
                Some(bar @ Action::Scroll(Scroll::To(..))) => self.act(settings, bar, to.1 / s),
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
                    (Panel::Book(_), Way::Up | Way::Down) if self.about.scroll(Scroll::Page(way == Way::Up), 0.0) => Wish::Redraw,
                    (Panel::Sort | Panel::Filters | Panel::Book(_) | Panel::Formats(_) | Panel::Join(_), Way::Down) => self.act(settings, Action::Show(Panel::None), 0.0),
                    _ => Wish::Nothing,
                }
            }
            Input::Forward | Input::Back | Input::Scroll(_) if self.panel == Panel::None => {
                let on = matches!(input, Input::Forward | Input::Scroll(true));
                self.act(settings, Action::Scroll(Scroll::Page(on)), 0.0)
            }
            Input::Scroll(on) if matches!(self.panel, Panel::Book(_)) => self.act(settings, Action::ScrollAbout(Scroll::Page(on)), 0.0),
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
                self.about = List::default();
                self.panel = panel;
            }
            Action::Read(index) => {
                self.panel = Panel::None;
                self.opening = Some(index);
                return Wish::Read(index);
            }
            Action::Finish(index, finished) => {
                self.panel = Panel::None;
                return Wish::Finish(index, finished);
            }
            Action::Update(index) => {
                self.panel = Panel::Update;
                self.update = Some(Update::new(index, self.cover(&self.books[index]).is_some()));
                return Wish::FindDetails(index, false);
            }
            Action::Delete(index) => {
                self.panel = Panel::None;
                return Wish::Delete(index);
            }
            Action::Join(index, other) => {
                self.panel = Panel::None;
                return Wish::Join(index, other);
            }
            Action::Separate(index) => {
                self.panel = Panel::None;
                return Wish::Separate(index);
            }
            Action::Series(index) => {
                self.query = self.series()[index].clone().map(|(name, _)| name).unwrap_or_default();
                (self.found, self.panel) = (true, Panel::None);
                self.start_over();
            }
            Action::DeleteFormat(index) => {
                self.panel = Panel::None;
                return Wish::DeleteFormat(index);
            }
            Action::Scroll(scroll) => return if self.list.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
            Action::ScrollAbout(scroll) => return if self.about.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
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
            Action::Help => {
                self.panel = Panel::None;
                return Wish::Help;
            }
            Action::Quick => return Wish::Quick,
            Action::Web => {
                self.panel = Panel::None;
                return Wish::Web;
            }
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
                let mut items = vec![("Settings", Action::Settings), ("Web browser", Action::Web), ("Help", Action::Help)];
                items.retain(|(_, action)| *action != Action::Web || status.has_web);
                let names: Vec<&str> = items.iter().map(|(name, _)| *name).collect();
                let (r, places) = widgets::menu(c, w - 37.0, 222.0, &names);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip(items.into_iter().map(|(_, action)| action)));
            }
            Panel::Sort => self.draw_sort(c, &settings.shelf),
            Panel::Filters => self.draw_filters(c, &settings.shelf),
            Panel::Book(index) => self.draw_book(c, index),
            Panel::Formats(index) => self.draw_formats(c, index),
            Panel::Join(index) => self.draw_join(c, index),
            Panel::DeleteFormat(index) => {
                let format = self.books[index].format();
                let text = "The book stays in the library in its other format, and so does your place. Highlights and notes made in \
                            this one are kept, but only show if you add it again.";
                let (r, places) = widgets::dialog(c, &format!("Delete the {format}?"), text, &["CANCEL", "DELETE"]);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip([Action::Show(Panel::None), Action::DeleteFormat(index)]));
            }
            Panel::Update => {
                if let Some(mut update) = self.update.take() {
                    update.draw(c, &self.books[update.index], self.cover(&self.books[update.index]));
                    self.update = Some(update);
                }
            }
            Panel::Delete(index) => {
                let title = self.books[index].title.clone();
                let files = match self.with_copies(index).len() {
                    1 => "the file".into(),
                    count => format!("all {count} files of this book"),
                };
                let text = format!("This deletes {files}. Your highlights and notes are kept, and come back if you add the book again.");
                let (r, places) = widgets::dialog(c, &format!("Delete {title}?"), &text, &["CANCEL", "DELETE"]);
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
                icons::dots_on_cover(c, r.x + r.w - 35.0, r.y + r.h - 35.0);
                self.touch.push((Rect::new(x, y, wide, tall), Action::Read(index)));
                self.touch.push((Rect::new(r.x + r.w - 80.0, r.y + r.h - 110.0, 95.0, 125.0), Action::Show(Panel::Book(index))));
                if self.is_opening(index) {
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

    fn cover(&self, book: &BookInfo) -> Option<&Page> {
        self.covers.get(&book.path)?.as_ref()
    }

    fn draw_cover(&self, c: &mut Canvas, index: usize, r: Rect) -> Rect {
        let book = &self.books[index];
        widgets::cover(c, book, self.cover(book), r)
    }

    /// How far a book has been read, on a label at the bottom of its cover, where few covers have their title.
    fn draw_badge(&self, c: &mut Canvas, book: &BookInfo, r: Rect) {
        const HEIGHT: f32 = 46.0;
        let (word, ink, paper) = if book.finished {
            ("Read".to_string(), WHITE, BLACK)
        } else if book.is_new() {
            ("Unread".to_string(), BLACK, WHITE)
        } else {
            (format!("{}%", book.percent), BLACK, WHITE)
        };
        let t = Type { gray: ink, ..bold(25.0) };
        let sign = if book.is_new() && !book.finished { 0.0 } else { 34.0 };
        let wide = c.text_width(&word, t) + sign + 34.0;
        let (x, y) = (r.x + 12.0, r.y + r.h - HEIGHT - 12.0);
        let middle = y + HEIGHT / 2.0;
        // A thin line of the other colour keeps it apart from any picture.
        c.panel(Rect::new(x, y, wide, HEIGHT), HEIGHT / 2.0, 2.5, if book.finished { WHITE } else { BLACK }, paper);
        if book.finished {
            c.lines(&[(x + 17.0, middle), (x + 25.0, middle + 8.0), (x + 39.0, middle - 9.0)], 4.5, ink);
        } else if !book.is_new() {
            icons::pie(c, x + 28.0, middle, 12.0, book.percent as f32 / 100.0);
        }
        c.text(x + 17.0 + sign, middle + 9.0, &word, t, Align::Left);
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
            if self.is_opening(index) {
                c.text(208.0, y + 142.0, "Opening…", plain(29.0), Align::Left);
            } else {
                widgets::progress(c, 208.0, y + 108.0, &book);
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
            let count = self.books.len() - self.hidden().len();
            let says = format!("{count} book{}", if count == 1 { "" } else { "s" });
            c.text(w / 2.0, h - 42.0, &says, plain(34.0), Align::Center);
            return;
        };
        self.visible.push(index);
        // The cover stands out over the line.
        c.fill(Rect::new(36.0, h - 158.0, 106.0, 158.0), WHITE);
        let r = self.draw_cover(c, index, Rect::new(42.0, h - 157.0, 94.0, 130.0));
        widgets::outline(c, r, BLACK);
        let book = self.books[index].clone();
        let more = if self.is_opening(index) {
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

    fn draw_book(&mut self, c: &mut Canvas, index: usize) {
        let mut book = self.books[index].clone();
        let mut actions = Vec::new();
        let all = self.series();
        if let Some((name, number)) = all[index].clone() {
            (book.series, book.number) = (name, number);
        }
        let hidden = self.hidden();
        let others = all.iter().enumerate().filter(|(other, series)| !hidden.contains(other) && series.as_ref().is_some_and(|(name, _)| *name == book.series));
        if !book.series.is_empty() && others.count() > 1 {
            actions.push(("See the Whole Series", Action::Series(index)));
        }
        // One that is being read can go either way.
        if !book.finished {
            actions.push(("Mark as Read", Action::Finish(index, true)));
        }
        if book.finished || !book.is_new() {
            actions.push(("Mark as Unread", Action::Finish(index, false)));
        }
        actions.push(("Update Covers and Metadata", Action::Update(index)));
        let formats = self.formats(index);
        let mut names: Vec<String> = formats.iter().map(|index| self.books[*index].format()).collect();
        names.dedup();
        let names = names.join(", ");
        let several = format!("Formats: {names}");
        if formats.len() > 1 {
            actions.push((&several, Action::Show(Panel::Formats(index))));
        }
        if !self.like(index).is_empty() {
            actions.push(("Same Book as Another…", Action::Show(Panel::Join(index))));
        }
        actions.push(("Delete", Action::Show(Panel::Delete(index))));
        let names: Vec<&str> = actions.iter().map(|(name, _)| *name).collect();
        let mut list = self.about;
        let about = widgets::about(c, &book, self.cover(&book), &names, &mut list);
        self.about = list;
        self.cover_all(c, about.frame);
        self.touch.push((about.frame, Action::ScrollAbout(Scroll::Page(true))));
        self.touch.push((Rect { h: 100.0, ..about.frame }, Action::Show(Panel::None)));
        self.touch.extend(about.scroll.into_iter().map(|(place, scroll)| (place, Action::ScrollAbout(scroll))));
        self.touch.extend(about.actions.into_iter().zip(actions.into_iter().map(|(_, action)| action)));
    }

    fn draw_formats(&mut self, c: &mut Canvas, index: usize) {
        const HEAD: f32 = 262.0;
        const ROW: f32 = 136.0;
        let w = c.width();
        let formats = self.formats(index);
        let joined = self.copies_of(index).is_some_and(|same| same.joined);
        let height = HEAD + ROW * formats.len() as f32 + if joined { ROW } else { 0.0 };
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        c.text(52.0, top + 126.0, "Formats", bold(38.0), Align::Left);
        let hint = "Tap one to read it from the same place. Highlights and notes stay with the format they were made in.";
        c.paragraph(52.0, top + 178.0, w - 104.0, 40.0, 2, hint, plain(27.0), None);
        if joined {
            let y = top + HEAD + ROW * formats.len() as f32;
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), BLACK);
            c.text(52.0, y + 80.0, "These Are Different Books", plain(33.0), Align::Left);
            self.touch.push((Rect::new(0.0, y, w, ROW), Action::Separate(index)));
        }
        for (row, copy) in formats.into_iter().enumerate() {
            let (y, book) = (top + HEAD + ROW * row as f32, &self.books[copy]);
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), BLACK);
            icons::radio(c, 75.0, y + ROW / 2.0, copy == index);
            let name = if joined { format!("{}: {}", book.format(), book.title) } else { book.format() };
            let name = c.fit(&name, bold(33.0), w - 330.0);
            c.text(130.0, y + 58.0, &name, bold(33.0), Align::Left);
            let about = c.fit(&format!("{} in {}", size(book.size), folder(book)), plain(27.0), w - 330.0);
            c.text(130.0, y + 102.0, &about, plain(27.0), Align::Left);
            icons::bin(c, w - 85.0, y + ROW / 2.0);
            self.touch.push((Rect::new(0.0, y, w - 170.0, ROW), Action::Read(copy)));
            self.touch.push((Rect::new(w - 170.0, y, 170.0, ROW), Action::Show(Panel::DeleteFormat(copy))));
        }
    }

    fn draw_join(&mut self, c: &mut Canvas, index: usize) {
        const HEAD: f32 = 262.0;
        const ROW: f32 = 136.0;
        let (w, h) = (c.width(), c.height());
        let like = self.like(index);
        let fits = (((h * 0.85 - HEAD) / ROW) as usize).min(like.len());
        let height = HEAD + ROW * fits as f32;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        let title = c.fit(&format!("Which one is also {}?", self.books[index].title), bold(38.0), w - 104.0);
        c.text(52.0, top + 126.0, &title, bold(38.0), Align::Left);
        let hint = "They then show as one book, and you can choose which to read. Nothing is deleted, and you can undo it from Formats.";
        c.paragraph(52.0, top + 178.0, w - 104.0, 40.0, 2, hint, plain(27.0), None);
        for (row, other) in like.into_iter().take(fits).enumerate() {
            let (y, book) = (top + HEAD + ROW * row as f32, &self.books[other]);
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), BLACK);
            let title = c.fit(&book.title, bold(33.0), w - 200.0);
            c.text(52.0, y + 58.0, &title, bold(33.0), Align::Left);
            let author = c.fit(&book.author, plain(27.0), w - 200.0);
            c.text(52.0, y + 102.0, &author, plain(27.0), Align::Left);
            icons::chevron(c, w - 85.0, y + ROW / 2.0, 20.0);
            self.touch.push((Rect::new(0.0, y, w, ROW), Action::Join(index, other)));
        }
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
            let hidden = self.hidden();
            let mut found: Vec<usize> = (0..self.books.len()).filter(|index| !hidden.contains(index) && matches(&self.books[*index], &self.query)).collect();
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
    fn a_book_in_two_kinds_of_file_is_shown_once() {
        let file = |path: &str, opened: u64| BookInfo { path: path.into(), ..book("Alice’s Day", "Lewis Carroll", opened) };
        let shown = |books: Vec<BookInfo>| {
            let library = Library::new(books);
            library.order(&Shelf::default()).into_iter().map(|index| library.books[index].path.display().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(shown(vec![file("a.mobi", 0), file("b.epub", 0)]), ["b.epub"]);
        assert_eq!(shown(vec![file("a.mobi", 7), file("b.epub", 0)]), ["a.mobi"], "the one being read");
        assert_eq!(shown(vec![file("a.epub", 0), file("b.epub", 0)]).len(), 2, "two editions");
        let library = Library::new(vec![file("a.mobi", 0), file("b.epub", 0), book("Other", "Lewis Carroll", 0)]);
        assert_eq!((library.with_copies(1), library.with_copies(2)), (vec![1, 0], vec![2]));
        assert_eq!((library.formats(1), library.formats(2)), (vec![1, 0], vec![2]), "one format is nothing to choose from");
        assert_eq!((library.shown_for(0), library.shown_for(1)), (Some(1), None));
        assert_eq!((library.next_format(1), library.next_format(0), library.next_format(2)), (Some(0), None, None));
    }

    #[test]
    fn joined_books_are_shown_once() {
        let file = |title: &str, path: &str, joined: &str| BookInfo { path: path.into(), joined: joined.into(), ..book(title, "James Hunter", 0) };
        // Each is here twice, and only one file of each was marked.
        let books = vec![file("Dan", "a.epub", "x"), file("Dan", "a.mobi", ""), file("Dan 1: Dan", "b.epub", ""), file("Dan 1: Dan", "b.mobi", "x"), file("Kiosk", "c.epub", "")];
        let mut library = Library::new(books);
        assert_eq!(titles(&library, &Shelf { descending: false, ..Shelf::default() }).len(), 2);
        assert_eq!(library.with_copies(0).len(), 4);
        library.books.iter_mut().for_each(|book| book.joined.clear());
        assert_eq!(titles(&library, &Shelf::default()).len(), 3);
        assert_eq!(library.like(0)[0], 2, "the likeliest comes first");
    }

    #[test]
    fn a_series_is_in_order_and_copies_share_it() {
        let file = |title: &str, path: &str, series: &str, number: f32| BookInfo { path: path.into(), series: series.into(), number, ..book(title, "James Hunter", 0) };
        let mut library = Library::new(vec![
            file("Kiosk", "k.epub", "", 0.0),
            file("Kiosk", "k.mobi", "Dan", 10.0),
            file("Alone", "a.epub", "", 0.0),
            file("Cul-de-sac", "c.epub", "Dan", 2.0),
            file("First", "f.epub", "Dan", 1.0),
        ]);
        let shelf = Shelf { sort: Sort::Series, descending: false, ..Shelf::default() };
        assert_eq!(titles(&library, &shelf), ["First", "Cul-de-sac", "Kiosk", "Alone"]);
        (library.query, library.found) = ("dan".into(), true);
        assert_eq!(titles(&library, &Shelf::default()), ["First", "Cul-de-sac", "Kiosk"]);
    }

    #[test]
    fn filters_leave_out_the_rest() {
        let mut library = Library::new(vec![book("A", "", 1), book("B", "", 0)]);
        library.books[0].finished = true;
        let shelf = Shelf { read: Some(false), ..Shelf::default() };
        assert_eq!(titles(&library, &shelf), ["B"]);
    }
}
