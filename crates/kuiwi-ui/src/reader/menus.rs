//! The menus over the page.

use anyhow::Result;
use kuiwi_book::{BOLD_STEPS, DARK_STEPS, Margins, Spacing};

use super::{Action, Only, Panel, Purpose, Reader, TURNS_TO_LEARN, Tab};
use crate::burrow::TRACKS;
use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, Type, WHITE, bold, plain};
use crate::state::{Progress, Theme};
use crate::widgets::Scroll;
use crate::{Status, burrow::News, icons, kiwi, widgets};

const TABS: [(Tab, &str); 4] = [(Tab::Themes, "Themes"), (Tab::Font, "Font"), (Tab::Layout, "Layout"), (Tab::More, "More")];
const PROGRESS: [(Progress, &str); 4] = [
    (Progress::Page, "Page in book"),
    (Progress::TimeInChapter, "Time left in chapter"),
    (Progress::TimeInBook, "Time left in book"),
    (Progress::Nothing, "None"),
];
const CONTENTS_ROW: f32 = 131.0;
/// How much taller than wide the small pages are.
pub(super) const GRID_SHAPE: f32 = 1.335;
const LEARNING: &str = "Learning reading speed…";

fn minutes(seconds: f32) -> String {
    let minutes = (seconds / 60.0).round().max(1.0) as u32;
    let count = |n: u32, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    match (minutes / 60, minutes % 60) {
        (0, m) => count(m, "min"),
        (h, 0) => count(h, "hr"),
        (h, m) => format!("{} {}", count(h, "hr"), count(m, "min")),
    }
}

/// What a font is called that comes with a book.
const OWN_FONT: &str = "Publisher Font";

impl Reader {
    fn time_left(&self, page: usize, end: usize, of: &str) -> String {
        match end.saturating_sub(page) {
            0 => format!("{} complete", if of == "chapter" { "Chapter" } else { "Book" }),
            _ if self.state.turns_seen < TURNS_TO_LEARN => LEARNING.into(),
            pages => format!("{} left in {of}", minutes(pages as f32 * self.state.seconds_per_page)),
        }
    }

    pub(super) fn draw_footer(&mut self, c: &mut Canvas, status: &Status) {
        let (w, h) = (c.width(), c.height());
        // Numbers that are still being counted would change under a page that does not.
        self.counted = self.book.is_laid_out();
        let left = match self.settings.progress {
            Progress::Page | Progress::TimeInBook if !self.counted => String::new(),
            Progress::Page => format!("Page {}", self.book.number(self.page)),
            Progress::TimeInChapter => self.time_left(self.page, self.chapter_end(self.page), "chapter"),
            Progress::TimeInBook => self.time_left(self.page, self.book.pages(), "book"),
            Progress::Nothing => String::new(),
        };
        c.text(65.0, h - 23.0, &left, bold(29.0), Align::Left);
        if self.counted {
            c.text(w - 65.0, h - 23.0, &format!("{}%", self.percent(self.page)), bold(29.0), Align::Right);
        }
        if self.settings.clock {
            c.text(w / 2.0, h - 23.0, &status.time, bold(29.0), Align::Center);
        }
    }

