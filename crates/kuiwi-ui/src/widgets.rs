//! Pieces that several screens share.

use std::time::{Duration, Instant};

use kuiwi_book::Page;

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::related::show_number;
use crate::state::View;
use crate::{BookInfo, Status, icons};

pub fn file_size(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB", bytes.div_ceil(1000)) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}

/// The action under a finger. Later areas lie on top of earlier ones.
pub fn hit<A: Copy>(touch: &[(Rect, A)], x: f32, y: f32) -> Option<A> {
    touch.iter().rev().find(|(area, _)| area.contains(x, y)).map(|(_, action)| *action)
}

pub(crate) fn triple_tap(tapped: &mut (u32, Instant)) -> bool {
    let (count, last) = *tapped;
    let next = if last.elapsed() < Duration::from_millis(900) { count + 1 } else { 1 };
    *tapped = (next % 3, Instant::now());
    next == 3
}

/// The clock, the handle and the battery. Returns the part that opens Quick Actions.
pub fn status_bar(c: &mut Canvas, status: &Status) -> Rect {
    let w = c.width();
    c.text(29.0, 60.0, &status.time, plain(29.0), Align::Left);
    icons::handle(c, w / 2.0, 28.0);
    icons::battery(c, w - 29.0, 51.0, status.battery, status.charging);
    let wide = c.text(w - 93.0, 60.0, &format!("{}%", status.battery), plain(29.0), Align::Right);
    if status.airplane {
        icons::airplane(c, w - 129.0 - wide, 50.0, 18.0, BLACK);
    } else if status.online {
        icons::wireless(c, w - 128.0 - wide, 49.0, BLACK);
    } else {
        icons::wireless_alone(c, w - 128.0 - wide, 49.0, BLACK);
    }
    let mut left = w - 180.0 - wide;
    if status.hot {
        icons::thermometer(c, left, 50.0);
        left -= 40.0;
    }
    // It keeps Wi-Fi on, and lets others in.
    for (name, _) in [("SSH", status.ssh == Some(true)), ("Sharing", status.shared)].into_iter().filter(|(_, on)| *on) {
        let t = bold(20.0);
        let wide = c.text_width(name, t) + 18.0;
        let r = Rect::new(left + 20.0 - wide, 34.0, wide, 32.0);
        c.panel(r, 7.0, 2.0, BLACK, WHITE);
        c.text(r.x + r.w / 2.0, 57.0, name, t, Align::Center);
        left = r.x - 30.0;
    }
    Rect::new(0.0, 0.0, w, 95.0)
}

/// Four words that people compare, in two lines.
pub fn sentence(c: &mut Canvas, y: f32, sentence: &str) {
    let middle = sentence.match_indices(' ').nth(1).map_or(sentence.len(), |(at, _)| at);
    for (line, y) in [(&sentence[..middle], y), (sentence[middle..].trim_start(), y + 95.0)] {
        c.text(c.width() / 2.0, y, line, bold(80.0), Align::Center);
    }
}

/// Where a list has been scrolled to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct List {
    pub top: usize,
    /// How many rows fit, and how many there are.
    pub rows: usize,
    pub total: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scroll {
    Page(bool),
    /// Along the bar: where it starts, and its length.
    To(f32, f32),
}

impl List {
    /// Notes the length of a list about to be drawn, and keeps `top` inside it.
    pub fn begin(&mut self, rows: usize, total: usize) {
        *self = Self { top: self.top.min(total.saturating_sub(rows)), rows: rows.max(1), total };
    }

    /// Returns whether it moved.
    pub fn scroll(&mut self, scroll: Scroll, y: f32) -> bool {
        let last = self.total.saturating_sub(self.rows);
        let top = match scroll {
            Scroll::Page(true) => (self.top + self.rows).min(last),
            Scroll::Page(false) => self.top.saturating_sub(self.rows),
            Scroll::To(start, length) => {
                let along = ((y - start) / length).clamp(0.0, 1.0);
                ((along * self.total as f32 - self.rows as f32 / 2.0).max(0.0) as usize).min(last)
            }
        };
        std::mem::replace(&mut self.top, top) != top
    }

    /// Arrows above and below a bar. Nothing when everything fits.
    pub fn bar(&self, c: &mut Canvas, x: f32, y: f32, height: f32) -> Vec<(Rect, Scroll)> {
        if self.total <= self.rows {
            return Vec::new();
        }
        let (start, length) = (y + 61.0, height - 122.0);
        // Nothing in gray, as what moves is first drawn in black and white only, and would stay black where it has been.
        let (up, down) = (self.top > 0, self.top + self.rows < self.total);
        // Hollow where there is nothing further on.
        let mut arrow = |tip: f32, base: f32, on: bool| {
            let corners = [(x - 16.0, base), (x, tip), (x + 16.0, base)];
            if on {
                c.shape(&corners, BLACK);
            } else {
                c.lines(&[corners[0], corners[1], corners[2], corners[0], corners[1]], 2.0, BLACK);
            }
        };
        arrow(y, y + 19.0, up);
        arrow(y + height, y + height - 19.0, down);
        let share = |n: usize| n as f32 / self.total as f32 * length;
        c.fill(Rect::new(x - 1.0, start, 2.0, length), BLACK);
        c.panel(Rect::new(x - 5.0, start + share(self.top), 10.0, share(self.rows).max(40.0)), 5.0, 5.0, BLACK, BLACK);
        let around = |y: f32, h: f32| Rect::new(x - 45.0, y, 90.0, h);
        vec![
            (around(start, length), Scroll::To(start, length)),
            (around(y - 30.0, 88.0), Scroll::Page(false)),
            (around(y + height - 58.0, 88.0), Scroll::Page(true)),
        ]
    }
}

/// The lower part of the screen, with a handle to push it away. Returns its top.
pub fn sheet(c: &mut Canvas, height: f32) -> f32 {
    let (w, h) = (c.width(), c.height());
    let top = h - height;
    c.fill(Rect::new(0.0, top, w, height), WHITE);
    c.fill(Rect::new(0.0, top, w, 8.0), BLACK);
    icons::handle(c, w / 2.0, top + 42.0);
    top
}

/// A round-ended button, with `pad` at each end. Returns where it is.
#[allow(clippy::too_many_arguments)]
pub fn pill(c: &mut Canvas, x: f32, y: f32, pad: f32, text: &str, icon: Option<icons::Icon>, on: bool, enabled: bool) -> Rect {
    let ink = if on { WHITE } else if enabled { BLACK } else { GRAY };
    let t = Type { gray: ink, ..plain(33.0) };
    let inset = if icon.is_some() { 107.0 } else { pad };
    let r = Rect::new(x, y, c.text_width(text, t) + inset + pad, 85.0);
    c.panel(r, 42.5, 2.0, if on { BLACK } else { GRAY + 40 }, if on { BLACK } else { WHITE });
    if let Some(icon) = icon {
        icon(c, x + 55.0, y + 42.5, ink);
    }
    c.text(x + inset, y + 54.0, text, t, Align::Left);
    r
}

/// Pills beside each other: what each says, its icon, and whether it is on. Returns where they are.
pub fn pill_row(c: &mut Canvas, y: f32, pills: &[(&str, Option<icons::Icon>, bool)]) -> Vec<Rect> {
    const GAP: f32 = 15.0;
    let words: f32 = pills.iter().map(|(name, ..)| c.text_width(name, plain(33.0))).sum();
    let icons = pills.iter().filter(|(_, icon, _)| icon.is_some()).count() as f32;
    let width = |pad| words + icons * 107.0 + (2.0 * pills.len() as f32 - icons) * pad + pills.len().saturating_sub(1) as f32 * GAP;
    let pad = if width(35.0) > c.width() - 113.0 { 16.0 } else { 35.0 };
    let mut x = ((c.width() - width(pad)) / 2.0).min(93.0);
    let place = |(name, icon, on): &(&str, Option<icons::Icon>, bool)| {
        let r = pill(c, x, y, pad, name, *icon, *on, true);
        x += r.w + GAP;
        r
    };
    pills.iter().map(place).collect()
}

/// The title of a part of a sheet.
pub fn heading(c: &mut Canvas, y: f32, text: &str) {
    c.text(93.0, y, text, bold(36.0), Align::Left);
    c.fill(Rect::new(36.0, y + 36.0, c.width() - 72.0, 4.0), BLACK);
}

/// The bar above books, with what they are filtered and sorted by, and which way. Returns where to press for filters, and for sorting.
pub fn tools(c: &mut Canvas, only: &str, sort: &str, descending: bool) -> (Rect, Rect) {
    const LINE: f32 = 277.0;
    let w = c.width();
    let sort = if sort == "Published" { "Date" } else { sort };
    icons::sort(c, w - 58.0, 266.0, descending);
    let sorted = c.text(w - 100.0, LINE, sort, bold(29.0), Align::Right);
    icons::filters(c, 58.0, 266.0);
    // With room for an icon between both.
    let only = c.fit(only, bold(29.0), w - 360.0 - sorted);
    let wide = if only.is_empty() { 0.0 } else { c.text(100.0, LINE, &only, bold(29.0), Align::Left) };
    c.fill(Rect::new(0.0, 317.0, w, 3.0), LIGHT);
    (Rect::new(0.0, 213.0, 130.0 + wide, 105.0), Rect::new(w - 130.0 - sorted, 213.0, 130.0 + sorted, 105.0))
}

/// Left of books, in line with the search above them, and right of them for the bar.
const MARGIN: f32 = 40.0;
const STRIP: f32 = 70.0;

/// The bar beside a list of books, close to the edge. A finger has all of the strip for it.
pub fn book_bar(c: &mut Canvas, list: &List, area: Rect) -> Vec<(Rect, Scroll)> {
    list.bar(c, c.width() - STRIP / 2.0, area.y + 40.0, area.h - 80.0)
}

/// Lays books out as covers, three across. Returns the size of a cover, and the place of each one on the screen.
pub fn grid(area: Rect, list: &mut List, count: usize) -> ((f32, f32), Vec<(usize, Rect)>) {
    const ACROSS: usize = 3;
    const GAP: f32 = 29.0;
    let wide = ((area.w - MARGIN - STRIP - GAP * (ACROSS - 1) as f32) / ACROSS as f32).floor();
    let tall = (wide * 1.542).round();
    let rows = ((area.h - 28.0 + GAP) / (tall + GAP)).max(1.0) as usize;
    list.begin(rows, count.div_ceil(ACROSS));
    let first = list.top * ACROSS;
    // One more row peeks out below.
    let places = (first..count.min(first + (rows + 1) * ACROSS)).map(|n| {
        let (row, column) = ((n - first) / ACROSS, n % ACROSS);
        (n, Rect::new(MARGIN + column as f32 * (wide + GAP), area.y + 28.0 + row as f32 * (tall + GAP), wide, tall))
    });
    ((wide, tall), places.collect())
}

/// Those just off the screen, for getting them ready: twice as many as there are on it further on, and then as many before.
pub fn nearby(places: &[(usize, Rect)], count: usize) -> impl Iterator<Item = usize> + use<> {
    let (first, end) = (places.first().map_or(0, |(n, _)| *n), places.last().map_or(0, |(n, _)| n + 1));
    (end..count.min(end + 2 * places.len())).chain(first.saturating_sub(places.len())..first)
}

pub const VIEWS: [(View, &str, icons::Icon); 3] = [(View::Grid, "Grid", icons::grid), (View::List, "List", icons::list), (View::Compact, "Compact", icons::rows)];
/// The height of a row in a list, and in a compact one.
pub const ROW: f32 = 244.0;
pub const SLIM: f32 = 92.0;

/// Lays books out one below the other, each this high. Returns the place of each one on the screen.
pub fn rows(area: Rect, list: &mut List, count: usize, high: f32) -> Vec<(usize, Rect)> {
    let rows = ((area.h - 8.0) / high).max(1.0) as usize;
    list.begin(rows, count);
    let top = list.top;
    (top..count.min(top + rows + 1)).map(|n| (n, Rect::new(0.0, area.y + 8.0 + (n - top) as f32 * high, area.w - STRIP, high))).collect()
}

/// The cover, title and author of a book in such a row. Returns where the cover is.
pub fn book_row(c: &mut Canvas, book: &BookInfo, picture: Option<&Page>, r: Rect) -> Rect {
    let place = cover(c, book, picture, Rect::new(36.0, r.y + 15.0, 143.0, 215.0));
    let inside = r.w - 308.0;
    let title = c.fit(&book.title, bold(33.0), inside);
    c.text(208.0, r.y + 47.0, &title, bold(33.0), Align::Left);
    let author = c.fit(&book.author, plain(29.0), inside);
    c.text(208.0, r.y + 92.0, &author, plain(29.0), Align::Left);
    c.fill(Rect::new(36.0, r.y + r.h - 1.0, r.w - 36.0, 2.0), BLACK);
    place
}

/// A book in as little room as possible, with something about it on the right, which ends at `right`.
pub fn slim_row(c: &mut Canvas, title: &str, below: &str, sign: Sign, more: &str, right: f32, r: Rect) {
    let middle = r.y + r.h / 2.0;
    match sign {
        Sign::None => {}
        Sign::Tick => c.lines(&[(43.0, middle), (53.0, middle + 10.0), (70.0, middle - 11.0)], 5.0, BLACK),
        Sign::Part(part) => icons::pie(c, 56.0, middle, 13.0, part),
    }
    let wide = if more.is_empty() { 0.0 } else { c.text(right, middle + 10.0, more, plain(29.0), Align::Right) + 25.0 };
    let inside = right - wide - 95.0;
    let title = c.fit(title, bold(31.0), inside);
    c.text(95.0, r.y + 41.0, &title, bold(31.0), Align::Left);
    let below = c.fit(below, plain(25.0), inside);
    c.text(95.0, r.y + 75.0, &below, plain(25.0), Align::Left);
    c.fill(Rect::new(36.0, r.y + r.h - 1.0, r.w - 36.0, 2.0), LIGHT);
}

/// What comes before the word on a badge.
#[derive(Clone, Copy, PartialEq)]
pub enum Sign {
    None,
    Tick,
    /// A circle filled this far.
    Part(f32),
}

/// A label at the bottom of a cover, where few covers have their title. One with a tick is black.
/// Returns where it is.
pub fn badge(c: &mut Canvas, cover: Rect, word: &str, sign: Sign) -> Rect {
    const HEIGHT: f32 = 46.0;
    let (ink, paper) = if sign == Sign::Tick { (WHITE, BLACK) } else { (BLACK, WHITE) };
    let t = Type { gray: ink, ..bold(25.0) };
    let room = if sign == Sign::None { 0.0 } else { 34.0 };
    let wide = c.text_width(word, t) + room + 34.0;
    let (x, y) = (cover.x + 12.0, cover.y + cover.h - HEIGHT - 12.0);
    let middle = y + HEIGHT / 2.0;
    // A thin line of the other colour keeps it apart from any picture.
    let r = Rect::new(x, y, wide, HEIGHT);
    c.panel(r, HEIGHT / 2.0, 2.5, ink, paper);
    match sign {
        Sign::None => {}
        Sign::Tick => c.lines(&[(x + 17.0, middle), (x + 25.0, middle + 8.0), (x + 39.0, middle - 9.0)], 4.5, ink),
        Sign::Part(part) => icons::pie(c, x + 28.0, middle, 12.0, part),
    }
    c.text(x + 17.0 + room, middle + 9.0, word, t, Align::Left);
    r
}

/// A menu hanging from the top right corner at `right` and `top`. Returns where each item is.
pub fn menu(c: &mut Canvas, right: f32, top: f32, items: &[&str]) -> (Rect, Vec<Rect>) {
    menu_with_gray(c, right, top, items, None)
}

/// The same with one item that is there but cannot be chosen.
pub fn menu_with_gray(c: &mut Canvas, right: f32, top: f32, items: &[&str], gray: Option<usize>) -> (Rect, Vec<Rect>) {
    let t = plain(36.0);
    let wide = items.iter().map(|item| c.text_width(item, t)).fold(320.0, f32::max) + 124.0;
    let step = 105.0;
    let r = Rect::new(right - wide, top, wide, step * items.len() as f32 + 46.0);
    c.fill(r, BLACK);
    c.fill(Rect::new(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0), WHITE);
    let places = items.iter().enumerate().map(|(n, item)| {
        let y = r.y + 23.0 + n as f32 * step;
        let t = if gray == Some(n) { Type { gray: GRAY, ..t } } else { t };
        c.text(r.x + 63.0, y + 65.0, item, t, Align::Left);
        Rect::new(r.x, y, r.w, step)
    });
    let places = places.collect();
    (r, places)
}

/// A question or a message in the middle of the screen. Returns where it is, and where each button is.
pub fn dialog(c: &mut Canvas, title: &str, text: &str, buttons: &[&str]) -> (Rect, Vec<Rect>) {
    dialog_below(c, 0.0, title, text, buttons)
}

/// The same with room for something above the title.
pub fn dialog_below(c: &mut Canvas, room: f32, title: &str, text: &str, buttons: &[&str]) -> (Rect, Vec<Rect>) {
    let (w, h) = (c.width(), c.height());
    let wide = (w - 200.0).min(1050.0);
    let lines = (h / 52.0 / 2.0) as usize;
    let used = c.count_lines(wide - 120.0, lines, text, plain(36.0));
    let r = Rect::new((w - wide) / 2.0, h * 0.3 - room / 2.0, wide, 320.0 + room + used as f32 * 54.0);
    c.panel(r, 8.0, 6.0, BLACK, WHITE);
    let name = c.fit(title, bold(42.0), wide - 120.0);
    c.text(r.x + 60.0, r.y + room + 98.0, &name, bold(42.0), Align::Left);
    c.paragraph(r.x + 60.0, r.y + room + 180.0, wide - 120.0, 54.0, lines, text, plain(36.0), None);
    let mut right = r.x + r.w - 65.0;
    let mut places: Vec<Rect> = buttons
        .iter()
        .rev()
        .map(|name| {
            let wide = c.text(right, r.y + r.h - 62.0, name, bold(36.0), Align::Right);
            let place = Rect::new(right - wide - 40.0, r.y + r.h - 132.0, wide + 80.0, 120.0);
            right -= wide + 90.0;
            place
        })
        .collect();
    places.reverse();
    (r, places)
}

/// An address for the camera of a phone.
pub fn qr_code(c: &mut Canvas, text: &str, r: Rect) {
    let Ok(code) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else { return };
    // Whole pixels, so that every square is the same size.
    let count = code.size();
    let step = ((r.w * c.scale()) / count as f32).floor().max(1.0) / c.scale();
    let (left, top) = (r.x + (r.w - step * count as f32) / 2.0, r.y + (r.h - step * count as f32) / 2.0);
    for y in 0..count {
        for x in (0..count).filter(|x| code.get_module(*x, y)) {
            c.fill(Rect::new(left + x as f32 * step, top + y as f32 * step, step, step), BLACK);
        }
    }
}

/// A list to choose from in the middle of the screen: names, with a few words about each or none. Returns where each is.
pub fn choices(c: &mut Canvas, title: &str, rows: &[(&str, &str)]) -> (Rect, Vec<Rect>) {
    const HEAD: f32 = 140.0;
    // Names by themselves need less room.
    let each = if rows.iter().all(|(_, about)| about.is_empty()) { 116.0 } else { 136.0 };
    let (w, h) = (c.width(), c.height());
    let wide = (w - 200.0).min(900.0);
    let tall = HEAD + each * rows.len() as f32 + 12.0;
    let r = Rect::new((w - wide) / 2.0, (h - tall) / 2.0, wide, tall);
    c.panel(r, 8.0, 6.0, BLACK, WHITE);
    c.text(r.x + 60.0, r.y + 88.0, title, bold(42.0), Align::Left);
    let row = |(n, (name, about)): (usize, &(&str, &str))| {
        let place = Rect::new(r.x, r.y + HEAD + each * n as f32, wide, each);
        c.fill(Rect::new(place.x + 30.0, place.y - 1.0, wide - 60.0, 2.0), LIGHT);
        let y = place.y + if about.is_empty() { each / 2.0 + 13.0 } else { 60.0 };
        c.text(place.x + 60.0, y, name, plain(38.0), Align::Left);
        c.text(place.x + 60.0, y + 42.0, about, plain(27.0), Align::Left);
        place
    };
    (r, rows.iter().enumerate().map(row).collect())
}

/// The grays of a book without a cover, and of the line around one with a cover.
const BLANK: u8 = 236;
const SPINE: u8 = 72;
const EDGE: u8 = 96;

/// Draws a cover, or something in its place. Returns where it ended up, as covers have different shapes.
pub fn cover(c: &mut Canvas, book: &BookInfo, cover: Option<&Page>, r: Rect) -> Rect {
    if let Some(cover) = cover {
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
        outline(c, place, EDGE);
        return place;
    }
    // A plain book: its spine at the left, then the title and the author.
    let k = r.w / 343.0;
    c.fill(r, SPINE);
    let spine = (26.0 * k).max(7.0);
    c.fill(Rect::new(r.x + spine, r.y + 2.0, r.w - spine - 2.0, r.h - 4.0), BLANK);
    let icon = if book.document { icons::document } else { icons::book };
    // Too small for words.
    if k > 0.2 && k < 0.45 {
        icon(c, r.x + (r.w + spine) / 2.0, r.y + r.h / 2.0, 42.0);
        return r;
    }
    let (left, inside) = (r.x + spine + 24.0 * k, r.w - spine - 44.0 * k);
    let gap = 43.0 * k;
    let (lines, _) = c.paragraph(left, r.y + 72.0 * k, inside, gap, 5, &book.title, bold(34.0 * k), None);
    let y = r.y + 72.0 * k + lines.max(1) as f32 * gap;
    c.fill(Rect::new(left, y - 16.0 * k, 60.0 * k, 4.0 * k), BLACK);
    c.paragraph(left, y + 34.0 * k, inside, 38.0 * k, 2, &book.author, plain(28.0 * k), None);
    r
}

pub fn outline(c: &mut Canvas, r: Rect, gray: u8) {
    for (x, y, w, h) in [(r.x, r.y, r.w, 2.0), (r.x, r.y + r.h - 2.0, r.w, 2.0), (r.x, r.y, 2.0, r.h), (r.x + r.w - 2.0, r.y, 2.0, r.h)] {
        c.fill(Rect::new(x, y, w, h), gray);
    }
}

/// Whether a book is new or finished, or how much of it has been read. The badge is 44 tall.
pub fn progress(c: &mut Canvas, x: f32, y: f32, book: &BookInfo) {
    if book.finished || book.is_new() {
        let word = if book.finished { "Read" } else { "Unread" };
        let wide = c.text_width(word, bold(29.0)) + 26.0;
        c.panel(Rect::new(x, y, wide, 44.0), 4.0, 4.0, BLACK, BLACK);
        c.text(x + wide / 2.0, y + 33.0, word, Type { gray: WHITE, ..bold(29.0) }, Align::Center);
        return;
    }
    let bar = Rect::new(x, y + 23.0, 207.0, 11.0);
    c.panel(bar, 5.0, 5.0, 220, 220);
    let done = (bar.w * book.percent as f32 / 100.0).max(11.0);
    c.panel(Rect { w: done, ..bar }, 5.0, 5.0, 64, 64);
    c.text(x + 222.0, y + 38.0, &format!("{}% Read", book.percent), plain(29.0), Align::Left);
}

pub struct About {
    pub frame: Rect,
    /// The cover and the title.
    pub book: [Rect; 2],
    /// The author's name, where there are things to do.
    pub author: Option<Rect>,
    /// Where each thing to do is.
    pub actions: Vec<Rect>,
    pub scroll: Vec<(Rect, Scroll)>,
}

/// A pane that says what a book is, with things to do below.
pub fn about(c: &mut Canvas, book: &BookInfo, picture: Option<&Page>, actions: &[&str], list: &mut List) -> About {
    const HEAD: f32 = 368.0;
    const ROW: f32 = 108.0;
    const LINE: f32 = 47.0;
    let (w, h) = (c.width(), c.height());
    let (t, inside) = (plain(31.0), w - 160.0);
    let below = actions.len() as f32 * ROW;
    // Some of the screen behind stays in sight.
    let most = ((h * 0.85 - HEAD - below - 60.0) / LINE).max(1.0) as usize;
    let text = if book.description.is_empty() { Vec::new() } else { c.break_lines(inside, &book.description, t) };
    let lines = text.len().min(most);
    list.begin(most, text.len());
    let mut scroll = Vec::new();
    let words = if lines > 0 { lines as f32 * LINE + 60.0 } else { 0.0 };
    let height = HEAD + words + below;
    let top = sheet(c, height);

    let picture_at = Rect::new(52.0, top + 113.0, 143.0, 215.0);
    cover(c, book, picture, picture_at);
    let (left, wide) = (229.0, w - 229.0 - 52.0);
    let (used, _) = c.paragraph(left, top + 145.0, wide, 44.0, 2, &book.title, bold(33.0), None);
    let title = Rect::new(left, top + 105.0, wide, used.max(1) as f32 * 44.0 + 6.0);
    let mut y = top + 145.0 + used.max(1) as f32 * 44.0;
    let by: Vec<&str> = [Some(book.author.as_str()), book.year()].into_iter().flatten().filter(|text| !text.is_empty()).collect();
    let mut author = None;
    if !by.is_empty() {
        let by = c.fit(&by.join("  |  "), plain(29.0), wide);
        c.text(left, y, &by, plain(29.0), Align::Left);
        if !actions.is_empty() && !book.author.is_empty() {
            let long = c.text_width(&book.author, plain(29.0)).min(wide);
            c.fill(Rect::new(left, y + 7.0, long, 2.0), BLACK);
            author = Some(Rect::new(left - 20.0, y - 44.0, long.max(160.0) + 40.0, 70.0));
        }
        y += 16.0;
    } else {
        y -= 28.0;
    }
    if !book.series.is_empty() {
        let series = if book.number > 0 { format!("Book {} of {}", show_number(book.number), book.series) } else { book.series.clone() };
        let series = c.fit(&series, plain(29.0), wide);
        c.text(left, y + 24.0, &series, plain(29.0), Align::Left);
        y += 40.0;
    }
    // Without a file, it is not here to be read.
    if !book.path.as_os_str().is_empty() {
        progress(c, left, y, book);
    }

    let mut y = top + HEAD;
    if lines > 0 {
        c.fill(Rect::new(0.0, y - 4.0, w, 4.0), BLACK);
        for (n, line) in text.iter().skip(list.top).take(most).enumerate() {
            c.text(52.0, y + 56.0 + n as f32 * LINE, line, t, Align::Left);
        }
        scroll = list.bar(c, w - 58.0, y + 24.0, words - 48.0);
        y += words;
    }
    let actions = actions
        .iter()
        .map(|name| {
            let place = Rect::new(0.0, y, w, ROW);
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), BLACK);
            c.text(52.0, y + 66.0, name, plain(33.0), Align::Left);
            y += ROW;
            place
        })
        .collect();
    About { frame: Rect::new(0.0, top, w, height), book: [picture_at, title], author, actions, scroll }
}

