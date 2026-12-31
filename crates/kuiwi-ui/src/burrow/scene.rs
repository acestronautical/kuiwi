//! What there is to see in the burrow at some hour, put together from its parts.

use kuiwi_book::Page;

use super::{Burrow, Tally, day, parts};
use crate::Clock;

const WIDE: usize = 1264;
const HIGH: usize = parts::BURROW + 843;
/// From how many books on the kiwi digs, before the first room is full.
const DIGS: usize = 115;
const FIRST: usize = parts::SHELF + parts::PILES.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    First,
    Library,
}

impl Room {
    /// Whether there is a second one yet.
    pub fn is_dug(tally: &Tally) -> bool {
        tally.finished > FIRST
    }
}

/// Something the kiwi does.
struct Pose {
    part: &'static str,
    /// What it takes, or nothing.
    needs: &'static str,
    /// From how many books on, and up to how many, as things stand in the way later.
    books: (usize, usize),
}

const fn pose(part: &'static str, needs: &'static str, from: usize, to: usize) -> Pose {
    Pose { part, needs, books: (from, to) }
}

const ALWAYS: usize = usize::MAX;
/// Once the shelf is full, books lie on the stump.
const STUMP: usize = parts::SHELF;

const BY_DAY: [Pose; 20] = [
    pose("k-looks", "", 0, ALWAYS),
    pose("k-coffee", "", 0, ALWAYS),
    pose("k-yoga", "", 0, ALWAYS),
    pose("k-takeout", "", 0, ALWAYS),
    pose("k-chairreads", "", 1, FIRST - 7),
    pose("k-dreams", "", 0, STUMP),
    pose("k-mail", "", 0, ALWAYS),
    pose("k-sky", "", 0, ALWAYS),
    pose("k-stumpcoffee", "", 0, STUMP),
    pose("k-eats", "", 0, STUMP),
    pose("k-standson", "", 0, STUMP),
    pose("k-letter", "", 5, STUMP),
    pose("k-shelves", "", 3, STUMP),
    pose("k-straightens", "paints", 0, FIRST - 7),
    pose("k-waters", "fern", 0, STUMP),
    pose("k-paints", "paints", 0, ALWAYS),
    pose("k-tea", "tea", 0, STUMP),
    pose("k-lifts", "weights", 0, ALWAYS),
    pose("k-music", "music", 0, ALWAYS),
    pose("k-boardgame", "game", 0, ALWAYS),
];

fn part(name: &str) -> &'static parts::Part {
    parts::PARTS.iter().find(|part| part.name == name).expect("all parts are there")
}

/// Whether something is where the tree stands in the holidays.
fn is_at_tree(name: &str) -> bool {
    let (kiwi, tree) = (part(name), part("w-tree"));
    let (right, tree_right) = (kiwi.x + Layer::open(name).wide, tree.x + Layer::open("w-tree").wide);
    right > tree.x && kiwi.x + 20 < tree_right && kiwi.y > parts::BURROW
}

/// Gray and how solid it is, for each pixel.
struct Layer {
    wide: usize,
    pixels: Vec<u8>,
}

impl Layer {
    fn open(name: &str) -> Self {
        let (wide, pixels) = kuiwi_book::layer(part(name).file).expect("our own pictures can be read");
        Self { wide, pixels }
    }
}

struct Picture(Vec<u8>);

impl Picture {
    /// A room, and what is above it.
    fn open(room: &str, above: &str) -> Self {
        let mut picture = Self(vec![0; WIDE * HIGH]);
        for (name, y) in [(room, parts::BURROW), (above, 0)] {
            for (gray, pixel) in picture.0[y * WIDE..].iter_mut().zip(Layer::open(name).pixels.as_chunks::<2>().0) {
                *gray = pixel[0];
            }
        }
        picture
    }

    fn put(&mut self, name: &str) {
        self.put_layer(name, Layer::open(name));
    }

    /// The same with walls that are gray at night.
    fn put_wall(&mut self, name: &str, is_dark: bool) {
        let mut layer = Layer::open(name);
        if is_dark {
            layer.pixels.as_chunks_mut::<2>().0.iter_mut().filter(|pixel| pixel[0] > 235).for_each(|pixel| pixel[0] = 187);
        }
        self.put_layer(name, layer);
    }

