//! Books to download, from Project Gutenberg or someone's own Calibre or drive. It looks and works like the library.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kuiwi_book::Page;

use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, WHITE, bold, plain};
use crate::keyboard::{Key, Keyboard};
use crate::related::{Number, show_number};
use crate::state::{CalibreSort, CloudDrive, CloudSort, FreeSort, Settings, View};
use crate::widgets::{self, List, Scroll, Sign};
use crate::{BookInfo, Input, Status, Way, icons};

const ABOUT_GUTENBERG: &str = "A library of more than 75,000 free ebooks, made by volunteers since 1971. Most are older books that are no longer under copyright in the United States. Elsewhere, check the law where you live.";

const FREE_SORTS: [(FreeSort, &str); 4] = [(FreeSort::Popular, "Popular"), (FreeSort::Newest, "Newest"), (FreeSort::Title, "Title"), (FreeSort::Random, "Random")];
const CALIBRE_SORTS: [(CalibreSort, &str); 5] = [
    (CalibreSort::Recent, "Recent"),
    (CalibreSort::Title, "Title"),
    (CalibreSort::Author, "Author"),
    (CalibreSort::Series, "Series"),
    (CalibreSort::Published, "Published"),
];

const CLOUD_SORTS: [(CloudSort, &str); 4] = [(CloudSort::Recent, "Recent"), (CloudSort::Title, "Title"), (CloudSort::Author, "Author"), (CloudSort::Size, "Size")];

/// Those Project Gutenberg has a good number of books in.
const LANGUAGES: [(&str, &str); 16] = [
    ("en", "English"),
    ("fr", "French"),
    ("de", "German"),
    ("es", "Spanish"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("nl", "Dutch"),
    ("fi", "Finnish"),
    ("sv", "Swedish"),
    ("da", "Danish"),
    ("hu", "Hungarian"),
    ("pl", "Polish"),
    ("el", "Greek"),
    ("la", "Latin"),
    ("zh", "Chinese"),
    ("eo", "Esperanto"),
];

/// Words that the subjects of a book have there, and what to call them.
const SUBJECTS: [(&str, &str); 16] = [
    ("adventure", "Adventure"),
    ("biography", "Biography"),
    ("children", "Children’s"),
    ("drama", "Drama"),
    ("fairy tales", "Fairy tales"),
    ("fantasy", "Fantasy"),
    ("history", "History"),
    ("horror", "Horror"),
    ("humor", "Humor"),
    ("detective mystery", "Mystery"),
    ("philosophy", "Philosophy"),
    ("poetry", "Poetry"),
    ("love stories", "Romance"),
    ("science fiction", "Science fiction"),
    ("short stories", "Short stories"),
    ("travel", "Travel"),
];

/// Covers kept in memory. A Kindle has little to spare.
const COVERS: usize = 40;

/// Where the books are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Gutenberg,
    Calibre,
    Cloud,
}

/// A file of a book.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// As in "epub".
    pub kind: String,
    pub url: String,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub author: String,
    /// Empty if it is not in one.
    pub series: String,
    pub number: Number,
    pub about: String,
    pub cover: Option<String>,
    /// Where its files and what it is about can be found, if they are not here yet.
    pub more: Option<String>,
    /// The best first.
    pub files: Vec<Source>,
    /// The name of its file, where there is nothing else to know it by.
    pub file: Option<String>,
    pub can_delete: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    pub entries: Vec<Entry>,
    /// Where the list goes on.
    pub next: Option<String>,
    /// The libraries in someone's Calibre: what each is known by, and its name.
    pub libraries: Vec<(String, String)>,
}

/// Which books are wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Search {
    Gutenberg { text: String, sort: FreeSort, language: Option<String>, subject: Option<String> },
    /// `address` is only there if it was typed. `login` is a name and a password.
    Calibre { text: String, sort: CalibreSort, descending: bool, library: Option<String>, address: Option<String>, login: Option<(String, String)> },
    /// What is there is only looked at once, unless this says to do it `again`.
    Cloud { text: String, sort: CloudSort, descending: bool, drive: CloudDrive, again: bool },
}

/// Why a list did not come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub why: String,
    /// A name and a password would help.
    pub sign_in: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The start of a list, or what follows at `next`. The answer has the same number.
    List { number: u32, search: Search, next: Option<String> },
    Book { url: String },
    Cover { url: String, width: u32, height: u32 },
    Get { title: String, author: String, file: Option<String>, source: Source },
    /// Deletes a file from someone's drive.
    Remove { url: String },
}

