//! The web browser's screen. Another program loads the pages, and this shows the pictures it makes of them.

mod talk;

use kuiwi_book::Page;

pub use talk::{Ask, Look, News};

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, WHITE, bold, plain};
use crate::keyboard::{self, Key, Keyboard};
use crate::state::{Settings, Site, Web};
use crate::widgets::{self, List, Scroll};
use crate::{Input, Status, Way, icons};

/// How big text is, beside its usual size.
pub const SIZES: [f32; 7] = [0.75, 0.87, 1.0, 1.15, 1.35, 1.6, 2.0];
/// How wide a page is at the usual size, in CSS pixels for each inch of screen. Sites then look as they do on a phone.
const PER_INCH: f32 = 142.0;
/// Where pages start.
const TOP: f32 = 216.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panel {
    None,
    Menu,
    /// Typing an address or something to look for.
    Address,
    /// Typing in a field on the page.
    Field { field: u64, password: bool },
    /// Choosing one of a few things on the page.
    Choices { field: u64 },
    /// Whether to download a book.
    Offer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Nothing,
    Back,
    Close,
    Quick,
    Show(Panel),
    Stop,
    Key(Key),
    /// Puts what was typed in the field, without sending it.
    Done,
    Pick(usize),
    Save,
    Bookmark(usize),
    DeleteBookmark(usize),
    Scroll(Scroll),
    Reload,
    NewTab,
    Keep,
    Article,
    Pictures,
    Size(bool),
    Forget,
    /// On the page itself.
    Page,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Nothing,
    Redraw,
    Close,
    Quick,
    Ask(Ask),
    /// Ends whatever it is doing.
    Stop,
    Say(&'static str, String),
    /// A book has been downloaded, with this file name.
    Saved(String),
}

struct Shown {
    url: String,
    title: String,
    article: bool,
    y: f64,
    tall: f64,
    x: f64,
    wide: f64,
    picture: Page,
}

pub struct Browser {
    /// Pages to go back to, with how far down each was.
    before: Vec<(String, f64)>,
    shown: Option<Shown>,
    /// What it is waiting for, in words.
    loading: Option<String>,
    /// Going back, so the page being left is not one to go back to.
    returning: bool,
    /// The other program has nothing open, as it was stopped.
    stopped: bool,
    panel: Panel,
    typed: String,
    keyboard: Keyboard,
    choices: Vec<(String, bool)>,
    /// The name of a book that can be downloaded, and its size in bytes.
    offer: (String, Option<u64>),
    list: List,
    touch: Vec<(Rect, Action)>,
    look: Look,
    /// How the page on show was asked for.
    opened: Look,
    /// Whether a touch has gone to the page and is not answered yet.
    asked: bool,
}

fn bytes(size: u64) -> String {
    if size < 1_000_000 { format!("{} KB", size.div_ceil(1000)) } else { format!("{:.1} MB", size as f64 / 1e6) }
}

/// The part of an address that says whose site it is.
fn site(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b' ' => "+".into(),
            byte if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) => char::from(byte).to_string(),
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

/// Where to go for something someone typed: an address, or a search.
fn address(typed: &str) -> String {
    let typed = typed.trim();
    let lower = typed.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return typed.into();
    }
    let host = typed.split(['/', '?', '#', ':']).next().unwrap_or("");
    let is_site = !typed.contains(char::is_whitespace) && host.rsplit_once('.').is_some_and(|(name, end)| {
        !name.is_empty() && end.chars().all(char::is_alphanumeric) && (end.len() > 1)
    });
    // Computers at home, such as one that runs Calibre's server, seldom have certificates.
    let is_near = host.parse::<std::net::Ipv4Addr>().is_ok() || lower.starts_with("localhost") || host.ends_with(".local") || host.ends_with(".lan");
    if is_near {
        format!("http://{typed}")
    } else if is_site { format!("https://{typed}") } else { format!("https://html.duckduckgo.com/html/?q={}", encode(typed)) }
}

