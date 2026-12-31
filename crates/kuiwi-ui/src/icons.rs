//! Icons, which are Lucide's, and what shows how something is, which is drawn here.

mod lucide;

use crate::canvas::{BLACK, Canvas, GRAY, LIGHT, Rect, WHITE};

/// An icon on a square of this size. Lines are as thick in small icons as in large ones, except in very large ones.
fn line_icon(c: &mut Canvas, lines: &str, x: f32, y: f32, size: f32, ink: u8) {
    c.drawn(lines, 24.0, (4.0 * 24.0 / size).max(1.5), x, y, size, ink);
}

pub fn back(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::ARROW_LEFT, x, y, 60.0, BLACK);
}

pub fn contents(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::LIST, x, y, 48.0, BLACK);
}

pub fn close(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::X, x, y, 62.0, BLACK);
}

/// Points left when `size` is negative.
pub fn chevron(c: &mut Canvas, x: f32, y: f32, size: f32) {
    line_icon(c, if size < 0.0 { lucide::CHEVRON_LEFT } else { lucide::CHEVRON_RIGHT }, x, y, size.abs() * 2.8, BLACK);
}

/// A short round-ended bar, on anything that can be pulled or pushed away.
pub fn handle(c: &mut Canvas, x: f32, y: f32) {
    c.panel(Rect::new(x - 55.0, y - 5.0, 110.0, 10.0), 5.0, 1.0, BLACK, BLACK);
}

/// The kind of icon that can be drawn on black too.
pub type Icon = fn(&mut Canvas, f32, f32, u8);

pub fn forward(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::ARROW_RIGHT, x, y, 60.0, BLACK);
}

/// For those who work on Kuiwi.
pub fn terminal(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::SQUARE_TERMINAL, x, y, 46.0, ink);
}

pub fn clock(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::CLOCK, x, y, 50.0, ink);
}

pub fn calendar(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::CALENDAR, x, y, 48.0, ink);
}

/// Closes a whole screen, where `close` closes a window.
pub fn cross(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::X, x, y, 62.0, BLACK);
}

pub fn dots(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::ELLIPSIS_VERTICAL, x, y, 52.0, BLACK);
}

/// Dots in a circle, so that they show up on any picture.
pub fn dots_on_cover(c: &mut Canvas, x: f32, y: f32) {
    c.dot(x, y, 23.0, BLACK);
    c.dot(x, y, 20.5, WHITE);
    for dot in [-9.0, 0.0, 9.0] {
        c.dot(x + dot, y, 3.2, BLACK);
    }
}

/// A circle filled clockwise from the top, up to `part` of it.
pub fn pie(c: &mut Canvas, x: f32, y: f32, radius: f32, part: f32) {
    c.ring(x, y, radius, 2.5, BLACK);
    if part <= 0.0 {
        return;
    }
    let steps = (part.clamp(0.0, 1.0) * 48.0).round().max(2.0) as usize;
    let around = (0..=steps).map(|n| {
        let turn = std::f32::consts::TAU * n as f32 / 48.0;
        (x + radius * turn.sin(), y - radius * turn.cos())
    });
    let points: Vec<(f32, f32)> = std::iter::once((x, y)).chain(around).collect();
    c.shape(&points, BLACK);
}

pub fn filters(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::SLIDERS_HORIZONTAL, x, y, 52.0, BLACK);
}

/// An arrow beside a list.
pub fn sort(c: &mut Canvas, x: f32, y: f32, descending: bool) {
    line_icon(c, if descending { lucide::ARROW_DOWN_WIDE_NARROW } else { lucide::ARROW_UP_WIDE_NARROW }, x, y, 52.0, BLACK);
}

pub fn grid(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::LAYOUT_GRID, x, y, 46.0, ink);
}

pub fn list(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::LIST, x, y, 46.0, ink);
}

pub fn rows(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::ROWS_4, x, y, 44.0, ink);
}

/// A closed book, for one without a cover.
pub fn book(c: &mut Canvas, x: f32, y: f32, size: f32) {
    line_icon(c, lucide::BOOK, x, y, size * 1.15, BLACK);
}

/// A sheet of paper with a folded corner.
pub fn document(c: &mut Canvas, x: f32, y: f32, size: f32) {
    line_icon(c, lucide::FILE_TEXT, x, y, size * 1.15, BLACK);
}

