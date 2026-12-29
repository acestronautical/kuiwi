//! Books to download, from Project Gutenberg and someone's own Calibre.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use kuiwi_book::Page;

use crate::canvas::{Align, BLACK, Canvas, LIGHT, Rect, WHITE, bold, plain};
use crate::keyboard::{self, Key, Keyboard};
use crate::state::Settings;
use crate::widgets::{self, List, Scroll};
use crate::{BookInfo, Input, Status, Way, icons};

/// Stands for the address of someone's own Calibre, which is looked for each time.
pub const LIBRARY: &str = "calibre";
const GUTENBERG: &str = "https://www.gutenberg.org/ebooks.opds/";
const ABOUT_GUTENBERG: &str = "Project Gutenberg is a library of more than 75,000 free ebooks, made by volunteers since 1971. Most are older books that are no longer under copyright in the United States. Elsewhere, check the law where you live.";
/// Where everything below the title starts.
const TOP: f32 = 216.0;
const ROW: f32 = 117.0;
/// How much the search takes on the first page.
const SEARCH: f32 = 149.0;
/// Covers across, their size, and how far apart they are.
const ACROSS: usize = 4;
const COVER: (f32, f32) = (262.0, 404.0);
const GAP: f32 = 26.0;
const LEFT: f32 = 48.0;

/// A file of a book.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// As in "epub".
    pub kind: String,
    pub url: String,
    pub size: Option<u64>,
}

/// A book, or another list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub author: String,
    pub about: String,
    pub cover: Option<String>,
    /// The list it leads to. For a book without files, this says more about it.
    pub list: Option<String>,
    pub is_book: bool,
    /// The best first.
    pub files: Vec<Source>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    pub title: String,
    pub entries: Vec<Entry>,
    /// Where the list goes on.
    pub next: Option<String>,
    /// An address with `{searchTerms}` in it.
    pub search: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    List { url: String },
    /// Calibre, at the address that was typed, if any. The answer has `LIBRARY` as its address.
    Library { typed: Option<String> },
    Book { url: String },
    Cover { url: String, width: u32, height: u32 },
    Get { title: String, author: String, source: Source },
}

pub enum News {
    List { url: String, found: Result<Feed, String> },
    Book { url: String, found: Result<Entry, String> },
    Cover { url: String, cover: Option<Page> },
    /// In percent.
    Getting(u8),
    Got(Result<PathBuf, String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Nothing,
    Back,
    Close,
    Quick,
    /// Asks for the address of Calibre again.
    Address,
    Entry(usize),
    Search,
    Key(Key),
    StopTyping,
    Again,
    Scroll(Scroll),
    ScrollAbout(Scroll),
    CloseBook,
    By,
    Get,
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

struct Place {
    url: String,
    title: String,
    /// Nothing while it is on its way.
    feed: Option<Feed>,
    failed: Option<String>,
    list: List,
    /// The end of the list has been asked for.
    more: bool,
}

/// How a book on show is doing.
enum Getting {
    No,
    Percent(u8),
    Here(PathBuf),
    Failed(String),
}

struct Open {
    entry: Entry,
    /// More about it is on its way.
    waiting: bool,
    getting: Getting,
}

#[derive(Clone, Copy, PartialEq)]
enum Typing {
    Search,
    Address,
}

#[derive(Default)]
pub struct Catalog {
    /// It shows someone's own Calibre.
    own: bool,
    /// Only for a Calibre that is not found without.
    typed_address: Option<String>,
    /// Lists that lead to the one on show, which is last.
    places: Vec<Place>,
    covers: HashMap<String, Option<Page>>,
    asked: HashSet<String>,
    open: Option<Open>,
    typing: Option<Typing>,
    typed: String,
    keyboard: Keyboard,
    about: List,
    touch: Vec<(Rect, Action)>,
    asks: Vec<Ask>,
}

fn size(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB", bytes.div_ceil(1000)) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}

fn encode(text: &str) -> String {
    let safe = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte);
    text.trim().bytes().map(|byte| if safe(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

/// The address of a Calibre that someone meant. At home they seldom have `https`, and few people know of the port.
fn address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() || typed.contains(char::is_whitespace) {
        return None;
    }
    if typed.to_ascii_lowercase().starts_with("http://") || typed.to_ascii_lowercase().starts_with("https://") {
        return Some(typed.into());
    }
    let host = typed.split(['/', '?']).next().unwrap_or(typed);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let (name, port) = host.split_once(':').map_or((host, None), |(name, port)| (name, Some(port)));
    let is_near = port.is_some() || name.ends_with(".local") || !name.contains('.') || name.split('.').all(|part| part.parse::<u8>().is_ok());
    if !is_near {
        return Some(format!("https://{typed}"));
    }
    let end = typed.find(['/', '?']).unwrap_or(typed.len());
    let port = if port.is_some() { "" } else { ":8080" };
    Some(format!("http://{}{port}{}", &typed[..end], &typed[end..]))
}

fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect();
    words.sort();
    words
}

/// The same book in the library, if it is there.
fn owned<'a>(entry: &Entry, books: &'a [BookInfo]) -> Option<&'a BookInfo> {
    let (title, author) = (words(&entry.title), words(&entry.author));
    books.iter().find(|book| words(&book.title) == title && (author.is_empty() || words(&book.author).iter().any(|word| word.len() > 2 && author.contains(word))))
}

impl Catalog {
    pub fn gutenberg() -> Self {
        let mut catalog = Self::default();
        catalog.enter("Project Gutenberg".into(), GUTENBERG.into());
        catalog
    }

