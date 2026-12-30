//! The library: every book, as covers or as a list.

use std::{
    cmp::{Ordering, Reverse},
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
};

use kuiwi_book::Page;

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::keyboard::{Key, Keyboard};
use crate::related::{self, Number, show_number};
use crate::state::{Settings, Shelf, Sort, Stage, View};
use crate::update::{self, Update};
use crate::widgets::{self, List, Scroll, Sign};
use crate::{BookInfo, Host, Input, Offer, Status, Upload, Way, icons};

const SORTS: [(Sort, &str); 6] = [
    (Sort::Recent, "Recent"),
    (Sort::Title, "Title"),
    (Sort::Author, "Author"),
    (Sort::Series, "Series"),
    (Sort::Published, "Published"),
    (Sort::Size, "Size"),
];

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
    /// Finding a cover and details for a book.
    Update,
    /// Typing what to look for.
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Nothing,
    /// Back to the first books.
    Top,
    Show(Panel),
    Read(usize),
    Finish(usize, bool),
    Delete(usize),
    DeleteFormat(usize),
    Update(usize),
    Upload(usize),
    /// Every book by the author of this one.
    By(usize),
    /// Every book, those that belong with this one first.
    Related(usize),
    Scroll(Scroll),
    ScrollAbout(Scroll),
    Sort(Sort),
    Descending(bool),
    View(View),
    Stage(Stage),
    /// One of the types of file there are.
    Type(usize),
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
    /// Look for covers inside the book, or for everything online.
    FindDetails(usize, bool),
    /// Use these, or the book's own.
    ChangeDetails(usize, Option<Offer>),
    /// Send a copy to someone's drive.
    Upload(usize),
    Quick,
    Settings,
    Web,
    Help,
}

