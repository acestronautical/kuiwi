//! Icons: Material Symbols where there is one, and a few shapes of our own.

use crate::canvas::{BLACK, Canvas, LIGHT, Rect, WHITE};
use crate::material as m;

/// `size` is that of the whole square, of which most icons fill three quarters.
fn symbol(c: &mut Canvas, d: &str, x: f32, y: f32, size: f32, ink: u8) {
    c.outline(d, (0.0, -960.0, 960.0), x, y, size, ink);
}

pub fn back(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::BACK, x, y, 54.0, BLACK);
}

pub fn contents(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::CONTENTS, x, y, 52.0, BLACK);
}

pub fn close(c: &mut Canvas, x: f32, y: f32) {
    c.lines(&[(x - 15.0, y - 15.0), (x + 15.0, y + 15.0)], 7.0, BLACK);
    c.lines(&[(x + 15.0, y - 15.0), (x - 15.0, y + 15.0)], 7.0, BLACK);
}

/// Points left when `size` is negative.
pub fn chevron(c: &mut Canvas, x: f32, y: f32, size: f32) {
    let half = size.abs() * 0.75;
    c.lines(&[(x - size / 2.0, y - half), (x + size / 2.0, y), (x - size / 2.0, y + half)], 5.0, BLACK);
}

/// A short round-ended bar, on anything that can be pulled or pushed away.
pub fn handle(c: &mut Canvas, x: f32, y: f32) {
    c.panel(Rect::new(x - 55.0, y - 5.0, 110.0, 10.0), 5.0, 1.0, BLACK, BLACK);
}

/// The kind of icon that can be drawn on black too.
pub type Icon = fn(&mut Canvas, f32, f32, u8);

pub fn forward(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::FORWARD, x, y, 54.0, BLACK);
}

/// Closes a whole screen, where `close` closes a window.
pub fn cross(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::CLOSE, x, y, 56.0, BLACK);
}

pub fn dots(c: &mut Canvas, x: f32, y: f32) {
    for dot in [-14.0, 0.0, 14.0] {
        c.dot(x, y + dot, 4.5, BLACK);
    }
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
    let steps = (part.clamp(0.0, 1.0) * 48.0).round().max(2.0) as usize;
    let around = (0..=steps).map(|n| {
        let turn = std::f32::consts::TAU * n as f32 / 48.0;
        (x + radius * turn.sin(), y - radius * turn.cos())
    });
    let points: Vec<(f32, f32)> = std::iter::once((x, y)).chain(around).collect();
    c.shape(&points, BLACK);
}

pub fn filters(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::TUNE, x, y, 54.0, BLACK);
}

pub fn sort(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::SORT, x, y, 58.0, BLACK);
}

pub fn grid(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::GRID, x, y, 46.0, ink);
}

pub fn list(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::LIST, x, y, 48.0, ink);
}

/// A closed book, for one without a cover.
pub fn book(c: &mut Canvas, x: f32, y: f32, size: f32) {
    symbol(c, m::BOOK, x, y, size * 1.3, BLACK);
}

/// A sheet of paper with a folded corner.
pub fn document(c: &mut Canvas, x: f32, y: f32, size: f32) {
    symbol(c, m::DESCRIPTION, x, y, size * 1.3, BLACK);
}

/// An open book, seen from above.
pub fn open_book(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::MENU_BOOK, x, y, 48.0, ink);
}

pub fn airplane(c: &mut Canvas, x: f32, y: f32, size: f32, ink: u8) {
    symbol(c, m::FLIGHT, x, y, size * 2.4, ink);
}

/// Up to three parts. Those that are missing stay pale.
pub fn wifi(c: &mut Canvas, x: f32, y: f32, strength: u8, ink: u8) {
    for (part, d) in m::WIFI.iter().enumerate() {
        // It sits above the middle of its square.
        c.outline(d, (0.0, 0.0, 24.0), x, y + 1.0, 44.0, if part < usize::from(strength) { ink } else { LIGHT });
    }
}

