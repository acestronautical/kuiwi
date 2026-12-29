//! Pieces that several screens share.

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::{BookInfo, Status, icons};

/// The action under a finger. Later areas lie on top of earlier ones.
pub fn hit<A: Copy>(touch: &[(Rect, A)], x: f32, y: f32) -> Option<A> {
    touch.iter().rev().find(|(area, _)| area.contains(x, y)).map(|(_, action)| *action)
}

/// The clock, the handle and the battery. Returns the part that opens Quick Actions.
pub fn status_bar(c: &mut Canvas, status: &Status) -> Rect {
    let w = c.width();
    c.text(29.0, 60.0, &status.time, plain(29.0), Align::Left);
    icons::handle(c, w / 2.0 - 3.0, 34.0, 1.0);
    icons::battery(c, w - 29.0, 51.0, status.battery, status.charging);
    let wide = c.text(w - 93.0, 60.0, &format!("{}%", status.battery), plain(29.0), Align::Right);
    if status.airplane {
        icons::airplane(c, w - 129.0 - wide, 50.0, 18.0, BLACK);
    }
    Rect::new(0.0, 0.0, w, 95.0)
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
        let shade = |on: bool| if on { BLACK } else { LIGHT };
        let (up, down) = (self.top > 0, self.top + self.rows < self.total);
        c.shape(&[(x - 18.0, y + 21.0), (x, y), (x + 18.0, y + 21.0)], shade(up));
        c.shape(&[(x - 18.0, y + height - 21.0), (x, y + height), (x + 18.0, y + height - 21.0)], shade(down));
        let share = |n: usize| n as f32 / self.total as f32 * length;
        c.panel(Rect::new(x - 5.0, start, 10.0, length), 5.0, 5.0, LIGHT, LIGHT);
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
    icons::handle(c, w / 2.0, top + 46.0, 1.0);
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

/// A menu hanging from the top right corner at `right` and `top`. Returns where each item is.
pub fn menu(c: &mut Canvas, right: f32, top: f32, items: &[&str]) -> (Rect, Vec<Rect>) {
    let t = plain(36.0);
    let wide = items.iter().map(|item| c.text_width(item, t)).fold(320.0, f32::max) + 124.0;
    let step = 105.0;
    let r = Rect::new(right - wide, top, wide, step * items.len() as f32 + 46.0);
    c.fill(r, BLACK);
    c.fill(Rect::new(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0), WHITE);
    let places = items.iter().enumerate().map(|(n, item)| {
        let y = r.y + 23.0 + n as f32 * step;
        c.text(r.x + 63.0, y + 65.0, item, t, Align::Left);
        Rect::new(r.x, y, r.w, step)
    });
    let places = places.collect();
    (r, places)
}

/// A question or a message in the middle of the screen. Returns where it is, and where each button is.
pub fn dialog(c: &mut Canvas, title: &str, text: &str, buttons: &[&str]) -> (Rect, Vec<Rect>) {
    let (w, h) = (c.width(), c.height());
    let wide = (w - 200.0).min(1050.0);
    let lines = (h / 52.0 / 2.0) as usize;
    // Drawn twice, as the box has to fit the words that go on top of it.
    let mut r = Rect::new((w - wide) / 2.0, h * 0.3, wide, 0.0);
    for _ in 0..2 {
        if r.h > 0.0 {
            c.panel(r, 8.0, 6.0, BLACK, WHITE);
        }
        let name = c.fit(title, bold(42.0), wide - 120.0);
        c.text(r.x + 60.0, r.y + 98.0, &name, bold(42.0), Align::Left);
        let (used, _) = c.paragraph(r.x + 60.0, r.y + 180.0, wide - 120.0, 54.0, lines, text, plain(36.0), None);
        r.h = 180.0 + used as f32 * 54.0 + 140.0;
    }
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

pub struct About {
    pub frame: Rect,
    pub close: Rect,
}

/// The window that says what a book is.
pub fn about(c: &mut Canvas, book: &BookInfo) -> About {
    let (w, h) = (c.width(), c.height());
    let frame = Rect::new(w * 0.23, -10.0, w * 0.7, 10.0);
    let inside = frame.w - 100.0;
    let most = ((h - 620.0) / 48.0).max(3.0) as usize;
    let mut r = frame;
    // Drawn twice, as the box has to fit the words that go on top of it.
    for _ in 0..2 {
        if r.h > 10.0 {
            c.panel(r, 0.0, 4.0, BLACK, WHITE);
        }
        c.text(r.x + 36.0, 79.0, "About This Book", bold(45.0), Align::Left);
        c.fill(Rect::new(r.x, 123.0, r.w, 4.0), BLACK);
        let left = r.x + 52.0;
        let (lines, _) = c.paragraph(left, 176.0, inside, 48.0, 4, &book.title, bold(38.0), None);
        let mut y = 176.0 + lines.max(1) as f32 * 48.0 - 6.0;
        for line in [book.author.clone(), book.year().map(|year| format!("Published {year}")).unwrap_or_default()] {
            if !line.is_empty() {
                let line = c.fit(&line, plain(29.0), inside);
                c.text(left, y, &line, plain(29.0), Align::Left);
                y += 44.0;
            }
        }
        c.fill(Rect::new(r.x + 34.0, y, r.w - 92.0, 2.0), BLACK);
        y += 66.0;
        let about = if book.description.is_empty() { "This book has no description." } else { &book.description };
        let (lines, _) = c.paragraph(left, y, inside, 48.0, most, about, plain(33.0), None);
        r.h = y + lines.max(1) as f32 * 48.0 + 20.0 - r.y;
    }
    icons::close(c, r.x + r.w - 64.0, 62.0);
    About { frame: r, close: Rect::new(r.x + r.w - 130.0, 0.0, 130.0, 123.0) }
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