    fn put_layer(&mut self, name: &str, layer: Layer) {
        let at = part(name);
        let high = layer.pixels.len() / 2 / layer.wide;
        self.copy(&layer, (0, 0, layer.wide, high), (at.x, at.y));
    }

    /// Puts a piece of a layer somewhere.
    fn copy(&mut self, layer: &Layer, (left, top, wide, high): (usize, usize, usize, usize), (x, y): (usize, usize)) {
        for row in 0..high.min(HIGH.saturating_sub(y)) {
            for column in 0..wide.min(WIDE.saturating_sub(x)) {
                let from = 2 * ((top + row) * layer.wide + left + column);
                let (gray, cover) = (u32::from(layer.pixels[from]), u32::from(layer.pixels[from + 1]));
                let under = &mut self.0[(y + row) * WIDE + x + column];
                *under = ((gray * cover + u32::from(*under) * (255 - cover) + 127) / 255) as u8;
            }
        }
    }

    /// Books on shelves, whose layer has the number of each instead of how solid it is.
    fn shelve(&mut self, name: &str, books: usize) {
        let layer = Layer::open(name);
        let at = part(name);
        for (n, pixel) in layer.pixels.as_chunks::<2>().0.iter().enumerate() {
            if pixel[1] > 0 && usize::from(pixel[1]) <= books {
                self.0[(at.y + n / layer.wide) * WIDE + at.x + n % layer.wide] = pixel[0];
            }
        }
    }

    /// Books in piles, behind the kiwi or before it.
    fn pile(&mut self, books: usize, before: bool) {
        if books == 0 {
            return;
        }
        let layer = Layer::open("piles");
        for (left, top, wide, high, first, later, is_before) in parts::PILES.into_iter().take(books) {
            if is_before == before {
                self.copy(&layer, (left, top, wide, high), if books > parts::MOVED { later } else { first });
            }
        }
    }

    /// A lamp shines down a wall, brighter in the middle.
    fn shine(&mut self) {
        const TOP: usize = 334;
        const MIDDLE: usize = 643;
        let wall = Layer::open("wall");
        for y in TOP..HIGH - parts::BURROW {
            for x in 0..WIDE {
                let (n, at, away) = (y * WIDE + x, (parts::BURROW + y) * WIDE + x, x.abs_diff(MIDDLE));
                let reach = |hundredths: usize| 46 + (y - TOP) * hundredths / 100;
                if wall.pixels[2 * n] > 127 && self.0[at] > 150 && away < reach(62) {
                    self.0[at] = if away < reach(42) { 0xff } else { 0xdd };
                }
            }
        }
        self.put("bulb");
    }
}

/// Chooses the same all the time for the same number, but without a pattern.
fn mix(seed: i64, salt: u64) -> usize {
    let mut n = (seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 30)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((n ^ (n >> 31)) >> 1) as usize
}

fn moon(day: i64) -> &'static str {
    // January 7, 2000 was a new moon.
    const NEW: i64 = 730_432;
    let age = ((day - NEW) * 10_000).rem_euclid(295_306) / 10_000;
    match age {
        0..=5 => "s-moon1",
        6..=11 => "s-moon2",
        12..=17 => "s-moon3",
        18..=23 => "s-moon4",
        _ => "s-moon5",
    }
}

/// The burrow as it is now, `wide` pixels wide.
pub fn picture(burrow: &Burrow, tally: &Tally, clock: &Clock, room: Room, southern: bool, wide: usize) -> Page {
    let books = tally.finished;
    let today = day(clock);
    let is_night = !(7..21).contains(&clock.hour);
    let is_evening = (19..23).contains(&clock.hour);
    // It does something else every two hours, and sleeps in one place all night.
    let seed = if is_night && !is_evening { today * 12 - i64::from(clock.hour < 7) * 12 } else { today * 12 + i64::from(clock.hour / 2) };
    let is_dark = is_night || is_evening;
    let mut p = if room == Room::Library { library(books - FIRST.min(books), is_dark, mix(seed, 9) % 3 == 0 && !is_night) } else { first(burrow, tally, clock, today, seed, is_night, is_dark, southern) };
    // Sixteen grays are all there is.
    p.0.iter_mut().for_each(|gray| *gray = ((u16::from(*gray) + 8) / 17 * 17) as u8);
    let whole = Page { width: WIDE as u32, height: HIGH as u32, gray: p.0, cover: true };
    if wide == WIDE { whole } else { crate::Canvas::shrink(&whole, wide, wide * HIGH / WIDE) }
}

