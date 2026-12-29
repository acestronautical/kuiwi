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