/// The search field at the top of the screen. Returns the field, the place to press for searching, and the close button.
pub fn search_field(c: &mut Canvas, query: &str, hint: &str, typing: bool) -> (Rect, Rect, Rect) {
    let w = c.width();
    let field = Rect::new(37.0, 109.0, w - 160.0, 99.0);
    c.panel(field, 49.0, if typing { 5.0 } else { 2.0 }, BLACK, WHITE);
    icons::search(c, 113.0, 158.0, 40.0);
    let shown = if query.is_empty() { hint.to_string() } else { c.fit(query, plain(36.0), field.w - 260.0) };
    let t = Type { gray: if query.is_empty() { GRAY } else { BLACK }, ..plain(36.0) };
    let width = c.text(162.0, 171.0, &shown, t, Align::Left);
    if typing {
        c.fill(Rect::new(162.0 + if query.is_empty() { -3.0 } else { width + 3.0 }, 136.0, 3.0, 44.0), BLACK);
    }
    let go = Rect::new(field.x + field.w - 120.0, 109.0, 120.0, 99.0);
    if typing && !query.is_empty() {
        icons::forward(c, field.x + field.w - 62.0, 158.0);
    }
    icons::cross(c, w - 58.0, 158.0);
    (field, go, Rect::new(w - 120.0, 90.0, 120.0, 130.0))
}