pub struct Library {
    pub books: Vec<BookInfo>,
    /// Where the ways to the filters and the order are, if they are on the screen.
    tools: Option<(Rect, Rect)>,
    covers: HashMap<PathBuf, Option<Page>>,
    /// The largest cover, in pixels.
    cover_size: (u32, u32),
    update: Option<Update>,
    /// Those on the screen, for loading their covers.
    visible: Vec<usize>,
    /// Those a screen further on, and then those a screen back.
    nearby: Vec<usize>,
    /// The book that is about to open.
    pub opening: Option<usize>,
    /// How the book on show is doing on its way to a drive.
    pub upload: Option<Upload>,
    panel: Panel,
    touch: Vec<(Rect, Action)>,
    list: List,
    /// The description of the book that is open in the pane.
    about: List,
    keyboard: Keyboard,
    query: String,
    /// Showing only what matches the query.
    found: bool,
    /// Showing what belongs with this book first, instead of sorting.
    related: Option<PathBuf>,
    /// The order for that.
    nearest: Vec<usize>,
    /// The series each book is in, and its number there.
    series: Vec<Option<(String, Number)>>,
    /// What the last two were worked out from.
    arranged: u64,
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

const STAGES: [(Stage, &str); 3] = [(Stage::Unread, "Unread"), (Stage::Started, "Started"), (Stage::Read, "Read")];

/// The same as the label on its cover.
fn stage(book: &BookInfo) -> Stage {
    match (book.finished, book.is_new()) {
        (true, _) => Stage::Read,
        (_, true) => Stage::Unread,
        _ => Stage::Started,
    }
}

/// The type of its file, with one name for web pages.
fn file_type(book: &BookInfo) -> String {
    match book.format() {
        page if page == "HTM" || page == "XHTML" => "HTML".into(),
        other => other,
    }
}

/// Puts something in a list, or takes it out if it is there.
fn toggle<T: PartialEq>(list: &mut Vec<T>, item: T) {
    match list.iter().position(|other| *other == item) {
        Some(at) => drop(list.remove(at)),
        None => list.push(item),
    }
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
            tools: None,
            books,
            covers: HashMap::new(),
            cover_size: (1, 1),
            update: None,
            visible: Vec::new(),
            nearby: Vec::new(),
            opening: None,
            upload: None,
            panel: Panel::None,
            touch: Vec::new(),
            list: List::default(),
            about: List::default(),
            keyboard: Keyboard::default(),
            query: String::new(),
            found: false,
            related: None,
            nearest: Vec::new(),
            series: Vec::new(),
            arranged: 0,
        }
    }

    /// Finds out which books belong together, if that is needed and they have changed.
    fn arrange(&mut self, shelf: &Shelf) {
        let to = self.related.as_ref().and_then(|path| self.books.iter().position(|book| book.path == *path));
        if to.is_none() {
            self.related = None;
            if shelf.sort != Sort::Series {
                return;
            }
        }
        let mut hasher = DefaultHasher::new();
        to.hash(&mut hasher);
        for book in &self.books {
            (&book.path, &book.title, &book.author, &book.series, book.number).hash(&mut hasher);
        }
        let now = hasher.finish();
        if now != self.arranged {
            self.series = related::series(&self.books);
            self.nearest = to.map_or(Vec::new(), |to| related::related(&self.books, to));
            self.arranged = now;
        }
    }

    /// The room a book takes with all its copies, while books are shown by size.
    fn room(&self, shelf: &Shelf, index: usize) -> Option<String> {
        let by_size = !self.found && self.related.is_none() && shelf.sort == Sort::Size;
        by_size.then(|| size(self.with_copies(index).into_iter().map(|index| self.books[index].size).sum()))
    }

    /// The number of a book in its series, while books are shown by series.
    fn number(&self, shelf: &Shelf, index: usize) -> Option<String> {
        let by_series = !self.found && (self.related.is_some() || shelf.sort == Sort::Series);
        let (_, number) = self.series.get(index).filter(|_| by_series)?.as_ref()?;
        (*number > 0).then(|| format!("#{}", show_number(*number)))
    }

    /// The last book that was opened.
    pub fn current(&self) -> Option<usize> {
        (0..self.books.len()).filter(|index| self.books[*index].opened > 0).max_by_key(|index| self.books[*index].opened)
    }

    /// Books that are here as another kind of file too, by title and author. Several of the same kind are editions, and stay.
    fn copies(&self) -> HashMap<(String, String), Vec<usize>> {
        let mut copies: HashMap<_, Vec<usize>> = HashMap::new();
        for (index, book) in self.books.iter().enumerate().filter(|(_, book)| !book.author.is_empty()) {
            let words = |text: &str| text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
            copies.entry((words(&book.title), words(&book.author))).or_default().push(index);
        }
        copies.retain(|_, same| same.iter().any(|index| rank(&self.books[*index]) != rank(&self.books[same[0]])));
        copies
    }

    /// Dictionaries, and those left out because the same book is shown already: the kind being read, or else the best one.
    fn hidden(&self) -> HashSet<usize> {
        let mut hidden: HashSet<usize> = (0..self.books.len()).filter(|index| self.books[*index].dictionary).collect();
        for same in self.copies().into_values() {
            let best = same.iter().min_by_key(|index| (Reverse(self.books[**index].opened), rank(&self.books[**index])));
            let kind = best.map(|index| rank(&self.books[*index]));
            hidden.extend(same.into_iter().filter(|index| Some(rank(&self.books[*index])) != kind));
        }
        hidden
    }

    /// A book and all that are hidden behind it.
    pub fn with_copies(&self, index: usize) -> Vec<usize> {
        let hidden = self.hidden();
        let same = self.copies().into_values().find(|same| same.contains(&index)).unwrap_or_default();
        std::iter::once(index).chain(same.into_iter().filter(|other| *other != index && hidden.contains(other))).collect()
    }

    /// The copy that is shown while this one is hidden.
    pub fn shown_for(&self, index: usize) -> Option<usize> {
        let hidden = self.hidden();
        if !hidden.contains(&index) {
            return None;
        }
        let same = self.copies().into_values().find(|same| same.contains(&index))?;
        same.into_iter().filter(|other| !hidden.contains(other)).max_by_key(|other| self.books[*other].opened)
    }

    /// The copy that will be shown once this one is gone, if none is yet.
    pub fn next_format(&self, index: usize) -> Option<usize> {
        let hidden = self.hidden();
        let same = self.copies().into_values().find(|same| same.contains(&index))?;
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

    /// The types of file of each book that is shown, with those of its copies.
    fn types(&self) -> HashMap<usize, Vec<String>> {
        let hidden = self.hidden();
        let mut types: HashMap<usize, Vec<String>> = (0..self.books.len()).filter(|index| !hidden.contains(index)).map(|index| (index, vec![file_type(&self.books[index])])).collect();
        for same in self.copies().into_values() {
            let all: Vec<String> = same.iter().map(|index| file_type(&self.books[*index])).collect();
            for index in same {
                if let Some(types) = types.get_mut(&index) {
                    types.clone_from(&all);
                }
            }
        }
        types
    }

    /// The books to show, in order.
    fn order(&self, shelf: &Shelf) -> Vec<usize> {
        let hidden = self.hidden();
        if self.related.is_some() && !self.found {
            return self.nearest.iter().copied().filter(|index| !hidden.contains(index)).collect();
        }
        let types = if shelf.types.is_empty() { HashMap::new() } else { self.types() };
        let mut order: Vec<usize> = (0..self.books.len())
            .filter(|index| !hidden.contains(index))
            .filter(|index| {
                let book = &self.books[*index];
                if self.found {
                    return matches(book, &self.query);
                }
                let fits = shelf.types.is_empty() || types.get(index).is_some_and(|types| types.iter().any(|kind| shelf.types.contains(kind)));
                fits && (shelf.stages.is_empty() || shelf.stages.contains(&stage(book)))
            })
            .collect();
        let compare = |a: &BookInfo, b: &BookInfo| -> Ordering {
            let recent = |book: &BookInfo| book.opened.max(book.added);
            match shelf.sort {
                Sort::Recent => recent(a).cmp(&recent(b)),
                Sort::Title => sort_title(&a.title).cmp(&sort_title(&b.title)),
                Sort::Author => surname(&a.author).cmp(&surname(&b.author)).then_with(|| sort_title(&a.title).cmp(&sort_title(&b.title))),
                Sort::Published => a.published.cmp(&b.published),
                // Further down.
                Sort::Series | Sort::Size => Ordering::Equal,
            }
        };
        if shelf.sort == Sort::Size && !self.found {
            let mut room: HashMap<usize, u64> = order.iter().map(|index| (*index, self.books[*index].size)).collect();
            for same in self.copies().into_values() {
                let all = same.iter().filter(|index| hidden.contains(index)).map(|index| self.books[*index].size).sum::<u64>();
                same.iter().for_each(|index| *room.entry(*index).or_default() += all);
            }
            order.sort_by(|a, b| {
                let way = if shelf.descending { room[b].cmp(&room[a]) } else { room[a].cmp(&room[b]) };
                way.then_with(|| self.books[*a].path.cmp(&self.books[*b].path))
            });
            return order;
        }
        if shelf.sort == Sort::Series && !self.found {
            let name = |index: usize| self.series.get(index).and_then(Option::as_ref).map(|(name, _)| name);
            let number = |index: usize| self.series.get(index).and_then(Option::as_ref).map_or(0, |(_, number)| if *number > 0 { *number } else { Number::MAX });
            order.sort_by(|a, b| {
                let way = if shelf.descending { name(*b).cmp(&name(*a)) } else { name(*a).cmp(&name(*b)) };
                let (one, other) = (&self.books[*a], &self.books[*b]);
                // Those without a series come last, and each series is in the order to read it, either way.
                (name(*a).is_none().cmp(&name(*b).is_none())).then(way).then_with(|| number(*a).cmp(&number(*b))).then_with(|| {
                    let by = if name(*a).is_none() { surname(&one.author).cmp(&surname(&other.author)) } else { Ordering::Equal };
                    by.then_with(|| sort_title(&one.title).cmp(&sort_title(&other.title))).then_with(|| one.path.cmp(&other.path))
                })
            });
            return order;
        }
        order.sort_by(|a, b| {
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
        matches!(self.panel, Panel::Book(_) | Panel::Delete(_) | Panel::Formats(_) | Panel::DeleteFormat(_) | Panel::Update)
    }

    /// Its pictures take up memory.
    fn close_update(&mut self) {
        (self.panel, self.update) = (Panel::None, None);
    }

    /// Loads a book's cover again.
    pub fn forget_cover(&mut self, index: usize) {
        self.covers.remove(&self.books[index].path);
    }

    /// Goes back to all of the books, from the top.
    fn reset(&mut self) {
        self.come_back();
        self.found = false;
        self.query.clear();
        self.list.top = 0;
    }

    /// After a book is closed. What was looked for and how far down that was stays, as finding it again takes long among many books.
    pub fn come_back(&mut self) {
        self.panel = Panel::None;
        if !self.found {
            self.query.clear();
        }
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
        let next = self.visible.iter().chain(&self.nearby).find(|index| self.books.get(**index).is_some_and(|book| !self.covers.contains_key(&book.path)));
        let Some(index) = next.copied() else {
            return false;
        };
        let book = &self.books[index];
        if self.covers.len() >= COVERS {
            let keep: Vec<&PathBuf> = self.visible.iter().chain(&self.nearby).filter_map(|index| Some(&self.books.get(*index)?.path)).collect();
            self.covers.retain(|path, _| keep.contains(&path));
        }
        let cover = host.cover(book, self.cover_size.0, self.cover_size.1);
        self.covers.insert(book.path.clone(), cover);
        // Those that nobody sees yet change nothing.
        self.visible.contains(&index) && self.have_covers(&self.visible)
    }

    fn have_covers(&self, books: &[usize]) -> bool {
        books.iter().filter_map(|index| self.books.get(*index)).all(|book| self.covers.contains_key(&book.path))
    }

    /// Whether nobody is in the middle of something.
    pub fn is_calm(&self) -> bool {
        self.panel == Panel::None && self.opening.is_none()
    }

    /// Whether everything on the screen has its cover, and what is close to it too.
    pub fn settled(&self) -> bool {
        self.books.iter().all(|book| book.known) && self.have_covers(&self.visible) && self.have_covers(&self.nearby)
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
                Some(Action::Scroll(Scroll::Page(on))) => {
                    self.list.top = if on { usize::MAX } else { 0 };
                    Wish::Redraw
                }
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
                    (Panel::Sort | Panel::Filters | Panel::Book(_) | Panel::Formats(_), Way::Down) => self.act(settings, Action::Show(Panel::None), 0.0),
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
            Action::Upload(index) => return Wish::Upload(index),
            Action::Update(index) => {
                self.panel = Panel::Update;
                self.update = Some(Update::new(index, self.cover(&self.books[index]).is_some()));
                return Wish::FindDetails(index, false);
            }
            Action::By(index) => {
                // The first of several, as the others may not have written the rest with them.
                self.query = self.books[index].author.split(['&', ';']).next().unwrap_or("").trim().into();
                self.found = true;
                self.panel = Panel::None;
                self.start_over();
            }
            Action::Related(index) => {
                self.related = Some(self.books[index].path.clone());
                self.found = false;
                self.query.clear();
                self.panel = Panel::None;
                self.start_over();
            }
            Action::Delete(index) => {
                self.panel = Panel::None;
                return Wish::Delete(index);
            }
            Action::DeleteFormat(index) => {
                self.panel = Panel::None;
                return Wish::DeleteFormat(index);
            }
            Action::Top => self.start_over(),
            Action::Scroll(scroll) => return if self.list.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
            Action::ScrollAbout(scroll) => return if self.about.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
            Action::Sort(sort) => {
                self.related = None;
                // Names start from A, dates from the latest, and sizes from the largest.
                shelf.descending = matches!(sort, Sort::Recent | Sort::Published | Sort::Size);
                shelf.sort = sort;
                self.start_over();
            }
            Action::Descending(descending) => {
                self.related = None;
                shelf.descending = descending;
                self.start_over();
            }
            Action::View(view) => {
                shelf.view = view;
                self.start_over();
            }
            Action::Stage(stage) => {
                self.related = None;
                toggle(&mut shelf.stages, stage);
                self.start_over();
            }
            Action::Type(index) => {
                self.related = None;
                if let Some((kind, _)) = self.found_types(shelf).into_iter().nth(index) {
                    toggle(&mut shelf.types, kind);
                }
                self.start_over();
            }
            Action::ClearFilters => {
                self.related = None;
                shelf.stages.clear();
                shelf.types.clear();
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
        self.arrange(&settings.shelf);
        let order = self.order(&settings.shelf);
        let area = Rect::new(0.0, if self.found { 247.0 } else { 320.0 }, w, 0.0);
        let area = Rect { h: h - 111.0 - area.y, ..area };
        self.tools = None;
        self.visible.clear();
        self.nearby.clear();
        if order.is_empty() {
            self.draw_empty(c, area);
        } else {
            match settings.shelf.view {
                View::Grid => self.draw_grid(c, &settings.shelf, &order, area),
                View::List if !self.found => self.draw_list(c, &settings.shelf, &order, area),
                View::List => self.draw_grid(c, &settings.shelf, &order, area),
                View::Compact => self.draw_compact(c, &settings.shelf, &order, area),
            }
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
                items.retain(|(_, action)| *action != Action::Web || status.has_web || status.demo);
                let gray = items.iter().position(|(_, action)| *action == Action::Web && !status.has_web);
                if let Some(gray) = gray {
                    items[gray].1 = Action::Nothing;
                }
                let names: Vec<&str> = items.iter().map(|(name, _)| *name).collect();
                let (r, places) = widgets::menu_with_gray(c, w - 37.0, 222.0, &names, gray);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip(items.into_iter().map(|(_, action)| action)));
            }
            Panel::Sort => self.draw_sort(c, &settings.shelf),
            Panel::Filters => self.draw_filters(c, &settings.shelf),
            Panel::Book(index) => self.draw_book(c, settings, index),
            Panel::Formats(index) => self.draw_formats(c, index),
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
                let text = format!("This deletes {files}. Your highlights and notes are kept.");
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

    /// With a sheet open, what opens the other one still does, unless the sheet is over it.
    fn keep_tool(&mut self, top: f32, other: Panel) {
        let Some((filters, sort)) = self.tools else { return };
        let place = if other == Panel::Filters { filters } else { sort };
        if place.y + place.h <= top {
            self.touch.push((place, Action::Show(other)));
        }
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

        let stages = STAGES.iter().filter(|(stage, _)| shelf.stages.contains(stage)).map(|(_, name)| *name);
        let only: Vec<&str> = stages.chain(shelf.types.iter().map(String::as_str)).collect();
        let by = SORTS.iter().find(|(sort, _)| *sort == shelf.sort).map_or("", |(_, name)| name);
        let (up, middle) = (self.list.top > 0 && self.list.top >= self.list.rows, w / 2.0);
        let bold = bold(29.0);
        let only = if up { c.fit(&only.join(", "), bold, middle - 260.0) } else { only.join(", ") };
        let (filters, sort) = match self.related {
            // The whole library, whatever the filters are.
            Some(_) => widgets::tools(c, "", "Related", true),
            None => widgets::tools(c, &only, by, shelf.descending),
        };
        self.tools = Some((filters, sort));
        self.touch.push((filters, Action::Show(Panel::Filters)));
        self.touch.push((sort, Action::Show(Panel::Sort)));
        if up {
            let wide = c.text(middle + 22.0, 277.0, "Back to top", bold, Align::Center);
            let x = middle - wide / 2.0 - 18.0;
            c.shape(&[(x - 16.0, 276.0), (x, 257.0), (x + 16.0, 276.0)], BLACK);
            self.touch.push((Rect::new(middle - wide / 2.0 - 60.0, 213.0, wide + 110.0, 105.0), Action::Top));
        }
    }

    fn draw_empty(&self, c: &mut Canvas, area: Rect) {
        let (first, second) = if self.found {
            (format!("Nothing found for “{}”.", self.query), "")
        } else if self.books.is_empty() {
            ("There are no books yet.".into(), "Connect to a computer to add some.")
        } else {
            ("No books match these filters.".into(), "")
        };
        let mut y = area.y + area.h * 0.35;
        if self.books.is_empty() && !self.found {
            y += 180.0;
            crate::kiwi::LOOKING.draw(c, area.w / 2.0, y - 110.0, 500.0);
        }
        c.text(area.w / 2.0, y, &first, plain(38.0), Align::Center);
        c.text(area.w / 2.0, y + 60.0, second, plain(29.0), Align::Center);
    }

    /// Covers are loaded as large as the grid shows them, wherever they are.
    fn fit_covers(&mut self, c: &Canvas, (wide, tall): (f32, f32)) {
        let size = ((wide * c.scale()) as u32, (tall * c.scale()) as u32);
        if size != self.cover_size {
            self.covers.clear();
            self.cover_size = size;
        }
    }

    fn draw_grid(&mut self, c: &mut Canvas, shelf: &Shelf, order: &[usize], area: Rect) {
        let (size, places) = widgets::grid(area, &mut self.list, order.len());
        self.fit_covers(c, size);
        self.nearby = widgets::nearby(&places, order.len()).map(|n| order[n]).collect();
        for (n, place) in places {
            let index = order[n];
            self.visible.push(index);
            let r = self.draw_cover(c, index, place);
            // There is no room for both.
            let badge = match self.room(shelf, index) {
                Some(room) => widgets::badge(c, r, &room, Sign::None),
                None => self.draw_badge(c, &self.books[index], r),
            };
            if let Some(number) = self.number(shelf, index) {
                widgets::badge(c, Rect { x: badge.x + badge.w - 4.0, ..r }, &number, Sign::None);
            }
            icons::dots_on_cover(c, r.x + r.w - 35.0, r.y + r.h - 35.0);
            self.touch.push((place, Action::Read(index)));
            self.touch.push((Rect::new(r.x + r.w - 80.0, r.y + r.h - 110.0, 95.0, 125.0), Action::Show(Panel::Book(index))));
            if self.is_opening(index) {
                c.fill(Rect::new(r.x, r.y + r.h - 66.0, r.w, 66.0), BLACK);
                c.text(r.x + r.w / 2.0, r.y + r.h - 23.0, "Opening", Type { gray: WHITE, ..plain(29.0) }, Align::Center);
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

    /// How far a book has been read.
    fn draw_badge(&self, c: &mut Canvas, book: &BookInfo, r: Rect) -> Rect {
        if book.finished {
            widgets::badge(c, r, "Read", Sign::Tick)
        } else if book.is_new() {
            widgets::badge(c, r, "Unread", Sign::None)
        } else {
            widgets::badge(c, r, &format!("{}%", book.percent), Sign::Part(book.percent as f32 / 100.0))
        }
    }

    fn draw_list(&mut self, c: &mut Canvas, shelf: &Shelf, order: &[usize], area: Rect) {
        self.fit_covers(c, widgets::grid(area, &mut List::default(), 0).0);
        let places = widgets::rows(area, &mut self.list, order.len(), widgets::ROW);
        self.nearby = widgets::nearby(&places, order.len()).map(|n| order[n]).collect();
        for (n, r) in places {
            let index = order[n];
            self.visible.push(index);
            let book = self.books[index].clone();
            let cover = widgets::book_row(c, &book, self.cover(&book), r);
            if let Some(number) = self.number(shelf, index) {
                widgets::badge(c, cover, &number, Sign::None);
            }
            if self.is_opening(index) {
                c.text(208.0, r.y + 142.0, "Opening…", plain(29.0), Align::Left);
            } else {
                widgets::progress(c, 208.0, r.y + 108.0, &book);
            }
            if let Some(room) = self.room(shelf, index) {
                c.text(208.0, r.y + 200.0, &room, plain(29.0), Align::Left);
            }
            icons::dots(c, r.w - 51.0, r.y + 58.0);
            self.touch.push((r, Action::Read(index)));
            self.touch.push((Rect::new(r.w - 120.0, r.y, 140.0, 130.0), Action::Show(Panel::Book(index))));
        }
        self.bar(c, area);
    }

    fn draw_compact(&mut self, c: &mut Canvas, shelf: &Shelf, order: &[usize], area: Rect) {
        // For the one at the bottom.
        self.fit_covers(c, widgets::grid(area, &mut List::default(), 0).0);
        for (n, r) in widgets::rows(area, &mut self.list, order.len(), widgets::SLIM) {
            let index = order[n];
            let book = &self.books[index];
            let sign = if book.finished { Sign::Tick } else { Sign::Part(book.percent as f32 / 100.0) };
            let more = self.room(shelf, index).or_else(|| self.number(shelf, index)).unwrap_or_default();
            // A number says little without its series.
            let series = self.number(shelf, index).map_or("", |_| book.series.as_str());
            let below = match (self.is_opening(index), book.author.as_str()) {
                (true, _) => "Opening…".into(),
                (_, author) if author.is_empty() || series.is_empty() => format!("{author}{series}"),
                (_, author) => format!("{author}  |  {series}"),
            };
            widgets::slim_row(c, &book.title, &below, sign, &more, r.w - 95.0, r);
            icons::dots(c, r.w - 51.0, r.y + r.h / 2.0);
            self.touch.push((r, Action::Read(index)));
            self.touch.push((Rect::new(r.w - 90.0, r.y, 110.0, r.h), Action::Show(Panel::Book(index))));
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

    fn draw_sort(&mut self, c: &mut Canvas, shelf: &Shelf) {
        let w = c.width();
        let top = widgets::sheet(c, 762.0);
        self.cover_all(c, Rect::new(0.0, top, w, 762.0));
        self.keep_tool(top, Panel::Filters);
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        widgets::heading(c, top + 146.0, "Sort by");
        let sorted = self.related.is_none();
        let mut row = |c: &mut Canvas, y: f32, pills: &[(&str, Option<icons::Icon>, bool)], actions: &[Action]| {
            self.touch.extend(widgets::pill_row(c, y, pills).into_iter().zip(actions.iter().copied()));
        };
        row(c, top + 216.0, &SORTS.map(|(sort, name)| (name, None, sorted && sort == shelf.sort)), &SORTS.map(|(sort, _)| Action::Sort(sort)));
        c.fill(Rect::new(72.0, top + 315.0, w - 144.0, 2.0), GRAY + 20);
        let ways = [("Ascending", None, sorted && !shelf.descending), ("Descending", None, sorted && shelf.descending)];
        row(c, top + 346.0, &ways, &[false, true].map(Action::Descending));
        widgets::heading(c, top + 547.0, "View options");
        row(c, top + 616.0, &widgets::VIEWS.map(|(view, name, icon)| (name, Some(icon), view == shelf.view)), &widgets::VIEWS.map(|(view, ..)| Action::View(view)));
    }

    /// Every type of file there is, with how many books have it, the most first. One that is chosen stays, so that it can be
    /// turned off.
    fn found_types(&self, shelf: &Shelf) -> Vec<(String, usize)> {
        let mut found: HashMap<String, usize> = shelf.types.iter().map(|chosen| (chosen.clone(), 0)).collect();
        for mut types in self.types().into_values() {
            types.sort();
            types.dedup();
            types.into_iter().for_each(|kind| *found.entry(kind).or_default() += 1);
        }
        let mut found: Vec<(String, usize)> = found.into_iter().collect();
        found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        found
    }

    fn draw_filters(&mut self, c: &mut Canvas, shelf: &Shelf) {
        const LEFT: f32 = 58.0;
        const LINE: f32 = 100.0;
        let w = c.width();
        let hidden = self.hidden();
        let count = |wanted: Stage| (0..self.books.len()).filter(|index| !hidden.contains(index) && stage(&self.books[*index]) == wanted).count();
        let stages = STAGES.map(|(stage, name)| (name.to_string(), count(stage), shelf.stages.contains(&stage), Action::Stage(stage)));
        let types = self.found_types(shelf);
        let types: Vec<_> = types.into_iter().enumerate().map(|(n, (name, count))| (shelf.types.contains(&name), name, count, Action::Type(n))).collect();
        let mut rows = vec![("Status", stages.to_vec())];
        // One type of file is nothing to choose from.
        if types.len() > 1 || types.iter().any(|(on, ..)| *on) {
            rows.push(("File type", types.into_iter().map(|(on, name, count, action)| (name, count, on, action)).collect()));
        }

        // Where each pill goes, as they may need more than one line.
        let mut y = 243.0;
        let mut pills = Vec::new();
        let mut names = Vec::new();
        for (name, row) in rows {
            names.push((name, y));
            let (mut x, mut line) = (LEFT, y + 41.0);
            for (name, count, on, action) in row {
                let text = format!("{name} ({count})");
                let wide = c.text_width(&text, plain(33.0)) + 70.0;
                if x > LEFT && x + wide > w - LEFT {
                    (x, line) = (LEFT, line + LINE);
                }
                pills.push((x, line, text, count > 0, on, action));
                x += wide + 15.0;
            }
            y = line + 158.0;
        }

        let height = y - 16.0;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.keep_tool(top, Panel::Sort);
        self.touch.push((Rect::new(0.0, top, w, 95.0), Action::Show(Panel::None)));
        c.text(LEFT, top + 147.0, "Filters", bold(42.0), Align::Left);
        let wide = c.text(w - 33.0, top + 145.0, "Clear all", plain(32.0), Align::Right);
        c.fill(Rect::new(w - 33.0 - wide, top + 151.0, wide, 3.0), BLACK);
        self.touch.push((Rect::new(w - 90.0 - wide, top + 95.0, wide + 90.0, 85.0), Action::ClearFilters));
        c.fill(Rect::new(0.0, top + 182.0, w, 4.0), BLACK);
        for (n, (name, y)) in names.into_iter().enumerate() {
            c.text(LEFT, top + y, name, bold(34.0), Align::Left);
            if n > 0 {
                c.fill(Rect::new(36.0, top + y - 57.0, w - 72.0, 2.0), GRAY + 20);
            }
        }
        for (x, y, text, any, on, action) in pills {
            let r = widgets::pill(c, x, top + y, 35.0, &text, None, on, any);
            // One that is on can always be turned off.
            self.touch.push((r, if any || on { action } else { Action::Nothing }));
        }
    }

    /// The book whose details are on the screen.
    pub fn shown(&self) -> Option<&BookInfo> {
        if let Panel::Book(index) = self.panel { self.books.get(index) } else { None }
    }

    fn draw_book(&mut self, c: &mut Canvas, settings: &Settings, index: usize) {
        let book = self.books[index].clone();
        let mut actions = Vec::new();
        // One that is being read can go either way.
        if !book.finished {
            actions.push(("Mark as Read", Action::Finish(index, true)));
        }
        if book.finished || !book.is_new() {
            actions.push(("Mark as Unread", Action::Finish(index, false)));
        }
        actions.push(("Find Related", Action::Related(index)));
        actions.push(("Update Covers and Metadata", Action::Update(index)));
        let drive = &settings.cloud.drive;
        let to = drive.title();
        let (upload, action) = match &self.upload {
            None => (format!("Upload to {to}"), Action::Upload(index)),
            Some(Upload::Waiting) => (format!("Uploading to {to}…"), Action::Nothing),
            Some(Upload::Percent(percent)) => (format!("Uploading to {to}… {percent}%"), Action::Nothing),
            Some(Upload::Done) => (format!("Uploaded to {to}"), Action::Nothing),
            Some(Upload::There) => (format!("Already in {to}"), Action::Nothing),
            Some(Upload::Failed(why)) => (format!("Upload Again. {why}"), Action::Upload(index)),
        };
        let upload = c.fit(&upload, plain(33.0), c.width() - 104.0);
        if drive.is_known() {
            actions.push((&upload, action));
        }
        let formats = self.formats(index);
        let mut names: Vec<String> = formats.iter().map(|index| self.books[*index].format()).collect();
        names.dedup();
        let names = names.join(", ");
        let several = format!("Formats: {names}");
        if formats.len() > 1 {
            actions.push((&several, Action::Show(Panel::Formats(index))));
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
        self.touch.extend(about.book.map(|place| (place, Action::Read(index))));
        self.touch.extend(about.author.map(|place| (place, Action::By(index))));
        self.touch.extend(about.actions.into_iter().zip(actions.into_iter().map(|(_, action)| action)));
    }

    fn draw_formats(&mut self, c: &mut Canvas, index: usize) {
        const HEAD: f32 = 262.0;
        const ROW: f32 = 136.0;
        let w = c.width();
        let formats = self.formats(index);
        let height = HEAD + ROW * formats.len() as f32;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        c.text(52.0, top + 126.0, "Formats", bold(38.0), Align::Left);
        let hint = "Tap one to read it. Highlights and notes stay with their own format.";
        c.paragraph(52.0, top + 178.0, w - 104.0, 40.0, 2, hint, plain(27.0), None);
        for (row, copy) in formats.into_iter().enumerate() {
            let (y, book) = (top + HEAD + ROW * row as f32, &self.books[copy]);
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), BLACK);
            icons::radio(c, 75.0, y + ROW / 2.0, copy == index);
            c.text(130.0, y + 58.0, &book.format(), bold(33.0), Align::Left);
            let about = c.fit(&format!("{} in {}", size(book.size), folder(book)), plain(27.0), w - 330.0);
            c.text(130.0, y + 102.0, &about, plain(27.0), Align::Left);
            icons::bin(c, w - 85.0, y + ROW / 2.0);
            self.touch.push((Rect::new(0.0, y, w - 170.0, ROW), Action::Read(copy)));
            self.touch.push((Rect::new(w - 170.0, y, 170.0, ROW), Action::Show(Panel::DeleteFormat(copy))));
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
    use crate::canvas::Rect;
    use crate::{BookInfo, widgets};
    use crate::state::{Shelf, Sort, Stage};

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
    fn series_are_in_the_order_to_read_them() {
        let part = |title: &str, series: &str, number| BookInfo { series: series.into(), number, ..book(title, "", 0) };
        let mut library = Library::new(vec![
            book("Emma", "Jane Austen", 9),
            part("Soulsmith", "Cradle", 200),
            part("Edgedancer", "Stormlight", 250),
            part("Unsouled", "Cradle", 100),
        ]);
        let mut shelf = Shelf { sort: Sort::Series, descending: false, ..Shelf::default() };
        library.arrange(&shelf);
        assert_eq!(titles(&library, &shelf), ["Unsouled", "Soulsmith", "Edgedancer", "Emma"]);
        assert_eq!(library.number(&shelf, 2).as_deref(), Some("#2.5"));
        shelf.descending = true;
        assert_eq!(titles(&library, &shelf), ["Edgedancer", "Unsouled", "Soulsmith", "Emma"]);
        // Filters do not hide what belongs to a book.
        (library.related, shelf.sort, shelf.stages) = (Some("Soulsmith".into()), Sort::Recent, vec![Stage::Read]);
        library.arrange(&shelf);
        assert_eq!(titles(&library, &shelf), ["Unsouled", "Soulsmith", "Edgedancer", "Emma"]);
        library.books.remove(1);
        library.arrange(&shelf);
        assert!(library.related.is_none() && titles(&library, &shelf).is_empty(), "it is gone, and so is the order");
    }

    #[test]
    fn reading_a_book_does_not_lose_the_place_among_many() {
        let mut library = Library::new((0..200).map(|n| book(&format!("Book {n}"), "", 0)).collect());
        (library.query, library.found, library.list.top) = ("book".into(), true, 90);
        library.come_back();
        assert_eq!((library.query.as_str(), library.found, library.list.top), ("book", true, 90));
        library.reset();
        assert_eq!((library.query.as_str(), library.found, library.list.top), ("", false, 0));
        library.query = "half a wo".into();
        library.come_back();
        assert!(library.query.is_empty(), "nobody has looked for that yet");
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
    fn the_next_screen_has_its_covers_before_anyone_goes_there() {
        let places: Vec<_> = (6..15).map(|n| (n, Rect::new(0.0, 0.0, 1.0, 1.0))).collect();
        assert_eq!(widgets::nearby(&places, 100).collect::<Vec<_>>(), (15..24).chain(0..6).collect::<Vec<_>>());
        assert_eq!(widgets::nearby(&places, 17).collect::<Vec<_>>(), [15, 16, 0, 1, 2, 3, 4, 5]);
        assert_eq!(widgets::nearby(&[], 0).count(), 0);
    }

    #[test]
    fn the_largest_come_first_with_all_their_files() {
        let file = |path: &str, title: &str, size| BookInfo { path: path.into(), size, ..book(title, "Someone", 0) };
        let library = Library::new(vec![file("a.epub", "A", 4_000_000), file("b.epub", "B", 3_000_000), file("b.azw3", "B", 2_500_000), file("c.epub", "C", 900)]);
        let shelf = Shelf { sort: Sort::Size, ..Shelf::default() };
        assert_eq!(titles(&library, &shelf), ["B", "A", "C"]);
        assert_eq!(library.room(&shelf, 1).as_deref(), Some("5.5 MB"));
    }

    #[test]
    fn dictionaries_are_not_for_reading() {
        let library = Library::new(vec![book("Emma", "", 0), BookInfo { dictionary: true, ..book("Oxford Dictionary", "", 0) }]);
        assert_eq!(titles(&library, &Shelf::default()), ["Emma"]);
    }

    #[test]
    fn filters_leave_out_the_rest() {
        let file = |path: &str, title: &str, percent| BookInfo { path: path.into(), percent, ..book(title, "Someone", 0) };
        let mut library = Library::new(vec![file("a.epub", "A", 0), file("b.epub", "B", 40), file("c.azw3", "C", 100), file("a.azw3", "A", 0), file("d.htm", "D", 0)]);
        library.books[2].finished = true;
        let shown = |stages: &[Stage], types: &[&str]| {
            let shelf = Shelf { sort: Sort::Title, descending: false, stages: stages.to_vec(), types: types.iter().map(|kind| kind.to_string()).collect(), ..Shelf::default() };
            titles(&library, &shelf).concat()
        };
        assert_eq!([shown(&[], &[]), shown(&[Stage::Unread], &[]), shown(&[Stage::Started, Stage::Read], &[])], ["ABCD", "AD", "BC"]);
        assert_eq!(shown(&[], &["AZW3"]), "AC", "a book counts for each kind of file there is of it");
        assert_eq!(shown(&[Stage::Unread], &["HTML", "EPUB"]), "AD");
        let types = |chosen: &str| library.found_types(&Shelf { types: vec![chosen.into()], ..Shelf::default() });
        assert_eq!(types("EPUB"), [("AZW3".into(), 2), ("EPUB".into(), 2), ("HTML".into(), 1)]);
        assert_eq!(types("MOBI").last(), Some(&("MOBI".into(), 0)), "it can be turned off after the last one is gone");
    }
}