    /// The library in Calibre.
    pub fn calibre(settings: &Settings) -> Self {
        let mut catalog = Self { own: true, typed_address: address(&settings.calibre), ..Self::default() };
        catalog.enter("Calibre".into(), LIBRARY.into());
        catalog
    }

    fn ask(&mut self, url: String) {
        self.asks.push(if url == LIBRARY { Ask::Library { typed: self.typed_address.clone() } } else { Ask::List { url } });
    }

    /// What it wants to know, to be asked of the host.
    pub fn asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    fn enter(&mut self, title: String, url: String) {
        self.ask(url.clone());
        self.places.push(Place { url, title, feed: None, failed: None, list: List::default(), more: false });
    }

    /// Whether this is where it began, with the search in plain sight.
    fn is_first(&self) -> bool {
        self.places.len() == 1
    }

    fn feed(&self) -> Option<&Feed> {
        self.places.last()?.feed.as_ref()
    }

    /// The way to search, from the nearest list that has one.
    fn search(&self) -> Option<&str> {
        self.places.iter().rev().find_map(|place| place.feed.as_ref()?.search.as_deref())
    }

    /// Takes in what the host has found. Returns whether the screen should be drawn again, or more.
    pub fn hear(&mut self, news: News) -> Wish {
        match news {
            News::List { url, found } => {
                let Some(place) = self.places.last_mut() else { return Wish::Nothing };
                if let Some(feed) = place.feed.as_mut().filter(|feed| feed.next.as_ref() == Some(&url)) {
                    place.more = false;
                    // Without an answer, it just ends here.
                    let rest = found.unwrap_or_default();
                    feed.next = rest.next;
                    feed.entries.extend(rest.entries);
                } else if place.url == url && place.feed.is_none() {
                    match found {
                        Ok(feed) => place.feed = Some(feed),
                        Err(why) => place.failed = Some(why),
                    }
                } else {
                    return Wish::Nothing;
                }
            }
            News::Book { url, found } => {
                let Some(open) = self.open.as_mut().filter(|open| open.waiting && open.entry.list.as_ref() == Some(&url)) else { return Wish::Nothing };
                open.waiting = false;
                match found {
                    Ok(more) => (open.entry.files, open.entry.about) = (more.files, more.about),
                    Err(why) => open.getting = Getting::Failed(why),
                }
            }
            News::Cover { url, cover } => {
                self.covers.insert(url, cover);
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
        }
        Wish::Redraw
    }

    /// Whether something that is on the screen is still to come.
    pub fn is_busy(&self) -> bool {
        self.places.last().is_some_and(|place| place.feed.is_none() && place.failed.is_none())
            || self.open.as_ref().is_some_and(|open| open.waiting || matches!(open.getting, Getting::Percent(_)))
            || self.asked.iter().any(|url| !self.covers.contains_key(url))
    }

    fn turn(&mut self, forward: bool) -> Wish {
        if self.open.is_some() {
            return if self.about.scroll(Scroll::Page(forward), 0.0) { Wish::Redraw } else { Wish::Nothing };
        }
        let moved = self.typing.is_none() && self.places.last_mut().is_some_and(|place| place.list.scroll(Scroll::Page(forward), 0.0));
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
            Input::Swipe { way, .. } => return self.turn(matches!(way, Way::Up | Way::Left)),
            Input::Forward | Input::Scroll(true) => return self.turn(true),
            Input::Back | Input::Scroll(false) => return self.turn(false),
            Input::Key(key) if self.typing.is_some() => (Action::Key(key), 0.0),
            _ => return Wish::Nothing,
        };
        match action {
            Action::Nothing => return Wish::Nothing,
            Action::Close => return Wish::Close,
            Action::Quick => return Wish::Quick,
            Action::Back => {
                self.asked.clear();
                self.places.pop();
                if self.places.is_empty() {
                    return Wish::Close;
                }
            }
            Action::Search | Action::Address => {
                let is_search = action == Action::Search;
                self.typing = Some(if is_search { Typing::Search } else { Typing::Address });
                self.typed = if is_search { String::new() } else { settings.calibre.clone() };
                self.keyboard = Keyboard::default();
            }
            Action::StopTyping => self.typing = None,
            Action::Key(key) => {
                if self.keyboard.press(key, &mut self.typed) {
                    match self.typing {
                        Some(Typing::Search) if !self.typed.trim().is_empty() => {
                            let Some(url) = self.search().map(|search| search.replace("{searchTerms}", &encode(&self.typed))) else { return Wish::Nothing };
                            self.enter(self.typed.trim().into(), url);
                        }
                        Some(Typing::Address) => {
                            // Without one, it is looked for again.
                            settings.calibre = self.typed.trim().into();
                            *self = Self::calibre(settings);
                        }
                        _ => return Wish::Nothing,
                    }
                    self.typing = None;
                }
            }
            Action::Entry(index) => {
                let Some(entry) = self.feed().and_then(|feed| feed.entries.get(index)).cloned() else { return Wish::Nothing };
                match &entry.list {
                    Some(url) if !entry.is_book => self.enter(entry.title.clone(), url.clone()),
                    list => {
                        let waiting = entry.files.is_empty() && list.is_some();
                        if waiting && let Some(url) = list {
                            self.asks.push(Ask::Book { url: url.clone() });
                        }
                        self.about = List::default();
                        self.open = Some(Open { entry, waiting, getting: Getting::No });
                    }
                }
            }
            Action::Again => {
                if let Some(place) = self.places.last_mut() {
                    place.failed = None;
                    let url = place.url.clone();
                    self.ask(url);
                }
            }
            Action::Scroll(scroll) => {
                let moved = self.places.last_mut().is_some_and(|place| place.list.scroll(scroll, y));
                return if moved { Wish::Redraw } else { Wish::Nothing };
            }
            Action::ScrollAbout(scroll) => return if self.about.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
            Action::CloseBook => self.open = None,
            Action::By => {
                let author = self.open.as_ref().map(|open| open.entry.author.split(" & ").next().unwrap_or("").to_string()).unwrap_or_default();
                let Some(url) = self.search().map(|search| search.replace("{searchTerms}", &encode(&author))) else { return Wish::Nothing };
                self.open = None;
                self.enter(author, url);
            }
            Action::Get => {
                let Some(open) = &mut self.open else { return Wish::Nothing };
                match &open.getting {
                    Getting::Percent(_) => return Wish::Nothing,
                    Getting::Here(path) => return Wish::Read(path.clone()),
                    Getting::No | Getting::Failed(_) => {}
                }
                if let Some(book) = owned(&open.entry, books) {
                    return Wish::Read(book.path.clone());
                }
                if let Some(source) = open.entry.files.first() {
                    self.asks.push(Ask::Get { title: open.entry.title.clone(), author: open.entry.author.clone(), source: source.clone() });
                    open.getting = Getting::Percent(0);
                } else if let Some(url) = open.entry.list.clone().filter(|_| !open.waiting) {
                    (open.waiting, open.getting) = (true, Getting::No);
                    self.asks.push(Ask::Book { url });
                } else {
                    return Wish::Nothing;
                }
            }
        }
        Wish::Redraw
    }