impl Browser {
    pub fn new() -> Self {
        Self {
            before: Vec::new(),
            shown: None,
            loading: None,
            returning: false,
            stopped: false,
            panel: Panel::None,
            typed: String::new(),
            keyboard: Keyboard::default(),
            choices: Vec::new(),
            offer: (String::new(), None),
            list: List::default(),
            touch: Vec::new(),
            look: Look::default(),
            opened: Look::default(),
            asked: false,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.loading.is_some() || self.asked
    }

    /// Whether there is only a page on the screen.
    pub fn shows_page(&self) -> bool {
        self.panel == Panel::None && self.shown.is_some()
    }

    fn go(&mut self, url: &str, y: f64, back: bool) -> Wish {
        self.panel = Panel::None;
        self.loading = Some(format!("Opening {}…", site(url)));
        self.returning = back;
        self.stopped = false;
        self.opened = self.look.clone();
        Wish::Ask(Ask::Open { url: url.into(), look: self.look.clone(), y, back })
    }

    /// Opens the same page again, as its look has changed or it may have.
    fn again(&mut self) -> Wish {
        let Some((url, y)) = self.shown.as_ref().map(|shown| (shown.url.clone(), if shown.article { 0.0 } else { shown.y })) else {
            self.panel = Panel::None;
            return Wish::Redraw;
        };
        self.go(&url, y, true)
    }

    fn ask(&mut self, ask: Ask) -> Wish {
        if self.is_busy() {
            return Wish::Nothing;
        }
        if self.stopped {
            return self.again();
        }
        self.asked = true;
        Wish::Ask(ask)
    }

    pub fn hear(&mut self, news: News) -> Wish {
        self.asked &= matches!(news, News::Saving { .. });
        match news {
            News::Loading { url } => self.loading = Some(format!("Opening {}…", site(&url))),
            News::Saving { name, percent } => {
                let percent = percent.map(|percent| format!("{percent}% of ")).unwrap_or_default();
                self.loading = Some(format!("Saving {percent}{name}…"));
            }
            News::Page { url, title, new, article, y, tall, x, wide, width, height, picture } => {
                self.loading = None;
                if new
                    && !std::mem::take(&mut self.returning)
                    && let Some(old) = &self.shown
                    && old.url != url
                {
                    self.before.push((old.url.clone(), if old.article { 0.0 } else { old.y }));
                }
                if picture.len() == width as usize * height as usize {
                    self.shown = Some(Shown { url, title, article, y, tall, x, wide, picture: Page { width, height, gray: picture, cover: true } });
                }
            }
            News::Field { field, text, password } => {
                self.typed = text;
                self.keyboard = Keyboard::default();
                self.panel = Panel::Field { field, password };
            }
            News::Choices { field, choices } => {
                self.list = List { top: choices.iter().position(|(_, on)| *on).unwrap_or(0), ..List::default() };
                self.choices = choices;
                self.panel = Panel::Choices { field };
            }
            News::Offer { name, size } => {
                self.loading = None;
                self.returning = false;
                self.offer = (name, size);
                self.panel = Panel::Offer;
            }
            News::Saved { name } => {
                self.loading = None;
                return Wish::Saved(name);
            }
            News::Failed { why } => {
                self.loading = None;
                return Wish::Say("That didn’t work", why);
            }
            News::Gone => {
                self.loading = None;
                self.stopped = true;
                return Wish::Say("The page stopped", "It may need too much memory. Try Reading View, or hide pictures.".into());
            }
            News::Nothing => return Wish::Nothing,
        }
        Wish::Redraw
    }

    /// How a page fits this screen.
    fn fit(&mut self, c: &Canvas, web: &Web) {
        let (w, h) = c.size();
        let size = SIZES[web.size.min(SIZES.len() - 1)];
        let top = (TOP * c.scale()).round() as u32;
        self.look = Look { width: w, height: h.saturating_sub(top), css_width: (c.width() / 300.0 * PER_INCH / size).round(), pictures: web.pictures };
    }

    pub fn input(&mut self, c: &Canvas, settings: &mut Settings, input: Input) -> Wish {
        let s = c.scale();
        self.fit(c, &settings.web);
        let typing = matches!(self.panel, Panel::Address | Panel::Field { .. });
        let on_page = self.shows_page();
        let (action, x, y) = match input {
            Input::Tap { x, y } => (widgets::hit(&self.touch, x / s, y / s).unwrap_or(Action::Nothing), x, y),
            Input::Key(key) if typing => (Action::Key(key), 0.0, 0.0),
            Input::Swipe { way: Way::Down, from, .. } if from.1 / s < 100.0 => return Wish::Quick,
            Input::Swipe { from, to, .. } | Input::Move { from, to } if !on_page => match widgets::hit(&self.touch, from.0 / s, from.1 / s) {
                Some(action @ Action::Scroll(Scroll::To(..))) => (action, to.0, to.1),
                _ => match input {
                    Input::Swipe { way, .. } => (Action::Scroll(Scroll::Page(matches!(way, Way::Up | Way::Left))), 0.0, 0.0),
                    _ => return Wish::Nothing,
                },
            },
            Input::Swipe { way: Way::Left | Way::Right, from, to } => {
                let top = (TOP * s).round();
                return self.ask(Ask::Side { x: from.0, y: (from.1 - top).max(0.0), by: f64::from(from.0 - to.0) });
            }
            Input::Swipe { way, .. } => return self.ask(Ask::Turn { forward: way == Way::Up }),
            Input::Forward | Input::Back | Input::Scroll(_) => {
                let forward = matches!(input, Input::Forward | Input::Scroll(true));
                if on_page {
                    return self.ask(Ask::Turn { forward });
                }
                (Action::Scroll(Scroll::Page(forward)), 0.0, 0.0)
            }
            _ => return Wish::Nothing,
        };
        self.act(settings, action, (x, y), s)
    }

    fn act(&mut self, settings: &mut Settings, action: Action, (x, y): (f32, f32), s: f32) -> Wish {
        let web = &mut settings.web;
        match action {
            Action::Nothing => return Wish::Nothing,
            Action::Page => {
                let top = (TOP * s).round();
                return self.ask(Ask::Tap { x, y: y - top });
            }
            Action::Close => return Wish::Close,
            Action::Quick => return Wish::Quick,
            Action::Back => {
                if self.panel != Panel::None {
                    return self.act(settings, Action::Show(Panel::None), (x, y), s);
                } else if self.loading.is_some() {
                    return self.act(settings, Action::Stop, (x, y), s);
                } else if let Some((url, y)) = self.before.pop() {
                    return self.go(&url, y, true);
                } else if self.shown.take().is_none() {
                    return Wish::Close;
                }
            }
            Action::Stop => {
                self.loading = None;
                self.asked = false;
                self.stopped = true;
                return Wish::Stop;
            }
            Action::Show(panel) => {
                if panel == Panel::Address {
                    self.typed = String::new();
                    self.keyboard = Keyboard::default();
                }
                self.panel = panel;
                if panel == Panel::None && self.shown.is_some() && self.opened != self.look {
                    return self.again();
                }
            }
            Action::Key(key) => {
                if self.keyboard.press(key, &mut self.typed) {
                    return self.enter();
                }
            }
            Action::Done => {
                let Panel::Field { field, .. } = self.panel else { return Wish::Nothing };
                self.panel = Panel::None;
                return self.ask(Ask::Type { field, text: self.typed.clone(), enter: false });
            }
            Action::Pick(choice) => {
                let Panel::Choices { field } = self.panel else { return Wish::Nothing };
                self.panel = Panel::None;
                return self.ask(Ask::Pick { field, choice });
            }
            Action::Save => {
                self.panel = Panel::None;
                self.loading = Some(format!("Saving {}…", self.offer.0));
                return Wish::Ask(Ask::Save);
            }
            Action::Bookmark(n) => {
                let Some(url) = web.bookmarks.get(n).map(|site| site.url.clone()) else { return Wish::Nothing };
                return self.go(&url, 0.0, false);
            }
            Action::DeleteBookmark(n) => {
                if n < web.bookmarks.len() {
                    web.bookmarks.remove(n);
                }
            }
            Action::Scroll(scroll) => return if self.list.scroll(scroll, y / s) { Wish::Redraw } else { Wish::Nothing },
            Action::NewTab => {
                self.panel = Panel::None;
                if let Some(old) = self.shown.take() {
                    self.before.push((old.url, old.y));
                }
                self.list = List::default();
            }
            Action::Reload => {
                let Some((url, y)) = self.shown.as_ref().map(|shown| (shown.url.clone(), shown.y)) else { return Wish::Nothing };
                return self.go(&url, y, false);
            }
            Action::Keep => {
                self.panel = Panel::None;
                let Some(shown) = &self.shown else { return Wish::Nothing };
                match web.bookmarks.iter().position(|site| site.url == shown.url) {
                    Some(n) => drop(web.bookmarks.remove(n)),
                    None => web.bookmarks.push(Site { name: shown.title.trim().into(), url: shown.url.clone() }),
                }
            }
            Action::Article => {
                self.panel = Panel::None;
                let on = self.shown.as_ref().is_some_and(|shown| !shown.article);
                return self.ask(Ask::Article { on });
            }
            Action::Pictures | Action::Size(_) => {
                match action {
                    Action::Size(true) => web.size = (web.size + 1).min(SIZES.len() - 1),
                    Action::Size(false) => web.size = web.size.saturating_sub(1),
                    _ => web.pictures = !web.pictures,
                }
                // The page is opened again when the menu closes.
            }
            Action::Forget => {
                self.panel = Panel::None;
                (self.before, self.shown) = (Vec::new(), None);
                return Wish::Ask(Ask::Forget);
            }
        }
        Wish::Redraw
    }

    /// Goes to what was typed, or sends it to the page.
    fn enter(&mut self) -> Wish {
        match self.panel {
            Panel::Address if self.typed.trim().is_empty() => Wish::Nothing,
            Panel::Address => {
                let url = address(&self.typed);
                self.go(&url, 0.0, false)
            }
            Panel::Field { field, .. } => {
                self.panel = Panel::None;
                self.ask(Ask::Type { field, text: self.typed.clone(), enter: true })
            }
            _ => Wish::Nothing,
        }
    }
}

impl Default for Browser {
    fn default() -> Self {
        Self::new()
    }
}

impl Browser {
    pub fn draw(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        self.fit(c, &settings.web);
        self.touch.clear();
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        match &self.shown {
            Some(shown) => {
                c.place(&shown.picture, 0.0, TOP);
                self.touch.push((Rect::new(0.0, TOP, w, h - TOP), Action::Page));
            }
            None => self.draw_bookmarks(c, &settings.web),
        }
        c.fill(Rect::new(0.0, 0.0, w, TOP), WHITE);
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        self.draw_bar(c);
        match self.panel {
            Panel::None => {}
            Panel::Menu => self.draw_menu(c, &settings.web),
            Panel::Address => {
                let (_, go, close) = widgets::search_field(c, &self.typed, "Search or enter an address", true);
                self.touch.push((go, Action::Key(Key::Enter)));
                self.touch.push((close, Action::Show(Panel::None)));
                self.draw_keys(c);
            }
            Panel::Field { password, .. } => self.draw_field(c, password),
            Panel::Choices { .. } => self.draw_choices(c),
            Panel::Offer => {
                let (name, size) = &self.offer;
                let size = size.map(|size| format!(" ({})", bytes(size))).unwrap_or_default();
                let text = format!("{name}{size} will be added to your library.");
                let (r, places) = widgets::dialog(c, "Download this book?", &text, &["CANCEL", "DOWNLOAD"]);
                self.cover(c, r, Action::Show(Panel::None));
                self.touch.extend(places.into_iter().zip([Action::Show(Panel::None), Action::Save]));
            }
        }
    }

