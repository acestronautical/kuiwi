//! The reading screen: the page, and the menus over it.

use std::{collections::BTreeMap, time::Instant};

use anyhow::Result;
use kuiwi_book::{Book, Chapter, FONT_SIZES, Family, Margins, Page, PageStyle, Spacing};

use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, Type, WHITE, bold, plain};
use crate::{Input, Outcome, Status, Way, icons};

const TABS: [(Tab, &str); 4] = [(Tab::Themes, "Themes"), (Tab::Font, "Font"), (Tab::Layout, "Layout"), (Tab::More, "More")];
/// Name, font size, spacing and margins.
const THEMES: [(&str, usize, Spacing, Margins); 3] = [
    ("Compact", 2, Spacing::Tight, Margins::Narrow),
    ("Standard", 4, Spacing::Normal, Margins::Narrow),
    ("Large", 7, Spacing::Normal, Margins::Narrow),
];
const CONTENTS_ROW: f32 = 131.0;
/// Turns to watch before saying how long the rest will take.
const TURNS_TO_LEARN: u32 = 3;
const LEARNING: &str = "Learning reading speed…";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Themes,
    Font,
    Layout,
    More,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    #[default]
    Page,
    TimeInChapter,
    TimeInBook,
    Nothing,
}

const PROGRESS: [(Progress, &str); 4] = [
    (Progress::Page, "Page in book"),
    (Progress::TimeInChapter, "Time left in chapter"),
    (Progress::TimeInBook, "Time left in book"),
    (Progress::Nothing, "None"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panel {
    None,
    Menu,
    /// Looking at another page without leaving this one.
    Flip { page: usize },
    /// Nine pages at once, from `top`.
    Grid { top: usize },
    Contents { top: usize },
    Aa(Tab),
    Fonts,
    Progress,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    /// Swallows taps on a panel's empty parts.
    Nothing,
    Library,
    Open(Panel),
    GoTo(usize),
    FlipTo(usize),
    /// Along the slider: where it starts, and its length.
    Slide(f32, f32),
    Size(usize),
    Family(usize),
    Theme(usize),
    Margins(Margins),
    Spacing(Spacing),
    Justify(bool),
    Progress(Progress),
    Clock,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReaderSettings {
    pub progress: Progress,
    pub clock: bool,
}

pub struct Reader {
    book: Book,
    title: String,
    families: Vec<Family>,
    chapters: Vec<Chapter>,
    page: usize,
    shown: Page,
    /// The next page, drawn while nothing else is happening.
    ahead: Option<(usize, Page)>,
    preview: Option<(usize, Page)>,
    /// Small pages for the grid, drawn one at a time so that slow Kindles stay responsive.
    small: BTreeMap<usize, Page>,
    small_size: (usize, usize),
    panel: Panel,
    touch: Vec<(Rect, Action)>,
    settings: ReaderSettings,
    /// Learned from page turns, for the time left.
    seconds_per_page: f32,
    turns_seen: u32,
    turned: Instant,
}

fn minutes(seconds: f32) -> String {
    let minutes = (seconds / 60.0).round().max(1.0) as u32;
    let count = |n: u32, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    match (minutes / 60, minutes % 60) {
        (0, m) => count(m, "min"),
        (h, 0) => count(h, "hr"),
        (h, m) => format!("{} {}", count(h, "hr"), count(m, "min")),
    }
}

impl Reader {
    /// `families` must include the book's reading font.
    pub fn new(mut book: Book, families: Vec<Family>, settings: ReaderSettings) -> Result<Self> {
        let shown = book.draw(1)?;
        Ok(Self {
            title: book.title().unwrap_or_else(|| "Untitled".into()),
            chapters: book.chapters(),
            book,
            families,
            page: 1,
            shown,
            ahead: None,
            preview: None,
            small: BTreeMap::new(),
            small_size: (1, 1),
            panel: Panel::None,
            touch: Vec::new(),
            settings,
            seconds_per_page: 60.0,
            turns_seen: 0,
            turned: Instant::now(),
        })
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn go_to(&mut self, page: usize) -> Result<()> {
        let page = page.clamp(1, self.book.pages().max(1));
        self.shown = match self.ahead.take() {
            Some((ready, drawn)) if ready == page => drawn,
            _ => self.book.draw(page)?,
        };
        self.page = page;
        self.turned = Instant::now();
        // Going there may have laid out more of the book, which moves later chapters.
        self.chapters = self.book.chapters();
        Ok(())
    }

    /// Work for quiet moments. Returns whether the screen should be drawn again.
    pub fn idle(&mut self) -> Result<bool> {
        if let Some(page) = self.book.catch_up(self.page)? {
            self.page = page;
            self.chapters = self.book.chapters();
            self.forget_drawn();
            // Page numbers settle quietly under a plain page, and at once where they are the point.
            return Ok(self.panel != Panel::None || self.settings.progress == Progress::Page);
        }
        if let Panel::Grid { top } = self.panel {
            let last = (top + 8).min(self.book.pages());
            if let Some(page) = (top..=last).find(|page| !self.small.contains_key(page)) {
                let drawn = self.book.draw(page)?;
                let (w, h) = self.small_size;
                self.small.insert(page, Canvas::shrink(&drawn, w, h));
                // A row at a time, as each redraw makes an e-ink screen flicker.
                return Ok((page - top) % 3 == 2 || page == last);
            }
        }
        let next = self.page + 1;
        if self.panel == Panel::None && next <= self.book.pages() && self.ahead.as_ref().is_none_or(|(page, _)| *page != next) {
            self.ahead = Some((next, self.book.draw(next)?));
            self.chapters = self.book.chapters();
        }
        Ok(false)
    }

    /// Whether page numbers are final and nothing on the screen is still to be drawn.
    pub fn settled(&self) -> bool {
        let drawn = match self.panel {
            Panel::Grid { top } => (top..=(top + 8).min(self.book.pages())).all(|page| self.small.contains_key(&page)),
            _ => true,
        };
        drawn && self.book.is_laid_out()
    }

    pub fn find(&self, text: &str) -> Result<Option<usize>> {
        Ok(self.book.find(text)?.first().copied())
    }

    fn forget_drawn(&mut self) {
        self.ahead = None;
        self.preview = None;
        self.small.clear();
    }

    fn turn(&mut self, forward: bool) -> Result<Outcome> {
        let to = if forward { self.page + 1 } else { self.page.saturating_sub(1) };
        if to < 1 || to > self.book.pages() {
            return Ok(Outcome::Nothing);
        }
        let took = self.turned.elapsed().as_secs_f32();
        // Shorter is skimming, and longer is a break.
        if forward && (5.0..300.0).contains(&took) {
            let share = if self.turns_seen < TURNS_TO_LEARN { 1.0 / (self.turns_seen + 1) as f32 } else { 0.1 };
            self.seconds_per_page += (took - self.seconds_per_page) * share;
            self.turns_seen += 1;
        }
        self.go_to(to)?;
        Ok(Outcome::Redraw)
    }

    fn restyle(&mut self, style: PageStyle) -> Result<()> {
        let Some(family) = self.families.iter().find(|family| family.name == style.family) else {
            return Ok(());
        };
        let files = family.files.clone();
        let page = self.book.restyle(style, &files, self.page)?;
        self.forget_drawn();
        self.go_to(page)
    }

    fn chapter(&self, page: usize) -> Option<usize> {
        self.chapters.iter().rposition(|chapter| chapter.page.is_some_and(|start| start <= page))
    }

    /// The last page before the next chapter.
    fn chapter_end(&self, page: usize) -> usize {
        self.chapters
            .iter()
            .filter_map(|chapter| chapter.page)
            .find(|start| *start > page)
            .map_or(self.book.pages(), |start| start - 1)
    }

    fn percent(&self, page: usize) -> usize {
        (page * 100).div_ceil(self.book.pages().max(1)).min(100)
    }

    fn time_left(&self, page: usize, end: usize, of: &str) -> String {
        match end.saturating_sub(page) {
            0 => format!("{} complete", if of == "chapter" { "Chapter" } else { "Book" }),
            _ if self.turns_seen < TURNS_TO_LEARN => LEARNING.into(),
            pages => format!("{} left in {of}", minutes(pages as f32 * self.seconds_per_page)),
        }
    }

    pub fn input(&mut self, canvas: &Canvas, input: Input) -> Result<Outcome> {
        let s = canvas.scale();
        match input {
            Input::Forward | Input::Back => {
                self.panel = Panel::None;
                let outcome = self.turn(input == Input::Forward)?;
                Ok(if outcome == Outcome::Nothing { Outcome::Redraw } else { outcome })
            }
            Input::Tap { x, y } => self.tap(x / s, y / s, canvas),
            Input::Swipe { way, from, to } => self.swipe(way, (from.0 / s, from.1 / s), to.0 / s),
        }
    }

    fn tap(&mut self, x: f32, y: f32, canvas: &Canvas) -> Result<Outcome> {
        let hit = self.touch.iter().rev().find(|(area, _)| area.contains(x, y)).map(|(_, action)| *action);
        if let Some(action) = hit {
            return self.act(action, x);
        }
        if self.panel != Panel::None {
            self.panel = Panel::None;
            return Ok(Outcome::Redraw);
        }
        if y < canvas.height() * 0.12 {
            self.panel = Panel::Menu;
            return Ok(Outcome::Redraw);
        }
        self.turn(x > canvas.width() * 0.25)
    }

    fn swipe(&mut self, way: Way, from: (f32, f32), to_x: f32) -> Result<Outcome> {
        let slider = self.touch.iter().rev().find(|(area, _)| area.contains(from.0, from.1)).map(|(_, action)| *action);
        if let Some(action @ Action::Slide(..)) = slider {
            return self.act(action, to_x);
        }
        match (self.panel, way) {
            (Panel::None, Way::Left) => self.turn(true),
            (Panel::None, Way::Right) => self.turn(false),
            (Panel::None, Way::Down) if from.1 < 200.0 => self.act(Action::Open(Panel::Menu), 0.0),
            (Panel::Flip { page }, Way::Left) => self.act(Action::FlipTo(page + 1), 0.0),
            (Panel::Flip { page }, Way::Right) => self.act(Action::FlipTo(page.saturating_sub(1)), 0.0),
            (Panel::Grid { top }, Way::Up | Way::Left) if top + 9 <= self.book.pages() => {
                self.act(Action::Open(Panel::Grid { top: top + 9 }), 0.0)
            }
            (Panel::Grid { top }, Way::Down | Way::Right) => {
                self.act(Action::Open(Panel::Grid { top: top.saturating_sub(9).max(1) }), 0.0)
            }
            (Panel::Contents { top }, Way::Up) => self.act(Action::Open(Panel::Contents { top: top + 7 }), 0.0),
            (Panel::Contents { top }, Way::Down) => self.act(Action::Open(Panel::Contents { top: top.saturating_sub(7) }), 0.0),
            (Panel::Aa(_) | Panel::Fonts | Panel::Progress | Panel::Menu, Way::Down) => {
                self.panel = Panel::None;
                Ok(Outcome::Redraw)
            }
            _ => Ok(Outcome::Nothing),
        }
    }

    fn act(&mut self, action: Action, x: f32) -> Result<Outcome> {
        let mut style = self.book.style().clone();
        match action {
            Action::Nothing => return Ok(Outcome::Nothing),
            Action::Library => return Ok(Outcome::Library),
            Action::Open(panel) => self.panel = panel,
            Action::GoTo(page) => {
                self.panel = Panel::None;
                self.go_to(page)?;
            }
            Action::FlipTo(page) => self.panel = Panel::Flip { page: page.clamp(1, self.book.pages().max(1)) },
            Action::Slide(start, length) => {
                let along = ((x - start) / length).clamp(0.0, 1.0);
                let page = 1 + (along * self.book.pages().saturating_sub(1) as f32).round() as usize;
                self.panel = Panel::Flip { page };
            }
            Action::Size(size) => style.size = size.clamp(1, FONT_SIZES.len()),
            Action::Family(index) => {
                if let Some(family) = self.families.get(index) {
                    style.family.clone_from(&family.name);
                }
            }
            Action::Theme(index) => (_, style.size, style.spacing, style.margins) = THEMES[index],
            Action::Margins(margins) => style.margins = margins,
            Action::Spacing(spacing) => style.spacing = spacing,
            Action::Justify(justify) => style.justify = justify,
            Action::Progress(progress) => self.settings.progress = progress,
            Action::Clock => self.settings.clock = !self.settings.clock,
        }
        if style != *self.book.style() {
            self.restyle(style)?;
        }
        Ok(Outcome::Redraw)
    }

    pub fn draw(&mut self, c: &mut Canvas, status: &Status) -> Result<()> {
        self.touch.clear();
        c.page(&self.shown);
        if !self.shown.cover {
            self.draw_footer(c, status);
        }
        match self.panel {
            Panel::None => {}
            Panel::Menu => self.draw_menu(c, status),
            Panel::Flip { page } => self.draw_flip(c, page)?,
            Panel::Grid { top } => self.draw_grid(c, top),
            Panel::Contents { top } => self.draw_contents(c, top),
            Panel::Aa(tab) => self.draw_aa(c, tab),
            Panel::Fonts => self.draw_fonts(c),
            Panel::Progress => self.draw_progress(c),
        }
        Ok(())
    }

    fn draw_footer(&mut self, c: &mut Canvas, status: &Status) {
        let (w, h) = (c.width(), c.height());
        let left = match self.settings.progress {
            Progress::Page => format!("Page {}", self.page),
            Progress::TimeInChapter => self.time_left(self.page, self.chapter_end(self.page), "chapter"),
            Progress::TimeInBook => self.time_left(self.page, self.book.pages(), "book"),
            Progress::Nothing => String::new(),
        };
        c.text(65.0, h - 23.0, &left, bold(29.0), Align::Left);
        c.text(w - 65.0, h - 23.0, &format!("{}%", self.percent(self.page)), bold(29.0), Align::Right);
        if self.settings.clock {
            c.text(w / 2.0, h - 23.0, &status.time, bold(29.0), Align::Center);
        }
    }

    fn draw_menu(&mut self, c: &mut Canvas, status: &Status) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, 338.0), WHITE);
        self.touch.push((Rect::new(0.0, 0.0, w, 338.0), Action::Nothing));
        c.text(29.0, 60.0, &status.time, plain(29.0), Align::Left);
        icons::handle(c, w / 2.0 - 3.0, 34.0);
        icons::battery(c, w - 29.0, 51.0, status.battery, status.charging);
        c.text(w - 93.0, 60.0, &format!("{}%", status.battery), plain(29.0), Align::Right);

        icons::back(c, 58.0, 158.0);
        let name = c.text(109.0, 171.0, "Library", plain(36.0), Align::Left);
        self.touch.push((Rect::new(0.0, 100.0, 130.0 + name, 112.0), Action::Library));
        for (from_right, open) in [
            (160.0, Panel::Aa(Tab::Font)),
            (58.0, Panel::Contents { top: self.chapter(self.page).unwrap_or(0).saturating_sub(3) }),
        ] {
            let x = w - from_right;
            if matches!(open, Panel::Aa(_)) {
                c.text(x, 171.0, "Aa", plain(36.0), Align::Center);
            } else {
                icons::contents(c, x, 158.0);
            }
            self.touch.push((Rect::new(x - 50.0, 100.0, 100.0, 112.0), Action::Open(open)));
        }
        c.fill(Rect::new(0.0, 212.0, w, 4.0), GRAY + 40);
        let title = c.fit(&self.title, bold(32.0), w - 74.0);
        c.text(37.0, 288.0, &title, bold(32.0), Align::Left);
        c.fill(Rect::new(0.0, 338.0, w, 4.0), BLACK);

        let top = h - 321.0;
        c.fill(Rect::new(0.0, top, w, 321.0), WHITE);
        self.touch.push((Rect::new(0.0, top, w, 321.0), Action::Nothing));
        c.fill(Rect::new(0.0, top, w, 3.0), BLACK);
        if let Some(chapter) = self.chapter(self.page) {
            let name = c.fit(&self.chapters[chapter].title.clone(), plain(42.0), w - 120.0);
            c.text(w / 2.0, h - 231.0, &name, plain(42.0), Align::Center);
        }
        let where_at = format!(
            "Page {} of {}  |  {}  |  {}%",
            self.page,
            self.book.pages(),
            self.time_left(self.page, self.chapter_end(self.page), "chapter"),
            self.percent(self.page)
        );
        c.text(w / 2.0, h - 167.0, &where_at, plain(33.0), Align::Center);
        self.view_buttons(c, self.page);
    }

    /// `page` is the one being looked at.
    fn view_buttons(&mut self, c: &mut Canvas, page: usize) {
        let r = Rect::new(c.width() / 2.0 - 159.0, c.height() - 97.0, 318.0, 64.0);
        let (flipping, grid) = (matches!(self.panel, Panel::Flip { .. }), matches!(self.panel, Panel::Grid { .. }));
        icons::views(c, r, flipping, grid);
        let around = |x: f32| Rect::new(x, r.y - 20.0, r.w / 2.0 + 30.0, r.h + 50.0);
        let flip = if flipping { Panel::Menu } else { Panel::Flip { page } };
        self.touch.push((around(r.x - 30.0), Action::Open(flip)));
        let nine = if grid { Panel::Menu } else { Panel::Grid { top: (page - 1) / 9 * 9 + 1 } };
        self.touch.push((around(r.x + r.w / 2.0), Action::Open(nine)));
    }

    fn draw_grid(&mut self, c: &mut Canvas, top: usize) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Nothing));
        let (gap, line) = (36.0, h - 130.0);
        let row = (line - 20.0) / 3.0;
        let small_h = row - 62.0;
        let small_w = (small_h * w / h).min((w - 4.0 * gap) / 3.0);
        let small_h = small_w * h / w;
        let across = (w - 3.0 * small_w) / 4.0;
        let s = c.scale();
        let size = ((small_w * s) as usize, (small_h * s) as usize);
        if size != self.small_size {
            self.small.clear();
            self.small_size = size;
        }
        for page in top..=(top + 8).min(self.book.pages()) {
            let n = page - top;
            let x = across + (n % 3) as f32 * (small_w + across);
            let y = 28.0 + (n / 3) as f32 * row;
            let here = page == self.page;
            let edge = if here { 7.0 } else { 2.0 };
            c.fill(Rect::new(x - edge, y - edge, small_w + 2.0 * edge, small_h + 2.0 * edge), if here { BLACK } else { GRAY });
            c.fill(Rect::new(x, y, small_w, small_h), WHITE);
            if let Some(small) = self.small.get(&page) {
                c.place(small, x, y);
            }
            let t = if here { bold(26.0) } else { plain(26.0) };
            c.text(x + small_w / 2.0, y + small_h + 36.0, &page.to_string(), t, Align::Center);
            self.touch.push((Rect::new(x - across / 2.0, y - 14.0, small_w + across, row), Action::GoTo(page)));
        }
        c.fill(Rect::new(0.0, line, w, 3.0), BLACK);
        self.view_buttons(c, top.max(self.page.min(top + 8)));
        icons::close(c, w - 67.0, h - 65.0);
        self.touch.push((Rect::new(w - 130.0, line, 130.0, 130.0), Action::Open(Panel::None)));
    }

    fn draw_flip(&mut self, c: &mut Canvas, page: usize) -> Result<()> {
        let (w, h) = (c.width(), c.height());
        let page = page.min(self.book.pages());
        if self.preview.as_ref().is_none_or(|(ready, _)| *ready != page) {
            self.preview = Some((page, self.book.draw(page)?));
        }

        let top = h - 321.0;
        c.fill(Rect::new(0.0, top, w, 321.0), WHITE);
        c.fill(Rect::new(0.0, top, w, 3.0), BLACK);
        self.touch.push((Rect::new(0.0, top, w, 321.0), Action::Nothing));

        let frame = Rect::new(w * 0.123, 72.0, w * 0.77, h * 0.72);
        c.panel(frame, 4.0, 5.0, BLACK, WHITE);
        let shrink = ((frame.w - 10.0) / w).min((frame.h - 10.0) / h);
        let small = Rect::new(frame.x + (frame.w - w * shrink) / 2.0, frame.y + 5.0, w * shrink, h * shrink);
        if let Some((_, drawn)) = &self.preview {
            let s = c.scale();
            c.place(&Canvas::shrink(drawn, (small.w * s) as usize, (small.h * s) as usize), small.x, small.y);
        }
        let label = format!("Page {page} of {}", self.book.pages());
        c.text(w / 2.0, frame.y + frame.h - 24.0, &label, bold(29.0), Align::Center);
        self.touch.push((frame, Action::GoTo(page)));
        for (x, size, to) in [(frame.x + 28.0, -28.0, page.saturating_sub(1)), (frame.x + frame.w - 28.0, 28.0, page + 1)] {
            icons::chevron(c, x, frame.y + frame.h / 2.0, size);
            self.touch.push((Rect::new(x - 60.0, frame.y + 120.0, 120.0, frame.h - 240.0), Action::FlipTo(to)));
        }
        icons::close(c, frame.x + frame.w - 48.0, frame.y + 48.0);
        self.touch.push((Rect::new(frame.x + frame.w - 110.0, frame.y - 20.0, 130.0, 130.0), Action::Open(Panel::None)));

        let here = self.chapter(page);
        if let Some(chapter) = here {
            let name = c.fit(&self.chapters[chapter].title.clone(), plain(42.0), w - 260.0);
            c.text(w / 2.0, top + 63.0, &name, plain(42.0), Align::Center);
        }
        let starts: Vec<usize> = self.chapters.iter().filter_map(|chapter| chapter.page).collect();
        let last = starts.iter().rev().find(|start| **start < page).copied();
        let next = starts.iter().find(|start| **start > page).copied();
        for (x, way, to) in [(75.0, -1.0, last), (w - 75.0, 1.0, next)] {
            if let Some(to) = to {
                icons::skip(c, x, top + 43.0, way);
                self.touch.push((Rect::new(x - 75.0, top, 150.0, 85.0), Action::FlipTo(to)));
            }
        }

        let (start, length, y) = (130.0, w - 260.0, top + 133.0);
        let along = (page - 1) as f32 / self.book.pages().saturating_sub(1).max(1) as f32;
        c.fill(Rect::new(start, y - 2.5, length, 5.0), BLACK);
        c.dot(start + along * length, y, 44.0, BLACK);
        c.dot(start + along * length, y, 40.0, WHITE);
        self.touch.push((Rect::new(0.0, y - 46.0, w, 92.0), Action::Slide(start, length)));
        self.view_buttons(c, page);
        Ok(())
    }

    fn draw_contents(&mut self, c: &mut Canvas, top: usize) {
        let (w, h) = (c.width(), c.height());
        let frame = Rect::new(98.0, 66.0, w - 197.0, h - 133.0);
        let (left, right) = (frame.x + 37.0, frame.x + frame.w - 63.0);
        c.panel(frame, 10.0, 5.0, BLACK, WHITE);
        self.touch.push((frame, Action::Nothing));
        c.text(frame.x + 38.0, 143.0, "Go To", bold(46.0), Align::Left);
        icons::close(c, frame.x + frame.w - 67.0, 127.0);
        self.touch.push((Rect::new(frame.x + frame.w - 130.0, 66.0, 130.0, 115.0), Action::Open(Panel::None)));
        c.fill(Rect::new(frame.x, 181.0, frame.w, 4.0), BLACK);
        c.text(left + 17.0, 265.0, "Beginning", plain(42.0), Align::Left);
        self.touch.push((Rect::new(frame.x, 185.0, frame.w, 131.0), Action::GoTo(1)));
        c.fill(Rect::new(frame.x, 316.0, frame.w, 4.0), BLACK);

        let list_top = 320.0;
        let list_height = frame.y + frame.h - 5.0 - list_top;
        let rows = (list_height / CONTENTS_ROW) as usize;
        let top = top.min(self.chapters.len().saturating_sub(rows));
        self.panel = Panel::Contents { top };
        let here = self.chapter(self.page);
        for (row, index) in (top..self.chapters.len().min(top + rows)).enumerate() {
            let chapter = self.chapters[index].clone();
            let y = list_top + row as f32 * CONTENTS_ROW;
            let t = if here == Some(index) { bold(42.0) } else { plain(42.0) };
            let number = chapter.page.map_or(String::new(), |page| page.to_string());
            let number_width = c.text(right - 21.0, y + 80.0, &number, t, Align::Right);
            let indent = left + 17.0 + 60.0 * chapter.depth.min(4) as f32;
            let name = c.fit(&chapter.title, t, right - 60.0 - number_width - indent);
            c.text(indent, y + 80.0, &name, t, Align::Left);
            if row + 1 < rows {
                c.fill(Rect::new(left, y + CONTENTS_ROW - 3.0, right - left, 3.0), BLACK);
            }
            if let Some(page) = chapter.page {
                self.touch.push((Rect::new(frame.x, y, frame.w, CONTENTS_ROW), Action::GoTo(page)));
            }
        }
        if self.chapters.len() > rows {
            let x = frame.x + frame.w - 34.0;
            let share = |n: usize| n as f32 / self.chapters.len() as f32 * list_height;
            c.fill(Rect::new(x, list_top, 3.0, list_height), BLACK);
            c.fill(Rect::new(x - 3.0, list_top + share(top), 9.0, share(rows)), BLACK);
        }
    }

    /// The lower part of the screen, with its top line. Returns where it starts.
    fn sheet(&mut self, c: &mut Canvas) -> f32 {
        let (w, h) = (c.width(), c.height());
        let top = (h * 0.4).round();
        c.fill(Rect::new(0.0, top, w, h - top), WHITE);
        self.touch.push((Rect::new(0.0, top, w, h - top), Action::Nothing));
        c.fill(Rect::new(0.0, top, w, 5.0), BLACK);
        c.fill(Rect::new(0.0, top + 107.0, w, 4.0), BLACK);
        top
    }

    fn sheet_title(&mut self, c: &mut Canvas, title: &str, back: Tab) -> f32 {
        let top = self.sheet(c);
        icons::chevron(c, 50.0, top + 54.0, -20.0);
        c.text(90.0, top + 67.0, title, bold(34.0), Align::Left);
        self.touch.push((Rect::new(0.0, top, 500.0, 107.0), Action::Open(Panel::Aa(back))));
        top
    }

    fn draw_aa(&mut self, c: &mut Canvas, tab: Tab) {
        let top = self.sheet(c);
        let mut x = 62.0;
        for (this, name) in TABS {
            let on = this == tab;
            let width = c.text(x, top + 67.0, name, if on { bold(34.0) } else { plain(34.0) }, Align::Left);
            if on {
                c.fill(Rect::new(x - 19.0, top + 98.0, width + 38.0, 10.0), BLACK);
            }
            self.touch.push((Rect::new(x - 40.0, top, width + 80.0, 107.0), Action::Open(Panel::Aa(this))));
            x += width + 82.0;
        }
        match tab {
            Tab::Themes => self.draw_themes(c, top),
            Tab::Font => self.draw_font(c, top),
            Tab::Layout => self.draw_layout(c, top),
            Tab::More => self.draw_more(c, top),
        }
    }

    fn draw_themes(&mut self, c: &mut Canvas, top: f32) {
        let style = self.book.style().clone();
        for (index, (name, size, spacing, margins)) in THEMES.iter().enumerate() {
            let x = 82.0 + (index % 2) as f32 * (c.width() - 130.0) / 2.0;
            let y = top + 181.0 + (index / 2) as f32 * 149.0;
            let on = (style.size, style.spacing, style.margins) == (*size, *spacing, *margins);
            c.panel(Rect::new(x, y, 78.0, 78.0), 12.0, 4.0, BLACK, WHITE);
            let (lines, weight) = [(6, 2.0), (4, 2.0), (3, 5.0)][index];
            for line in 0..lines {
                let gap = 52.0 / lines as f32;
                c.fill(Rect::new(x + 14.0, y + 13.0 + gap * (line as f32 + 0.5) - weight / 2.0, 50.0, weight), BLACK);
            }
            if on {
                c.lines(&[(x - 16.0, y), (x + 2.0, y + 18.0), (x + 32.0, y - 14.0)], 5.0, BLACK);
                c.text(x + 100.0, y + 28.0, name, bold(34.0), Align::Left);
                c.text(x + 100.0, y + 72.0, "Current Theme", Type { italic: true, ..plain(34.0) }, Align::Left);
            } else {
                c.text(x + 100.0, y + 51.0, name, plain(34.0), Align::Left);
            }
            self.touch.push((Rect::new(x - 20.0, y - 30.0, 480.0, 138.0), Action::Theme(index)));
        }
    }

    fn draw_font(&mut self, c: &mut Canvas, top: f32) {
        let w = c.width();
        let style = self.book.style().clone();
        c.text(63.0, top + 217.0, "Font Family", plain(34.0), Align::Left);
        let family = Some(style.family.as_str());
        let name = format!("— {}", style.family);
        let width = c.text(w - 154.0, top + 219.0, &name, Type { family, ..plain(36.0) }, Align::Right);
        c.text(w - 176.0 - width, top + 238.0, "Aa", Type { family, ..plain(88.0) }, Align::Right);
        icons::chevron(c, w - 90.0, top + 203.0, 20.0);
        self.touch.push((Rect::new(0.0, top + 120.0, w, 156.0), Action::Open(Panel::Fonts)));
        c.fill(Rect::new(63.0, top + 276.0, w - 126.0, 2.0), BLACK);

        let y = top + 361.0;
        c.text(62.0, y + 12.0, "Size", plain(34.0), Align::Left);
        icons::minus(c, 405.0, y);
        icons::plus(c, w - 109.0, y);
        let sizes = FONT_SIZES.len();
        let (start, step) = (465.0, (w - 620.0) / sizes as f32);
        for n in 1..=sizes {
            let x = start + (n - 1) as f32 * step;
            c.fill(Rect::new(x, y - 7.0, step - 9.0, 15.0), BLACK);
            if n > style.size {
                c.fill(Rect::new(x + 2.0, y - 5.0, step - 13.0, 11.0), WHITE);
            }
            self.touch.push((Rect::new(x - 4.0, y - 60.0, step, 120.0), Action::Size(n)));
        }
        let middle = start + (style.size as f32 - 0.5) * step - 4.5;
        c.text(middle, y - 16.0, &style.size.to_string(), plain(30.0), Align::Center);
        self.touch.push((Rect::new(340.0, y - 60.0, 120.0, 120.0), Action::Size(style.size - 1)));
        self.touch.push((Rect::new(w - 165.0, y - 60.0, 120.0, 120.0), Action::Size(style.size + 1)));
    }

    fn draw_layout(&mut self, c: &mut Canvas, top: f32) {
        let style = self.book.style().clone();
        let evenly = |left: f32, right: f32, from: f32, gap: f32, n: usize| -> Vec<(f32, f32, f32)> {
            (0..n).map(|line| (left, right, from + gap * line as f32)).collect()
        };
        let mut choice = |c: &mut Canvas, column: f32, row: f32, n: usize, lines: &[(f32, f32, f32)], on: bool, action| {
            let r = Rect::new(column + n as f32 * 169.0, top + row, 140.0, 79.0);
            icons::page_choice(c, r, lines, on);
            self.touch.push((Rect::new(r.x - 14.0, r.y - 30.0, 169.0, 139.0), action));
        };

        c.text(80.0, top + 199.0, "Alignment", plain(34.0), Align::Left);
        let ragged = [(22.0, 118.0, 22.0), (22.0, 110.0, 33.0), (22.0, 100.0, 44.0), (22.0, 118.0, 55.0)];
        choice(c, 80.0, 246.0, 0, &evenly(22.0, 118.0, 22.0, 11.0, 4), style.justify, Action::Justify(true));
        choice(c, 80.0, 246.0, 1, &ragged, !style.justify, Action::Justify(false));

        c.text(544.0, top + 199.0, "Margins", plain(34.0), Align::Left);
        for (n, (margins, inset)) in [(Margins::Narrow, 10.0), (Margins::Medium, 22.0), (Margins::Wide, 38.0)].into_iter().enumerate() {
            choice(c, 544.0, 246.0, n, &evenly(inset, 140.0 - inset, 17.0, 11.0, 5), style.margins == margins, Action::Margins(margins));
        }
        c.text(544.0, top + 438.0, "Spacing", plain(34.0), Align::Left);
        for (n, (spacing, from, gap, count)) in
            [(Spacing::Tight, 23.0, 11.0, 4), (Spacing::Normal, 18.0, 14.0, 4), (Spacing::Loose, 21.0, 19.0, 3)].into_iter().enumerate()
        {
            choice(c, 544.0, 485.0, n, &evenly(22.0, 118.0, from, gap, count), style.spacing == spacing, Action::Spacing(spacing));
        }
    }

    fn draw_more(&mut self, c: &mut Canvas, top: f32) {
        let w = c.width();
        let name = PROGRESS.iter().find(|(progress, _)| *progress == self.settings.progress).map_or("", |(_, name)| name);
        c.text(63.0, top + 235.0, "Reading Progress", plain(34.0), Align::Left);
        c.text(w - 126.0, top + 234.0, name, plain(33.0), Align::Right);
        icons::chevron(c, w - 85.0, top + 221.0, 20.0);
        self.touch.push((Rect::new(0.0, top + 111.0, w, 225.0), Action::Open(Panel::Progress)));
        c.fill(Rect::new(63.0, top + 335.0, w - 126.0, 2.0), BLACK);
        c.text(63.0, top + 461.0, "Show Clock While Reading", plain(34.0), Align::Left);
        icons::switch(c, Rect::new(w - 169.0, top + 421.0, 106.0, 56.0), self.settings.clock);
        self.touch.push((Rect::new(0.0, top + 337.0, w, 225.0), Action::Clock));
    }

    fn draw_fonts(&mut self, c: &mut Canvas) {
        let top = self.sheet_title(c, "Font Family", Tab::Font);
        let current = self.book.style().family.clone();
        let names: Vec<String> = self.families.iter().map(|family| family.name.clone()).collect();
        for (index, name) in names.iter().enumerate() {
            let x = 147.0 + (index % 2) as f32 * (c.width() - 190.0) / 2.0;
            let y = top + 211.0 + (index / 2) as f32 * 109.0;
            icons::radio(c, x, y, *name == current);
            c.text(x + 43.0, y + 12.0, name, Type { family: Some(name), ..plain(36.0) }, Align::Left);
            self.touch.push((Rect::new(x - 50.0, y - 54.0, 520.0, 109.0), Action::Family(index)));
        }
    }

    fn draw_progress(&mut self, c: &mut Canvas) {
        let top = self.sheet_title(c, "Reading Progress", Tab::More);
        for (index, (progress, name)) in PROGRESS.into_iter().enumerate() {
            let y = top + 211.0 + index as f32 * 109.0;
            icons::radio(c, 147.0, y, progress == self.settings.progress);
            c.text(190.0, y + 12.0, name, plain(36.0), Align::Left);
            self.touch.push((Rect::new(0.0, y - 54.0, c.width(), 109.0), Action::Progress(progress)));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use kuiwi_book::{Book, PageStyle, families};

    use super::{Reader, ReaderSettings, minutes};

    #[test]
    fn time_left_reads_naturally() {
        assert_eq!(minutes(10.0), "1 min");
        assert_eq!(minutes(360.0), "6 mins");
        assert_eq!(minutes(3600.0), "1 hr");
        assert_eq!(minutes(10500.0), "2 hrs 55 mins");
    }

    #[test]
    fn jumping_ahead_at_once_finds_the_right_chapter() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        let families = families(&folder.join("../../assets/fonts"));
        let font = families.iter().find(|family| family.name == "Literata").unwrap().files.clone();
        let book = Book::open(&folder.join("tests/chapters.md"), PageStyle::new(1264, 1680, 300), &font).unwrap();
        let mut reader = Reader::new(book, families, ReaderSettings::default()).unwrap();
        let page = reader.find("The last chapter starts here").unwrap().unwrap();
        reader.go_to(page).unwrap();
        let chapter = reader.chapter(reader.page()).unwrap();
        assert_eq!(reader.chapters[chapter].title, "Three");
        assert!(reader.chapters[0].page < reader.chapters[1].page, "{:?}", reader.chapters);
    }
}