/// An open book, seen from above.
pub fn open_book(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::BOOK_OPEN, x, y, 48.0, ink);
}

/// What a kiwi comes from.
pub fn egg(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::EGG, x, y, 48.0, ink);
}

/// `size` is half of how wide it is.
pub fn airplane(c: &mut Canvas, x: f32, y: f32, size: f32, ink: u8) {
    line_icon(c, lucide::PLANE, x, y, size * 2.4, ink);
}

/// Up to three parts. Those that are missing stay pale.
pub fn wifi(c: &mut Canvas, x: f32, y: f32, strength: u8, ink: u8) {
    if strength < 3 {
        line_icon(c, lucide::WIFI, x, y, 48.0, LIGHT);
    }
    line_icon(c, [lucide::WIFI_ZERO, lucide::WIFI_LOW, lucide::WIFI_HIGH, lucide::WIFI][usize::from(strength.min(3))], x, y, 48.0, ink);
}

/// The battery is very warm.
pub fn thermometer(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::THERMOMETER, x, y, 40.0, BLACK);
}

/// Wi-Fi is on, but there is no network so far.
pub fn wireless_alone(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    wifi(c, x, y, 0, ink);
}

pub fn wireless(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    wifi(c, x, y, 3, ink);
}

pub fn moon(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::MOON, x, y, 60.0, ink);
}

/// A phone that something comes out of.
pub fn send(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::SMARTPHONE, x - 10.0, y, 44.0, ink);
    line_icon(c, lucide::ARROW_RIGHT, x + 15.0, y, 36.0, ink);
}

/// A drive in the cloud.
pub fn cloud(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::CLOUD, x, y, 50.0, ink);
}

/// Going round between devices.
pub fn sync(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::REFRESH_CW, x, y, 46.0, ink);
}

/// A public library.
pub fn library(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::LANDMARK, x, y, 48.0, ink);
}

/// Books standing on a shelf.
pub fn shelf(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::LIBRARY, x, y, 50.0, ink);
}

/// Something that comes down to stay.
pub fn download(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::DOWNLOAD, x, y, 48.0, ink);
}

/// The world, for the web.
pub fn globe(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::GLOBE, x, y, 46.0, ink);
}

pub fn gear(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::SETTINGS, x, y, 64.0, ink);
}

pub fn sun(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::SUN, x, y, 46.0, ink);
}

pub fn device(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::TABLET, x, y, 46.0, ink);
}

pub fn question(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::CIRCLE_QUESTION_MARK, x, y, 46.0, ink);
}

pub fn info(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    line_icon(c, lucide::INFO, x, y, 46.0, ink);
}

/// Skips to the next chapter, or the last when `way` is -1.
pub fn skip(c: &mut Canvas, x: f32, y: f32, way: f32) {
    line_icon(c, if way < 0.0 { lucide::CHEVRON_FIRST } else { lucide::CHEVRON_LAST }, x, y, 62.0, BLACK);
}

pub fn battery(c: &mut Canvas, right: f32, y: f32, level: u8, charging: bool) {
    let (x, w) = (right - 57.0, 50.0);
    c.fill(Rect::new(x, y - 14.0, w, 28.0), BLACK);
    c.fill(Rect::new(x + 4.0, y - 10.0, w - 8.0, 20.0), WHITE);
    c.fill(Rect::new(x + w, y - 6.0, 7.0, 12.0), BLACK);
    if charging {
        let m = x + w / 2.0;
        c.shape(&[(m + 3.0, y - 8.0), (m - 13.0, y + 1.0), (m - 1.0, y + 1.0), (m - 3.0, y + 8.0), (m + 13.0, y - 1.0), (m + 1.0, y - 1.0)], BLACK);
    } else {
        c.fill(Rect::new(x + 7.0, y - 7.0, (w - 14.0) * f32::from(level.min(100)) / 100.0, 14.0), BLACK);
    }
}

pub fn radio(c: &mut Canvas, x: f32, y: f32, on: bool) {
    c.ring(x, y, 21.0, 2.0, BLACK);
    if on {
        c.dot(x, y, 15.0, BLACK);
    }
}