    pub(super) fn draw_menu(&mut self, c: &mut Canvas, status: &Status) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, 338.0), WHITE);
        self.touch.push((Rect::new(0.0, 0.0, w, 338.0), Action::Nothing));
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));

        icons::back(c, 58.0, 158.0);
        let name = c.text(109.0, 171.0, "Library", plain(36.0), Align::Left);
        self.touch.push((Rect::new(0.0, 100.0, 130.0 + name, 112.0), Action::Library));
        let here = self.chapter(self.page).unwrap_or(0).saturating_sub(3);
        let tools: [(f32, fn(&mut Canvas, f32, f32), Panel); 5] = [
            (459.0, |c, x, y| { c.text(x, y + 13.0, "Aa", plain(36.0), Align::Center); }, Panel::Aa(Tab::Font)),
            (358.0, icons::contents, Panel::Contents { top: here }),
            (258.0, icons::bookmark, Panel::Bookmarks),
            (159.0, |c, x, y| icons::search(c, x, y, 40.0), Panel::Search { top: 0, typing: true, only: Only::All }),
            (58.0, icons::dots, Panel::More),
        ];
        let marks = self.settings.marks();
        // Without bookmarks, those before that move up.
        let shift = |from_right: f32| if marks || from_right < 258.0 { from_right } else { from_right - 100.0 };
        for (from_right, icon, open) in tools.into_iter().filter(|(_, _, open)| marks || *open != Panel::Bookmarks) {
            let from_right = shift(from_right);
            icon(c, w - from_right, 158.0);
            self.touch.push((Rect::new(w - from_right - 50.0, 100.0, 100.0, 112.0), Action::Open(open)));
        }
        c.fill(Rect::new(0.0, 212.0, w, 4.0), GRAY + 40);
        let title = c.fit(&self.info.title.clone(), bold(32.0), if self.shows_kiwi() { w - 220.0 } else { w - 74.0 });
        if self.shows_kiwi() {
            self.draw_kiwi(c, w);
            let action = if self.news.is_some() { Action::Burrow } else { Action::Tracks };
            self.touch.push((Rect::new(w - 170.0, 216.0, 170.0, 122.0), action));
        }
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
        let time = self.settings.times().then(|| self.time_left(self.page, self.chapter_end(self.page), "chapter"));
        let (page, percent) = if self.counted {
            (format!("Page {} of {}", self.book.number(self.page), self.book.numbers()), Some(format!("{}%", self.percent(self.page))))
        } else {
            (match self.tenths() {
                0 => "Counting pages…".into(),
                tenths => format!("Counting pages… {}%", tenths * 10),
            }, None)
        };
        let where_at: Vec<String> = [Some(page), time, percent].into_iter().flatten().collect();
        c.text(w / 2.0, h - 167.0, &where_at.join("  |  "), plain(33.0), Align::Center);
        if let Some(page) = self.came_from.as_ref().and_then(|place| self.book.page_now(place)) {
            icons::chevron(c, 50.0, h - 65.0, -18.0);
            let wide = c.text(72.0, h - 54.0, &format!("Back to {}", self.book.number(page)), plain(33.0), Align::Left);
            self.touch.push((Rect::new(0.0, h - 120.0, wide + 100.0, 120.0), Action::GoBack));
        }
        self.view_buttons(c, self.page);
    }

    /// The kiwi, with what is new. Until it is there, more and more of its tracks are.
    fn draw_kiwi(&self, c: &mut Canvas, w: f32) {
        let (kiwi, wide) = match self.news {
            Some(News::Parcel) => (kiwi::PARCEL, 146.0),
            Some(News::Jar) => kiwi::full_jar(self.settings.burrow.owned.len() + self.settings.burrow.treats),
            Some(News::Made) => (kiwi::MADE, 140.0),
            Some(News::Letter) => (kiwi::LETTER, 130.0),
            Some(News::Hello) => kiwi::visitor(self.settings.burrow.earned),
            None => {
                let made = (self.settings.burrow.trail() * TRACKS as f32) as usize;
                for n in 0..TRACKS {
                    let (x, y) = (w - 40.0 - 29.0 * n as f32, if n % 2 == 0 { 270.0 } else { 296.0 });
                    kiwi::TRACK.draw_in(c, x, y, 26.0, if n < made { 0 } else { 190 });
                }
                return;
            }
        };
        kiwi.draw(c, w - 20.0 - wide / 2.0, 324.0, wide);
    }

    pub(super) fn draw_more_menu(&mut self, c: &mut Canvas, status: &Status) {
        // Without page buttons there would be no way to read on.
        let items = ["About This Book", "Settings", "Disable Touchscreen"];
        let items = if status.buttons { &items[..] } else { &items[..2] };
        let (r, places) = widgets::menu(c, c.width() - 37.0, 222.0, items);
        self.touch.push((Rect::new(0.0, 0.0, c.width(), c.height()), Action::Open(Panel::Menu)));
        self.touch.push((r, Action::Nothing));
        self.touch.extend(places.into_iter().zip([Action::Open(Panel::About), Action::Settings, Action::TouchOff]));
    }

    pub(super) fn draw_about(&mut self, c: &mut Canvas) {
        (self.info.percent, self.info.finished) = (self.state.percent, self.state.finished);
        self.info.opened = self.state.opened.max(1);
        let about = widgets::about(c, &self.info, self.cover.as_ref(), &[], &mut self.about);
        let r = about.frame;
        self.touch.push((r, Action::ScrollAbout(Scroll::Page(true))));
        self.touch.extend(about.scroll.into_iter().map(|(place, scroll)| (place, Action::ScrollAbout(scroll))));
        self.touch.push((Rect { h: 100.0, ..r }, Action::Open(Panel::None)));
    }

    /// `page` is the one being looked at.
    fn view_buttons(&mut self, c: &mut Canvas, page: usize) {
        const WIDE: f32 = 146.0;
        let r = Rect::new(c.width() / 2.0 - 1.5 * WIDE, c.height() - 97.0, 3.0 * WIDE, 64.0);
        let chosen = match self.panel {
            Panel::Flip { .. } => Some(0),
            Panel::Trail { .. } => Some(1),
            Panel::Grid { .. } => Some(2),
            _ => None,
        };
        icons::views(c, r, chosen);
        let views = [Panel::Flip { page }, Panel::Trail { top: 0 }, Panel::Grid { top: (page - 1) / 9 * 9 + 1 }];
        for (n, view) in views.into_iter().enumerate() {
            // The one that is on closes.
            let open = if chosen == Some(n) { Panel::Menu } else { view };
            self.touch.push((Rect::new(r.x + n as f32 * WIDE, r.y - 20.0, WIDE, r.h + 50.0), Action::Open(open)));
        }
    }

    /// Under each of the views: the chapter, the page and the way back to it, a slider through the book, and the view buttons.
    /// `page` is the one being looked at.
    pub(super) fn page_slider(&mut self, c: &mut Canvas, page: usize) {
        let (w, h) = (c.width(), c.height());
        let top = h - 321.0;
        c.fill(Rect::new(0.0, top, w, 321.0), WHITE);
        c.fill(Rect::new(0.0, top, w, 2.0), BLACK);
        self.touch.push((Rect::new(0.0, top, w, 321.0), Action::Nothing));
        if let Some(chapter) = self.chapter(page) {
            let name = c.fit(&self.chapters[chapter].title.clone(), plain(38.0), w - 120.0);
            c.text(w / 2.0, top + 60.0, &name, plain(38.0), Align::Center);
        }
        let pages = self.book.pages();
        let (number, is_away) = match self.panel {
            Panel::Grid { top } => {
                let last = (top + 8).min(pages);
                (format!("Pages {} to {} of {}", self.book.number(top), self.book.number(last), self.book.numbers()), !(top..=last).contains(&self.page))
            }
            _ => (format!("Page {} of {}", self.book.number(page), self.book.numbers()), page != self.page),
        };
        c.text(w / 2.0, top + 108.0, &number, plain(29.0), Align::Center);

        let (start, length, y) = (130.0, w - 260.0, top + 164.0);
        let along = |page: usize| start + (page - 1) as f32 / pages.saturating_sub(1).max(1) as f32 * length;
        let starts: Vec<usize> = self.chapters.iter().filter_map(|chapter| chapter.page).collect();
        let last = starts.iter().filter(|start| **start < page).max().copied();
        let next = starts.iter().filter(|start| **start > page).min().copied();
        for (x, way, to) in [(62.0, -1.0, last), (w - 62.0, 1.0, next)] {
            if let Some(to) = to {
                icons::skip(c, x, y, way);
                self.touch.push((Rect::new(x - 62.0, y - 50.0, 110.0, 90.0), Action::FlipTo(to)));
            }
        }
        c.fill(Rect::new(start, y - 2.0, length, 4.0), GRAY);
        c.fill(Rect::new(start, y - 2.0, along(page) - start, 4.0), BLACK);
        if is_away {
            // Where the page is that this began from, and the way back there.
            c.dot(along(self.page), y, 13.0, WHITE);
            c.dot(along(self.page), y, 10.0, BLACK);
            icons::chevron(c, 50.0, top + 97.0, -16.0);
            let wide = c.text(70.0, top + 108.0, &format!("Back to {}", self.book.number(self.page)), bold(29.0), Align::Left);
            self.touch.push((Rect::new(0.0, top + 66.0, wide + 100.0, 60.0), Action::FlipTo(self.page)));
        }
        c.dot(along(page), y, 27.0, BLACK);
        c.dot(along(page), y, 23.5, WHITE);
        if matches!(self.panel, Panel::Trail { .. }) {
            self.draw_marks_along(c, start, length, y);
        }
        self.touch.push((Rect::new(start - 20.0, y - 36.0, length + 40.0, 74.0), Action::Slide(start, length)));
        self.view_buttons(c, page);
    }

    /// Arrows at the sides, for a finger that does not want to swipe.
    fn side_arrows(&mut self, c: &mut Canvas, left: f32, right: f32, back: Option<usize>, on: Option<usize>) {
        let y = (c.height() - 321.0) / 2.0;
        for (x, size, to) in [(left, -28.0, back), (right, 28.0, on)] {
            if let Some(to) = to {
                icons::chevron(c, x, y, size);
                self.touch.push((Rect::new(x - 60.0, y - 300.0, 120.0, 600.0), Action::FlipTo(to)));
            }
        }
    }

    pub(super) fn draw_grid(&mut self, c: &mut Canvas, top: usize) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Nothing));
        let (gap, label) = (18.0, 42.0);
        // Room for the arrows at the sides, and for the slider below.
        let small_h = ((h - 321.0 - 24.0 - 3.0 * (gap + label)) / 3.0).min((w - 220.0 - 2.0 * gap) / 3.0 * GRID_SHAPE);
        let small_w = small_h / GRID_SHAPE;
        let left = (w - 3.0 * small_w - 2.0 * gap) / 2.0;
        let s = c.scale();
        let size = ((small_w * s) as usize, (small_h * s) as usize);
        if size != self.small_size {
            self.small.clear();
            self.small_size = size;
        }
        self.wanted = (top..=(top + 8).min(self.book.pages())).collect();
        self.nearby = (top + 9..=(top + 17).min(self.book.pages())).chain(top.saturating_sub(9).max(1)..top).collect();
        for page in top..=(top + 8).min(self.book.pages()) {
            let n = page - top;
            let x = left + (n % 3) as f32 * (small_w + gap);
            let y = 24.0 + (n / 3) as f32 * (small_h + label + gap);
            let here = page == self.page;
            let edge = if here { 7.0 } else { 2.0 };
            c.fill(Rect::new(x - edge, y - edge, small_w + 2.0 * edge, small_h + 2.0 * edge), if here { BLACK } else { GRAY });
            c.fill(Rect::new(x, y, small_w, small_h), WHITE);
            if let Some(small) = self.small.get(&page) {
                c.place(small, x, y);
            }
            let number = if here { bold(29.0) } else { plain(29.0) };
            c.text(x + small_w / 2.0, y + small_h + 39.0, &self.book.number(page).to_string(), number, Align::Center);
            self.touch.push((Rect::new(x - gap / 2.0, y - gap / 2.0, small_w + gap, small_h + label + gap), Action::GoTo(page)));
        }
        let back = (top > 1).then(|| top.saturating_sub(9).max(1));
        let on = (top + 9 <= self.book.pages()).then_some(top + 9);
        self.side_arrows(c, left / 2.0, w - left / 2.0, back, on);
        icons::close(c, w - left / 2.0, 58.0);
        self.touch.push((Rect::new(w - left, 0.0, left, 140.0), Action::Open(Panel::None)));
        // This page when it is among them, so switching views and back stays put.
        let page = if (top..top + 9).contains(&self.page) { self.page } else { top };
        self.page_slider(c, page);
    }

    pub(super) fn draw_flip(&mut self, c: &mut Canvas, page: usize) -> Result<()> {
        let (w, h) = (c.width(), c.height());
        let pages = self.book.pages();
        let page = page.min(pages);
        if self.preview.as_ref().is_none_or(|(ready, _)| *ready != page && !self.sliding) {
            self.preview = Some((page, self.book.draw(page)?));
        }
        self.page_slider(c, page);

        let frame = Rect::new(w * 0.123, 72.0, w * 0.77, h * 0.72);
        c.panel(frame, 3.0, 2.0, BLACK, WHITE);
        let shrink = ((frame.w - 4.0) / w).min((frame.h - 4.0) / h);
        if let Some((_, drawn)) = &self.preview {
            let s = c.scale();
            let small = Canvas::shrink(drawn, (w * shrink * s) as usize, (h * shrink * s) as usize);
            c.place(&small, frame.x + (frame.w - w * shrink) / 2.0, frame.y + 2.0);
        }
        self.touch.push((frame, Action::GoTo(page)));
        let (back, on) = ((page > 1).then(|| page - 1), (page < pages).then_some(page + 1));
        // Slim tabs at the edges of the screen, so that nothing is on the page.
        for (x, to) in [(-6.0, back), (w - 84.0, on)] {
            if to.is_some() {
                c.panel(Rect::new(x, (h - 321.0) / 2.0 - 250.0, 90.0, 500.0), 3.0, 2.0, BLACK, WHITE);
            }
        }
        self.side_arrows(c, 40.0, w - 40.0, back, on);
        icons::close(c, frame.x + frame.w - 48.0, frame.y + 48.0);
        self.touch.push((Rect::new(frame.x + frame.w - 110.0, frame.y - 20.0, 130.0, 130.0), Action::Open(Panel::None)));
        Ok(())
    }

    /// Keeps `top` within a list, and notes its length for scrolling.
    pub(super) fn begin_list(&mut self, top: usize, rows: usize, total: usize) -> usize {
        self.rows = (rows.max(1), total);
        top.min(total.saturating_sub(rows))
    }

    /// For the list just begun. Tap or drag it.
    pub(super) fn scroll_bar(&mut self, c: &mut Canvas, x: f32, y: f32, height: f32, top: usize) {
        let (rows, total) = self.rows;
        if total <= rows {
            return;
        }
        let share = |n: usize| n as f32 / total as f32 * height;
        c.fill(Rect::new(x, y, 3.0, height), BLACK);
        c.fill(Rect::new(x - 3.0, y + share(top), 9.0, share(rows).max(30.0)), BLACK);
        self.touch.push((Rect::new(x - 32.0, y, 70.0, height), Action::Scroll(y, height)));
    }

    /// The Go To window and its two tabs. Returns where it is.
    pub(super) fn draw_go_to(&mut self, c: &mut Canvas, contents: bool) -> Rect {
        let (w, h) = (c.width(), c.height());
        let frame = Rect::new(98.0, 66.0, w - 197.0, h - 133.0);
        c.panel(frame, 10.0, 5.0, BLACK, WHITE);
        self.touch.push((frame, Action::Nothing));
        c.text(frame.x + 38.0, 143.0, "Jump To", bold(46.0), Align::Left);
        icons::close(c, frame.x + frame.w - 67.0, 127.0);
        self.touch.push((Rect::new(frame.x + frame.w - 130.0, 66.0, 130.0, 115.0), Action::Open(Panel::None)));
        c.fill(Rect::new(frame.x, 181.0, frame.w, 4.0), BLACK);
        if !self.settings.marks() {
            c.text(frame.x + frame.w / 2.0, 248.0, "Contents", bold(42.0), Align::Center);
            return frame;
        }
        let half = frame.w / 2.0;
        let tabs = [("Contents", contents, Panel::Contents { top: 0 }), ("Notes & Highlights", !contents, Panel::Notes { top: 0 })];
        for (n, (name, on, panel)) in tabs.into_iter().enumerate() {
            let x = frame.x + n as f32 * half;
            c.text(x + half / 2.0, 248.0, name, if on { bold(42.0) } else { plain(42.0) }, Align::Center);
            if !on {
                // The open tab joins what is below it.
                c.fill(Rect::new(x + 5.0, 281.0, half - 10.0, 2.0), BLACK);
                c.fill(Rect::new(frame.x + half, 185.0, 2.0, 98.0), BLACK);
            }
            self.touch.push((Rect::new(x, 185.0, half, 98.0), Action::Open(panel)));
        }
        frame
    }

    pub(super) fn draw_contents(&mut self, c: &mut Canvas, top: usize) {
        let frame = self.draw_go_to(c, true);
        let (left, right) = (frame.x + 37.0, frame.x + frame.w - 63.0);
        c.text(left + 17.0, 365.0, "Beginning", plain(42.0), Align::Left);
        self.touch.push((Rect::new(frame.x, 285.0, frame.w, 131.0), Action::GoTo(1)));
        c.fill(Rect::new(left, 417.0, frame.w - 74.0, 3.0), BLACK);
        c.text(left + 17.0, 502.0, "Page", plain(42.0), Align::Left);
        c.shape(&[(right + 13.0, 474.0), (right + 37.0, 486.0), (right + 13.0, 498.0)], BLACK);
        self.touch.push((Rect::new(frame.x, 420.0, frame.w, 131.0), Action::Edit(Purpose::Page)));
        c.fill(Rect::new(frame.x, 553.0, frame.w, 4.0), BLACK);

        let list_top = 557.0;
        let list_height = frame.y + frame.h - 5.0 - list_top;
        let rows = (list_height / CONTENTS_ROW) as usize;
        let top = self.begin_list(top, rows, self.chapters.len());
        self.panel = Panel::Contents { top };
        let here = self.chapter(self.page);
        for (row, index) in (top..self.chapters.len().min(top + rows)).enumerate() {
            let chapter = self.chapters[index].clone();
            let y = list_top + row as f32 * CONTENTS_ROW;
            let t = if here == Some(index) { bold(42.0) } else { plain(42.0) };
            let number = chapter.page.map_or(String::new(), |page| self.book.number(page).to_string());
            let number_width = c.text(right - 21.0, y + 80.0, &number, t, Align::Right);
            let indent = left + 17.0 + 60.0 * chapter.depth.min(4) as f32;
            let name = c.fit(&chapter.title, t, right - 60.0 - number_width - indent);
            c.text(indent, y + 80.0, &name, t, Align::Left);
            if row + 1 < rows {
                c.fill(Rect::new(left, y + CONTENTS_ROW - 3.0, right - left, 3.0), BLACK);
            }
            if let Some(page) = chapter.page {
                self.touch.push((Rect::new(frame.x, y, frame.w - 70.0, CONTENTS_ROW), Action::GoTo(page)));
            }
        }
        self.scroll_bar(c, frame.x + frame.w - 34.0, list_top, list_height, top);
    }

    /// The lower part of the screen, with its top line. Returns where it starts.
    fn sheet(&mut self, c: &mut Canvas) -> f32 {
        let (w, h) = (c.width(), c.height());
        // Low screens, such as one on its side, need more of their height.
        let top = (h * 0.4).min(h - 860.0).round();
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

    pub(super) fn draw_aa(&mut self, c: &mut Canvas, tab: Tab) {
        let top = self.sheet(c);
        if self.book.is_fixed() {
            self.draw_fixed(c, top);
            return;
        }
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

    fn theme_icon(c: &mut Canvas, x: f32, y: f32, theme: Option<&Theme>, on: bool) {
        c.panel(Rect::new(x, y, 78.0, 78.0), 12.0, 4.0, BLACK, WHITE);
        match theme {
            // Settings that are not saved as a theme.
            None => {
                c.text(x + 39.0, y + 54.0, "A", plain(44.0), Align::Center);
            }
            Some(theme) if theme.own => {
                c.dot(x + 39.0, y + 29.0, 10.0, BLACK);
                c.panel(Rect::new(x + 20.0, y + 42.0, 38.0, 24.0), 11.0, 11.0, BLACK, BLACK);
                c.fill(Rect::new(x + 20.0, y + 55.0, 38.0, 14.0), WHITE);
            }
            Some(theme) => {
                let (lines, weight) = match theme.size {
                    0..=2 => (6, 2.0),
                    3..=5 => (4, 2.0),
                    6..=9 => (3, 5.0),
                    _ => (2, 9.0),
                };
                let gap = 52.0 / lines as f32;
                for line in 0..lines {
                    let y = y + 13.0 + gap * (line as f32 + 0.5) - weight / 2.0;
                    c.fill(Rect::new(x + 14.0, y, 50.0, weight), BLACK);
                }
            }
        }
        if on {
            c.lines(&[(x - 16.0, y), (x + 2.0, y + 18.0), (x + 32.0, y - 14.0)], 12.0, WHITE);
            c.lines(&[(x - 16.0, y), (x + 2.0, y + 18.0), (x + 32.0, y - 14.0)], 5.0, BLACK);
        }
    }

    fn theme_name(c: &mut Canvas, x: f32, y: f32, name: &str, on: bool, width: f32) {
        if on {
            let name = c.fit(name, bold(34.0), width);
            c.text(x, y + 28.0, &name, bold(34.0), Align::Left);
            c.text(x, y + 72.0, "Current Theme", Type { italic: true, ..plain(34.0) }, Align::Left);
        } else {
            let name = c.fit(name, plain(34.0), width);
            c.text(x, y + 51.0, &name, plain(34.0), Align::Left);
        }
    }

    /// The theme in use, if the settings match one.
    fn theme_now(&self) -> Option<usize> {
        self.settings.themes.iter().position(|theme| theme.matches(&self.settings.look))
    }

    fn draw_themes(&mut self, c: &mut Canvas, top: f32) {
        let (w, h) = (c.width(), c.height());
        let now = self.theme_now();
        let themes = self.settings.themes.clone();
        // The one in use comes first, even when it is hidden.
        let mut order = vec![now];
        order.extend((0..themes.len()).filter(|index| themes[*index].shown && Some(*index) != now).map(Some));
        // The rest are in Manage Themes.
        let room = ((h - 260.0 - (top + 150.0)) / 149.0) as usize * 2;
        for (n, index) in order.into_iter().take(room).enumerate() {
            let x = 82.0 + (n % 2) as f32 * (w - 130.0) / 2.0;
            let y = top + 181.0 + (n / 2) as f32 * 149.0;
            let theme = index.map(|index| &themes[index]);
            Self::theme_icon(c, x, y, theme, n == 0);
            Self::theme_name(c, x + 100.0, y, theme.map_or("Custom", |theme| &theme.name), n == 0, (w - 130.0) / 2.0 - 130.0);
            if let Some(index) = index {
                self.touch.push((Rect::new(x - 20.0, y - 30.0, (w - 130.0) / 2.0 - 10.0, 138.0), Action::Theme(index)));
            }
        }

        let save = Rect::new(63.0, h - 243.0, w - 126.0, 95.0);
        c.fill(save, BLACK);
        c.fill(Rect::new(save.x + 2.0, save.y + 2.0, save.w - 4.0, save.h - 4.0), WHITE);
        let t = Type { gray: if now.is_none() { BLACK } else { GRAY }, ..plain(34.0) };
        c.text(w / 2.0, save.y + 60.0, "Save Current Settings", t, Align::Center);
        // Already saved, so there is nothing to do.
        self.touch.push((save, if now.is_none() { Action::Edit(Purpose::NewTheme) } else { Action::Nothing }));
        c.fill(Rect::new(63.0, h - 115.0, w - 126.0, 4.0), BLACK);
        c.text(63.0, h - 44.0, "Manage Themes", plain(34.0), Align::Left);
        icons::chevron(c, w - 102.0, h - 58.0, 20.0);
        self.touch.push((Rect::new(0.0, h - 111.0, w, 111.0), Action::Open(Panel::ManageThemes { top: 0 })));
    }

    pub(super) fn draw_manage_themes(&mut self, c: &mut Canvas, from: usize) {
        let top = self.sheet_title(c, "Manage Themes", Tab::Themes);
        let (w, h) = (c.width(), c.height());
        let now = self.theme_now();
        let themes = self.settings.themes.clone();
        // Unsaved settings take the first row.
        let mut list: Vec<Option<usize>> = if now.is_none() { vec![None] } else { Vec::new() };
        list.extend((0..themes.len()).map(Some));
        let row = 142.0;
        let rows = ((h - top - 125.0) / row) as usize;
        let from = self.begin_list(from, rows, list.len());
        self.panel = Panel::ManageThemes { top: from };
        let right = if list.len() > rows { w - 110.0 } else { w - 68.0 };
        for (n, index) in list.iter().skip(from).take(rows).enumerate() {
            let y = top + 160.0 + n as f32 * row;
            let theme = index.map(|index| &themes[index]);
            let on = *index == now;
            Self::theme_icon(c, 83.0, y, theme, on);
            let name = theme.map_or("Custom", |theme| &theme.name);
            let own = theme.is_some_and(|theme| theme.own);
            Self::theme_name(c, 182.0, y, name, on, right - 182.0 - if own { 320.0 } else { 140.0 });
            let Some(index) = *index else { continue };
            self.touch.push((Rect::new(0.0, y - 32.0, right - 320.0, row), Action::Theme(index)));
            icons::switch(c, Rect::new(right - 106.0, y + 11.0, 106.0, 56.0), themes[index].shown);
            self.touch.push((Rect::new(right - 120.0, y - 32.0, 130.0, row), Action::ShowTheme(index)));
            if own {
                icons::pencil(c, right - 275.0, y + 39.0);
                self.touch.push((Rect::new(right - 325.0, y - 32.0, 100.0, row), Action::Edit(Purpose::RenameTheme(index))));
                icons::bin(c, right - 165.0, y + 39.0);
                self.touch.push((Rect::new(right - 215.0, y - 32.0, 95.0, row), Action::DeleteTheme(index)));
            }
        }
        self.scroll_bar(c, w - 50.0, top + 140.0, h - top - 170.0, from);
    }

    /// The book's own font, for showing its name in it. Nothing if that cannot be done.
    fn own_font_sample(&self, c: &mut Canvas) -> Option<String> {
        let font = self.book.own_font(self.page).or_else(|| self.book.main_font())?;
        c.add_own_font(&format!("{} {font}", self.info.path.display()), || self.book.font_file(&font, OWN_FONT))
    }

    fn draw_font(&mut self, c: &mut Canvas, top: f32) {
        let w = c.width();
        let style = self.settings.look.clone();
        c.text(63.0, top + 217.0, "Font Family", plain(34.0), Align::Left);
        let own = self.shows_own_font();
        let family = if own { self.own_font_sample(c) } else { Some(style.family.clone()) };
        let family = family.as_deref();
        let name = format!("— {}", if own { OWN_FONT } else { &style.family });
        let width = c.text(w - 154.0, top + 219.0, &name, Type { family, ..plain(36.0) }, Align::Right);
        if family.is_some() {
            c.text(w - 176.0 - width, top + 238.0, "Aa", Type { family, ..plain(88.0) }, Align::Right);
        }
        icons::chevron(c, w - 90.0, top + 203.0, 20.0);
        // Opens with the font in use in sight.
        let first = usize::from(self.has_own_font());
        let here = if own { 0 } else { self.families.iter().position(|family| family.name == style.family).map_or(0, |at| at + first) / 2 };
        self.touch.push((Rect::new(0.0, top + 120.0, w, 156.0), Action::Open(Panel::Fonts { top: here.saturating_sub(3) })));
        c.fill(Rect::new(63.0, top + 276.0, w - 126.0, 2.0), BLACK);

        self.stepper(c, top + 361.0, "Bold", style.bold, BOLD_STEPS, Action::Bold);
        c.fill(Rect::new(63.0, top + 443.0, w - 126.0, 2.0), BLACK);
        let (size, sizes) = style.step(self.settings.fine_sizes);
        self.stepper(c, top + 528.0, "Size", size, sizes, Action::Size);
    }

    /// A row of boxes filled up to `now`, between a minus and a plus.
    fn stepper(&mut self, c: &mut Canvas, y: f32, name: &str, now: usize, steps: usize, action: fn(usize) -> Action) {
        let w = c.width();
        c.text(62.0, y + 12.0, name, plain(34.0), Align::Left);
        icons::minus(c, 405.0, y);
        icons::plus(c, w - 109.0, y);
        let (start, step) = (465.0, (w - 620.0) / steps as f32);
        let gap = (step * 0.35).min(9.0);
        for n in 1..=steps {
            let x = start + (n - 1) as f32 * step;
            c.fill(Rect::new(x, y - 7.0, step - gap, 15.0), BLACK);
            if n > now {
                c.fill(Rect::new(x + 2.0, y - 5.0, step - gap - 4.0, 11.0), WHITE);
            }
            self.touch.push((Rect::new(x - 4.0, y - 60.0, step, 120.0), action(n)));
        }
        if now > 0 {
            let middle = start + (now as f32 - 0.5) * step - gap / 2.0;
            c.text(middle, y - 16.0, &now.to_string(), plain(30.0), Align::Center);
        }
        self.touch.push((Rect::new(340.0, y - 60.0, 120.0, 120.0), action(now.saturating_sub(1))));
        self.touch.push((Rect::new(w - 165.0, y - 60.0, 120.0, 120.0), action(now + 1)));
    }

    fn draw_layout(&mut self, c: &mut Canvas, top: f32) {
        let style = self.settings.look.clone();
        const STEP: f32 = 169.0;
        // Share spare width between the edges and the two groups of previews.
        let pair = STEP + 140.0;
        let triple = 2.0 * STEP + 140.0;
        let left = ((c.width() - pair - triple) / 3.0).min(80.0);
        let right = (c.width() - left - triple).min(544.0);
        let evenly = |left: f32, right: f32, from: f32, gap: f32, n: usize| -> Vec<(f32, f32, f32)> {
            (0..n).map(|line| (left, right, from + gap * line as f32)).collect()
        };
        c.text(left, top + 177.0, "Orientation", plain(34.0), Align::Left);
        let landscape = self.settings.landscape;
        for (x, wide, tall, sideways) in [(left, 88.0, 118.0, false), (left + 117.0, 118.0, 88.0, true)] {
            let lines = if sideways { evenly(18.0, wide - 17.0, 18.0, 12.5, 5) } else { evenly(16.0, wide - 15.0, 20.0, 16.0, 6) };
            let r = Rect::new(x, top + 226.0, wide, tall);
            icons::page_choice(c, r, &lines, sideways == landscape);
            self.touch.push((Rect::new(x - 14.0, r.y - 25.0, wide + 29.0, 165.0), Action::Landscape(sideways)));
        }
        let mut choice = |c: &mut Canvas, column: f32, row: f32, n: usize, lines: &[(f32, f32, f32)], on: bool, action| {
            let r = Rect::new(column + n as f32 * STEP, top + row, 140.0, 79.0);
            icons::page_choice(c, r, lines, on);
            self.touch.push((Rect::new(r.x - 14.0, r.y - 30.0, STEP, 139.0), action));
        };
        c.text(left, top + 438.0, "Alignment", plain(34.0), Align::Left);
        let ragged = [(22.0, 118.0, 22.0), (22.0, 110.0, 33.0), (22.0, 100.0, 44.0), (22.0, 118.0, 55.0)];
        choice(c, left, 485.0, 0, &evenly(22.0, 118.0, 22.0, 11.0, 4), style.justify, Action::Justify(true));
        choice(c, left, 485.0, 1, &ragged, !style.justify, Action::Justify(false));

        c.text(right, top + 199.0, "Margins", plain(34.0), Align::Left);
        for (n, (margins, inset)) in [(Margins::Narrow, 10.0), (Margins::Medium, 22.0), (Margins::Wide, 38.0)].into_iter().enumerate() {
            choice(c, right, 246.0, n, &evenly(inset, 140.0 - inset, 17.0, 11.0, 5), style.margins == margins, Action::Margins(margins));
        }
        c.text(right, top + 438.0, "Spacing", plain(34.0), Align::Left);
        for (n, (spacing, from, gap, count)) in
            [(Spacing::Tight, 23.0, 11.0, 4), (Spacing::Normal, 18.0, 14.0, 4), (Spacing::Loose, 21.0, 19.0, 3)].into_iter().enumerate()
        {
            choice(c, right, 485.0, n, &evenly(22.0, 118.0, from, gap, count), style.spacing == spacing, Action::Spacing(spacing));
        }
    }

    /// What can be changed about pages that are fixed, instead of the tabs.
    fn draw_fixed(&mut self, c: &mut Canvas, top: f32) {
        c.text(62.0, top + 67.0, "Page", bold(34.0), Align::Left);
        let look = self.settings.look.clone();
        let mut rows = vec![
            ("Landscape", Some(self.settings.landscape), Action::Landscape(!self.settings.landscape)),
            ("Cut Away Margins", Some(look.trim), Action::Trim),
            ("Read from Right to Left", Some(self.is_backwards()), Action::Backwards),
        ];
        // A comic has nothing below its pages.
        if !self.book.is_comic() {
            rows.insert(1, ("One Column at a Time", Some(self.state.columns), Action::Columns));
            rows.push(("Show Clock While Reading", Some(self.settings.clock), Action::Clock));
            rows.push(("Reading Progress", None, Action::Open(Panel::Progress)));
        }
        let (bottom, tall) = self.rows_of_choices(c, top, &rows, 1);
        self.stepper(c, bottom + tall / 2.0, "Darker", look.dark, DARK_STEPS, Action::Dark);
    }

    fn draw_more(&mut self, c: &mut Canvas, top: f32) {
        let rows = [
            ("Reading Progress", None, Action::Open(Panel::Progress)),
            ("Show Clock While Reading", Some(self.settings.clock), Action::Clock),
            ("Hyphenation", Some(self.settings.look.hyphenate), Action::Hyphenate),
            ("Show Details of New Books", Some(self.settings.about), Action::AboutFirst),
            ("Ask Before Highlighting", Some(self.settings.annotation_menu), Action::AnnotationMenu),
        ];
        let rows = if self.settings.marks() { &rows[..] } else { &rows[..4] };
        self.rows_of_choices(c, top, rows, 0);
    }

    /// Switches, and what else has a page of its own, with room for some more below. Returns where those go, and how tall each is.
    fn rows_of_choices(&mut self, c: &mut Canvas, top: f32, rows: &[(&str, Option<bool>, Action)], more: usize) -> (f32, f32) {
        let (w, h) = (c.width(), c.height());
        let progress = PROGRESS.iter().find(|(progress, _)| *progress == self.settings.progress).map_or("", |(_, name)| name);
        let tall = ((h - top - 111.0) / (rows.len() + more) as f32).min(150.0);
        for (n, (name, switch, action)) in rows.iter().enumerate() {
            let y = top + 111.0 + n as f32 * tall;
            let middle = y + tall / 2.0;
            if n > 0 {
                c.fill(Rect::new(63.0, y - 1.0, w - 126.0, 2.0), BLACK);
            }
            c.text(63.0, middle + 12.0, name, plain(34.0), Align::Left);
            match switch {
                Some(on) => icons::switch(c, Rect::new(w - 169.0, middle - 28.0, 106.0, 56.0), *on),
                None => {
                    c.text(w - 126.0, middle + 11.0, progress, plain(33.0), Align::Right);
                    icons::chevron(c, w - 85.0, middle, 20.0);
                }
            }
            self.touch.push((Rect::new(0.0, y, w, tall), *action));
        }
        let bottom = top + 111.0 + rows.len() as f32 * tall;
        if more > 0 {
            c.fill(Rect::new(63.0, bottom - 1.0, w - 126.0, 2.0), BLACK);
        }
        (bottom, tall)
    }

    pub(super) fn draw_fonts(&mut self, c: &mut Canvas, from: usize) {
        const ROW: f32 = 109.0;
        let top = self.sheet_title(c, "Font Family", Tab::Font);
        let (w, h) = (c.width(), c.height());
        let current = self.settings.look.family.clone();
        // The book's own comes first, if it has one.
        let own = self.shows_own_font();
        let choices: Vec<Option<usize>> = self.has_own_font().then_some(None).into_iter().chain((0..self.families.len()).map(Some)).collect();
        let rows = ((h - top - 156.0 - 40.0) / ROW) as usize;
        let from = self.begin_list(from, rows, choices.len().div_ceil(2));
        self.panel = Panel::Fonts { top: from };
        let wide = (w - 190.0) / 2.0;
        for (n, choice) in choices.iter().skip(from * 2).take(rows * 2).enumerate() {
            let x = 147.0 + (n % 2) as f32 * wide;
            let y = top + 211.0 + (n / 2) as f32 * ROW;
            let place = Rect::new(x - 50.0, y - 54.0, wide - 20.0, ROW);
            let Some(index) = *choice else {
                icons::radio(c, x, y, own);
                let family = self.own_font_sample(c);
                c.text(x + 43.0, y + 12.0, OWN_FONT, Type { family: family.as_deref(), ..plain(36.0) }, Align::Left);
                self.touch.push((place, Action::OwnFont));
                continue;
            };
            let family = &self.families[index];
            c.add_font(&family.name, &family.files[0]);
            icons::radio(c, x, y, !own && family.name == current);
            let t = Type { family: Some(&family.name), ..plain(36.0) };
            let name = c.fit(&family.name, t, wide - 100.0);
            c.text(x + 43.0, y + 12.0, &name, t, Align::Left);
            self.touch.push((place, Action::Family(index)));
        }
        self.scroll_bar(c, w - 40.0, top + 150.0, rows as f32 * ROW, from);
    }

    pub(super) fn draw_progress(&mut self, c: &mut Canvas) {
        let top = self.sheet_title(c, "Reading Progress", Tab::More);
        let times = self.settings.times();
        let choices = PROGRESS.into_iter().filter(|(progress, _)| times || matches!(progress, Progress::Page | Progress::Nothing));
        for (index, (progress, name)) in choices.enumerate() {
            let y = top + 211.0 + index as f32 * 109.0;
            icons::radio(c, 147.0, y, progress == self.settings.progress);
            c.text(190.0, y + 12.0, name, plain(36.0), Align::Left);
            self.touch.push((Rect::new(0.0, y - 54.0, c.width(), 109.0), Action::Progress(progress)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::minutes;

    #[test]
    fn time_left_reads_naturally() {
        assert_eq!(minutes(10.0), "1 min");
        assert_eq!(minutes(360.0), "6 mins");
        assert_eq!(minutes(3600.0), "1 hr");
        assert_eq!(minutes(10500.0), "2 hrs 55 mins");
    }
}