pub fn wireless(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    wifi(c, x, y, 3, ink);
}

pub fn half_moon(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::CONTRAST, x, y, 66.0, ink);
}

pub fn gear(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::SETTINGS, x, y, 66.0, ink);
}

pub fn sun(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::LIGHT_MODE, x, y, 48.0, ink);
}

pub fn device(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::TABLET, x, y, 46.0, ink);
}

pub fn question(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::HELP, x, y, 48.0, ink);
}

pub fn info(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    symbol(c, m::INFO, x, y, 48.0, ink);
}

/// Skips to the next chapter, or the last when `way` is -1.
pub fn skip(c: &mut Canvas, x: f32, y: f32, way: f32) {
    c.lines(&[(x - 7.0 * way, y - 17.0), (x + 7.0 * way, y), (x - 7.0 * way, y + 17.0)], 5.0, BLACK);
    c.fill(Rect::new(x + 9.0 * way - 2.5, y - 18.0, 5.0, 36.0), BLACK);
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
    c.fill(Rect::new(x - 16.0, y - 1.5, 33.0, 3.0), BLACK);
}

pub fn plus(c: &mut Canvas, x: f32, y: f32) {
    minus(c, x, y);
    c.fill(Rect::new(x - 1.5, y - 16.0, 3.0, 33.0), BLACK);
}

/// Two buttons: flip through pages one at a time, or look at many at once.
pub fn views(c: &mut Canvas, r: Rect, flipping: bool, grid: bool) {
    let half = Rect::new(r.x, r.y, r.w / 2.0, r.h);
    let other = Rect::new(r.x + r.w / 2.0 - 4.0, r.y, r.w / 2.0 + 4.0, r.h);
    let colours = |on: bool| if on { (WHITE, BLACK) } else { (BLACK, WHITE) };

    let (ink, paper) = colours(flipping);
    c.panel(half, 4.0, 4.0, BLACK, paper);
    let (x, y) = (half.x + half.w / 2.0, r.y + r.h / 2.0);
    c.fill(Rect::new(x - 11.0, y - 15.0, 22.0, 30.0), ink);
    for side in [-20.0, 14.0] {
        c.fill(Rect::new(x + side, y - 15.0, 6.0, 30.0), ink);
    }

    let (ink, paper) = colours(grid);
    c.panel(other, 4.0, 4.0, BLACK, paper);
    let x = other.x + other.w / 2.0;
    for n in 0..9 {
        c.fill(Rect::new(x - 15.0 + (n % 3) as f32 * 11.0, y - 15.0 + (n / 3) as f32 * 11.0, 9.0, 9.0), ink);
    }
}

pub fn search(c: &mut Canvas, x: f32, y: f32, size: f32) {
    symbol(c, m::SEARCH, x, y, size * 1.3, BLACK);
}

pub fn bookmark(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::BOOKMARK, x, y, 50.0, BLACK);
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
    symbol(c, m::EDIT, x, y, 48.0, BLACK);
}

pub fn bin(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::DELETE, x, y, 54.0, BLACK);
}

/// A round button with a plus, or a minus when there is something to take away.
pub fn add(c: &mut Canvas, x: f32, y: f32, adding: bool) {
    c.dot(x, y, 23.0, BLACK);
    c.fill(Rect::new(x - 12.0, y - 3.0, 24.0, 6.0), WHITE);
    if adding {
        c.fill(Rect::new(x - 3.0, y - 12.0, 6.0, 24.0), WHITE);
    }
}

pub fn shift(c: &mut Canvas, x: f32, y: f32, on: bool) {
    symbol(c, if on { m::SHIFT_FULL } else { m::SHIFT }, x, y, 60.0, BLACK);
}

pub fn backspace(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::BACKSPACE, x, y, 62.0, BLACK);
}

pub fn enter(c: &mut Canvas, x: f32, y: f32) {
    symbol(c, m::RETURN, x, y, 62.0, BLACK);
}