pub fn switch(c: &mut Canvas, r: Rect, on: bool) {
    let (line, inside) = if on { (BLACK, BLACK) } else { (BLACK, WHITE) };
    c.panel(r, r.h / 2.0, 2.0, line, inside);
    let half = r.h / 2.0;
    let x = if on { r.x + r.w - half } else { r.x + half };
    c.dot(x, r.y + half, half - 1.0, BLACK);
    c.dot(x, r.y + half, half - 5.0, WHITE);
}

/// A small page of text for the layout choices. `lines` are its left, right and top edges.
pub fn page_choice(c: &mut Canvas, r: Rect, lines: &[(f32, f32, f32)], on: bool) {
    c.panel(r, 12.0, if on { 5.0 } else { 2.0 }, BLACK, WHITE);
    for (left, right, y) in lines {
        c.fill(Rect::new(r.x + left, r.y + y, right - left, 2.0), BLACK);
    }
}

pub fn minus(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::MINUS, x, y, 56.0, BLACK);
}

pub fn plus(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::PLUS, x, y, 56.0, BLACK);
}

/// A clock that goes back, for what was before.
pub fn history(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::ROTATE_CCW_CLOCK, x, y, 50.0, BLACK);
}

/// Three choices: go through pages one at a time, see where one has been, or look at many at once. A bar is under the one that is
/// on, as with tabs.
pub fn views(c: &mut Canvas, r: Rect, chosen: Option<usize>) {
    let y = r.y + r.h / 2.0 - 4.0;
    let [left, middle, right] = [1.0, 3.0, 5.0].map(|sixth| r.x + r.w * sixth / 6.0);
    for (n, x) in [left, middle, right].into_iter().enumerate() {
        c.panel(Rect::new(x - 62.0, y - 34.0, 124.0, 68.0), 3.0, 2.0, GRAY, WHITE);
        if chosen == Some(n) {
            c.fill(Rect::new(x - 46.0, y + 40.0, 92.0, 8.0), BLACK);
        }
    }

    // A page with an arrow on each side.
    c.panel(Rect::new(left - 14.0, y - 19.0, 28.0, 38.0), 5.0, 4.0, BLACK, WHITE);
    line_icon(c, lucide::CHEVRON_LEFT, left - 32.0, y, 44.0, BLACK);
    line_icon(c, lucide::CHEVRON_RIGHT, left + 32.0, y, 44.0, BLACK);
    // Four small pages.
    grid(c, right, y, BLACK);
    history(c, middle, y);
}

/// `size` is how wide it is.
pub fn search(c: &mut Canvas, x: f32, y: f32, size: f32) {
    line_icon(c, lucide::SEARCH, x, y, size * 1.3, BLACK);
}

pub fn bookmark(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::BOOKMARK, x, y, 50.0, BLACK);
}

/// A ribbon hanging down from `y`.
pub fn ribbon(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, solid: bool) {
    let notch = w * 0.38;
    let at = |inset: f32| {
        let (l, r, b) = (x - w / 2.0 + inset, x + w / 2.0 - inset, y + h - inset * 1.9);
        [(l, y + inset), (r, y + inset), (r, b), (x, b - notch), (l, b)]
    };
    c.shape(&at(0.0), BLACK);
    if !solid {
        c.shape(&at(4.0), WHITE);
    }
}

pub fn pencil(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::PENCIL, x, y, 44.0, BLACK);
}

pub fn bin(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::TRASH, x, y, 50.0, BLACK);
}

/// A plus, or a minus when there is something to take away.
pub fn add(c: &mut Canvas, x: f32, y: f32, adding: bool) {
    line_icon(c, if adding { lucide::CIRCLE_PLUS } else { lucide::CIRCLE_MINUS }, x, y, 56.0, BLACK);
}

pub fn shift(c: &mut Canvas, x: f32, y: f32, on: bool) {
    if on {
        c.outline(lucide::ARROW_BIG_UP, 24.0, x, y, 60.0, BLACK);
    }
    line_icon(c, lucide::ARROW_BIG_UP, x, y, 60.0, BLACK);
}

pub fn backspace(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::DELETE, x, y, 62.0, BLACK);
}

pub fn enter(c: &mut Canvas, x: f32, y: f32) {
    line_icon(c, lucide::CORNER_DOWN_LEFT, x, y, 62.0, BLACK);
}
