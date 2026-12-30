//! Icons, drawn here rather than copied from the Kindle.

use crate::canvas::{BLACK, Canvas, GRAY, LIGHT, Rect, WHITE};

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

/// A short round-ended bar, on anything that can be pulled or pushed away.
pub fn handle(c: &mut Canvas, x: f32, y: f32) {
    c.panel(Rect::new(x - 55.0, y - 5.0, 110.0, 10.0), 5.0, 1.0, BLACK, BLACK);
}

/// The kind of icon that can be drawn on black too.
pub type Icon = fn(&mut Canvas, f32, f32, u8);

pub fn forward(c: &mut Canvas, x: f32, y: f32) {
    c.lines(&[(x - 18.0, y), (x + 17.0, y)], 4.0, BLACK);
    c.lines(&[(x - 1.0, y - 17.0), (x + 16.0, y), (x - 1.0, y + 17.0)], 4.0, BLACK);
}

/// Closes a whole screen, where `close` closes a window.
pub fn cross(c: &mut Canvas, x: f32, y: f32) {
    c.lines(&[(x - 16.0, y - 16.0), (x + 16.0, y + 16.0)], 4.0, BLACK);
    c.lines(&[(x + 16.0, y - 16.0), (x - 16.0, y + 16.0)], 4.0, BLACK);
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

/// On a square of 256. These four are from Phosphor Icons; see `assets/icons/PHOSPHOR-LICENSE`.
const FUNNEL: &str = "M234.3 47.9C231.1 40.7 223.9 36 216 36L40 36C32.1 36 24.9 40.7 21.7 47.9C18.5 55.1 19.9 63.6 25.2 69.5L25.3 69.6L92 140.8L92 216C92 223.4 96.1 230.2 102.6 233.6C109.1 237.1 117 236.7 123.1 232.6L155.1 211.3C160.7 207.6 164 201.3 164 194.7L164 140.8L230.7 69.6L230.8 69.5C236.1 63.6 237.5 55.2 234.3 47.9ZM143.3 127.8C141.2 130 140 132.9 140 136L140 192.5L116 208.5L116 136C116 133 114.8 130 112.7 127.8L49.2 60L206.8 60L143.3 127.8Z";
const FUNNEL_FULL: &str = "M227.8 66.8L227.7 66.9L160 139.2L160 194.7C160 200 157.3 205 152.9 208L120.9 229.3C116 232.6 109.6 232.9 104.4 230.1C99.2 227.3 96 221.9 96 216L96 139.2L28.3 66.8L28.2 66.8C23.9 62.1 22.8 55.3 25.4 49.5C27.9 43.8 33.7 40 40 40L216 40C222.3 40 228.1 43.7 230.6 49.5C233.2 55.3 232.1 62.1 227.8 66.8L227.8 66.8Z";
const LINES_AND_DOWN: &str = "M128 128C128 134.6 122.6 140 116 140L32 140C25.4 140 20 134.6 20 128C20 121.4 25.4 116 32 116L116 116C122.6 116 128 121.4 128 128ZM32 76L180 76C186.6 76 192 70.6 192 64C192 57.4 186.6 52 180 52L32 52C25.4 52 20 57.4 20 64C20 70.6 25.4 76 32 76ZM100 180L32 180C25.4 180 20 185.4 20 192C20 198.6 25.4 204 32 204L100 204C106.6 204 112 198.6 112 192C112 185.4 106.6 180 100 180ZM232.5 159.5C230.2 157.3 227.2 156 224 156C220.8 156 217.7 157.3 215.5 159.5L196 179L196 112C196 105.4 190.6 100 184 100C177.4 100 172 105.4 172 112L172 179L152.5 159.5C147.8 154.8 140.2 154.8 135.5 159.5C130.8 164.2 130.8 171.8 135.5 176.5L175.5 216.5C177.7 218.7 180.8 220 184 220C187.2 220 190.2 218.7 192.5 216.5L232.5 176.5C237.2 171.8 237.2 164.2 232.5 159.5Z";
const LINES_AND_UP: &str = "M20 128C20 121.4 25.4 116 32 116L116 116C122.6 116 128 121.4 128 128C128 134.6 122.6 140 116 140L32 140C25.4 140 20 134.6 20 128ZM32 76L100 76C106.6 76 112 70.6 112 64C112 57.4 106.6 52 100 52L32 52C25.4 52 20 57.4 20 64C20 70.6 25.4 76 32 76ZM180 180L32 180C25.4 180 20 185.4 20 192C20 198.6 25.4 204 32 204L180 204C186.6 204 192 198.6 192 192C192 185.4 186.6 180 180 180ZM232.5 79.5L192.5 39.5C190.2 37.3 187.2 36 184 36C180.8 36 177.7 37.3 175.5 39.5L135.5 79.5C130.8 84.2 130.8 91.8 135.5 96.5C140.2 101.2 147.8 101.2 152.5 96.5L172 77L172 144C172 150.6 177.4 156 184 156C190.6 156 196 150.6 196 144L196 77L215.5 96.5C220.2 101.2 227.8 101.2 232.5 96.5C237.2 91.8 237.2 84.2 232.5 79.5L232.5 79.5Z";

/// A funnel with a list beside it, filled when something is filtered out. The list is ours, on the same square of 256.
pub fn filters(c: &mut Canvas, x: f32, y: f32, on: bool) {
    const SIZE: f32 = 56.0;
    const THICK: f32 = 4.0;
    c.outline(if on { FUNNEL_FULL } else { FUNNEL }, 256.0, x, y, SIZE, BLACK);
    let at = |place: f32| (place - 128.0) * SIZE / 256.0;
    for (from, row) in [(208.0, 126.0), (187.0, 168.0), (187.0, 210.0)] {
        let (left, right, middle) = (x + at(from), x + at(238.0), y + at(row));
        c.fill(Rect::new(left, middle - THICK / 2.0, right - left, THICK), BLACK);
        c.dot(left, middle, THICK / 2.0, BLACK);
        c.dot(right, middle, THICK / 2.0, BLACK);
    }
}

/// A list beside an arrow, which goes the way it is sorted. Its lines begin further out than Phosphor's, so that it is as wide as
/// `filters`.
pub fn sort(c: &mut Canvas, x: f32, y: f32, descending: bool) {
    c.outline(if descending { LINES_AND_DOWN } else { LINES_AND_UP }, 256.0, x, y, 60.0, BLACK);
}

pub fn grid(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    for n in 0..9 {
        c.fill(Rect::new(x - 16.0 + (n % 3) as f32 * 12.0, y - 16.0 + (n / 3) as f32 * 12.0, 9.0, 9.0), ink);
    }
}

pub fn list(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    for row in [-13.0, 0.0, 13.0] {
        c.fill(Rect::new(x - 16.0, y + row - 2.0, 4.0, 4.0), ink);
        c.fill(Rect::new(x - 8.0, y + row - 2.0, 25.0, 4.0), ink);
    }
}

/// A closed book, for one without a cover.
pub fn book(c: &mut Canvas, x: f32, y: f32, size: f32) {
    let k = size / 52.0;
    let at = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
    let line = 4.0 * k;
    c.panel(Rect::new(x - 22.0 * k, y - 17.0 * k, 44.0 * k, 43.0 * k), 5.0 * k, line, BLACK, WHITE);
    c.lines(&[at(-20.0, -10.0), at(-20.0, -24.0), at(16.0, -24.0), at(16.0, -16.0)], line, BLACK);
    c.lines(&[at(-20.0, -24.0), at(-13.0, -15.0)], line, BLACK);
}

/// A sheet of paper with a folded corner.
pub fn document(c: &mut Canvas, x: f32, y: f32, size: f32) {
    let k = size / 52.0;
    let at = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
    c.lines(&[at(-3.0, -24.0), at(16.0, -24.0), at(16.0, 24.0), at(-16.0, 24.0), at(-16.0, -10.0), at(-3.0, -24.0), at(-3.0, -10.0), at(-16.0, -10.0)], 4.0 * k, BLACK);
}

/// An open book, seen from above.
pub fn open_book(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    for side in [-1.0, 1.0] {
        c.shape(&[(x + side * 1.5, y - 11.0), (x + side * 18.0, y - 16.0), (x + side * 18.0, y + 11.0), (x + side * 1.5, y + 16.0)], ink);
    }
}

pub fn airplane(c: &mut Canvas, x: f32, y: f32, size: f32, ink: u8) {
    let half = [
        (0.0, -1.0), (0.13, -0.82), (0.15, -0.3), (1.0, 0.18), (1.0, 0.36), (0.15, 0.12), (0.12, 0.62), (0.42, 0.84), (0.42, 0.97), (0.0, 0.85),
    ];
    let points: Vec<(f32, f32)> = half
        .iter()
        .copied()
        .chain(half.iter().rev().map(|(dx, dy)| (-dx, *dy)))
        .map(|(dx, dy)| (x + dx * size, y + dy * size))
        .collect();
    c.shape(&points, ink);
}

/// The parts of the Wi-Fi sign from the bottom, on a square of 24. From Google's Material Icons; see `assets/icons/LICENSE`.
const WIFI: [&str; 3] = [
    "M9 17l3 3 3-3c-1.65-1.66-4.34-1.66-6 0z",
    "M5 13l2 2c2.76-2.76 7.24-2.76 10 0l2-2C15.14 9.14 8.87 9.14 5 13z",
    "M1 9l2 2c4.97-4.97 13.03-4.97 18 0l2-2C16.93 2.93 7.08 2.93 1 9z",
];

/// Up to three parts. Those that are missing stay pale.
pub fn wifi(c: &mut Canvas, x: f32, y: f32, strength: u8, ink: u8) {
    for (part, outline) in WIFI.iter().enumerate() {
        // It sits above the middle of its square.
        c.outline(outline, 24.0, x, y + 1.0, 44.0, if part < usize::from(strength) { ink } else { LIGHT });
    }
}

pub fn wireless(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    wifi(c, x, y, 3, ink);
}

pub fn half_moon(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.ring(x, y, 27.0, 4.0, ink);
    let arc: Vec<(f32, f32)> = (0..=16)
        .map(|n| {
            let turn = std::f32::consts::PI * (0.5 + n as f32 / 16.0);
            (x + 25.0 * turn.cos(), y + 25.0 * turn.sin())
        })
        .collect();
    c.shape(&arc, ink);
}

pub fn phone(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    let paper = if ink == WHITE { BLACK } else { WHITE };
    c.panel(Rect::new(x - 12.0, y - 20.0, 24.0, 40.0), 5.0, 3.5, ink, paper);
    c.fill(Rect::new(x - 4.0, y + 11.0, 8.0, 3.0), ink);
}

/// A phone that something comes out of.
pub fn send(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    phone(c, x - 9.0, y, ink);
    c.lines(&[(x + 7.0, y), (x + 22.0, y)], 4.0, ink);
    c.lines(&[(x + 14.0, y - 9.0), (x + 22.5, y), (x + 14.0, y + 9.0)], 4.0, ink);
}

/// A public library.
pub fn library(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.shape(&[(x - 21.0, y - 7.0), (x, y - 20.0), (x + 21.0, y - 7.0)], ink);
    for column in [-15.0, -2.5, 10.0] {
        c.fill(Rect::new(x + column, y - 3.0, 5.0, 14.0), ink);
    }
    c.fill(Rect::new(x - 20.0, y + 14.0, 40.0, 4.5), ink);
}

/// Books standing on a shelf.
pub fn shelf(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.fill(Rect::new(x - 18.0, y - 13.0, 8.0, 25.0), ink);
    c.fill(Rect::new(x - 7.0, y - 19.0, 8.0, 31.0), ink);
    c.shape(&[(x + 4.0, y - 13.0), (x + 11.5, y - 15.5), (x + 20.0, y + 9.5), (x + 12.5, y + 12.0)], ink);
    c.fill(Rect::new(x - 20.0, y + 14.5, 40.0, 4.0), ink);
}

/// Something that comes down to stay.
pub fn download(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.lines(&[(x, y - 19.0), (x, y + 6.0)], 4.0, ink);
    c.lines(&[(x - 11.0, y - 4.0), (x, y + 7.0), (x + 11.0, y - 4.0)], 4.0, ink);
    c.lines(&[(x - 18.0, y + 6.0), (x - 18.0, y + 17.0), (x + 18.0, y + 17.0), (x + 18.0, y + 6.0)], 4.0, ink);
}

/// The world, for the web.
pub fn globe(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    const R: f32 = 19.0;
    c.ring(x, y, R, 3.5, ink);
    let bend = |wide: f32| -> Vec<(f32, f32)> {
        (0..=16).map(|n| std::f32::consts::PI * n as f32 / 16.0).map(|turn| (x + wide * turn.sin(), y - R * turn.cos())).collect()
    };
    c.lines(&bend(9.0), 3.0, ink);
    c.lines(&bend(-9.0), 3.0, ink);
    c.lines(&[(x - R, y), (x + R, y)], 3.0, ink);
}

pub fn gear(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.ring(x, y, 23.0, 5.0, ink);
    for n in 0..8 {
        let turn = std::f32::consts::PI * (n as f32 + 0.5) / 4.0;
        let (dx, dy) = (turn.cos(), turn.sin());
        c.lines(&[(x + dx * 20.0, y + dy * 20.0), (x + dx * 28.0, y + dy * 28.0)], 10.0, ink);
    }
}

pub fn sun(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.ring(x, y, 8.0, 3.0, ink);
    for n in 0..8 {
        let turn = std::f32::consts::PI * n as f32 / 4.0;
        let (dx, dy) = (turn.cos(), turn.sin());
        c.lines(&[(x + dx * 12.0, y + dy * 12.0), (x + dx * 18.0, y + dy * 18.0)], 3.5, ink);
    }
}

pub fn device(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.panel(Rect::new(x - 13.0, y - 18.0, 26.0, 36.0), 4.0, 3.0, ink, WHITE);
    c.fill(Rect::new(x - 12.0, y + 11.0, 24.0, 4.0), ink);
}

pub fn question(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.ring(x, y, 18.0, 3.0, ink);
    c.text(x, y + 11.0, "?", crate::canvas::Type { gray: ink, ..crate::canvas::bold(30.0) }, crate::canvas::Align::Center);
}

pub fn info(c: &mut Canvas, x: f32, y: f32, ink: u8) {
    c.ring(x, y, 18.0, 3.0, ink);
    c.fill(Rect::new(x - 2.0, y - 2.0, 4.0, 11.0), ink);
    c.dot(x, y - 8.0, 2.8, ink);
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

/// A clock that goes back, for what was before.
pub fn history(c: &mut Canvas, x: f32, y: f32) {
    let x = x + 2.0;
    let around = |n: i32| {
        let turn = (n as f32 * 7.6 - 150.0).to_radians();
        (x + 18.0 * turn.cos(), y + 18.0 * turn.sin())
    };
    let arc: Vec<(f32, f32)> = (0..=40).map(around).collect();
    c.lines(&arc, 4.0, BLACK);
    let (tip_x, tip_y) = arc[0];
    c.shape(&[(tip_x - 8.0, tip_y - 5.0), (tip_x + 9.0, tip_y - 1.5), (tip_x - 3.0, tip_y + 10.5)], BLACK);
    c.lines(&[(x, y - 10.0), (x, y + 1.5), (x + 8.0, y + 6.0)], 4.0, BLACK);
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
    frame(c, Rect::new(left - 14.0, y - 19.0, 28.0, 38.0));
    for side in [-1.0, 1.0] {
        c.lines(&[(left + side * 27.0, y - 11.0), (left + side * 38.0, y), (left + side * 27.0, y + 11.0)], 4.0, BLACK);
    }

    // Four small pages.
    for (dx, dy) in [(-19.0, -19.0), (3.0, -19.0), (-19.0, 2.0), (3.0, 2.0)] {
        frame(c, Rect::new(right + dx, y + dy, 16.0, 17.0));
    }

    history(c, middle, y);
}

fn frame(c: &mut Canvas, r: Rect) {
    c.fill(r, BLACK);
    c.fill(Rect::new(r.x + 4.0, r.y + 4.0, r.w - 8.0, r.h - 8.0), WHITE);
}

pub fn search(c: &mut Canvas, x: f32, y: f32, size: f32) {
    let r = size * 0.38;
    c.ring(x - size * 0.1, y - size * 0.1, r + 2.0, size * 0.1, BLACK);
    let (from, to) = (r * 0.72 - size * 0.1, size * 0.48);
    c.lines(&[(x + from, y + from), (x + to, y + to)], size * 0.11, BLACK);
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