    fn draw_bar(&mut self, c: &mut Canvas) {
        let w = c.width();
        if self.panel == Panel::Address {
            // The field for typing goes here.
            c.fill(Rect::new(0.0, TOP - 4.0, w, 4.0), LIGHT);
            return;
        }
        icons::back(c, 58.0, 158.0);
        self.touch.push((Rect::new(0.0, 97.0, 112.0, 115.0), Action::Back));
        let field = Rect::new(116.0, 109.0, w - 341.0, 99.0);
        c.panel(field, 49.0, 2.0, BLACK, WHITE);
        self.touch.push((field, Action::Show(Panel::Address)));
        let (left, wide) = (field.x + 50.0, field.w - 100.0);
        if let Some(loading) = &self.loading {
            let text = c.fit(loading, plain(33.0), wide - 60.0);
            c.text(left, 170.0, &text, plain(33.0), Align::Left);
            let x = field.x + field.w - 56.0;
            icons::cross(c, x, 158.0);
            self.touch.push((Rect::new(x - 60.0, 100.0, 116.0, 115.0), Action::Stop));
        } else if let Some(shown) = &self.shown {
            let name = c.fit(site(&shown.url), bold(33.0), wide);
            let taken = c.text(left, 170.0, &name, bold(33.0), Align::Left) + 26.0;
            if wide - taken > 120.0 {
                let title = c.fit(shown.title.trim(), plain(29.0), wide - taken);
                c.text(left + taken, 169.0, &title, plain(29.0), Align::Left);
            }
        } else {
            c.text(left, 170.0, "Search or enter an address", crate::canvas::Type { gray: GRAY, ..plain(33.0) }, Align::Left);
        }
        icons::dots(c, w - 164.0, 158.0);
        self.touch.push((Rect::new(w - 222.0, 97.0, 108.0, 115.0), Action::Show(Panel::Menu)));
        icons::cross(c, w - 58.0, 158.0);
        self.touch.push((Rect::new(w - 114.0, 97.0, 114.0, 115.0), Action::Close));

        // How far down the page this is.
        c.fill(Rect::new(0.0, TOP - 4.0, w, 4.0), LIGHT);
        if let Some(shown) = &self.shown {
            let height = f64::from(shown.picture.height);
            if shown.tall > height + 1.0 {
                let part = |y: f64| (y / shown.tall).clamp(0.0, 1.0) as f32 * w;
                let (from, to) = (part(shown.y), part(shown.y + height));
                c.fill(Rect::new(from, TOP - 6.0, (to - from).max(8.0), 6.0), BLACK);
            }
            let width = f64::from(shown.picture.width);
            if shown.wide > width + 1.0 {
                let part = |x: f64| (x / shown.wide).clamp(0.0, 1.0) as f32 * w;
                let (from, to, bottom) = (part(shown.x), part(shown.x + width), c.height());
                c.fill(Rect::new(0.0, bottom - 10.0, w, 10.0), WHITE);
                c.fill(Rect::new(0.0, bottom - 4.0, w, 4.0), LIGHT);
                c.fill(Rect::new(from, bottom - 6.0, to - from, 6.0), BLACK);
            }
        }
    }

