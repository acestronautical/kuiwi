//! Icons, drawn here rather than copied from the Kindle.

use crate::canvas::{BLACK, Canvas, Rect, WHITE};

pub fn back(c: &mut Canvas, x: f32, y: f32) {
    c.lines(&[(x - 17.0, y), (x + 18.0, y)], 4.0, BLACK);
    c.lines(&[(x + 1.0, y - 17.0), (x - 16.0, y), (x + 1.0, y + 17.0)], 4.0, BLACK);
}

pub fn contents(c: &mut Canvas, x: f32, y: f32) {
    for row in [-14.0, 0.0, 14.0] {
        c.fill(Rect::new(x - 18.0, y + row - 2.0, 5.0, 4.0), BLACK);
        c.fill(Rect::new(x - 8.0, y + row - 2.0, 26.0, 4.0), BLACK);
    }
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

/// The handle at the top edge.
pub fn handle(c: &mut Canvas, x: f32, y: f32) {
    c.lines(&[(x - 62.0, y - 6.0), (x, y + 6.0), (x + 62.0, y - 6.0)], 6.0, BLACK);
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
    let r = size * 0.38;
    c.ring(x - size * 0.1, y - size * 0.1, r + 2.0, size * 0.1, BLACK);
    let (from, to) = (r * 0.72 - size * 0.1, size * 0.48);
    c.lines(&[(x + from, y + from), (x + to, y + to)], size * 0.11, BLACK);
}

pub fn notebook(c: &mut Canvas, x: f32, y: f32) {
    c.panel(Rect::new(x - 13.0, y - 17.0, 29.0, 35.0), 4.0, 4.0, BLACK, WHITE);
    for ring in [-10.0, 0.0, 10.0] {
        c.fill(Rect::new(x - 18.0, y + ring - 1.5, 9.0, 4.0), BLACK);
    }
    c.fill(Rect::new(x + 4.0, y - 15.0, 6.0, 13.0), BLACK);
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
    let shaft = [(x - 15.0, y + 9.0), (x + 9.0, y - 15.0), (x + 16.0, y - 8.0), (x - 8.0, y + 16.0)];
    let tip = [(x - 18.0, y + 18.0), shaft[0], shaft[1]];
    c.lines(&[&shaft[..], &tip[..]].concat(), 3.0, BLACK);
}

pub fn bin(c: &mut Canvas, x: f32, y: f32) {
    c.fill(Rect::new(x - 20.0, y - 17.0, 40.0, 4.0), BLACK);
    c.fill(Rect::new(x - 7.0, y - 23.0, 14.0, 7.0), BLACK);
    c.panel(Rect::new(x - 15.0, y - 13.0, 30.0, 36.0), 3.0, 4.0, BLACK, WHITE);
    for bar in [-6.0, 0.0, 6.0] {
        c.fill(Rect::new(x + bar - 1.5, y - 5.0, 3.0, 20.0), BLACK);
    }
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
    let arrow = [
        (x, y - 22.0),
        (x + 22.0, y + 2.0),
        (x + 10.0, y + 2.0),
        (x + 10.0, y + 20.0),
        (x - 10.0, y + 20.0),
        (x - 10.0, y + 2.0),
        (x - 22.0, y + 2.0),
    ];
    if on {
        c.shape(&arrow, BLACK);
    } else {
        c.lines(&[&arrow[..], &arrow[..2]].concat(), 4.0, BLACK);
    }
}

pub fn backspace(c: &mut Canvas, x: f32, y: f32) {
    let (l, r, t, b) = (x - 32.0, x + 30.0, y - 18.0, y + 18.0);
    c.lines(&[(l, y), (l + 18.0, t), (r, t), (r, b), (l + 18.0, b), (l, y), (l + 18.0, t)], 3.5, BLACK);
    c.lines(&[(x - 5.0, y - 9.0), (x + 13.0, y + 9.0)], 4.0, BLACK);
    c.lines(&[(x + 13.0, y - 9.0), (x - 5.0, y + 9.0)], 4.0, BLACK);
}

pub fn enter(c: &mut Canvas, x: f32, y: f32) {
    c.lines(&[(x + 24.0, y - 18.0), (x + 24.0, y + 6.0), (x - 14.0, y + 6.0)], 6.0, BLACK);
    c.shape(&[(x - 27.0, y + 6.0), (x - 8.0, y - 8.0), (x - 8.0, y + 20.0)], BLACK);
}
