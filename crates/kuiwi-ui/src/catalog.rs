//! Books to download, from Project Gutenberg, someone's own Calibre, server or drive, or another reader. It looks and works like the library.

mod draw;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kuiwi_book::Page;

use crate::canvas::{Canvas, Rect};
use crate::keyboard::{Key, Keyboard};
use crate::related::Number;
use crate::state::{CalibreSort, CloudDrive, CloudSort, FreeSort, Settings, View};
use crate::widgets::{self, List, Scroll};
use crate::{BookInfo, Input, Way};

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

/// What a reader is called before it is there.
const ANOTHER: &str = "another reader";

/// Covers kept in memory. A Kindle has little to spare.
const COVERS: usize = 40;

/// Where the books are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Gutenberg,
    Calibre,
    Cloud,
    /// Whatever has a catalogue in OPDS. Its lists lead to further lists.
    Server,
    /// Another reader with Kuiwi, close by.
    Reader,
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
    /// This is not a book but a further list, which is there.
    pub folder: Option<String>,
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
    /// One of its lists, or else the first one or a search.
    Server { text: String, server: CloudDrive, folder: Option<String> },
    Reader { text: String, sort: CloudSort, descending: bool },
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
    /// Another reader is there. Its owner is asked, and sees the same sentence.
    Nearby { name: String, sentence: String },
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

/// A list that led to the one on show.
struct Level {
    title: String,
    folder: Option<String>,
    entries: Vec<Entry>,
    next: Option<String>,
    list: List,
}