    /// A new tab.
    fn draw_bookmarks(&mut self, c: &mut Canvas, web: &Web) {
        const ROW: f32 = 136.0;
        let (w, h) = (c.width(), c.height());
        c.text(37.0, TOP + 90.0, "Bookmarks", bold(38.0), Align::Left);
        let top = TOP + 130.0;
        if web.bookmarks.is_empty() {
            c.text(37.0, top + 50.0, "Open a page, then choose Add Bookmark from the menu.", plain(31.0), Align::Left);
        }
        let fits = ((h - top - 30.0) / ROW) as usize;
        self.list.begin(fits, web.bookmarks.len());
        let bar = self.list.bar(c, w - 58.0, top + 20.0, ROW * fits as f32 - 40.0);
        let right = if bar.is_empty() { w } else { w - 110.0 };
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
        for (row, (n, mark)) in web.bookmarks.iter().enumerate().skip(self.list.top).take(fits).enumerate() {
            let y = top + ROW * row as f32;
            c.fill(Rect::new(37.0, y - 2.0, right - 74.0, 2.0), LIGHT);
            icons::globe(c, 75.0, y + ROW / 2.0, BLACK);
            let name = c.fit(&mark.name, bold(34.0), right - 330.0);
            c.text(130.0, y + 58.0, &name, bold(34.0), Align::Left);
            let host = c.fit(site(&mark.url), plain(27.0), right - 330.0);
            c.text(130.0, y + 102.0, &host, plain(27.0), Align::Left);
            icons::bin(c, right - 85.0, y + ROW / 2.0);
            self.touch.push((Rect::new(0.0, y, right - 170.0, ROW), Action::Bookmark(n)));
            self.touch.push((Rect::new(right - 170.0, y, 170.0, ROW), Action::DeleteBookmark(n)));
        }
    }