fn library(books: usize, is_dark: bool, is_in: bool) -> Picture {
    let mut p = Picture::open("library", if is_dark { "a-forest-night" } else { "a-forest" });
    if is_dark {
        let wall = Layer::open("library-wall");
        for (gray, wall) in p.0[parts::BURROW * WIDE..].iter_mut().zip(wall.pixels.as_chunks::<2>().0) {
            if wall[0] > 127 {
                *gray = (u32::from(*gray) * 187 / 255) as u8;
            }
        }
    }
    p.shelve("library-books", books);
    if is_in {
        p.put("l-reads");
    }
    p
}

#[expect(clippy::too_many_arguments)]
fn first(burrow: &Burrow, tally: &Tally, clock: &Clock, today: i64, seed: i64, is_night: bool, is_dark: bool, southern: bool) -> Picture {
    let books = tally.finished;
    // It does not leave its tree up for long.
    let is_holiday = clock.month == 12 && (10..=26).contains(&clock.day);
    let has_room = books < parts::SHELF + 10;
    let has_tree = is_holiday && has_room;
    let is_unpacking = burrow.unpacked == Some(today) && !is_night;
    let month = if southern { (clock.month + 5) % 12 + 1 } else { clock.month };
    let weather = mix(today, 5) % 10;
    let above = match month {
        _ if is_dark => "a-night",
        12 if weather < 3 => "a-snow",
        1 | 2 if weather < 4 => "a-snow",
        3..=11 if weather < 2 => "a-rain",
        3..=5 => "a-spring",
        10 | 11 => "a-autumn",
        _ => "a-day",
    };
    let kiwi = if Room::is_dug(tally) && mix(seed, 9) % 3 == 0 && !is_night {
        // It is in the other room.
        None
    } else {
        Some(match () {
            // Later the chair is full of books.
            () if is_night && burrow.has("nest") && (mix(seed, 1) % 2 == 0 || books > FIRST - 7) => "k-nest",
            () if is_night => "k-sleeps",
            () if is_unpacking && !has_tree => "k-unpacks",
            () if burrow.is_making("rug", clock) && !has_tree => "k-knits",
            () if burrow.is_making("paints", clock) && !has_tree => "k-paints",
            // It looks whether something has come.
            () if burrow.ordered.is_some() && mix(seed, 11) % 2 == 0 => "k-mail",
            () if Room::is_dug(tally) && mix(seed, 10) % 4 == 0 => "k-tunnel",
            () if (DIGS..=FIRST).contains(&books) && mix(seed, 2) % 2 == 0 => "k-digs",
            // Half of the time it reads along.
            () if !tally.reading.is_empty() && !has_tree && mix(seed, 3) % 5 < 2 => match tally.reading.len() {
                1 => "k-reads",
                2 => "k-reads2",
                _ => "k-reads3",
            },
            () => {
                let can: Vec<_> = BY_DAY.iter().filter(|pose| (pose.needs.is_empty() || burrow.has(pose.needs)) && (pose.books.0..=pose.books.1).contains(&books) && !(has_tree && is_at_tree(pose.part)) && !(above == "a-rain" && ["k-sky", "k-mail"].contains(&pose.part))).collect();
                can[mix(seed, 4) % can.len()].part
            }
        })
    };
    let is = |name: &str| kiwi == Some(name);

    let mut p = Picture::open(if is_dark { "night" } else { "day" }, above);
    if is_dark {
        p.put(moon(today));
    } else if above == "a-day" || above == "a-spring" {
        p.put("s-sun");
    }
    // In the evening it still has the light on.
    if is_dark && !is_night {
        p.shine();
    }

    if Room::is_dug(tally) {
        p.put_wall("tunnel", is_dark);
    }
    if burrow.has("rug") && !burrow.is_making("rug", clock) {
        p.put("rug");
    }
    if burrow.has("flags") {
        p.put("flags");
    }
    if burrow.has("paints") && !burrow.is_making("paints", clock) {
        // It takes a while to paint.
        for (painting, from) in [("p-sunny", 0), ("p-cup", 16), ("p-hill", 28)] {
            if books >= from {
                p.put(painting);
            }
        }
    }
    if burrow.has("fern") && !is("k-waters") {
        p.put("fern");
    }
    if books <= parts::SHELF + parts::MOVED && !is("k-eats") && !is("k-standson") {
        p.put("stump");
    }
    p.shelve("shelf", books);
    if is_holiday {
        p.put("w-lights");
    }
    // Where the cushion and the blanket are changes from day to day.
    let mess = mix(today, 6) % 6;
    if burrow.has("cushion") {
        match mess {
            0 if has_room && !is("k-reads3") => {
                p.put("chair-cushionfloor");
                p.put("t-cushion");
            }
            1 if has_room && !is("k-reads3") => {
                p.put("chair-blanketfloor");
                p.put("t-blanket");
            }
            2 | 3 => p.put("chair-blanketback"),
            _ => p.put("chair"),
        }
    }
    let piled = books.saturating_sub(parts::SHELF);
    p.pile(piled, false);
    // Nothing stands where the kiwi does something.
    let is_on_rug = !kiwi.is_none_or(|kiwi| ["k-sleeps", "k-chairreads", "k-mail", "k-sky", "k-digs", "k-straightens", "k-shelves", "k-dreams"].contains(&kiwi));
    if has_room {
        if has_tree {
            p.put("w-tree");
        } else if burrow.has_mail(clock) && !is_on_rug && !is("k-dreams") {
            p.put("t-parcel");
        } else if burrow.has("weights") && !is_on_rug && !is("k-dreams") && mix(today, 7) % 3 == 0 {
            p.put("t-barbell");
        }
        if burrow.has("music") && !is("k-music") && books <= parts::SHELF && mix(today, 8) % 3 == 0 {
            p.put("t-xylophone");
        }
    }
    match kiwi {
        Some("k-digs") => p.put_wall("k-digs", is_dark),
        Some(kiwi) => p.put(kiwi),
        None => {}
    }
    p.pile(piled, true);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::burrow::THINGS;

    #[test]
    fn every_hour_with_any_number_of_books_has_a_picture() {
        let all = Burrow { owned: THINGS.iter().map(|thing| thing.id.into()).collect(), ..Burrow::default() };
        for (n, books) in [0, 1, 39, 40, 41, 95, 96, 120, 129, 130, 223, 900].into_iter().enumerate() {
            let tally = Tally { finished: books, this_year: books, reading: vec!["Emma".into(); n % 4] };
            for hour in [3, 9, 12, 20, 22] {
                let clock = Clock { year: 2027, month: n as u32 + 1, day: 11, hour, minute: 0 };
                for burrow in [&all, &Burrow::default()] {
                    assert_eq!(picture(burrow, &tally, &clock, Room::First, false, 600).height, (600 * HIGH / WIDE) as u32);
                }
                picture(&all, &tally, &clock, Room::Library, true, 1072);
            }
        }
    }

    #[test]
    fn walls_are_white_by_day_and_gray_at_night() {
        let at = |hour| {
            let clock = Clock { year: 2027, month: 6, day: 11, hour, minute: 0 };
            picture(&Burrow::default(), &Tally::default(), &clock, Room::First, false, WIDE).gray[(parts::BURROW + 500) * WIDE + 440]
        };
        assert_eq!((at(12), at(2)), (255, 187));
    }

    #[test]
    fn the_moon_is_the_one_in_the_sky() {
        let on = |year, month, day| moon(super::day(&Clock { year, month, day, hour: 22, minute: 0 }));
        assert_eq!(on(2026, 12, 24), "s-moon3", "full on December 24");
        assert_eq!(on(2027, 1, 9), "s-moon1", "new late on January 7");
    }
}
