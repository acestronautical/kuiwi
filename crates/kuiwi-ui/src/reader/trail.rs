//! The way through a book: where reading stopped, and what was marked. For finding a place again after looking something up.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::menus::GRID_SHAPE;
use super::*;
use crate::canvas::{Align, BLACK, GRAY, Type, WHITE, bold, plain};
use crate::state::Stop;
use crate::{Clock, icons};

/// How many of the latest places where reading stopped are kept. Those before are just what someone has read.
const STOPPED: usize = 3;
/// The same for places that were left for another one, which also go after some time, in seconds.
const JUMPED: usize = 8;
const AGE: u64 = 30 * 24 * 60 * 60;
/// Dots on the slider that would be closer than this are one.
const APART: f32 = 24.0;
/// Nobody reads a page in less. It is only a look, or the pages turn by themselves in a bag.
const STAY: Duration = Duration::from_secs(5);
const ROW: f32 = 262.0;
/// How large the dots of the latest stops are. All before those have the last one.
const DOTS: [f32; 6] = [16.0, 13.0, 11.0, 9.0, 7.5, 6.0];
/// How near a finger has to be to a mark on the slider.
const REACH: f32 = 36.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Stop,
    Bookmark,
    Highlight,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    pub(super) page: usize,
    pub(super) kind: Kind,
    /// What was marked.
    text: String,
    /// In seconds since 1970, or 0 if nobody knows.
    at: u64,
    jumped: bool,
}

impl Entry {
    /// What happened there, and when.
    fn says(&self, when: String) -> String {
        if self.kind != Kind::Stop || when.is_empty() {
            return when;
        }
        let when = match when.split_once(", ") {
            Some((day @ ("Today" | "Yesterday"), time)) => format!("{}, {time}", day.to_lowercase()),
            _ if when.contains(" days ago") => when,
            _ => format!("on {when}"),
        };
        format!("{} {when}", if self.jumped { "Jumped from here" } else { "Stopped reading" })
    }
}

pub(super) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// When something was, seen from `now`, which is `clock` where the reader is.
fn when(at: u64, now: u64, clock: Clock, whole_day: bool) -> String {
    const DAY: i64 = 24 * 60;
    if at == 0 {
        return String::new();
    }
    let minutes = i64::from(clock.minutes()) - (now.saturating_sub(at) / 60) as i64;
    let (days, of_day) = (-minutes.div_euclid(DAY), minutes.rem_euclid(DAY) as u32);
    let time = Clock { hour: of_day / 60, minute: of_day % 60, ..clock }.time(whole_day);
    match days {
        ..=0 => format!("Today, {time}"),
        1 => format!("Yesterday, {time}"),
        2..=6 => format!("{days} days ago, {time}"),
        _ => clock.days_ago(days as u32).date(),
    }
}

/// Which stops are left, of those in order with the oldest first.
fn drop_old(stops: &mut Vec<Stop>, now: u64) {
    let (mut stopped, mut jumped) = (0, 0);
    let mut left: Vec<Stop> = std::mem::take(stops).into_iter().rev().collect();
    left.retain(|stop| {
        let count = if stop.jumped { &mut jumped } else { &mut stopped };
        *count += 1;
        *count <= if stop.jumped { JUMPED } else { STOPPED } && (!stop.jumped || now.saturating_sub(stop.at) < AGE)
    });
    left.reverse();
    *stops = left;
}

impl Reader {
    /// How many pages apart is still about the same place. Less in something short.
    pub(super) fn nearby(&self) -> usize {
        (self.book.pages() / 10).clamp(2, 10)
    }

    /// Called before leaving a page. If it was read, it is the one to come back to.
    pub(super) fn note_read(&mut self) {
        if self.turned.elapsed() >= STAY {
            self.read.clone_from(&self.state.place);
        }
    }

    /// Remembers the page that was read last, which may be long before this one. A stop nearby moves there. Called before jumping somewhere else, and when
    /// reading stops.
    pub(crate) fn stop_here(&mut self, jumped: bool) {
        self.note_read();
        let Some(place) = self.read.clone() else { return };
        let Some(page) = self.book.page_now(&place) else { return };
        let (near, book) = (self.nearby(), &self.book);
        self.state.stops.retain(|stop| stop.place != place && book.page_now(&stop.place).is_none_or(|other| other.abs_diff(page) > near));
        self.state.stops.push(Stop { place, at: now(), jumped });
        drop_old(&mut self.state.stops, now());
        self.changed = true;
    }

    /// Finds the page of one stop or mark, so that nobody has to wait for all of them later. Returns whether there was one left.
    pub(super) fn find_a_stop(&self) -> bool {
        let (state, marks) = (&self.state, self.settings.marks());
        let places = state.stops.iter().map(|stop| &stop.place).chain(state.bookmarks.iter().filter(|_| marks).map(|mark| &mark.place)).chain(state.highlights.iter().filter(|_| marks).map(|mark| &mark.start));
        let next = if self.book.is_laid_out() { places.into_iter().find(|place| !self.book.knows(place)) } else { None };
        if let Some(place) = next {
            self.book.page_now(place);
        }
        next.is_some()
    }