/// What was looked for before. Returns the link that forgets it all, and where each one is.
pub fn recent_searches(c: &mut Canvas, searches: &[String]) -> (Rect, Vec<Rect>) {
    let w = c.width();
    c.text(37.0, 300.0, "Recent searches", bold(34.0), Align::Left);
    let t = plain(29.0);
    let wide = c.text(w - 37.0, 300.0, "Clear history", t, Align::Right);
    c.fill(Rect::new(w - 37.0 - wide, 306.0, wide, 2.0), BLACK);
    let places = searches.iter().enumerate().map(|(n, search)| {
        let y = 370.0 + n as f32 * 92.0;
        let search = c.fit(search, plain(36.0), w - 160.0);
        c.text(66.0, y, &search, plain(36.0), Align::Left);
        Rect::new(0.0, y - 58.0, w, 92.0)
    });
    let places = places.collect();
    (Rect::new(w - 100.0 - wide, 250.0, wide + 100.0, 80.0), places)
}

#[cfg(test)]
mod tests {
    use super::{List, Scroll};

    #[test]
    fn lists_scroll_without_leaving_their_ends() {
        let mut list = List::default();
        list.begin(4, 10);
        assert!(list.scroll(Scroll::Page(true), 0.0));
        assert!(list.scroll(Scroll::Page(true), 0.0));
        assert_eq!(list.top, 6);
        assert!(!list.scroll(Scroll::Page(true), 0.0));
        assert!(list.scroll(Scroll::To(100.0, 200.0), 100.0));
        assert_eq!(list.top, 0);
        list.top = 6;
        list.begin(4, 3);
        assert_eq!(list.top, 0);
    }
}