pub enum News {
    List { number: u32, found: Result<Feed, Trouble> },
    Book { url: String, found: Result<Entry, String> },
    Cover { url: String, cover: Option<Page> },
    /// In percent.
    Getting(u8),
    Got(Result<PathBuf, String>),
    Removed { url: String, done: Result<(), String> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panel {
    None,
    Sort,
    Filters,
    /// What Project Gutenberg is.
    About,
    /// Typing what to look for.
    Search,
    /// Asking whether to delete the book on show from the drive.
    Remove,
    /// Typing where Calibre or the drive is.
    Address,
    /// Typing who signs in, and then the password.
    Name,
    Password,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Nothing,
    Close,
    Quick,
    Show(Panel),
    Key(Key),
    LeaveSearch,
    Again,
    Entry(usize),
    CloseBook,
    By,
    Get,
    Remove,
    Scroll(Scroll),
    ScrollAbout(Scroll),
    /// One of the ways to sort.
    Sort(usize),
    Descending(bool),
    View(View),
    /// One of the filters of a group.
    Filter(usize, usize),
    ClearFilters,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    Nothing,
    Redraw,
    Close,
    Quick,
    Read(PathBuf),
    /// A book has come, so the library should look.
    Look,
}

/// How a book on show is doing.
enum Getting {
    No,
    Percent(u8),
    Here(PathBuf),
    Failed(String),
}

/// Whether the book on show is being deleted where it came from.
enum Removing {
    No,
    Now,
    Failed(String),
}

struct Open {
    entry: Entry,
    /// More about it is on its way.
    waiting: bool,
    getting: Getting,
    removing: Removing,
}

pub struct Catalog {
    /// Where the ways to the filters and the order are, if they are on the screen.
    tools: Option<(Rect, Rect)>,
    from: Origin,
    /// What the drive is called.
    title: String,
    /// It closes once the address is typed.
    only_address: bool,
    entries: Vec<Entry>,
    /// The same books in the library, where they are there.
    owned: Vec<Option<PathBuf>>,
    /// What `owned` was made from.
    compared: (usize, usize, usize),
    libraries: Vec<(String, String)>,
    /// Goes up with each new list, so that answers for the last one are known.
    number: u32,
    loaded: bool,
    failed: Option<Trouble>,
    next: Option<String>,
    /// The rest of the list has been asked for.
    more: bool,
    /// It did not come. Moving through the list asks again.
    stuck: bool,
    /// The sorting or the filters changed while their sheet was open.
    changed: bool,
    list: List,
    covers: HashMap<String, Option<Page>>,
    /// Covers on their way.
    asked: HashSet<String>,
    /// Those of the books on the screen.
    visible: HashSet<String>,
    open: Option<Open>,
    panel: Panel,
    query: String,
    typed: String,
    /// Who signs in, while the password is typed.
    name: String,
    keyboard: Keyboard,
    about: List,
    touch: Vec<(Rect, Action)>,
    asks: Vec<Ask>,
}

fn size(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB", bytes.div_ceil(1000)) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}

/// The address of a Calibre that someone meant. At home they seldom have `https`, and few people know of the port.
fn address(typed: &str, from: Origin) -> Option<String> {
    let typed = typed.trim();
    // Folders on a drive may have spaces in their names.
    let whole = if from == Origin::Cloud { typed.split('/').next().unwrap_or(typed) } else { typed };
    if typed.is_empty() || whole.contains(char::is_whitespace) {
        return None;
    }
    if typed.to_ascii_lowercase().starts_with("http://") || typed.to_ascii_lowercase().starts_with("https://") {
        return Some(typed.into());
    }
    let host = typed.split(['/', '?']).next().unwrap_or(typed);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let (name, port) = host.split_once(':').map_or((host, None), |(name, port)| (name, Some(port)));
    // Passwords for a drive only go without `https` where it says so, or at home.
    let is_near = from != Origin::Cloud && port.is_some() || name.ends_with(".local") || !name.contains('.') || name.split('.').all(|part| part.parse::<u8>().is_ok());
    if !is_near {
        return Some(format!("https://{typed}"));
    }
    let end = typed.find(['/', '?']).unwrap_or(typed.len());
    let port = if port.is_some() || from == Origin::Cloud { "" } else { ":8080" };
    Some(format!("http://{}{port}{}", &typed[..end], &typed[end..]))
}

fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect();
    words.sort();
    words
}

/// For each entry, the same book in the library, if it is there.
fn compare(entries: &[Entry], books: &[BookInfo]) -> Vec<Option<PathBuf>> {
    let mut titles: HashMap<Vec<String>, Vec<&BookInfo>> = HashMap::new();
    for book in books {
        titles.entry(words(&book.title)).or_default().push(book);
    }
    let stem = |path: &Path| words(&path.file_stem().unwrap_or_default().to_string_lossy());
    let files: HashMap<Vec<String>, &BookInfo> = if entries.iter().any(|entry| entry.file.is_some()) { books.iter().map(|book| (stem(&book.path), book)).collect() } else { HashMap::new() };
    let same = |entry: &Entry| {
        if let Some(book) = entry.file.as_ref().and_then(|file| files.get(&stem(Path::new(file)))) {
            return Some(book.path.clone());
        }
        let author = words(&entry.author);
        let by = |book: &&&BookInfo| author.is_empty() || words(&book.author).iter().any(|word| word.len() > 2 && author.contains(word));
        Some(titles.get(&words(&entry.title))?.iter().find(by)?.path.clone())
    };
    entries.iter().map(same).collect()
}

/// The first of several, as the others may not have written the rest with them.
fn first_author(author: &str) -> &str {
    author.split(['&', ';']).next().unwrap_or("").trim()
}

fn toggle(now: &mut Option<String>, to: &str) {
    *now = if now.as_deref() == Some(to) { None } else { Some(to.into()) };
}

impl Catalog {
    pub fn new(from: Origin, settings: &Settings) -> Self {
        let mut catalog = Self::empty(from);
        catalog.start(settings);
        catalog
    }

    /// Only for typing where Calibre is.
    pub fn address(settings: &Settings) -> Self {
        Self { panel: Panel::Address, typed: settings.own_calibre.address.clone(), only_address: true, ..Self::empty(Origin::Calibre) }
    }

    /// For typing where someone's drive is and who signs in, and then for what is there.
    pub fn drive(settings: &Settings) -> Self {
        Self { panel: Panel::Address, typed: settings.cloud.drive.address.clone(), ..Self::empty(Origin::Cloud) }
    }

    fn empty(from: Origin) -> Self {
        Self {
            tools: None,
            from,
            title: String::new(),
            only_address: false,
            entries: Vec::new(),
            owned: Vec::new(),
            compared: (0, 0, 0),
            libraries: Vec::new(),
            number: 0,
            loaded: false,
            failed: None,
            next: None,
            more: false,
            stuck: false,
            changed: false,
            list: List::default(),
            covers: HashMap::new(),
            asked: HashSet::new(),
            visible: HashSet::new(),
            open: None,
            panel: Panel::None,
            query: String::new(),
            typed: String::new(),
            name: String::new(),
            keyboard: Keyboard::default(),
            about: List::default(),
            touch: Vec::new(),
            asks: Vec::new(),
        }
    }

    /// What it wants to know, to be asked of the host.
    pub fn asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    fn wanted(&self, settings: &Settings, again: bool) -> Search {
        let text = self.query.trim().to_string();
        match self.from {
            Origin::Cloud => {
                let cloud = &settings.cloud;
                Search::Cloud { text, sort: cloud.sort, descending: cloud.descending, drive: cloud.drive.clone(), again }
            }
            Origin::Calibre => {
                let own = &settings.own_calibre;
                let login = Some((own.name.clone(), own.password.clone())).filter(|(name, _)| !name.is_empty());
                Search::Calibre { text, sort: own.sort, descending: own.descending, library: own.library.clone(), address: address(&own.address, self.from), login }
            }
            Origin::Gutenberg => {
                let free = &settings.gutenberg;
                Search::Gutenberg { text, sort: free.sort, language: free.language.clone(), subject: free.subject.clone() }
            }
        }
    }

    /// Asks for the list from its beginning.
    fn start(&mut self, settings: &Settings) {
        // The first time, and after something went wrong.
        let again = self.number == 0 || self.failed.is_some();
        self.title = settings.cloud.drive.title();
        self.number += 1;
        self.entries.clear();
        (self.loaded, self.failed, self.next) = (false, None, None);
        (self.more, self.stuck, self.changed) = (false, false, false);
        self.list = List::default();
        let search = self.wanted(settings, again);
        self.asks.push(Ask::List { number: self.number, search, next: None });
    }

    /// Takes in what the host has found. Returns whether the screen should be drawn again, or more.
    pub fn hear(&mut self, news: News) -> Wish {
        match news {
            News::List { number, found } => {
                if number != self.number {
                    return Wish::Nothing;
                }
                self.more = false;
                match found {
                    Ok(feed) => {
                        self.entries.extend(feed.entries);
                        self.next = feed.next;
                        if !feed.libraries.is_empty() {
                            self.libraries = feed.libraries;
                        }
                        self.loaded = true;
                    }
                    Err(_) if self.loaded => self.stuck = true,
                    Err(trouble) => self.failed = Some(trouble),
                }
            }
            News::Book { url, found } => {
                let Some(open) = self.open.as_mut().filter(|open| open.waiting && open.entry.more.as_ref() == Some(&url)) else { return Wish::Nothing };
                open.waiting = false;
                match found {
                    Ok(more) => (open.entry.files, open.entry.about) = (more.files, more.about),
                    Err(why) => open.getting = Getting::Failed(why),
                }
            }
            News::Cover { url, cover } => {
                self.asked.remove(&url);
                let seen = self.visible.contains(&url) || self.open.as_ref().is_some_and(|open| open.entry.cover.as_ref() == Some(&url));
                self.covers.insert(url, cover);
                if !seen {
                    return Wish::Nothing;
                }
            }
            News::Getting(percent) => {
                let Some(open) = &mut self.open else { return Wish::Nothing };
                open.getting = Getting::Percent(percent);
            }
            News::Got(got) => {
                let here = got.is_ok();
                if let Some(open) = &mut self.open {
                    open.getting = got.map_or_else(Getting::Failed, Getting::Here);
                }
                return if here { Wish::Look } else { Wish::Redraw };
            }
            News::Removed { url, done } => {
                let is_it = |entry: &Entry| entry.files.iter().any(|file| file.url == url);
                if done.is_ok() {
                    self.entries.retain(|entry| !is_it(entry));
                }
                if let Some(open) = self.open.as_mut().filter(|open| is_it(&open.entry)) {
                    match done {
                        Ok(()) => self.open = None,
                        Err(why) => open.removing = Removing::Failed(why),
                    }
                }
            }
        }
        Wish::Redraw
    }

    /// Whether something that is on the screen is still to come.
    pub fn is_busy(&self) -> bool {
        self.number > 0 && !self.loaded && self.failed.is_none()
            || self.open.as_ref().is_some_and(|open| open.waiting || matches!(open.getting, Getting::Percent(_)) || matches!(open.removing, Removing::Now))
            || !self.asked.is_empty()
    }

    /// The filters in groups, with whether each is on.
    fn filters(&self, settings: &Settings) -> Vec<(&'static str, Vec<(String, bool)>)> {
        let of = |known: &[(&str, &str)], now: &Option<String>| known.iter().map(|(id, name)| (name.to_string(), now.as_deref() == Some(id))).collect();
        let missing = |on: bool| ("Status", vec![("Not downloaded".to_string(), on)]);
        match self.from {
            Origin::Gutenberg => {
                let free = &settings.gutenberg;
                return vec![("Language", of(&LANGUAGES, &free.language)), ("Subject", of(&SUBJECTS, &free.subject))];
            }
            Origin::Cloud => return vec![missing(settings.cloud.missing)],
            Origin::Calibre => {}
        }
        let own = &settings.own_calibre;
        let mut groups = vec![missing(own.missing)];
        if self.libraries.len() > 1 {
            groups.push(("Library", self.libraries.iter().map(|(id, name)| (name.clone(), own.library.as_ref() == Some(id))).collect()));
        }
        groups
    }

    fn filter(&mut self, settings: &mut Settings, group: usize, n: usize) {
        match (self.from, group) {
            (Origin::Gutenberg, 0) => toggle(&mut settings.gutenberg.language, LANGUAGES[n].0),
            (Origin::Gutenberg, _) => toggle(&mut settings.gutenberg.subject, SUBJECTS[n].0),
            // Those are only left out here, so there is nothing to ask.
            (Origin::Cloud, _) | (Origin::Calibre, 0) => {
                let missing = if self.from == Origin::Cloud { &mut settings.cloud.missing } else { &mut settings.own_calibre.missing };
                *missing = !*missing;
                self.list = List::default();
                return;
            }
            (Origin::Calibre, _) => {
                if let Some((id, _)) = self.libraries.get(n) {
                    toggle(&mut settings.own_calibre.library, id);
                }
            }
        }
        self.changed = true;
    }

    fn is_typing(&self) -> bool {
        matches!(self.panel, Panel::Search | Panel::Address | Panel::Name | Panel::Password)
    }

    fn turn(&mut self, forward: bool) -> Wish {
        let moved = if self.open.is_some() {
            self.about.scroll(Scroll::Page(forward), 0.0)
        } else {
            self.stuck = false;
            self.panel == Panel::None && self.list.scroll(Scroll::Page(forward), 0.0)
        };
        if moved { Wish::Redraw } else { Wish::Nothing }
    }

    pub fn input(&mut self, c: &Canvas, settings: &mut Settings, books: &[BookInfo], input: Input) -> Wish {
        let s = c.scale();
        let (action, y) = match input {
            Input::Tap { x, y } => match widgets::hit(&self.touch, x / s, y / s) {
                Some(action) => (action, y / s),
                None => return Wish::Nothing,
            },
            Input::Move { from, to } => match widgets::hit(&self.touch, from.0 / s, from.1 / s) {
                Some(action @ (Action::Scroll(Scroll::To(..)) | Action::ScrollAbout(Scroll::To(..)))) => (action, to.1 / s),
                _ => return Wish::Nothing,
            },
            Input::Swipe { way: Way::Down, from, .. } if from.1 / s < 100.0 => (Action::Quick, 0.0),
            Input::Swipe { way: Way::Down, .. } if matches!(self.panel, Panel::Sort | Panel::Filters) => (Action::Show(Panel::None), 0.0),
            Input::Swipe { way, .. } => return self.turn(matches!(way, Way::Up | Way::Left)),
            Input::Forward | Input::Scroll(true) => return self.turn(true),
            Input::Back | Input::Scroll(false) => return self.turn(false),
            Input::Key(key) if self.is_typing() => (Action::Key(key), 0.0),
            _ => return Wish::Nothing,
        };
        match action {
            Action::Nothing => return Wish::Nothing,
            Action::Close => return Wish::Close,
            Action::Quick => return Wish::Quick,
            // Nothing has been asked for yet.
            Action::Show(Panel::None) if self.number == 0 => return Wish::Close,
            Action::Show(panel) => {
                let is_cloud = self.from == Origin::Cloud;
                self.typed = match panel {
                    Panel::Address if is_cloud => settings.cloud.drive.address.clone(),
                    Panel::Name if is_cloud => settings.cloud.drive.name.clone(),
                    Panel::Address => settings.own_calibre.address.clone(),
                    Panel::Name => settings.own_calibre.name.clone(),
                    _ => self.query.clone(),
                };
                self.keyboard = Keyboard::default();
                self.panel = panel;
                // Not for each pill on the way.
                if panel == Panel::None && self.changed {
                    self.start(settings);
                }
            }
            Action::Key(key) => {
                if self.keyboard.press(key, &mut self.typed) {
                    let typed = std::mem::take(&mut self.typed);
                    match self.panel {
                        Panel::Address if self.from == Origin::Cloud => {
                            let Some(address) = address(&typed, self.from) else { return Wish::Redraw };
                            let drive = &mut settings.cloud.drive;
                            if drive.address != address {
                                // The password was for the other one.
                                *drive = CloudDrive { address, ..CloudDrive::default() };
                            }
                            self.typed.clone_from(&drive.name);
                            self.keyboard = Keyboard::default();
                            self.panel = Panel::Name;
                            return Wish::Redraw;
                        }
                        Panel::Address => {
                            let own = &mut settings.own_calibre;
                            if own.address != typed.trim() {
                                // The password was for the other one. Without an address, it is looked for again.
                                own.address = typed.trim().into();
                                (own.name, own.password) = (String::new(), String::new());
                            }
                            if self.only_address {
                                return Wish::Close;
                            }
                        }
                        Panel::Name => {
                            self.name = typed.trim().into();
                            self.keyboard = Keyboard::default();
                            self.panel = if self.name.is_empty() { Panel::Name } else { Panel::Password };
                            return Wish::Redraw;
                        }
                        Panel::Password if self.from == Origin::Cloud => {
                            (settings.cloud.drive.name, settings.cloud.drive.password) = (std::mem::take(&mut self.name), typed);
                            // What is there has to be looked at anew.
                            self.number = 0;
                        }
                        Panel::Password => (settings.own_calibre.name, settings.own_calibre.password) = (std::mem::take(&mut self.name), typed),
                        _ => self.query = typed.trim().into(),
                    }
                    self.panel = Panel::None;
                    self.start(settings);
                }
            }
            Action::LeaveSearch => {
                self.query.clear();
                self.start(settings);
            }
            Action::Again => self.start(settings),
            Action::Remove => {
                self.panel = Panel::None;
                let Some(open) = &mut self.open else { return Wish::Nothing };
                let Some(file) = open.entry.files.first() else { return Wish::Nothing };
                self.asks.push(Ask::Remove { url: file.url.clone() });
                open.removing = Removing::Now;
            }
            Action::Sort(n) => {
                // Names start from A, and dates from the latest.
                match self.from {
                    Origin::Calibre => {
                        let sort = CALIBRE_SORTS[n].0;
                        settings.own_calibre.descending = matches!(sort, CalibreSort::Recent | CalibreSort::Published);
                        settings.own_calibre.sort = sort;
                    }
                    Origin::Cloud => {
                        let sort = CLOUD_SORTS[n].0;
                        settings.cloud.descending = matches!(sort, CloudSort::Recent | CloudSort::Size);
                        settings.cloud.sort = sort;
                    }
                    Origin::Gutenberg => settings.gutenberg.sort = FREE_SORTS[n].0,
                }
                self.changed = true;
            }
            Action::Descending(descending) => {
                *(if self.from == Origin::Cloud { &mut settings.cloud.descending } else { &mut settings.own_calibre.descending }) = descending;
                self.changed = true;
            }
            Action::View(view) => {
                settings.shelf.view = view;
                self.list = List::default();
            }
            Action::Filter(group, n) => self.filter(settings, group, n),
            Action::ClearFilters => {
                match self.from {
                    Origin::Gutenberg => (settings.gutenberg.language, settings.gutenberg.subject) = (None, None),
                    Origin::Calibre => (settings.own_calibre.missing, settings.own_calibre.library) = (false, None),
                    Origin::Cloud => settings.cloud.missing = false,
                }
                self.changed = true;
            }
            Action::Entry(index) => {
                let Some(entry) = self.entries.get(index).cloned() else { return Wish::Nothing };
                let waiting = entry.files.is_empty() && entry.more.is_some();
                if waiting && let Some(url) = &entry.more {
                    self.asks.push(Ask::Book { url: url.clone() });
                }
                self.about = List::default();
                self.open = Some(Open { entry, waiting, getting: Getting::No, removing: Removing::No });
            }
            Action::Scroll(scroll) => {
                self.stuck = false;
                return if self.list.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing };
            }
            Action::ScrollAbout(scroll) => return if self.about.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
            Action::CloseBook => self.open = None,
            Action::By => {
                let Some(open) = self.open.take() else { return Wish::Nothing };
                self.query = first_author(&open.entry.author).into();
                self.start(settings);
            }
            Action::Get => {
                let Some(open) = &mut self.open else { return Wish::Nothing };
                match &open.getting {
                    Getting::Percent(_) => return Wish::Nothing,
                    Getting::Here(path) => return Wish::Read(path.clone()),
                    Getting::No | Getting::Failed(_) => {}
                }
                if let Some(Some(path)) = compare(std::slice::from_ref(&open.entry), books).pop() {
                    return Wish::Read(path);
                }
                if let Some(source) = open.entry.files.first() {
                    self.asks.push(Ask::Get { title: open.entry.title.clone(), author: open.entry.author.clone(), file: open.entry.file.clone(), source: source.clone() });
                    open.getting = Getting::Percent(0);
                } else if let Some(url) = open.entry.more.clone().filter(|_| !open.waiting) {
                    (open.waiting, open.getting) = (true, Getting::No);
                    self.asks.push(Ask::Book { url });
                } else {
                    return Wish::Nothing;
                }
            }
        }
        Wish::Redraw
    }

    pub fn draw(&mut self, c: &mut Canvas, settings: &Settings, books: &[BookInfo], status: &Status) {
        let (w, h) = (c.width(), c.height());
        self.touch.clear();
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        if self.is_typing() {
            return self.draw_typing(c, status);
        }
        let now = (self.entries.len(), books.len(), books.iter().filter(|book| book.known).count());
        if self.compared != now || self.owned.len() != self.entries.len() {
            self.owned = compare(&self.entries, books);
            self.compared = now;
        }

        // Books first, so that whatever overlaps them hides them.
        let area = Rect::new(0.0, 320.0, w, h - 320.0);
        let missing = match self.from {
            Origin::Gutenberg => false,
            Origin::Calibre => settings.own_calibre.missing,
            Origin::Cloud => settings.cloud.missing,
        };
        let shown: Vec<usize> = (0..self.entries.len()).filter(|index| !missing || self.owned[*index].is_none()).collect();
        if let Some(trouble) = self.failed.clone() {
            self.draw_failed(c, &trouble);
        } else if shown.is_empty() {
            let coming = !self.loaded || self.next.is_some() && !self.stuck;
            let looking = self.from == Origin::Calibre && self.libraries.is_empty();
            let empty = self.from == Origin::Cloud && self.entries.is_empty() && self.query.is_empty();
            let text = if !coming && empty { "No books here yet." } else if !coming { "Nothing found." } else if looking { "Looking for Calibre…" } else { "Loading…" };
            c.text(w / 2.0, area.y + area.h * 0.35, text, plain(38.0), Align::Center);
        }
        self.draw_books(c, settings, &shown, area);
        c.fill(Rect::new(0.0, 0.0, w, area.y), WHITE);
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        self.draw_top(c, settings);

        match self.panel {
            Panel::Sort => self.draw_sort(c, settings),
            Panel::Filters => self.draw_filters(c, settings),
            Panel::About => {
                let (r, places) = widgets::dialog(c, "Project Gutenberg", ABOUT_GUTENBERG, &["CLOSE"]);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().map(|place| (place, Action::Show(Panel::None))));
            }
            _ => {}
        }
        self.draw_open(c, books);
        if self.panel == Panel::Remove
            && let Some(open) = &self.open
        {
            let text = format!("“{}” will be gone from {}, for all your devices. A copy on this one stays.", open.entry.title, self.title);
            let (r, places) = widgets::dialog(c, &format!("Delete from {}?", self.title), &text, &["CANCEL", "DELETE"]);
            self.cover_all(c, r);
            self.touch.extend(places.into_iter().zip([Action::Show(Panel::None), Action::Remove]));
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

    fn draw_top(&mut self, c: &mut Canvas, settings: &Settings) {
        let w = c.width();
        icons::back(c, 58.0, 158.0);
        self.touch.push((Rect::new(0.0, 97.0, 110.0, 115.0), Action::Close));
        let field = Rect::new(112.0, 109.0, w - 149.0, 99.0);
        c.panel(field, 49.0, 2.0, BLACK, WHITE);
        icons::search(c, field.x + 76.0, 158.0, 40.0);
        self.touch.push((field, Action::Show(Panel::Search)));
        let left = field.x + 125.0;
        if self.query.is_empty() {
            let hint = match self.from {
                Origin::Gutenberg => "Search Project Gutenberg".into(),
                Origin::Calibre => "Search Calibre".into(),
                Origin::Cloud => c.fit(&format!("Search {}", self.title), bold(36.0), field.w - 160.0),
            };
            c.text(left, 171.0, &hint, bold(36.0), Align::Left);
        } else {
            let query = c.fit(&self.query, plain(36.0), field.w - 250.0);
            c.text(left, 171.0, &query, plain(36.0), Align::Left);
            icons::cross(c, w - 95.0, 158.0);
            self.touch.push((Rect::new(w - 155.0, 97.0, 155.0, 115.0), Action::LeaveSearch));
        }
        let on: Vec<String> = self.filters(settings).into_iter().flat_map(|(_, filters)| filters).filter(|(_, on)| *on).map(|(name, _)| name).collect();
        let (sorts, descending) = self.sorts(settings);
        let by = sorts.iter().find(|(_, on)| *on).map_or("", |(name, _)| *name);
        // Project Gutenberg has only one way for each.
        let descending = descending.unwrap_or(settings.gutenberg.sort != FreeSort::Title);
        let (filters, sort) = widgets::tools(c, &on.join(", "), by, descending);
        self.tools = Some((filters, sort));
        self.touch.push((filters, Action::Show(Panel::Filters)));
        self.touch.push((sort, Action::Show(Panel::Sort)));
        if self.from == Origin::Gutenberg {
            icons::info(c, sort.x - 40.0, 266.0, BLACK);
            self.touch.push((Rect::new(sort.x - 95.0, 213.0, 95.0, 105.0), Action::Show(Panel::About)));
        }
    }

    fn draw_failed(&mut self, c: &mut Canvas, trouble: &Trouble) {
        let (lines, _) = c.paragraph(65.0, 430.0, c.width() - 130.0, 50.0, 5, &trouble.why, plain(36.0), None);
        let (name, action) = if trouble.sign_in { ("Sign In", Action::Show(Panel::Name)) } else { ("Try Again", Action::Again) };
        let again = widgets::pill(c, 65.0, 430.0 + lines as f32 * 50.0, 44.0, name, None, true, true);
        self.touch.push((again, action));
        if self.from != Origin::Gutenberg {
            let name = if self.from == Origin::Cloud { "Change Its Address" } else { "Type Its Address" };
            let change = widgets::pill(c, again.x + again.w + 30.0, again.y, 44.0, name, None, false, true);
            self.touch.push((change, Action::Show(Panel::Address)));
        }
    }

    fn draw_books(&mut self, c: &mut Canvas, settings: &Settings, shown: &[usize], area: Rect) {
        let view = settings.shelf.view;
        let (cover, places) = match view {
            View::Grid => widgets::grid(area, &mut self.list, shown.len()),
            View::List => ((143.0, 215.0), widgets::rows(area, &mut self.list, shown.len(), widgets::ROW)),
            View::Compact => ((0.0, 0.0), widgets::rows(area, &mut self.list, shown.len(), widgets::SLIM)),
        };
        let last = places.last().map_or(0, |(n, _)| n + 1);
        let nearby: Vec<usize> = widgets::nearby(&places, shown.len()).map(|n| shown[n]).collect();
        self.visible = places.iter().filter_map(|(n, _)| self.entries[shown[*n]].cover.clone()).collect();
        if self.covers.len() > COVERS {
            let keep: HashSet<&String> = self.visible.iter().chain(nearby.iter().filter_map(|index| self.entries[*index].cover.as_ref())).collect();
            self.covers.retain(|url, _| keep.contains(url));
        }
        let s = c.scale();
        let by_series = self.from == Origin::Calibre && settings.own_calibre.sort == CalibreSort::Series;
        for (n, place) in &places {
            let index = shown[*n];
            let entry = &self.entries[index];
            let picture = entry.cover.as_ref().and_then(|url| self.covers.get(url)?.as_ref());
            let info = BookInfo { title: entry.title.clone(), author: entry.author.clone(), ..BookInfo::default() };
            let number = if entry.number > 0 { format!("#{}", show_number(entry.number)) } else { String::new() };
            let series = format!("{} {number}", entry.series);
            let series = series.trim();
            let is_here = self.owned[index].is_some();
            match view {
                View::Grid => {
                    let r = widgets::cover(c, &info, picture, *place);
                    // There is no room for both.
                    if is_here {
                        widgets::badge(c, r, "Downloaded", Sign::Tick);
                    } else if by_series && !number.is_empty() {
                        widgets::badge(c, r, &number, Sign::None);
                    }
                }
                View::List => {
                    widgets::book_row(c, &info, picture, *place);
                    let series = c.fit(series, plain(29.0), place.w - 308.0);
                    let below = [series.as_str(), if is_here { "Downloaded" } else { "" }];
                    for (line, text) in below.into_iter().filter(|text| !text.is_empty()).enumerate() {
                        c.text(208.0, place.y + 137.0 + 45.0 * line as f32, text, plain(29.0), Align::Left);
                    }
                }
                View::Compact => {
                    let between = if series.is_empty() || info.author.is_empty() { "" } else { "  |  " };
                    widgets::slim_row(c, &info.title, &format!("{}{between}{series}", info.author), Sign::None, if is_here { "Downloaded" } else { "" }, place.w - 20.0, *place);
                }
            }
            self.touch.push((*place, Action::Entry(index)));
            if view != View::Compact
                && let Some(url) = &entry.cover
                && !self.covers.contains_key(url)
                && self.asked.insert(url.clone())
            {
                self.asks.push(Ask::Cover { url: url.clone(), width: (cover.0 * s) as u32, height: (cover.1 * s) as u32 });
            }
        }
        // What is on the screen comes first, and then what is close to it.
        if view != View::Compact && self.visible.iter().all(|url| self.covers.contains_key(url)) {
            for url in nearby.iter().filter_map(|index| self.entries[*index].cover.as_ref()) {
                if !self.covers.contains_key(url) && self.asked.insert(url.clone()) {
                    self.asks.push(Ask::Cover { url: url.clone(), width: (cover.0 * s) as u32, height: (cover.1 * s) as u32 });
                }
            }
        }
        // The rest of the list comes before anyone gets to the end of this.
        if !self.more
            && !self.stuck
            && !self.changed
            && last + 3 * places.len() >= shown.len()
            && let Some(next) = &self.next
        {
            self.asks.push(Ask::List { number: self.number, search: self.wanted(settings, false), next: Some(next.clone()) });
            self.more = true;
        }
        let bar = self.list.bar(c, c.width() - 58.0, area.y + 40.0, area.h - 80.0);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
    }

    /// The ways to sort, with whether each is on, and whether the order goes down, where that can be chosen.
    fn sorts(&self, settings: &Settings) -> (Vec<(&'static str, bool)>, Option<bool>) {
        match self.from {
            Origin::Gutenberg => (FREE_SORTS.iter().map(|(sort, name)| (*name, *sort == settings.gutenberg.sort)).collect(), None),
            Origin::Calibre => (CALIBRE_SORTS.iter().map(|(sort, name)| (*name, *sort == settings.own_calibre.sort)).collect(), Some(settings.own_calibre.descending)),
            Origin::Cloud => (CLOUD_SORTS.iter().map(|(sort, name)| (*name, *sort == settings.cloud.sort)).collect(), Some(settings.cloud.descending)),
        }
    }

    fn draw_sort(&mut self, c: &mut Canvas, settings: &Settings) {
        let w = c.width();
        let (sorts, descending) = self.sorts(settings);
        let below = if descending.is_some() { 547.0 } else { 416.0 };
        let top = widgets::sheet(c, below + 215.0);
        self.cover_all(c, Rect::new(0.0, top, w, below + 215.0));
        self.keep_tool(top, Panel::Filters);
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        widgets::heading(c, top + 146.0, "Sort by");
        let mut row = |c: &mut Canvas, y: f32, pills: &[(&str, Option<icons::Icon>, bool)], action: &dyn Fn(usize) -> Action| {
            self.touch.extend(widgets::pill_row(c, y, pills).into_iter().enumerate().map(|(n, place)| (place, action(n))));
        };
        let pills: Vec<(&str, Option<icons::Icon>, bool)> = sorts.into_iter().map(|(name, on)| (name, None, on)).collect();
        row(c, top + 216.0, &pills, &Action::Sort);
        if let Some(descending) = descending {
            c.fill(Rect::new(72.0, top + 315.0, w - 144.0, 2.0), GRAY + 20);
            row(c, top + 346.0, &[("Ascending", None, !descending), ("Descending", None, descending)], &|n| Action::Descending(n == 1));
        }
        widgets::heading(c, top + below, "View options");
        let views = widgets::VIEWS.map(|(view, name, icon)| (name, Some(icon), view == settings.shelf.view));
        row(c, top + below + 69.0, &views, &|n| Action::View(widgets::VIEWS[n].0));
    }

    fn draw_filters(&mut self, c: &mut Canvas, settings: &Settings) {
        const PAD: f32 = 35.0;
        let w = c.width();
        let groups = self.filters(settings);
        // Where everything goes comes first, as the sheet is as high as that needs.
        let mut y = 243.0;
        let mut places = Vec::new();
        for (_, filters) in &groups {
            let (start, mut x) = (y, 58.0);
            y += 41.0;
            let mut row = Vec::new();
            for (name, _) in filters {
                let wide = c.text_width(name, plain(33.0)) + 2.0 * PAD;
                if x + wide > w - 40.0 {
                    (x, y) = (58.0, y + 100.0);
                }
                row.push((x, y));
                x += wide + 15.0;
            }
            places.push((start, row));
            y += 158.0;
        }
        let height = y - 17.0;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.keep_tool(top, Panel::Sort);
        self.touch.push((Rect::new(0.0, top, w, 95.0), Action::Show(Panel::None)));
        c.text(58.0, top + 147.0, "Filters", bold(42.0), Align::Left);
        let wide = c.text(w - 33.0, top + 145.0, "Clear all", plain(32.0), Align::Right);
        c.fill(Rect::new(w - 33.0 - wide, top + 151.0, wide, 3.0), BLACK);
        self.touch.push((Rect::new(w - 90.0 - wide, top + 95.0, wide + 90.0, 85.0), Action::ClearFilters));
        c.fill(Rect::new(0.0, top + 182.0, w, 4.0), BLACK);
        for (group, ((name, filters), (start, row))) in groups.iter().zip(places).enumerate() {
            if group > 0 {
                c.fill(Rect::new(36.0, top + start - 57.0, w - 72.0, 2.0), GRAY + 20);
            }
            c.text(58.0, top + start, name, bold(34.0), Align::Left);
            for (n, ((name, on), (x, y))) in filters.iter().zip(row).enumerate() {
                let r = widgets::pill(c, x, top + y, PAD, name, None, *on, true);
                self.touch.push((r, Action::Filter(group, n)));
            }
        }
    }

    fn draw_typing(&mut self, c: &mut Canvas, status: &Status) {
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        let hint = match self.panel {
            Panel::Address => "Address",
            Panel::Name => "Name",
            Panel::Password => "Password",
            _ => "Title or author",
        };
        let (_, go, close) = widgets::search_field(c, &self.typed, hint, true);
        self.touch.push((close, Action::Show(Panel::None)));
        self.touch.push((go, Action::Key(Key::Enter)));
        let texts: &[&str] = match (self.from, self.panel) {
            (Origin::Cloud, Panel::Address) => &[
                "Any drive with WebDAV works. For Nextcloud, type the address you open it at. Others show an address for WebDAV in their settings.",
                "Books come from the folder Books, or from the folder at the end of the address.",
            ],
            (Origin::Cloud, Panel::Name) => &["The name or the email address you sign in to the drive with."],
            (Origin::Cloud, Panel::Password) => &["Better than your own password is one just for Kuiwi, which you can take back at any time. Nextcloud makes one under Security."],
            (_, Panel::Address) => &[
                "At home: in Calibre, choose Connect/share, then Start Content server. That menu then shows an address, such as 192.168.0.5. Leave this empty to find it automatically.",
                "Away from home: set a username and password in Calibre first, under Sharing over the net. Then use a tunnel, such as Tailscale Funnel, on the computer and type the https address it gives you.",
            ],
            _ => &[],
        };
        let mut y = 300.0;
        for text in texts {
            let (lines, _) = c.paragraph(65.0, y, c.width() - 130.0, 46.0, 5, text, plain(31.0), None);
            y += 30.0 + lines as f32 * 46.0;
        }
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(place, key)| (place, Action::Key(key))));
    }

    fn draw_open(&mut self, c: &mut Canvas, books: &[BookInfo]) {
        let Some(open) = &self.open else { return };
        let entry = &open.entry;
        let info = BookInfo { title: entry.title.clone(), author: entry.author.clone(), series: entry.series.clone(), number: entry.number, description: entry.about.clone(), ..BookInfo::default() };
        let is_here = compare(std::slice::from_ref(entry), books).iter().any(Option::is_some);
        let action = match &open.getting {
            Getting::Percent(percent) => format!("Downloading… {percent}%"),
            Getting::Here(_) => "Read Now".into(),
            Getting::No | Getting::Failed(_) if is_here => "Read Now".into(),
            Getting::Failed(why) => format!("Try Again. {why}"),
            Getting::No if open.waiting => "Loading…".into(),
            Getting::No => match entry.files.first() {
                Some(Source { kind, size: Some(bytes), .. }) => format!("Download {}, {}", kind.to_uppercase(), size(*bytes)),
                Some(file) => format!("Download {}", file.kind.to_uppercase()),
                None => "There is no format that Kuiwi opens".into(),
            },
        };
        let action = c.fit(&action, plain(33.0), c.width() - 104.0);
        let cover = entry.cover.as_ref().and_then(|url| self.covers.get(url)?.as_ref());
        let remove = match &open.removing {
            Removing::No => format!("Delete from {}", self.title),
            Removing::Now => "Deleting…".into(),
            Removing::Failed(why) => format!("Not deleted. {why}"),
        };
        let remove = c.fit(&remove, plain(33.0), c.width() - 104.0);
        let (mut names, mut actions) = (vec![action.as_str()], vec![Action::Get]);
        if entry.can_delete {
            names.push(&remove);
            actions.push(if matches!(open.removing, Removing::Now) { Action::Nothing } else { Action::Show(Panel::Remove) });
        }
        let sheet = widgets::about(c, &info, cover, &names, &mut self.about);
        // The compact view has none yet.
        if let Some(url) = &entry.cover
            && !self.covers.contains_key(url)
            && self.asked.insert(url.clone())
        {
            self.asks.push(Ask::Cover { url: url.clone(), width: (143.0 * c.scale()) as u32, height: (215.0 * c.scale()) as u32 });
        }
        self.touch.push((Rect::new(0.0, 0.0, c.width(), sheet.frame.y), Action::CloseBook));
        self.touch.push((sheet.frame, Action::ScrollAbout(Scroll::Page(true))));
        self.touch.push((Rect { h: 100.0, ..sheet.frame }, Action::CloseBook));
        self.touch.extend(sheet.scroll.into_iter().map(|(place, scroll)| (place, Action::ScrollAbout(scroll))));
        // Downloading is only for those who ask for it.
        if is_here {
            self.touch.extend(sheet.book.map(|place| (place, Action::Get)));
        }
        self.touch.extend(sheet.author.map(|place| (place, Action::By)));
        self.touch.extend(sheet.actions.into_iter().zip(actions));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, author: &str) -> Entry {
        Entry { title: title.into(), author: author.into(), ..Entry::default() }
    }

    fn feed(titles: &[&str], next: Option<&str>) -> Feed {
        Feed { entries: titles.iter().map(|title| entry(title, "")).collect(), next: next.map(str::to_string), ..Feed::default() }
    }

    fn draw(catalog: &mut Catalog, settings: &Settings, books: &[BookInfo]) -> Vec<Ask> {
        catalog.draw(&mut Canvas::new(1264, 1680, 300), settings, books, &Status::default());
        catalog.asks()
    }

    #[test]
    fn addresses_are_completed_as_people_mean_them() {
        let is = |typed: &str, url: &str| assert_eq!(address(typed, Origin::Calibre).as_deref(), Some(url));
        is("192.168.0.5:8080", "http://192.168.0.5:8080");
        is(" books.example.org/calibre ", "https://books.example.org/calibre");
        is("nas.local", "http://nas.local:8080");
        is("192.168.0.5", "http://192.168.0.5:8080");
        is("me:pw@192.168.0.5/opds", "http://me:pw@192.168.0.5:8080/opds");
        is("HTTP://a.b", "HTTP://a.b");
        assert_eq!(["", "two words"].map(|typed| address(typed, Origin::Calibre)), [None, None]);
        let drive = |typed: &str| CloudDrive { address: address(typed, Origin::Cloud).unwrap(), ..CloudDrive::default() };
        let is = |typed: &str, url: &str, title: &str| assert_eq!((drive(typed).address.as_str(), drive(typed).title().as_str()), (url, title));
        is("dav.example.org/My Books", "https://dav.example.org/My Books", "dav.example.org");
        is("cloud.example.org:8443/remote.php/webdav", "https://cloud.example.org:8443/remote.php/webdav", "Nextcloud");
        is("192.168.0.5:5005/books", "http://192.168.0.5:5005/books", "your cloud drive");
    }

    #[test]
    fn a_book_in_the_library_is_known_again() {
        let book = |title: &str, author: &str| BookInfo { title: title.into(), author: author.into(), path: title.into(), ..BookInfo::default() };
        let books = [book("Dracula", "Stoker, Bram"), book("Emma", "Jane Austen")];
        let entries = [entry("Dracula", "Bram Stoker"), entry("Dracula", "Someone Else"), entry("Dracula's Guest", "Bram Stoker"), entry("Emma", "")];
        assert_eq!(compare(&entries, &books), [Some("Dracula".into()), None, None, Some("Emma".into())]);
    }

    #[test]
    fn a_list_goes_on_until_the_screen_is_full() {
        let settings = Settings::default();
        let mut catalog = Catalog::new(Origin::Gutenberg, &settings);
        assert!(matches!(&catalog.asks()[..], [Ask::List { number: 1, next: None, .. }]));
        assert_eq!(catalog.hear(News::List { number: 0, found: Ok(feed(&["x"], None)) }), Wish::Nothing, "for a list that is gone");
        catalog.hear(News::List { number: 1, found: Ok(feed(&["1"], Some("b"))) });
        assert!(matches!(&draw(&mut catalog, &settings, &[])[..], [Ask::List { next: Some(next), .. }] if next == "b"));
        assert_eq!(draw(&mut catalog, &settings, &[]), [], "it is only asked for once");
        catalog.hear(News::List { number: 1, found: Err(Trouble { why: "No network.".into(), sign_in: false }) });
        assert_eq!(draw(&mut catalog, &settings, &[]), [], "nor again and again when that fails");
        catalog.turn(true);
        assert_eq!(draw(&mut catalog, &settings, &[]).len(), 1);
        catalog.hear(News::List { number: 1, found: Ok(feed(&["2"], None)) });
        assert_eq!((catalog.entries.len(), draw(&mut catalog, &settings, &[]).len()), (2, 0));
    }

    #[test]
    fn filters_are_asked_for_once_their_sheet_closes() {
        let mut settings = Settings::default();
        let mut catalog = Catalog::new(Origin::Gutenberg, &settings);
        catalog.asks();
        catalog.hear(News::List { number: 1, found: Ok(feed(&["1"], None)) });
        catalog.panel = Panel::Filters;
        for (id, _) in &LANGUAGES[..2] {
            let n = LANGUAGES.iter().position(|(known, _)| known == id).unwrap();
            catalog.filter(&mut settings, 0, n);
            assert_eq!(draw(&mut catalog, &settings, &[]), []);
        }
        let c = Canvas::new(1264, 1680, 300);
        catalog.input(&c, &mut settings, &[], Input::Tap { x: 600.0, y: 20.0 });
        catalog.input(&c, &mut settings, &[], Input::Tap { x: 600.0, y: 240.0 });
        assert!(matches!(&catalog.asks()[..], [Ask::List { number: 2, search: Search::Gutenberg { language: Some(fr), .. }, .. }] if fr == "fr"));
    }

    #[test]
    fn books_that_are_here_can_be_left_out() {
        let mut settings = Settings::default();
        let mut catalog = Catalog::new(Origin::Calibre, &settings);
        catalog.hear(News::List { number: 1, found: Ok(feed(&["Emma", "Dracula"], None)) });
        let books = [BookInfo { title: "Emma".into(), known: true, ..BookInfo::default() }];
        let shown = |catalog: &Catalog| catalog.touch.iter().filter_map(|(_, action)| if let Action::Entry(n) = action { Some(*n) } else { None }).collect::<Vec<_>>();
        draw(&mut catalog, &settings, &books);
        assert_eq!(shown(&catalog), [0, 1]);
        catalog.filter(&mut settings, 0, 0);
        draw(&mut catalog, &settings, &books);
        assert_eq!(shown(&catalog), [1]);
    }

    #[test]
    fn signing_in_is_remembered() {
        let mut settings = Settings::default();
        let mut catalog = Catalog::new(Origin::Calibre, &settings);
        catalog.hear(News::List { number: 1, found: Err(Trouble { why: "Who?".into(), sign_in: true }) });
        draw(&mut catalog, &settings, &[]);
        let sign_in = catalog.touch.iter().find(|(_, action)| *action == Action::Show(Panel::Name)).unwrap().0;
        let c = Canvas::new(1264, 1680, 300);
        catalog.input(&c, &mut settings, &[], Input::Tap { x: sign_in.x + 5.0, y: sign_in.y + 5.0 });
        for text in ["reader", "tea & Cake "] {
            for letter in text.chars() {
                catalog.input(&c, &mut settings, &[], Input::Key(Key::Char(letter)));
            }
            catalog.input(&c, &mut settings, &[], Input::Key(Key::Enter));
        }
        let wanted = Some(("reader".to_string(), "tea & Cake ".to_string()));
        assert!(matches!(&catalog.asks()[..], [Ask::List { search: Search::Calibre { login, .. }, .. }] if *login == wanted));
        assert!(matches!(&Catalog::new(Origin::Calibre, &settings).asks()[..], [Ask::List { search: Search::Calibre { login, .. }, .. }] if *login == wanted));
    }

    #[test]
    fn calibre_is_looked_for_unless_its_address_was_typed() {
        let mut settings = Settings::default();
        let mut catalog = Catalog::new(Origin::Calibre, &settings);
        let typed = |asks: Vec<Ask>| match asks.into_iter().next_back() {
            Some(Ask::List { search: Search::Calibre { address, .. }, .. }) => address,
            other => panic!("{other:?}"),
        };
        assert_eq!(typed(catalog.asks()), None);
        catalog.panel = Panel::Address;
        let c = Canvas::new(1264, 1680, 300);
        for letter in "192.168.0.5".chars() {
            catalog.input(&c, &mut settings, &[], Input::Key(Key::Char(letter)));
        }
        catalog.input(&c, &mut settings, &[], Input::Key(Key::Enter));
        assert_eq!(typed(catalog.asks()).as_deref(), Some("http://192.168.0.5:8080"));
        assert_eq!(typed(Catalog::new(Origin::Calibre, &settings).asks()).as_deref(), Some("http://192.168.0.5:8080"));

        settings.own_calibre.password = "for the first".into();
        let mut only = Catalog::address(&settings);
        for _ in "192.168.0.5".chars() {
            only.input(&c, &mut settings, &[], Input::Key(Key::Backspace));
        }
        assert_eq!(only.input(&c, &mut settings, &[], Input::Key(Key::Enter)), Wish::Close);
        assert_eq!((typed(Catalog::new(Origin::Calibre, &settings).asks()), settings.own_calibre.password.as_str()), (None, ""));
    }
}