    /// The latest first. Marks from before there were times come last, in the order of the book.
    pub(super) fn trail(&self) -> Vec<Entry> {
        let entry = |place: &str, kind: Kind, text: &str, at: u64| Some(Entry { page: self.book.page_now(place)?, kind, text: text.into(), at, jumped: false });
        let stops = self.state.stops.iter().rev().filter_map(|stop| Some(Entry { jumped: stop.jumped, ..entry(&stop.place, Kind::Stop, "", stop.at)? }));
        let marks = self.settings.marks();
        let bookmarks = self.state.bookmarks.iter().filter(|_| marks).filter_map(|bookmark| entry(&bookmark.place, Kind::Bookmark, &bookmark.text, bookmark.at));
        let highlights = self.state.highlights.iter().filter(|_| marks).filter_map(|highlight| entry(&highlight.start, Kind::Highlight, &highlight.text, highlight.at));
        // Nobody needs to find the page they are on.
        let mut trail: Vec<Entry> = stops.filter(|stop| stop.page != self.page).chain(bookmarks).chain(highlights).collect();
        trail.sort_by_key(|entry| (std::cmp::Reverse(entry.at), if entry.at == 0 { entry.page } else { 0 }));
        trail
    }

    /// How far along the slider a page is, from 0 to 1.
    fn along(&self, page: usize) -> f32 {
        (page - 1) as f32 / self.book.pages().saturating_sub(1).max(1) as f32
    }

    /// The stops that have a dot on the slider, the latest first: where, how large, and the page. Of those that would touch, only
    /// the latest has one.
    fn dots(&self, start: f32, length: f32) -> Vec<(f32, f32, usize)> {
        let mut dots: Vec<(f32, f32, usize)> = Vec::new();
        for (n, stop) in self.trail().into_iter().filter(|entry| entry.kind == Kind::Stop).enumerate() {
            let x = start + self.along(stop.page) * length;
            if dots.iter().all(|(other, ..)| (other - x).abs() >= APART) {
                dots.push((x, DOTS[n.min(DOTS.len() - 1)], stop.page));
            }
        }
        dots
    }

    /// On the slider, stops are dots, of which the latest is the largest. Bookmarks hang below. There can be too many highlights
    /// for that.
    pub(super) fn draw_marks_along(&self, c: &mut Canvas, start: f32, length: f32, y: f32) {
        for entry in self.trail().iter().filter(|entry| entry.kind == Kind::Bookmark) {
            icons::ribbon(c, start + self.along(entry.page) * length, y + 9.0, 17.0, 27.0, true);
        }
        for (x, size, _) in self.dots(start, length).into_iter().rev() {
            c.dot(x, y, size + 3.0, WHITE);
            c.dot(x, y, size, BLACK);
        }
    }

    /// The page of a mark that a finger on the slider means.
    pub(super) fn mark_near(&self, x: f32, start: f32, length: f32) -> Option<usize> {
        let bookmarks = self.trail().into_iter().filter(|entry| entry.kind == Kind::Bookmark).map(|entry| (start + self.along(entry.page) * length, entry.page));
        let marks = self.dots(start, length).into_iter().map(|(x, _, page)| (x, page)).chain(bookmarks);
        let near = marks.map(|(mark, page)| ((mark - x).abs(), page)).filter(|(far, _)| *far <= REACH);
        near.min_by(|(a, _), (b, _)| a.total_cmp(b)).map(|(_, page)| page)
    }