    pub fn draw(&mut self, c: &mut Canvas, books: &[BookInfo], status: &Status) {
        let (w, h) = (c.width(), c.height());
        self.touch.clear();
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        if let Some(typing) = self.typing {
            return self.draw_typing(c, typing);
        }
        icons::back(c, 58.0, 158.0);
        self.touch.push((Rect::new(0.0, 97.0, 500.0, 115.0), Action::Back));
        let title = self.places.last().map(|place| place.title.clone()).unwrap_or_default();
        let title = c.fit(&title, bold(36.0), w - 137.0 - 260.0);
        c.text(137.0, 169.0, &title, bold(36.0), Align::Left);
        let on_top = self.is_first() && self.search().is_some();
        if !on_top && self.search().is_some() {
            icons::search(c, w - 160.0, 158.0, 40.0);
            self.touch.push((Rect::new(w - 220.0, 97.0, 100.0, 115.0), Action::Search));
        }
        icons::cross(c, w - 57.0, 158.0);
        self.touch.push((Rect::new(w - 115.0, 97.0, 115.0, 115.0), Action::Close));
        c.fill(Rect::new(0.0, 212.0, w, 4.0), LIGHT);

        match self.places.last() {
            None => {}
            Some(Place { failed: Some(why), .. }) => {
                let (lines, _) = c.paragraph(65.0, 330.0, w - 130.0, 50.0, 4, why, plain(36.0), None);
                let again = widgets::pill(c, 65.0, 330.0 + lines as f32 * 50.0, 44.0, "Try Again", None, true, true);
                self.touch.push((again, Action::Again));
                if self.own && self.is_first() {
                    let change = widgets::pill(c, again.x + again.w + 30.0, again.y, 44.0, "Type Its Address", None, false, true);
                    self.touch.push((change, Action::Address));
                }
            }
            Some(Place { feed: None, .. }) => {
                let text = if self.own && self.is_first() { "Looking for Calibre…" } else { "Loading…" };
                c.text(w / 2.0, 420.0, text, plain(38.0), Align::Center);
            }
            Some(Place { feed: Some(feed), .. }) if feed.entries.is_empty() => {
                c.text(w / 2.0, 420.0, "Nothing found.", plain(38.0), Align::Center);
            }
            Some(_) => self.draw_entries(c, if on_top { TOP + SEARCH } else { TOP }),
        }
        if on_top {
            let r = Rect::new(37.0, TOP + 25.0, w - 74.0, 99.0);
            c.panel(r, 49.0, 3.0, BLACK, WHITE);
            icons::search(c, 112.0, r.y + 49.0, 40.0);
            let hint = if self.own { "Search your library" } else { "Search Project Gutenberg" };
            c.text(162.0, r.y + 61.0, hint, bold(34.0), Align::Left);
            self.touch.push((r, Action::Search));
            if !self.own {
                let y = TOP + SEARCH + self.feed().map_or(0, |feed| feed.entries.len()) as f32 * ROW + 80.0;
                c.paragraph(65.0, y, w - 130.0, 48.0, 6, ABOUT_GUTENBERG, plain(33.0), None);
            }
        }
        self.draw_open(c, books);
    }