    fn draw_menu(&mut self, c: &mut Canvas, web: &Web) {
        let mut items = Vec::new();
        if let Some(shown) = &self.shown {
            let kept = web.bookmarks.iter().any(|site| site.url == shown.url);
            items.push(("New Tab", Action::NewTab));
            items.push(("Reload", Action::Reload));
            items.push((if kept { "Remove Bookmark" } else { "Add Bookmark" }, Action::Keep));
            items.push((if shown.article { "Whole Page" } else { "Reading View" }, Action::Article));
        }
        items.push((if web.pictures { "Hide Pictures" } else { "Show Pictures" }, Action::Pictures));
        if web.size + 1 < SIZES.len() {
            items.push(("Larger Text", Action::Size(true)));
        }
        if web.size > 0 {
            items.push(("Smaller Text", Action::Size(false)));
        }
        items.push(("Clear Browsing Data", Action::Forget));
        let names: Vec<&str> = items.iter().map(|(name, _)| *name).collect();
        let (r, places) = widgets::menu(c, c.width() - 37.0, TOP + 6.0, &names);
        self.cover(c, r, Action::Show(Panel::None));
        self.touch.extend(places.into_iter().zip(items.into_iter().map(|(_, action)| action)));
    }

    /// Touches outside a window do `outside`, and touches on its empty parts do nothing.
    fn cover(&mut self, c: &Canvas, window: Rect, outside: Action) {
        self.touch.push((Rect::new(0.0, 0.0, c.width(), c.height()), outside));
        self.touch.push((window, Action::Nothing));
    }