    pub(super) fn draw_trail(&mut self, c: &mut Canvas, status: &Status, top: usize) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Nothing));
        let trail = self.trail();
        let list = Rect::new(0.0, 20.0, w, h - 321.0 - 20.0);
        let rows = (list.h / ROW).max(1.0) as usize;
        let top = self.begin_list(top, rows, trail.len());
        self.panel = Panel::Trail { top };
        let (small_h, s) = (ROW - 36.0, c.scale());
        let small_w = small_h / GRID_SHAPE;
        let size = ((small_w * s) as usize, (small_h * s) as usize);
        if size != self.small_size {
            self.small.clear();
            self.small_size = size;
        }
        self.wanted = trail.iter().skip(top).take(rows).map(|entry| entry.page).collect();
        self.nearby = trail.iter().skip(top + rows).take(rows).chain(trail.iter().take(top).skip(top.saturating_sub(rows))).map(|entry| entry.page).collect();
        if trail.is_empty() {
            let text = if self.settings.marks() {
                "Pages where you stop reading show up here, with your bookmarks and highlights."
            } else {
                "Pages where you stop reading show up here."
            };
            c.paragraph(150.0, h * 0.32, w - 300.0, 52.0, 3, text, plain(36.0), None);
        }
        let (now, whole_day) = (now(), self.settings.whole_day_clock);
        // Each stop has the dot that it has on the slider.
        let mut sizes = trail.iter().take(top).filter(|entry| entry.kind == Kind::Stop).count();
        for (row, entry) in trail.iter().skip(top).take(rows).enumerate() {
            let y = list.y + row as f32 * ROW;
            let picture = Rect::new(60.0, y + 18.0, small_w, small_h);
            c.fill(Rect::new(picture.x - 2.0, picture.y - 2.0, picture.w + 4.0, picture.h + 4.0), GRAY);
            c.fill(picture, WHITE);
            if let Some(small) = self.small.get(&entry.page) {
                c.place(small, picture.x, picture.y);
            }
            let (left, right) = (picture.x + small_w + 40.0, w - 130.0);
            let middle = left + 20.0;
            match entry.kind {
                Kind::Stop => {
                    c.dot(middle, y + 62.0, DOTS[sizes.min(DOTS.len() - 1)], BLACK);
                    sizes += 1;
                }
                Kind::Bookmark => icons::ribbon(c, middle, y + 44.0, 24.0, 36.0, true),
                Kind::Highlight => icons::pencil(c, middle, y + 62.0),
            }
            c.text(left + 60.0, y + 75.0, &format!("Page {}", self.book.number(entry.page)), bold(36.0), Align::Left);
            let chapter = self.chapter(entry.page).map(|chapter| self.chapters[chapter].title.clone()).unwrap_or_default();
            let gray = Type { gray: 90, ..plain(29.0) };
            let lines = [(chapter, plain(31.0)), (entry.text.clone(), Type { italic: true, ..plain(31.0) }), (entry.says(when(entry.at, now, status.clock, whole_day)), gray)];
            for (n, (text, t)) in lines.into_iter().filter(|(text, _)| !text.is_empty()).enumerate() {
                let text = c.fit(&text, t, right - left);
                c.text(left, y + 126.0 + n as f32 * 48.0, &text, t, Align::Left);
            }
            c.fill(Rect::new(60.0, y + ROW - 1.0, right - 60.0, 2.0), GRAY);
            self.touch.push((Rect::new(0.0, y, w - 90.0, ROW), Action::GoTo(entry.page)));
        }
        self.scroll_bar(c, w - 58.0, 150.0, list.h - 160.0, top);
        icons::close(c, w - 58.0, 58.0);
        self.touch.push((Rect::new(w - 120.0, 0.0, 120.0, 130.0), Action::Open(Panel::None)));
        self.page_slider(c, self.page);
        c.fill(Rect::new(0.0, h - 321.0, w, 3.0), BLACK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_stops_fall_off() {
        const NOW: u64 = 1_800_000_000;
        let left = |stops: &[(u64, bool)]| {
            let mut stops: Vec<Stop> = stops.iter().map(|(days, jumped)| Stop { place: days.to_string(), at: NOW - days * 86_400, jumped: *jumped }).collect();
            drop_old(&mut stops, NOW);
            stops.into_iter().map(|stop| stop.place).collect::<Vec<_>>()
        };
        assert_eq!(left(&[(9, false), (8, true), (7, false), (6, false), (5, false)]), ["8", "7", "6", "5"], "a novel, every night");
        assert_eq!(left(&[(400, false), (399, true), (300, false)]), ["400", "300"], "after a long break");
        assert_eq!(left(&(0..30).rev().map(|day| (day, true)).collect::<Vec<_>>()).len(), JUMPED);
    }

    #[test]
    fn times_are_told_as_people_say_them() {
        let clock = Clock { year: 2027, month: 1, day: 2, hour: 9, minute: 30 };
        let now = 1_800_000_000;
        let ago = |minutes: u64| when(now - minutes * 60, now, clock, true);
        assert_eq!([ago(0), ago(9 * 60 + 30), ago(9 * 60 + 31)], ["Today, 09:30", "Today, 00:00", "Yesterday, 23:59"]);
        assert_eq!([ago(2 * 1440), ago(6 * 1440), ago(7 * 1440)], ["2 days ago, 09:30", "6 days ago, 09:30", "Dec 26, 2026"]);
        assert_eq!((when(0, now, clock, true), when(now + 90, now, clock, false)), (String::new(), "Today, 9:30 AM".into()));
        let entry = |jumped: bool| Entry { page: 1, kind: Kind::Stop, text: String::new(), at: 1, jumped };
        assert_eq!(entry(false).says(ago(9 * 60 + 31)), "Stopped reading yesterday, 23:59");
        assert_eq!([2, 7].map(|days| entry(true).says(ago(days * 1440))), ["Jumped from here 2 days ago, 09:30", "Jumped from here on Dec 26, 2026"]);
    }
}