    fn draw_typing(&mut self, c: &mut Canvas, typing: Typing) {
        let hint = if typing == Typing::Search { "Search" } else { "Address" };
        let (_, go, close) = widgets::search_field(c, &self.typed, hint, true);
        self.touch.push((close, Action::StopTyping));
        self.touch.push((go, Action::Key(Key::Enter)));
        if typing == Typing::Address {
            let text = "In Calibre, choose Connect/share, then Start Content server. That menu then shows an address, such as 192.168.0.5. Type it here.";
            c.paragraph(65.0, 300.0, c.width() - 130.0, 46.0, 4, text, plain(31.0), None);
        }
        debug_assert!(keyboard::HEIGHT < c.height());
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(place, key)| (place, Action::Key(key))));
    }

    /// Books as covers, or else lists as rows. Where there are both, the books are what matters.
    fn draw_entries(&mut self, c: &mut Canvas, top: f32) {
        let (w, h) = (c.width(), c.height());
        let Some(place) = self.places.last_mut() else { return };
        let Some(feed) = &place.feed else { return };
        let books: Vec<usize> = (0..feed.entries.len()).filter(|index| feed.entries[*index].is_book).collect();
        if books.is_empty() {
            let rows = ((h - top - 20.0) / ROW) as usize;
            place.list.begin(rows, feed.entries.len());
            // Room for the scroll bar, if there will be one.
            let right = if feed.entries.len() > rows { w - 114.0 } else { w - 36.0 };
            for (n, (index, entry)) in feed.entries.iter().enumerate().skip(place.list.top).take(rows).enumerate() {
                let y = top + n as f32 * ROW;
                let name = c.fit(&entry.title, bold(33.0), right - 166.0);
                c.text(65.0, y + 70.0, &name, bold(33.0), Align::Left);
                icons::chevron(c, right - 50.0, y + ROW / 2.0, 20.0);
                c.fill(Rect::new(36.0, y + ROW - 1.0, right - 36.0, 2.0), LIGHT);
                self.touch.push((Rect::new(0.0, y, right, ROW), Action::Entry(index)));
            }
        } else {
            let across = (((w - LEFT - 100.0 + GAP) / (COVER.0 + GAP)) as usize).max(ACROSS);
            let rows = (((h - top - 24.0 + GAP) / (COVER.1 + GAP)) as usize).max(1);
            place.list.begin(rows, books.len().div_ceil(across));
            let (from, count) = (place.list.top * across, rows * across);
            let s = c.scale();
            for (n, index) in books.iter().skip(from).take(count).enumerate() {
                let entry = &feed.entries[*index];
                let r = Rect::new(LEFT + (n % across) as f32 * (COVER.0 + GAP), top + 24.0 + (n / across) as f32 * (COVER.1 + GAP), COVER.0, COVER.1);
                let cover = entry.cover.as_ref().and_then(|url| self.covers.get(url)?.as_ref());
                let info = BookInfo { title: entry.title.clone(), author: entry.author.clone(), ..BookInfo::default() };
                widgets::cover(c, &info, cover, r);
                self.touch.push((r, Action::Entry(*index)));
                if let Some(url) = &entry.cover
                    && !self.covers.contains_key(url)
                    && self.asked.insert(url.clone())
                {
                    self.asks.push(Ask::Cover { url: url.clone(), width: (COVER.0 * s) as u32, height: (COVER.1 * s) as u32 });
                }
            }
            // The rest of the list comes before anyone gets to the end of this.
            if !place.more
                && from + 2 * count >= books.len()
                && let Some(next) = &feed.next
            {
                place.more = true;
                self.asks.push(Ask::List { url: next.clone() });
            }
        }
        let bar = place.list.bar(c, w - 58.0, top + 40.0, h - top - 84.0);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
    }

    fn draw_open(&mut self, c: &mut Canvas, books: &[BookInfo]) {
        let Some(open) = &self.open else { return };
        let entry = &open.entry;
        let info = BookInfo { title: entry.title.clone(), author: entry.author.clone(), description: entry.about.clone(), ..BookInfo::default() };
        let action = match &open.getting {
            Getting::Percent(percent) => format!("Downloading… {percent}%"),
            Getting::Here(_) => "Read Now".into(),
            Getting::No | Getting::Failed(_) if owned(entry, books).is_some() => "In Your Library: Read Now".into(),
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
        let sheet = widgets::about(c, &info, cover, &[&action], &mut self.about);
        self.touch.push((Rect::new(0.0, 0.0, c.width(), sheet.frame.y), Action::CloseBook));
        self.touch.push((sheet.frame, Action::Nothing));
        self.touch.push((Rect { h: 100.0, ..sheet.frame }, Action::CloseBook));
        self.touch.extend(sheet.scroll.into_iter().map(|(place, scroll)| (place, Action::ScrollAbout(scroll))));
        self.touch.extend(sheet.author.map(|place| (place, Action::By)));
        self.touch.extend(sheet.actions.into_iter().map(|place| (place, Action::Get)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_completed_as_people_mean_them() {
        let is = |typed: &str, url: &str| assert_eq!(address(typed).as_deref(), Some(url));
        is("192.168.0.5:8080", "http://192.168.0.5:8080");
        is(" books.example.org/opds ", "https://books.example.org/opds");
        is("nas.local", "http://nas.local:8080");
        is("192.168.0.5", "http://192.168.0.5:8080");
        is("me:pw@192.168.0.5/opds", "http://me:pw@192.168.0.5:8080/opds");
        is("me:pw@192.168.0.5:8080", "http://me:pw@192.168.0.5:8080");
        is("HTTP://a.b", "HTTP://a.b");
        assert_eq!((address(""), address("two words")), (None, None));
    }

    #[test]
    fn calibre_is_looked_for_unless_its_address_was_typed() {
        let mut settings = Settings::default();
        let mut catalog = Catalog::calibre(&settings);
        assert_eq!(catalog.asks(), [Ask::Library { typed: None }]);
        catalog.hear(News::List { url: LIBRARY.into(), found: Err("Not found.".into()) });
        catalog.typing = Some(Typing::Address);
        let c = Canvas::new(1264, 1680, 300);
        for letter in "192.168.0.5".chars() {
            catalog.input(&c, &mut settings, &[], Input::Key(Key::Char(letter)));
        }
        catalog.input(&c, &mut settings, &[], Input::Key(Key::Enter));
        let asked = [Ask::Library { typed: Some("http://192.168.0.5:8080".into()) }];
        assert_eq!(catalog.asks(), asked);
        assert_eq!(Catalog::calibre(&settings).asks(), asked);
    }

    #[test]
    fn a_book_in_the_library_is_known_again() {
        let book = |title: &str, author: &str| BookInfo { title: title.into(), author: author.into(), ..BookInfo::default() };
        let books = [book("Dracula", "Stoker, Bram"), book("Emma", "Jane Austen")];
        let entry = |title: &str, author: &str| Entry { title: title.into(), author: author.into(), ..Entry::default() };
        assert!(owned(&entry("Dracula", "Bram Stoker"), &books).is_some());
        assert!(owned(&entry("Dracula", "Someone Else"), &books).is_none());
        assert!(owned(&entry("Dracula's Guest", "Bram Stoker"), &books).is_none());
    }

    #[test]
    fn a_list_goes_on_where_it_ended() {
        let mut catalog = Catalog::default();
        catalog.enter("A".into(), "a".into());
        let feed = |title: &str, next: Option<&str>| Feed { entries: vec![Entry { title: title.into(), ..Entry::default() }], next: next.map(str::to_string), ..Feed::default() };
        assert_eq!(catalog.hear(News::List { url: "other".into(), found: Ok(feed("x", None)) }), Wish::Nothing);
        assert_eq!(catalog.hear(News::List { url: "a".into(), found: Ok(feed("1", Some("b"))) }), Wish::Redraw);
        catalog.hear(News::List { url: "b".into(), found: Ok(feed("2", None)) });
        assert_eq!(catalog.feed().unwrap().entries.len(), 2);
        assert_eq!(catalog.feed().unwrap().next, None);
    }
}