    fn draw_keys(&mut self, c: &mut Canvas) {
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(place, key)| (place, Action::Key(key))));
    }

    /// What is being typed, just above the keyboard.
    fn draw_field(&mut self, c: &mut Canvas, password: bool) {
        let (w, h) = (c.width(), c.height());
        let top = h - keyboard::HEIGHT - 150.0;
        let window = Rect::new(0.0, top, w, h - top);
        self.cover(c, window, Action::Done);
        c.fill(window, WHITE);
        c.fill(Rect::new(0.0, top, w, 8.0), BLACK);
        let field = Rect::new(37.0, top + 32.0, w - 260.0, 90.0);
        c.panel(field, 8.0, 5.0, BLACK, WHITE);
        let text = if password { "•".repeat(self.typed.chars().count()) } else { self.typed.clone() };
        // The end matters most while typing.
        let mut start = 0;
        while c.text_width(&text[start..], plain(36.0)) > field.w - 60.0 {
            start += text[start..].chars().next().map_or(1, char::len_utf8);
        }
        let end = c.text(field.x + 26.0, field.y + 58.0, &text[start..], plain(36.0), Align::Left);
        c.fill(Rect::new(field.x + 30.0 + end, field.y + 22.0, 3.0, 46.0), BLACK);
        c.text(w - 112.0, top + 90.0, "DONE", bold(34.0), Align::Center);
        self.touch.push((Rect::new(w - 220.0, top + 10.0, 220.0, 135.0), Action::Done));
        self.draw_keys(c);
    }

    fn draw_choices(&mut self, c: &mut Canvas) {
        const ROW: f32 = 105.0;
        const HEAD: f32 = 90.0;
        let (w, h) = (c.width(), c.height());
        let fits = self.choices.len().min(((h * 0.7) / ROW) as usize);
        let height = HEAD + ROW * fits as f32;
        let top = widgets::sheet(c, height);
        self.cover(c, Rect::new(0.0, top, w, height), Action::Show(Panel::None));
        self.list.begin(fits, self.choices.len());
        for (row, (n, (name, on))) in self.choices.iter().enumerate().skip(self.list.top).take(fits).enumerate() {
            let y = top + HEAD + ROW * row as f32;
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), LIGHT);
            icons::radio(c, 75.0, y + ROW / 2.0, *on);
            let name = c.fit(name, plain(34.0), w - 280.0);
            c.text(130.0, y + 64.0, &name, plain(34.0), Align::Left);
            self.touch.push((Rect::new(0.0, y, w, ROW), Action::Pick(n)));
        }
        let bar = self.list.bar(c, w - 58.0, top + HEAD + 10.0, ROW * fits as f32 - 20.0);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Ask, Browser, News, Panel, Wish, address, site};
    use crate::state::Settings;

    #[test]
    fn typing_leads_to_a_site_or_a_search() {
        for (typed, url) in [
            ("gutenberg.org", "https://gutenberg.org"),
            (" bbc.co.uk/news?x=1 ", "https://bbc.co.uk/news?x=1"),
            ("http://old.example", "http://old.example"),
            ("192.168.1.20:8080", "http://192.168.1.20:8080"),
            ("mr. darcy", "https://html.duckduckgo.com/html/?q=mr.+darcy"),
            ("kiwi", "https://html.duckduckgo.com/html/?q=kiwi"),
        ] {
            assert_eq!(address(typed), url);
        }
        assert_eq!(site("https://www.gutenberg.org/ebooks/1342"), "gutenberg.org");
    }

    fn page(url: &str, new: bool, y: f64) -> News {
        News::Page { url: url.into(), title: "T".into(), new, article: false, y, tall: 900.0, x: 0.0, wide: 1.0, width: 1, height: 1, picture: vec![0] }
    }

    #[test]
    fn going_back_returns_to_each_page_where_it_was() {
        let (mut browser, mut settings) = (Browser::new(), Settings::default());
        browser.hear(page("https://a.test/", true, 0.0));
        browser.hear(page("https://a.test/", false, 300.0));
        browser.hear(page("https://b.test/", true, 0.0));
        let mut back = |browser: &mut Browser| browser.act(&mut settings, Action::Back, (0.0, 0.0), 1.0);
        let Wish::Ask(Ask::Open { url, y, back: true, .. }) = back(&mut browser) else { panic!() };
        assert_eq!((url.as_str(), y), ("https://a.test/", 300.0));
        browser.hear(page("https://a.test/", true, 300.0));
        assert_eq!(back(&mut browser), Wish::Redraw, "to the bookmarks");
        assert_eq!(back(&mut browser), Wish::Close);
    }

    #[test]
    fn a_page_that_was_stopped_is_opened_again_when_touched() {
        let (mut browser, mut settings) = (Browser::new(), Settings::default());
        browser.hear(page("https://a.test/", true, 0.0));
        assert_eq!(browser.act(&mut settings, Action::Stop, (0.0, 0.0), 1.0), Wish::Stop);
        assert!(matches!(browser.ask(Ask::Turn { forward: true }), Wish::Ask(Ask::Open { .. })));
        assert!(browser.is_busy() && browser.ask(Ask::Turn { forward: true }) == Wish::Nothing);
    }

    #[test]
    fn a_book_is_only_downloaded_when_asked_for() {
        let (mut browser, mut settings) = (Browser::new(), Settings::default());
        browser.hear(page("https://a.test/", true, 0.0));
        let offer = News::Offer { name: "Emma.epub".into(), size: Some(430_000) };
        browser.hear(offer.clone());
        assert_eq!(browser.act(&mut settings, Action::Show(Panel::None), (0.0, 0.0), 1.0), Wish::Redraw);
        browser.hear(offer);
        assert_eq!(browser.act(&mut settings, Action::Save, (0.0, 0.0), 1.0), Wish::Ask(Ask::Save));
        assert!(browser.is_busy());
        assert!(matches!(browser.hear(News::Saved { name: "Emma.epub".into() }), Wish::Saved(_)));
    }

    #[test]
    fn a_field_on_the_page_gets_what_is_typed() {
        let (mut browser, mut settings) = (Browser::new(), Settings::default());
        browser.hear(page("https://a.test/", true, 0.0));
        browser.hear(News::Field { field: 7, text: "k".into(), password: false });
        assert_eq!(browser.panel, Panel::Field { field: 7, password: false });
        browser.act(&mut settings, Action::Key(crate::Key::Char('i')), (0.0, 0.0), 1.0);
        let sent = browser.act(&mut settings, Action::Key(crate::Key::Enter), (0.0, 0.0), 1.0);
        assert_eq!(sent, Wish::Ask(Ask::Type { field: 7, text: "ki".into(), enter: true }));
    }
}