pub struct Catalog {
    /// Where the ways to the filters and the order are, if they are on the screen.
    tools: Option<(Rect, Rect)>,
    from: Origin,
    /// What the drive or the other reader is called.
    title: String,
    /// What the owner of another reader compares before anyone is let in.
    sentence: String,
    /// It closes once the address is typed.
    only_address: bool,
    /// The list on show is this one of a server, and not its first.
    folder: Option<String>,
    /// What that is called.
    heading: String,
    above: Vec<Level>,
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

/// The address of a Calibre that someone meant. At home they seldom have `https`, and few people know of the port.
fn address(typed: &str, from: Origin) -> Option<String> {
    let typed = typed.trim();
    // Folders on a drive may have spaces in their names.
    let whole = if from != Origin::Calibre { typed.split('/').next().unwrap_or(typed) } else { typed };
    if typed.is_empty() || whole.contains(char::is_whitespace) {
        return None;
    }
    if typed.to_ascii_lowercase().starts_with("http://") || typed.to_ascii_lowercase().starts_with("https://") {
        return Some(typed.into());
    }
    let host = typed.split(['/', '?']).next().unwrap_or(typed);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let (name, port) = host.split_once(':').map_or((host, None), |(name, port)| (name, Some(port)));
    // Passwords for a drive or a server only go without `https` where it says so, or at home.
    let is_near = from == Origin::Calibre && port.is_some() || name.ends_with(".local") || !name.contains('.') || name.split('.').all(|part| part.parse::<u8>().is_ok());
    if !is_near {
        return Some(format!("https://{typed}"));
    }
    let end = typed.find(['/', '?']).unwrap_or(typed.len());
    let port = if port.is_some() || from != Origin::Calibre { "" } else { ":8080" };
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

    /// The same for a server.
    pub fn server(settings: &Settings) -> Self {
        Self { panel: Panel::Address, typed: settings.server.at.address.clone(), ..Self::empty(Origin::Server) }
    }

    fn empty(from: Origin) -> Self {
        Self {
            tools: None,
            from,
            title: String::new(),
            sentence: String::new(),
            only_address: false,
            folder: None,
            heading: String::new(),
            above: Vec::new(),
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
            Origin::Reader => Search::Reader { text, sort: settings.nearby.sort, descending: settings.nearby.descending },
            Origin::Server => Search::Server { text, server: settings.server.at.clone(), folder: self.folder.clone() },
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
        match self.from {
            Origin::Server => self.title = settings.server.title(),
            Origin::Reader if again => self.title = ANOTHER.into(),
            Origin::Reader => {}
            _ => self.title = settings.cloud.drive.title(),
        }
        if again {
            self.covers.retain(|_, cover| cover.is_some());
        }
        self.number += 1;
        self.entries.clear();
        (self.loaded, self.failed, self.next) = (false, None, None);
        (self.more, self.stuck, self.changed) = (false, false, false);
        self.list = List::default();
        let search = self.wanted(settings, again);
        self.asks.push(Ask::List { number: self.number, search, next: None });
    }

    /// The same from the first list, or from a search.
    fn start_over(&mut self, settings: &Settings) {
        (self.folder, self.heading) = (None, String::new());
        self.above.clear();
        self.start(settings);
    }

    /// Goes to a further list. What led there stays, so that going back takes no time.
    fn enter(&mut self, title: String, folder: String, settings: &Settings) {
        self.above.push(Level {
            title: std::mem::replace(&mut self.heading, title),
            folder: self.folder.replace(folder),
            entries: std::mem::take(&mut self.entries),
            next: self.next.take(),
            list: self.list,
        });
        self.start(settings);
    }

    fn leave(&mut self) -> bool {
        let Some(level) = self.above.pop() else { return false };
        self.number += 1;
        (self.heading, self.folder, self.entries, self.next, self.list) = (level.title, level.folder, level.entries, level.next, level.list);
        (self.loaded, self.failed, self.more, self.stuck) = (true, None, false, false);
        self.owned.clear();
        true
    }

    /// Takes in what the host has found. Returns whether the screen should be drawn again, or more.
    pub fn hear(&mut self, news: News) -> Wish {
        match news {
            News::Nearby { name, sentence } => (self.title, self.sentence) = (name, sentence),
            News::List { number, found } => {
                if number != self.number {
                    return Wish::Nothing;
                }
                self.more = false;
                self.sentence.clear();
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
            Origin::Server => return vec![missing(settings.server.missing)],
            Origin::Reader => return vec![missing(settings.nearby.missing)],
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
            (Origin::Cloud | Origin::Server | Origin::Reader, _) | (Origin::Calibre, 0) => {
                let missing = match self.from {
                    Origin::Cloud => &mut settings.cloud.missing,
                    Origin::Server => &mut settings.server.missing,
                    Origin::Reader => &mut settings.nearby.missing,
                    _ => &mut settings.own_calibre.missing,
                };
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
            Action::Close => return if self.leave() { Wish::Redraw } else { Wish::Close },
            Action::Quick => return Wish::Quick,
            // Nothing has been asked for yet.
            Action::Show(Panel::None) if self.number == 0 => return Wish::Close,
            Action::Show(panel) => {
                let drive = match self.from {
                    Origin::Cloud => Some(&settings.cloud.drive),
                    Origin::Server => Some(&settings.server.at),
                    _ => None,
                };
                self.typed = match (panel, drive) {
                    (Panel::Address, Some(drive)) => drive.address.clone(),
                    (Panel::Name, Some(drive)) => drive.name.clone(),
                    (Panel::Address, None) => settings.own_calibre.address.clone(),
                    (Panel::Name, None) => settings.own_calibre.name.clone(),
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
                        Panel::Address if self.from == Origin::Server => {
                            let Some(address) = address(&typed, self.from) else { return Wish::Redraw };
                            let server = &mut settings.server.at;
                            if server.address != address {
                                *server = CloudDrive { address, ..CloudDrive::default() };
                            }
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
                        Panel::Password if self.from == Origin::Server => (settings.server.at.name, settings.server.at.password) = (std::mem::take(&mut self.name), typed),
                        Panel::Password => (settings.own_calibre.name, settings.own_calibre.password) = (std::mem::take(&mut self.name), typed),
                        _ => self.query = typed.trim().into(),
                    }
                    self.panel = Panel::None;
                    self.start_over(settings);
                }
            }
            Action::LeaveSearch => {
                self.query.clear();
                self.start_over(settings);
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
                    Origin::Reader => {
                        let sort = CLOUD_SORTS[n].0;
                        settings.nearby.descending = matches!(sort, CloudSort::Recent | CloudSort::Size);
                        settings.nearby.sort = sort;
                    }
                    Origin::Gutenberg => settings.gutenberg.sort = FREE_SORTS[n].0,
                    // Its lists come as they are.
                    Origin::Server => return Wish::Nothing,
                }
                self.changed = true;
            }
            Action::Descending(descending) => {
                *match self.from {
                    Origin::Cloud => &mut settings.cloud.descending,
                    Origin::Reader => &mut settings.nearby.descending,
                    _ => &mut settings.own_calibre.descending,
                } = descending;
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
                    Origin::Reader => settings.nearby.missing = false,
                    Origin::Server => {
                        settings.server.missing = false;
                        return Wish::Redraw;
                    }
                }
                self.changed = true;
            }
            Action::Entry(index) => {
                let Some(entry) = self.entries.get(index).cloned() else { return Wish::Nothing };
                if let Some(folder) = entry.folder {
                    self.enter(entry.title, folder, settings);
                    return Wish::Redraw;
                }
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
                self.start_over(settings);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Status;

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
    fn lists_of_a_server_lead_to_others_and_back() {
        let mut settings = Settings::default();
        settings.server.at.address = "http://nas".into();
        let mut catalog = Catalog::new(Origin::Server, &settings);
        catalog.asks();
        let folder = |title: &str| Entry { folder: Some(format!("http://nas/{title}")), ..entry(title, "") };
        catalog.hear(News::List { number: 1, found: Ok(Feed { entries: vec![folder("Authors"), folder("New")], next: Some("more".into()), ..Feed::default() }) });
        let c = Canvas::new(1264, 1680, 300);
        let mut tap = |catalog: &mut Catalog, wanted: Action| {
            draw(catalog, &settings.clone(), &[]);
            let (place, _) = *catalog.touch.iter().rev().find(|(_, action)| *action == wanted).unwrap();
            let wish = catalog.input(&c, &mut settings, &[], Input::Tap { x: place.x + 5.0, y: place.y + 5.0 });
            (wish, catalog.asks())
        };
        let (_, asks) = tap(&mut catalog, Action::Entry(1));
        assert!(matches!(&asks[..], [Ask::List { number: 2, search: Search::Server { folder: Some(folder), .. }, next: None }] if folder == "http://nas/New"), "{asks:?}");
        assert_eq!(catalog.hear(News::List { number: 1, found: Ok(Feed::default()) }), Wish::Nothing, "the rest of the list before");
        catalog.hear(News::List { number: 2, found: Ok(feed(&["Emma"], None)) });
        assert_eq!(tap(&mut catalog, Action::Close), (Wish::Redraw, vec![]));
        assert_eq!((catalog.entries.len(), catalog.next.as_deref()), (2, Some("more")), "as it was");
        assert_eq!(tap(&mut catalog, Action::Close).0, Wish::Close);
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
