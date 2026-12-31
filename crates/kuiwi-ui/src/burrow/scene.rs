//! What there is to see in the burrow at some hour, put together from its parts.

mod layers;

use kuiwi_book::Page;
use layers::{Picture, grays};

use std::hash::{Hash, Hasher};

use super::{Burrow, SNAIL_INSIDE, Snail, Tally, day, parts};
use crate::Clock;

const WIDE: usize = 1264;
const HIGH: usize = parts::BURROW + 843;
/// Rows of sky above that, behind the clock and the icons, where only the tree reaches once it is old.
pub const ROOF: usize = 130;
/// With this one there are too many books. The kiwi swims in them once, and then digs.
const DIGS: usize = 81;
/// From how many on there is a second room, and how many books it carries over there between two visits.
const OPENS: usize = 90;
const CARRIES: usize = 8;
/// From how many on the chair is full of them.
const SEATED: usize = 96;
/// From how many on they need the fern's corner. It stands on the stump until there is a second room.
const CORNERED: usize = 79;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    First,
    Library,
}

impl Room {
    /// Whether there is a second one yet.
    pub fn is_dug(tally: &Tally) -> bool {
        tally.finished >= OPENS
    }
}

/// Only then can it do something.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Any,
    /// Outside, unless it rains.
    Dry,
    /// While the sun shines, outside or not.
    Sun,
    Stars,
    Rain,
    Snow,
    /// Outside, while leaves fall.
    Autumn,
    Morning,
    /// After getting up and before going to bed.
    Washing,
}

/// Something the kiwi does.
struct Pose {
    part: &'static str,
    /// What it takes, or nothing.
    needs: &'static str,
    /// From how many books on, and up to how many, as things stand in the way later.
    books: (usize, usize),
    when: When,
}

const fn pose(part: &'static str, needs: &'static str, from: usize, to: usize, when: When) -> Pose {
    Pose { part, needs, books: (from, to), when }
}

const ALWAYS: usize = usize::MAX;
/// Later there are books in the way.
const EARLY: usize = parts::SHELF;
/// What needs the top of the stump.
const ON_STUMP: [&str; 6] = ["k-stumpcoffee", "k-eats", "k-standson", "k-shelves", "k-tea", "k-sweeps"];
/// What stands on the table, or needs it free.
const AT_TABLE: [&str; 4] = ["k-morning", "k-eats-table", "k-tea-table", DINES];
pub const DINES: &str = "k-dines";
pub const POPCORN: &str = "k-popcorn";
/// What it has at the table, and when that is usual: 1 in the morning, 2 at noon, 4 in the evening and 8 at night.
const DISHES: [(&str, u8); 20] = [
    ("toast", 1), ("pancakes", 1), ("croissant", 1), ("porridge", 1), ("berries", 1 | 8), ("kiwi", 1 | 8), ("sandwich", 2), ("sushi", 2 | 4), ("tacos", 2 | 4), ("burger", 2 | 4),
    ("dumplings", 2 | 4), ("potato", 2 | 4), ("corn", 2), ("melon", 2), ("pizza", 4 | 8), ("spaghetti", 4), ("worms", 4), ("pie", 4 | 8), ("cheese", 8), ("doughnut", 1 | 8),
];
/// What it paints, one after the other, and the middle of each place on the walls. That there is no number that divides both lets
/// each of them hang everywhere in time.
const PAINTINGS: [&str; 11] = ["p-sunny", "p-cup", "p-hill", "p-portrait", "p-snail", "p-boat", "p-worm", "p-moon", "p-hedgehog", "p-fern", "p-splash"];
const PLACES: [(usize, usize); 3] = [(980, 827), (751, 979), (687, 893)];
/// Things pile up for so many visits. Then it cleans, and takes it all out.
const MESSY: i64 = 36;
/// How often it brings flowers, how long they last, and how long they look the same.
const FLOWERS: i64 = 26;
const WILTS: i64 = 4;
/// How many visits long the spider makes its web larger, before the kiwi takes it out.
const WEB: i64 = 9;
pub const CARRIES_SPIDER: &str = "k-spider";
pub const NOTICES_SNAIL: &str = "k-snail";
pub const CARRIES_SNAIL: &str = "k-snail-out";
/// What it does at night, when it cannot sleep.
const QUIET: [&str; 16] = ["k-chairreads", "k-reads-belly", "k-tea", "k-tea-table", "k-telescope", "k-coffee", "k-coffee-sits", "k-dreams", "k-sky", "k-paints", "k-types", "k-behind", "k-looks", DINES, "k-slurps", POPCORN];
/// Where the snail can be.
const SNAILS: [&str; 6] = ["snail-floor", "snail-shelf", "snail-frame", "snail-chair", "snail-wall", "snail-lamp"];
/// From how many books on one of the piles is as high as it gets, and good to sleep on.
const HIGH_PILE: usize = 78;

const IDEAS: [Pose; 53] = [
    pose("k-looks", "", 0, ALWAYS, When::Any),
    pose("k-dances", "radio", 0, ALWAYS, When::Any),
    pose("k-dances-leap", "radio", 0, ALWAYS, When::Any),
    pose("k-dances-broom", "radio", 0, ALWAYS, When::Any),
    pose("k-coffee", "", 0, ALWAYS, When::Any),
    pose("k-coffee-sits", "", 0, ALWAYS, When::Any),
    pose("k-reads-belly", "", 1, ALWAYS, When::Any),
    pose("k-back", "", 1, ALWAYS, When::Any),
    pose("k-yoga", "", 0, ALWAYS, When::Any),
    pose("k-yoga-head", "", 0, ALWAYS, When::Any),
    pose("k-chairreads", "", 1, SEATED - 1, When::Any),
    pose("k-behind", "", 0, ALWAYS, When::Any),
    pose("k-dreams", "", 0, EARLY, When::Any),
    pose("k-sky", "", 0, ALWAYS, When::Dry),
    pose("k-scratches", "", 0, ALWAYS, When::Any),
    pose("k-stumpcoffee", "", 0, ALWAYS, When::Any),
    pose("k-upside", "", 0, SEATED - 1, When::Any),
    pose("k-kite", "kite", 0, ALWAYS, When::Sun),
    pose("k-balances", "", 4, ALWAYS, When::Any),
    pose("k-standson", "", 0, EARLY, When::Any),
    pose("k-perches", "", 0, EARLY, When::Any),
    pose("k-letter", "", 5, ALWAYS, When::Any),
    pose("k-shelves", "", 3, EARLY, When::Any),
    pose("k-hero", "cushion", 1, ALWAYS, When::Any),
    pose("k-straightens", "paints", 0, SEATED - 1, When::Any),
    pose("k-chases", "", 0, ALWAYS, When::Sun),
    pose("k-waters", "fern", 0, ALWAYS, When::Any),
    pose("k-tent", "cushion", 15, ALWAYS, When::Any),
    pose("k-paints", "paints", 0, ALWAYS, When::Any),
    pose("k-snowkiwi", "", 0, ALWAYS, When::Snow),
    pose("k-tea", "tea", 0, ALWAYS, When::Any),
    pose("k-umbrella", "umbrella", 0, ALWAYS, When::Rain),
    pose("k-lifts", "weights", 0, ALWAYS, When::Any),
    pose("k-telescope", "telescope", 0, ALWAYS, When::Stars),
    pose("k-music", "music", 0, ALWAYS, When::Any),
    pose("k-boardgame", "game", 0, ALWAYS, When::Any),
    pose("k-morning", "table", 0, ALWAYS, When::Morning),
    pose("k-tea-table", "table", 0, ALWAYS, When::Any),
    pose("k-brushes", "", 0, ALWAYS, When::Washing),
    pose("k-worm", "", 0, ALWAYS, When::Dry),
    pose("k-leaves", "", 0, ALWAYS, When::Autumn),
    pose("k-records", "gramophone", 0, ALWAYS, When::Any),
    pose("k-types", "typewriter", 0, ALWAYS, When::Any),
    pose("k-bath", "tub", 0, ALWAYS, When::Any),
    pose("k-tunnel", "", 0, ALWAYS, When::Any),
    pose(DINES, "table", 0, ALWAYS, When::Any),
    pose("k-slurps", "", 0, ALWAYS, When::Any),
    pose("k-slurps-worms", "", 0, ALWAYS, When::Any),
    pose("k-slurps-salad", "", 0, ALWAYS, When::Any),
    pose(POPCORN, "", 0, ALWAYS, When::Any),
    pose("k-bubbles", "", 0, ALWAYS, When::Any),
    pose("k-folds", "", 0, ALWAYS, When::Any),
    pose("k-mail", "", 0, ALWAYS, When::Dry),
];

/// Where it sits in the chair, whose near arm is in front of it.
const IN_CHAIR: [&str; 4] = ["k-chairreads", "k-sleeps", "k-sleeps-melts", "k-upside"];

/// All the ways in which it can sleep in the first room now.
pub fn ways_to_sleep(burrow: &Burrow, tally: &Tally, clock: &Clock) -> Vec<&'static str> {
    let books = here(burrow, tally);
    let has_tree = has_tree(books, clock);
    // Later the chair is full of books.
    let all = [
        ("k-sleeps", books < SEATED), ("k-sleeps-ball", true), ("k-sleeps-melts", books < SEATED), ("k-sleeps-back", true),
        ("k-sleeps-standing", true), ("k-sleeps-pillow", true), ("k-sleeps-cap", true), ("k-sleeps-sitting", true),
        ("k-sleepwalks", burrow.has("cushion")), ("k-nest", burrow.has("nest")), ("k-pile", books >= HIGH_PILE),
    ];
    all.into_iter().filter(|(way, can)| *can && (!has_tree || beside_tree(way) != 0 || !meet(way, "w-tree"))).map(|(way, _)| way).collect()
}

/// A little farther left on the rug in December, between the table and the presents.
fn beside_tree(pose: &str) -> isize {
    match pose {
        "k-carries-home" => 0,
        "k-sleeps-back" => -19,
        "k-carries-stripes" | "k-carries-hug" => -25,
        "k-carries-tome" => -50,
        "k-sleeps-standing" | "k-sleeps-ball" | "k-sleeps-cap" | "k-sleeps-sitting" => -65,
        _ if pose.starts_with("k-carries") => -65,
        _ => 0,
    }
}

/// The way in which it has not slept for the longest time.
fn sleeps(burrow: &Burrow, tally: &Tally, clock: &Clock) -> &'static str {
    let ways = ways_to_sleep(burrow, tally, clock);
    least_recent(burrow, &ways)
}

fn least_recent(burrow: &Burrow, ways: &[&'static str]) -> &'static str {
    let last = |way: &str| burrow.did.get(way).copied().unwrap_or(-1);
    let now = ways.iter().find(|way| last(way) == burrow.earned);
    now.or_else(|| ways.iter().min_by_key(|way| last(way))).copied().expect("at least one available pose")
}

fn is_meal(part: &str) -> bool {
    part == DINES || part == POPCORN || part.starts_with("k-slurps")
}

/// Whether it is the usual time for a meal. At the table there is something for every hour.
fn is_usual(part: &str, hour: u32) -> bool {
    match part {
        "k-slurps" => !(4..11).contains(&hour),
        "k-slurps-salad" => (11..16).contains(&hour),
        "k-slurps-worms" => (17..22).contains(&hour),
        POPCORN => !(3..19).contains(&hour),
        _ => true,
    }
}

/// What it has at the table: mostly what is usual at that hour, and never what it had the last times.
pub fn dish(burrow: &Burrow, hour: u32) -> &'static str {
    let now = match hour {
        5..=10 => 1,
        11..=16 => 2,
        17..=21 => 4,
        _ => 8,
    };
    let is_strict = mix(burrow.earned, 22) % 4 > 0;
    let can: Vec<_> = DISHES.iter().filter(|(name, times)| (!is_strict || times & now > 0) && !burrow.ate.iter().any(|ate| ate == name)).collect();
    can.get(mix(burrow.earned, 23) % can.len().max(1)).map_or("toast", |(name, _)| name)
}

/// Different ways to do the same do not follow each other.
fn family(part: &str) -> &str {
    if matches!(part, "k-reads" | "k-reads2" | "k-reads3" | "k-reads-belly" | "k-chairreads" | "k-back" | "k-shelves" | "l-reads" | "l-turns" | "l-dusts" | "l-bookmark") {
        return "reading";
    }
    if is_meal(part) {
        return "meal";
    }
    ["k-dances", "k-coffee", "k-yoga"].into_iter().find(|family| part.starts_with(family)).unwrap_or(part)
}

/// What it does on some days of the year.
fn celebrates(burrow: &Burrow, clock: &Clock) -> Option<&'static str> {
    let today = day(clock);
    let easter = easter(clock.year);
    match (clock.month, clock.day) {
        (12, 31) | (1, 1..=3) => Some("k-newyear"),
        (10, 29..=31) => Some("k-ghost"),
        // The day someone first came to see it, from the next year on.
        _ if burrow.met.is_some_and(|(year, month, day)| year < clock.year && month == clock.month && (day..day + 3).contains(&clock.day)) => Some("k-birthday"),
        // The second new moon of the year, more or less.
        _ if (0..8).contains(&moon_age(today + 1)) && matches!(day_of_new_moon(clock), (1, 21..) | (2, ..=20)) => Some("k-lantern"),
        _ if (easter - 7..=easter + 1).contains(&today) => Some("k-eggs"),
        // Matariki, the new year where kiwis live, comes with the last quarter of the moon in the middle of their winter.
        (6, 19..) | (7, ..=16) if (20..26).contains(&moon_age(today)) => Some("k-fire"),
        _ => None,
    }
}

/// The day of Easter Sunday.
fn easter(year: i32) -> i64 {
    let (golden, century) = (year % 19, year / 100);
    let epact = (century - century / 4 - (8 * century + 13) / 25 + 19 * golden + 15) % 30;
    let full = epact - epact / 28 * (1 - 29 / (epact + 1) * ((21 - golden) / 11));
    let weekday = (year + year / 4 + full + 2 - century + century / 4) % 7;
    let from = full - weekday;
    let month = 3 + (from + 40) / 44;
    day(&Clock { year, month: month as u32, day: (from + 28 - 31 * (month / 4)) as u32, hour: 0, minute: 0 })
}

/// How many books are in the picture of the kiwi itself. They are missing from the shelf or the piles meanwhile.
fn held(part: &str) -> usize {
    match part {
        _ if part.starts_with("k-carries") => 1,
        "l-turns" | "l-dusts" | "l-dozes" | "l-bookmark" => 1,
        "k-back" | "k-chairreads" | "k-hero" | "k-reads" | "k-reads-belly" | "k-shelves" | "l-ladder" | "l-naps" | "l-reads" => 1,
        "k-reads2" => 2,
        "k-reads3" => 3,
        "k-balances" => 4,
        "k-tent" => 15,
        _ => 0,
    }
}

fn part(name: &str) -> &'static parts::Part {
    parts::PARTS.iter().find(|part| part.name == name).expect("all parts are there")
}

/// Whether two parts are in the same place. They may just touch.
fn meet(a: &str, b: &str) -> bool {
    let place = |name: &str| {
        let part = part(name);
        // Every PNG begins with its size, and unpacking one takes a while.
        let number = |at: usize| u32::from_be_bytes([part.file[at], part.file[at + 1], part.file[at + 2], part.file[at + 3]]) as usize;
        (part.x, part.y, part.x + number(16), part.y + number(20))
    };
    let (a, b) = (place(a), place(b));
    a.0 + 10 < b.2 && b.0 + 10 < a.2 && a.1 + 10 < b.3 && b.1 + 10 < a.3
}

/// Chooses the same all the time for the same number, but without a pattern.
fn mix(seed: i64, salt: u64) -> usize {
    let mut n = (seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 30)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((n ^ (n >> 31)) >> 1) as usize
}

pub fn is_night(clock: &Clock) -> bool {
    !(7..23).contains(&clock.hour)
}

/// In which room it is.
pub fn whereabouts(burrow: &Burrow, tally: &Tally, clock: &Clock) -> Room {
    // The first look at the new room.
    if burrow.moved == Some(burrow.earned) {
        return Room::Library;
    }
    let is_busy = is_night(clock) && there(burrow, tally) < held("l-naps") || burrow.is_planting() || burrow.is_carrying() || burrow.is_unpacking() || burrow.treat().is_some();
    // While it carries books over, it goes back and forth.
    let is_away = !is_busy && if is_moving(burrow, tally) { burrow.moved.is_some_and(|moved| (burrow.earned - moved) % 2 == 0) } else { mix(burrow.earned, 9) % 3 == 0 };
    if Room::is_dug(tally) && is_away { Room::Library } else { Room::First }
}

/// Days since the last new moon.
fn moon_age(day: i64) -> i64 {
    // January 7, 2000 was a new moon.
    const NEW: i64 = 730_432;
    ((day - NEW) * 10_000).rem_euclid(295_306) / 10_000
}

/// The month and the day of the last new moon, which can be tomorrow, as this is not exact.
fn day_of_new_moon(clock: &Clock) -> (u32, i64) {
    let there = i64::from(clock.day) + 1 - moon_age(day(clock) + 1);
    if there > 0 { (clock.month, there) } else { ((clock.month + 10) % 12 + 1, there + 31) }
}

fn moon(day: i64) -> &'static str {
    match moon_age(day) {
        0..=5 => "s-moon1",
        6..=11 => "s-moon2",
        12..=17 => "s-moon3",
        18..=23 => "s-moon4",
        _ => "s-moon5",
    }
}

/// The burrow as it is now, `wide` pixels wide.
pub fn picture(burrow: &Burrow, tally: &Tally, clock: &Clock, room: Room, southern: bool, wide: usize) -> Page {
    let is_here = whereabouts(burrow, tally, clock) == room;
    let mut p = if room == Room::Library { library(burrow, tally, clock, is_here) } else { first(burrow, tally, clock, is_here, southern, false) };
    // Sixteen grays are all there is.
    p.pixels.iter_mut().for_each(|gray| *gray = ((u16::from(*gray) + 8) / 17 * 17) as u8);
    let mut gray = vec![p.pixels[WIDE / 2]; WIDE * ROOF];
    if room == Room::First
        && let Some(stage) = burrow.tree(tally)
        && stage == OLD
    {
        let (above, month) = above(clock, southern);
        let mut top = Picture { pixels: gray, names: Vec::new() };
        top.grow(&format!("{stage}-{}-top", season(stage, month)), above == "a-night");
        gray = top.pixels;
        gray.iter_mut().for_each(|gray| *gray = ((u16::from(*gray) + 8) / 17 * 17) as u8);
    }
    gray.append(&mut p.pixels);
    let high = HIGH + ROOF;
    let whole = Page { width: WIDE as u32, height: high as u32, gray, cover: true };
    if wide == WIDE { whole } else { crate::Canvas::shrink(&whole, wide, wide * high / WIDE) }
}

/// How many books are in the first room. Once there is another, only those on the shelf stay.
fn here(burrow: &Burrow, tally: &Tally) -> usize {
    if !Room::is_dug(tally) {
        return tally.finished;
    }
    let visits = burrow.moved.map_or(usize::MAX, |moved| (burrow.earned - moved).max(0) as usize);
    OPENS.saturating_sub(visits.saturating_add(1).saturating_mul(CARRIES)).max(parts::SHELF)
}

fn is_digging(tally: &Tally) -> bool {
    (DIGS..OPENS).contains(&tally.finished)
}

/// Whether it still carries books over.
fn is_moving(burrow: &Burrow, tally: &Tally) -> bool {
    Room::is_dug(tally) && here(burrow, tally) > parts::SHELF
}

/// How many books are in the second room. Once it is full, some are given away, and it fills up again.
fn there(burrow: &Burrow, tally: &Tally) -> usize {
    kept(tally.finished - here(burrow, tally))
}

fn kept(books: usize) -> usize {
    const GIVEN: usize = 30;
    if books <= parts::LIBRARY { books } else { parts::LIBRARY - GIVEN + 1 + (books - parts::LIBRARY - 1) % GIVEN }
}

fn library(burrow: &Burrow, tally: &Tally, clock: &Clock, is_here: bool) -> Picture {
    let is_dark = !(7..19).contains(&clock.hour);
    let mut p = Picture::open("library", if is_dark { "a-forest-night" } else { "a-forest" }, false);
    if is_dark {
        for (gray, wall) in p.pixels[parts::BURROW * WIDE..].iter_mut().zip(grays("library-wall")) {
            if wall > 127 {
                *gray = (u32::from(*gray) * 187 / 255) as u8;
            }
        }
    }
    let books = there(burrow, tally);
    let kiwi = is_here.then(|| in_library(burrow, tally, clock));
    p.shelve("library-books", books.saturating_sub(kiwi.map_or(0, held)));
    if burrow.has("fern") {
        p.put("fern-library");
    }
    if let Some(kiwi) = kiwi {
        // The library rug is a little farther left than the one at home.
        p.put_moved(kiwi, if kiwi.starts_with("k-") { (-54, 0) } else { (0, 0) });
    }
    p
}

pub(super) fn in_library(burrow: &Burrow, tally: &Tally, clock: &Clock) -> &'static str {
    if burrow.moved == Some(burrow.earned) {
        return "l-ladder";
    }
    if is_night(clock) {
        return least_recent(burrow, &["l-naps", "l-dozes", "k-sleeps-cap", "k-sleeps-ball", "k-sleeps-pillow", "k-sleeps-standing", "k-sleeps-sitting", "k-back"]);
    }
    if is_moving(burrow, tally) {
        return least_recent(burrow, &["l-ladder", "k-carries-tome", "k-carries-beak"]);
    }
    // It packs those it gives away while there are few left.
    let has_given = tally.finished - here(burrow, tally) > parts::LIBRARY && there(burrow, tally) < parts::LIBRARY - 20;
    let first = if has_given { "l-packs" } else { "l-reads" };
    let mut ways = [first, "k-letter", "l-ladder", "l-turns", "k-folds", "l-dusts", "l-naps", "l-bookmark", "k-coffee-sits", "k-reads-belly"];
    let last = |way: &str| burrow.did.get(way).copied().unwrap_or(-1);
    if let Some(now) = ways.iter().find(|way| last(way) == burrow.earned) {
        return now;
    }
    // Choose among the three least recent, rather than repeating a fixed sequence.
    ways.sort_by_key(|way| last(way));
    ways[mix(burrow.earned, 13) % 3]
}

/// The last stage of the tree. It is higher than the picture.
const OLD: usize = 6;

/// How the tree looks in a month. A young one always looks the same.
fn season(stage: usize, month: u32) -> &'static str {
    match month {
        _ if stage < 3 => "summer",
        3..=5 => "spring",
        10 | 11 => "autumn",
        12 | 1 | 2 => "winter",
        _ => "summer",
    }
}

/// What it is like outside, and the month as it is in the north.
fn above(clock: &Clock, southern: bool) -> (&'static str, u32) {
    let month = if southern { (clock.month + 5) % 12 + 1 } else { clock.month };
    let weather = mix(day(clock), 5) % 10;
    let above = match month {
        _ if !(7..19).contains(&clock.hour) => "a-night",
        12 if weather < 3 => "a-snow",
        1 | 2 if weather < 4 => "a-snow",
        3..=11 if weather < 2 => "a-rain",
        3..=5 => "a-spring",
        10 | 11 => "a-autumn",
        _ => "a-day",
    };
    (above, month)
}

/// Whether it is light and dry.
fn is_fine(clock: &Clock, southern: bool) -> bool {
    !["a-rain", "a-snow", "a-night"].contains(&above(clock, southern).0)
}

/// It is up in the evening too.
pub fn can_plant(clock: &Clock, southern: bool) -> bool {
    !is_night(clock) && !["a-rain", "a-snow"].contains(&above(clock, southern).0)
}

fn has_tree(books: usize, clock: &Clock) -> bool {
    clock.month == 12 && (10..=26).contains(&clock.day) && books < parts::SHELF + 10
}

fn is_on_stump(burrow: &Burrow, books: usize) -> bool {
    burrow.has("fern") && books >= CORNERED
}

/// What it does when nothing else is going on: one of those it has not done for the longest time.
fn idea(burrow: &Burrow, tally: &Tally, clock: &Clock, southern: bool) -> Option<&'static str> {
    let (books, is_dark, has_table) = (here(burrow, tally), !(7..19).contains(&clock.hour), burrow.has("table"));
    let (above, _) = above(clock, southern);
    let (has_tree, on_stump) = (has_tree(books, clock), is_on_stump(burrow, books));
    let goes_on = |pose: &Pose| burrow.did.get(pose.part) == Some(&burrow.earned);
    let fits = |pose: &Pose| {
        let is_time = match pose.when {
            When::Any => true,
            When::Dry => above != "a-rain",
            When::Sun => is_fine(clock, southern),
            When::Stars => is_dark,
            When::Rain => above == "a-rain",
            When::Snow => above == "a-snow",
            When::Autumn => above == "a-autumn",
            When::Morning => goes_on(pose) || (7..11).contains(&clock.hour),
            When::Washing => goes_on(pose) || (7..10).contains(&clock.hour) || clock.hour >= 21,
        };
        is_time
            && (pose.needs.is_empty() || burrow.has(pose.needs))
            && (pose.books.0..=pose.books.1).contains(&books)
            && !(has_tree && meet(pose.part, "w-tree"))
            && !((on_stump || has_table) && ON_STUMP.contains(&pose.part))
            && !(on_stump && AT_TABLE.contains(&pose.part))
            && !(has_table && pose.part == "k-waters")
            && (pose.part != "k-tunnel" || Room::is_dug(tally))
            && (pose.part != "k-tea-table" || burrow.has("tea"))
    };
    // It goes on until someone has read again.
    if let Some(pose) = IDEAS.iter().find(|pose| goes_on(pose) && fits(pose)) {
        return Some(pose.part);
    }
    let last = |pose: &Pose| burrow.did.get(pose.part).copied().unwrap_or(-1);
    let was_like = |pose: &Pose| {
        let kind = family(pose.part);
        burrow.did.iter().any(|(did, at)| {
            let gap = if kind == "reading" && did != pose.part { 1 } else { 7 };
            (1..=gap).contains(&(burrow.earned - at)) && family(did) == kind
        })
    };
    let is_late = is_night(clock);
    if !is_late && !has_tree && let Some(play) = wrapping(burrow) {
        return Some(play);
    }
    // Now and then it has something at an odd hour, and at mealtimes it is hungrier.
    let is_lax = mix(burrow.earned, 20) % 4 == 0;
    let is_hungry = matches!(clock.hour, 7..=9 | 12..=13 | 18..=20) && mix(burrow.earned, 21) % 2 == 0;
    let mut can: Vec<_> = IDEAS.iter().enumerate().filter(|(_, pose)| fits(pose) && (!is_late || QUIET.contains(&pose.part)) && (is_usual(pose.part, clock.hour) || is_lax)).collect();
    // Try out a new present while it is still new, even if the first visit was busy.
    if let Some(opened) = burrow.unpacked.filter(|at| (1..=6).contains(&(burrow.earned - at)))
        && let Some(gift) = burrow.owned.last()
    {
        let uses = |pose: &Pose| pose.needs == gift || gift == "tea" && pose.part == "k-tea-table";
        if !IDEAS.iter().any(|pose| uses(pose) && last(pose) > opened)
            && let Some((_, pose)) = can.iter().find(|(_, pose)| uses(pose))
        {
            return Some(pose.part);
        }
    }
    can.sort_by_key(|(n, pose)| (was_like(pose), !(is_hungry && is_meal(pose.part)), last(pose), mix(*n as i64, 4)));
    let few = can.len().div_ceil(3);
    can.get(mix(burrow.earned, 16) % few.max(1)).map(|(_, pose)| pose.part)
}

/// What it does about its guests, unless it is asleep or has something else to do.
fn sees_to_guests(burrow: &Burrow, clock: &Clock, southern: bool, has_tree: bool) -> Option<&'static str> {
    let (above, _) = above(clock, southern);
    let is_dry = !["a-rain", "a-snow"].contains(&above);
    let is_now = |part: &str| burrow.did.get(part) == Some(&burrow.earned);
    let (snail, since) = burrow.snail;
    let does_spider = burrow.spider.is_some_and(|(since, out)| out.is_none() && burrow.awake - since >= WEB && is_dry);
    match () {
        () if does_spider || is_now(CARRIES_SPIDER) => Some(CARRIES_SPIDER),
        () if is_now(NOTICES_SNAIL) => Some(NOTICES_SNAIL),
        () if is_now(CARRIES_SNAIL) || snail == Snail::Noticed && is_dry => Some(CARRIES_SNAIL),
        () if snail == Snail::Inside && burrow.awake - since >= SNAIL_INSIDE && !(has_tree && meet(NOTICES_SNAIL, "w-tree")) => Some(NOTICES_SNAIL),
        () => None,
    }
}

/// The wrapping is a toy too, once per parcel, on a quiet visit.
fn wrapping(burrow: &Burrow) -> Option<&'static str> {
    let opened = burrow.unpacked?;
    if !(1..=5).contains(&(burrow.earned - opened)) {
        return None;
    }
    let play = match burrow.owned.last()?.as_str() {
        "armchair" | "table" | "tub" | "gramophone" => "k-castle",
        "tea" | "cushion" | "kite" | "flags" | "nest" => "k-bow",
        "paints" | "umbrella" | "telescope" | "game" | "typewriter" => "k-sailor",
        _ => "k-box",
    };
    burrow.did.get(play).is_none_or(|at| *at <= opened || *at == burrow.earned).then_some(play)
}

fn new_book(finished: usize) -> &'static str {
    const MILESTONES: [&str; 4] = ["k-carries-jump", "k-carries-sprig", "k-carries-crown", "k-carries-gift"];
    const WAYS: [&str; 14] = [
        "k-carries", "k-carries-push", "k-carries-beak", "k-carries-heart", "k-carries-hug", "k-carries-tome", "k-carries-home", "k-carries-star", "k-carries-head",
        "k-carries-ribbon", "k-carries-moon", "k-carries-daisy", "k-carries-stripes", "k-carries-music",
    ];
    // Neither a milestone nor moving books into the library skips a regular pose.
    let fifths = finished / 5;
    if finished == 0 {
        WAYS[0]
    } else if finished == 1 || finished.is_multiple_of(5) {
        MILESTONES[fifths % MILESTONES.len()]
    } else {
        WAYS[(finished - fifths - 2) % WAYS.len()]
    }
}

/// What the kiwi does.
pub fn does(burrow: &Burrow, tally: &Tally, clock: &Clock, southern: bool) -> &'static str {
    let (books, slot, is_night, has_table) = (here(burrow, tally), burrow.earned, is_night(clock), burrow.has("table"));
    let (above, _) = above(clock, southern);
    let (has_tree, on_stump) = (has_tree(books, clock), is_on_stump(burrow, books));
    let feast = celebrates(burrow, clock);
    let guests = sees_to_guests(burrow, clock, southern, has_tree);
    let recent = |part: &str, visits| burrow.did.get(part).is_some_and(|did| (1..=visits).contains(&(slot - did)));
    let has_just_read = burrow.did.iter().any(|(part, did)| {
        let gap = if matches!(part.as_str(), "k-reads" | "k-reads2" | "k-reads3") { 11 } else { 1 };
        (1..=gap).contains(&(slot - did)) && family(part) == "reading"
    });
    let mess = burrow.awake.rem_euclid(MESSY);
    match () {
        // What is new comes first, also at night.
        () if burrow.is_carrying() => {
            let way = new_book(tally.finished);
            match way {
                "k-carries-home" if above == "a-rain" => "k-carries",
                "k-carries-push" if has_tree => "k-carries-head",
                _ => way,
            }
        }
        () if burrow.treat().is_some() => match burrow.treat().map(|treat| treat.id) {
            Some("cake") => "k-cake",
            Some("puzzle") => "k-puzzle",
            Some("ice") => "k-ice",
            _ if on_stump => "k-takeout",
            _ if has_table => "k-eats-table",
            _ => "k-eats",
        },
        () if burrow.is_unpacking() => match burrow.owned.last().map(String::as_str) {
            Some("tea" | "flags" | "paints") => "k-unpacks-small",
            Some("telescope" | "umbrella" | "kite") => "k-unpacks-long",
            Some("weights" | "nest" | "tub" | "gramophone" | "table" | "armchair") => "k-unpacks-big",
            _ => "k-unpacks",
        },
        () if is_night && burrow.up != Some(slot) => sleeps(burrow, tally, clock),
        () if is_night => guests.or_else(|| idea(burrow, tally, clock, southern)).unwrap_or("k-looks"),
        () if burrow.is_planting() && can_plant(clock, southern) => "k-plants",
        () if guests.is_some() => guests.unwrap_or("k-looks"),
        () if mess == MESSY - 1 && books < CORNERED && !has_tree => if has_table { "k-sweeps-table" } else { "k-sweeps" },
        () if mess == 2 && burrow.awake > MESSY && above != "a-rain" => "k-trash",
        () if slot % 3 == 0 && feast.is_some_and(|feast| !(recent(feast, 7) || has_tree && meet(feast, "w-tree"))) => feast.unwrap_or("k-looks"),
        () if burrow.is_making("rug") && slot % 2 == 0 => "k-knits",
        () if burrow.is_making("paints") && slot % 2 == 0 => "k-paints",
        () if is_moving(burrow, tally) => {
            let ways = ["k-balances", "k-carries-hug", "k-carries-tome", "k-carries-push", "k-carries-head", "k-carries-star", "k-carries"];
            let way = ways[(slot / 2) as usize % ways.len()];
            if has_tree && matches!(way, "k-balances" | "k-carries-push") { "k-carries" } else { way }
        }
        () if is_digging(tally) && !recent("k-digs", 7) && (burrow.brought == Some(slot - 1) || mix(slot, 15) % 6 == 0) => "k-digs",
        // Now and then it reads along.
        () if (1..=books).contains(&tally.reading.len().min(3)) && !has_tree && mix(slot, 3) % 7 == 0 && !has_just_read => match tally.reading.len() {
            1 => "k-reads",
            2 => "k-reads2",
            _ => "k-reads3",
        },
        () => idea(burrow, tally, clock, southern).unwrap_or("k-looks"),
    }
}

/// A number for all there is to see in the first room, but for what changes by itself, such as the moon and what is in the jar.
pub fn made_of(burrow: &Burrow, tally: &Tally, clock: &Clock, southern: bool) -> u64 {
    let plan = first(burrow, tally, clock, true, southern, true);
    let mut hasher = std::hash::DefaultHasher::new();
    let is_small = |name: &&String| ["jar", "s-", "n-", "g-", "a-flag"].iter().any(|start| name.starts_with(start));
    plan.names.iter().filter(|name| !is_small(name)).for_each(|name| name.hash(&mut hasher));
    hasher.finish()
}

/// The jar on the wall, and what the kiwi wishes for.
fn hang(p: &mut Picture, burrow: &Burrow, tally: &Tally) {
    p.put(match burrow.savings(tally) {
        0..10 => "jar-empty",
        10..40 => "jar-some",
        40..70 => "jar-half",
        70..100 => "jar-most",
        _ => "jar",
    });
    if let Some((next, _)) = burrow.next() {
        let note = format!("n-{}", next.id);
        if parts::PARTS.iter().any(|part| part.name == note) {
            p.put(&note);
        }
    }
}

/// A passing sight stays put through redraws, but not until the next visit.
fn passing(above: &str, visit: i64, today: i64) -> Option<&'static str> {
    match (above, mix(visit, 41) % 24) {
        ("a-night", 0..=2) => Some("s-meteor"),
        ("a-day" | "a-spring", 0) => Some("s-balloon"),
        ("a-day" | "a-spring", 1) => Some("s-geese"),
        ("a-day" | "a-spring", 2) if mix(today - 1, 5) % 10 < 2 => Some("s-rainbow"),
        _ => None,
    }
}

fn first(burrow: &Burrow, tally: &Tally, clock: &Clock, is_here: bool, southern: bool, is_plan: bool) -> Picture {
    let (books, today, slot) = (here(burrow, tally), day(clock), burrow.earned);
    let is_night = is_night(clock);
    let is_dark = !(7..19).contains(&clock.hour);
    // It does not leave its tree up for long.
    let is_holiday = clock.month == 12 && (10..=26).contains(&clock.day);
    let has_room = books < parts::SHELF + 10;
    let (has_tree, on_stump) = (has_tree(books, clock), is_on_stump(burrow, books));
    let (above, month) = above(clock, southern);
    let has_table = burrow.has("table");
    let mess = burrow.awake.rem_euclid(MESSY);
    let kiwi = is_here.then(|| does(burrow, tally, clock, southern));
    let swims = books == DIGS && burrow.is_carrying() && burrow.treat().is_none();
    let is = |name: &str| kiwi == Some(name);
    let shift = if has_tree { kiwi.map_or(0, beside_tree) } else { 0 };
    // Where things are, from visit to visit.
    let roll = slot + burrow.dice * 7919;
    let is_outside = burrow.spider.is_some_and(|(_, out)| out.is_some_and(|out| out < slot));
    let is_free = |place: &str| kiwi.is_none_or(|kiwi| !meet(kiwi, place));

    let room = match (swims, is_dark, is_night) {
        (true, _, true) => "sea-sleeps-dark",
        (true, true, _) => "sea-swims-dark",
        (true, false, _) => "sea-swims",
        (false, true, _) => "night",
        (false, false, _) => "day",
    };
    let mut p = Picture::open(room, above, is_plan);
    if let Some(stage) = burrow.tree(tally).filter(|_| !is("k-plants")) {
        p.grow(&format!("{stage}-{}", season(stage, month)), is_dark);
    }
    if is_dark {
        p.put(moon(today));
    } else if (above == "a-day" || above == "a-spring") && !is("k-kite") {
        p.put("s-sun");
    }
    if let Some(sight) = passing(above, slot, today)
        && is_free(sight)
    {
        p.put(sight);
    }
    // The flag is up while something is on its way.
    if burrow.ordered.is_some() {
        p.put("a-flag");
    }
    if swims {
        hang(&mut p, burrow, tally);
        return p;
    }
    // In the evening it still has the light on.
    // Now and then it falls asleep with the light on, but nobody walks around in it.
    let has_light = !is_night || kiwi.is_some_and(|kiwi| !ways_to_sleep(burrow, tally, clock).contains(&kiwi)) || mix(roll, 19) % 4 == 0 && !is("k-sleepwalks");
    if is_dark && has_light {
        p.shine();
    }
    if is_outside {
        p.put("web-mail");
    }
    if burrow.snail.0 == Snail::Outside && !is(CARRIES_SNAIL) {
        p.put("snail-mail");
    }

    // It digs for a while before there is a way through.
    match books {
        _ if Room::is_dug(tally) => p.put_wall("tunnel", is_dark),
        _ if books >= (DIGS + OPENS) / 2 => p.put_wall("tunnel2", is_dark),
        _ if books >= DIGS => p.put_wall("tunnel1", is_dark),
        _ => {}
    }
    if burrow.has("rug") && !burrow.is_making("rug") {
        p.put("rug");
    } else {
        p.put("rug-old");
    }
    if burrow.has("flags") {
        p.put("flags");
    }
    // Once the walls are full, the newest hangs where the oldest was.
    let painted = burrow.paintings();
    let web = burrow.spider.filter(|(_, out)| out.is_none()).map(|(since, _)| burrow.awake - since);
    if let Some(since) = web {
        p.put(match since {
            0..3 => "web1",
            3..6 => "web2",
            _ => "web",
        });
    }
    // The first place is where the web is.
    for n in (painted.saturating_sub(PLACES.len())..painted).filter(|n| web.is_none() || n % PLACES.len() > 0) {
        p.put_around(PAINTINGS[n % PAINTINGS.len()], PLACES[n % PLACES.len()]);
    }
    hang(&mut p, burrow, tally);
    if burrow.has("fern") && books < CORNERED && !is("k-waters") {
        p.put("fern");
    }
    // The stump is where it is needed, and out of the way when it sweeps.
    let can_move = books <= parts::SHELF && !has_tree;
    let is_aside = can_move && (is("k-sweeps") || mix(roll, 14) % 3 == 0 && !on_stump && kiwi.is_none_or(|kiwi| !ON_STUMP.contains(&kiwi) && !meet(kiwi, "stumpside")) && !is("k-waters") && !is("k-letter"));
    match () {
        // These bring their own.
        () if ["k-eats", "k-standson", "k-stumpcoffee", "k-tea"].iter().any(|name| is(name)) => {}
        () if has_table => {
            // Now and then it stands in the middle, while nobody needs that.
            let is_middle = !on_stump && has_room && mix(roll, 17) % 3 == 0 && is_free("table-middle") && !has_tree;
            p.put(if is_middle { "table-middle" } else { "table" });
            let bunch = burrow.awake.rem_euclid(FLOWERS) / WILTS;
            let is_bare = shift == 0 && !is_middle && !on_stump && has_room && !kiwi.is_some_and(|kiwi| AT_TABLE.contains(&kiwi));
            if is_bare && is_free("flowers1") && burrow.awake >= FLOWERS && bunch < 3 {
                p.put(["flowers1", "flowers2", "flowers3"][bunch as usize]);
            } else if is_bare && is_free("m-box") && mess < MESSY - 1 {
                [("m-mug", 8), ("m-box", 20)].into_iter().filter(|(_, from)| mess >= *from).for_each(|(thing, _)| p.put(thing));
            }
        }
        () if is_aside => p.put("stumpside"),
        () if is("k-sweeps") => {}
        () => p.put("stump"),
    }
    if on_stump || is("k-waters") {
        p.put_moved("fern-stump", if has_table { (22, 30) } else { (0, 0) });
    }
    let stored = books.saturating_sub(kiwi.map_or(0, held));
    p.shelve("shelf", stored);
    if is_holiday {
        p.put("w-lights");
    }
    // It is content with an old one for a while.
    let (chair, arm) = if burrow.has("armchair") { ("chair", "chair-arm") } else { ("chair-old", "chair-old-arm") };
    p.put(chair);
    // Where the cushion and the blanket are changes from time to time.
    let fell = mix(roll, 6) % 6;
    let mut blanket = None;
    if burrow.has("cushion") && !is("k-tent") {
        let (cushion_fell, blanket_fell) = (fell == 0 && has_room && is_free("t-cushion"), fell == 1 && has_room && is_free("t-blanket") && !is("k-hero") && !is("k-sleepwalks"));
        blanket = match fell {
            // It wears the blanket.
            _ if is("k-hero") || is("k-sleepwalks") || blanket_fell => None,
            2 | 3 => Some("chair-blanketback"),
            _ => Some("chair-blanketarm"),
        };
        p.put(if cushion_fell { "t-cushion" } else { "chair-cushion" });
        p.put(arm);
        blanket.into_iter().for_each(|blanket| p.put(blanket));
        if blanket_fell {
            p.put("t-blanket");
        }
    }
    let piled = stored.saturating_sub(parts::SHELF);
    p.pile(piled, false);
    if burrow.has("radio") && !(burrow.is_unpacking() && burrow.owned.last().is_some_and(|last| last == "radio")) {
        // It stands on the books on top of the shelf, and makes room for whoever wants to sit there.
        let high = parts::GROWS.iter().take(piled).filter(|pile| **pile == 1).count();
        let under = high.checked_sub(1).map_or(0, |high| parts::PILES[1].0[high].3);
        p.put_moved("radio", if is("k-perches") { (-102, 1) } else if under > 0 { (31, 2 - under as isize) } else { (0, 0) });
    }
    if matches!(burrow.snail.0, Snail::Inside | Snail::Noticed) && !is(NOTICES_SNAIL) {
        let can = |place: &&&str| {
            is_free(place) && match **place {
                "snail-chair" => burrow.has("armchair") && books < SEATED && blanket != Some("chair-blanketback") && !kiwi.is_some_and(|kiwi| IN_CHAIR.contains(&kiwi)),
                "snail-wall" => burrow.next().is_none() && painted < 3,
                "snail-shelf" => !is("k-shelves"),
                _ => true,
            }
        };
        let places: Vec<_> = SNAILS.iter().filter(can).collect();
        if let Some(place) = places.get(mix(roll, 18) % places.len().max(1)) {
            p.put(place);
        }
    }
    // Nothing stands where the kiwi does something.
    if has_tree {
        p.put("w-tree");
    } else if has_room && burrow.has("weights") && is_free("t-barbell") && !is_aside && !is("k-lifts") && mix(roll, 7) % 3 == 0 {
        p.put("t-barbell");
    }
    if burrow.has("music") && !is("k-music") && is_free("t-xylophone") && books <= parts::SHELF && mix(roll, 8) % 3 == 0 {
        p.put("t-xylophone");
    }
    // What it leaves lying about.
    if has_room && !has_tree && mess < MESSY - 1 {
        // Another ball of paper each time, and later a second one.
        let paper = |n: i64| ["m-paper1", "m-paper2", "m-paper3"][(burrow.awake.div_euclid(MESSY) + n).rem_euclid(3) as usize];
        if burrow.corn && !is(POPCORN) {
            ["m-corn1", "m-corn3", "m-corn4"].into_iter().filter(|corn| is_free(corn)).for_each(|corn| p.put(corn));
        }
        for (thing, from) in [("feather1", 8), (paper(0), 12), ("m-mugfell", 16), ("feather3", 20), ("feather2", 26), (paper(1), 30)] {
            if mess >= from && is_free(thing) {
                p.put(thing);
            }
        }
    }
    if is_digging(tally) {
        p.put("heap");
    }
    if let Some(kiwi) = kiwi {
        p.put_moved(kiwi, (shift, 0));
        if is(DINES) {
            p.put(&format!("d-{}", burrow.ate.last().map_or("toast", String::as_str)));
        }
        if is(POPCORN) {
            ["m-corn1", "m-corn2", "m-corn3", "m-corn4"].into_iter().for_each(|corn| p.put(corn));
        }
        if is("k-paints") {
            // It works on what hangs on the wall next.
            p.put(&PAINTINGS[painted % PAINTINGS.len()].replacen("p-", "e-", 1));
        }
        if IN_CHAIR.contains(&kiwi) {
            p.put(arm);
            blanket.into_iter().filter(|blanket| *blanket == "chair-blanketarm").for_each(|blanket| p.put(blanket));
        }
    }
    p.pile(piled, true);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use layers::Layer;
    use crate::burrow::THINGS;

    #[test]
    fn every_hour_has_the_parts_for_its_picture() {
        let all = Burrow { owned: THINGS.iter().map(|thing| thing.id.into()).collect(), ..Burrow::default() };
        let empty = Burrow::default();
        let shelf = parts::SHELF;
        for (n, books) in [0, 1, shelf - 1, shelf, shelf + 1, DIGS - 1, DIGS, DIGS + 1, OPENS - 1, OPENS, OPENS + 1, 900].into_iter().enumerate() {
            let tally = Tally { finished: books, this_year: books, lately: books, reading: vec!["Emma".into(); n % 4] };
            for hour in 0..24 {
                let clock = Clock { year: 2027, month: n as u32 + 1, day: 11, hour, minute: 0 };
                for burrow in [&all, &empty] {
                    let is_here = whereabouts(burrow, &tally, &clock) == Room::First;
                    for name in first(burrow, &tally, &clock, is_here, false, true).names {
                        // The lamp lights the wall rather than adding a layer.
                        part(if name == "light" { "wall" } else { &name });
                    }
                }
            }
        }
    }

    #[test]
    fn both_rooms_fit_the_screen_by_day_and_night() {
        let burrow = Burrow { owned: THINGS.iter().map(|thing| thing.id.into()).collect(), ..Burrow::default() };
        for (room, wide, finished) in [(Room::First, 600, DIGS), (Room::Library, 1072, 900)] {
            for hour in [2, 12] {
                let clock = Clock { year: 2027, month: 6, day: 11, hour, minute: 0 };
                let page = picture(&burrow, &Tally { finished, ..Tally::default() }, &clock, room, true, wide);
                let high = wide * (HIGH + ROOF) / WIDE;
                assert_eq!((page.width, page.height, page.gray.len()), (wide as u32, high as u32, wide * high));
            }
        }
    }

    #[test]
    fn walls_are_white_by_day_and_gray_at_night() {
        let at = |hour| {
            let clock = Clock { year: 2027, month: 6, day: 11, hour, minute: 0 };
            picture(&Burrow::default(), &Tally::default(), &clock, Room::First, false, WIDE).gray[(ROOF + parts::BURROW + 500) * WIDE + 440]
        };
        assert_eq!((at(12), at(2)), (255, 187));
    }

    #[test]
    fn library_visits_remember_what_was_actually_seen() {
        let tally = Tally { finished: 100, ..Tally::default() };
        for hour in [13, 23] {
            let clock = Clock { year: 2027, month: 6, day: 11, hour, minute: 0 };
            let mut burrow = Burrow { seen: 100, ..Burrow::default() };
            let mut seen = Vec::new();
            for visit in 1..100 {
                burrow.earned = visit;
                if whereabouts(&burrow, &tally, &clock) != Room::Library {
                    continue;
                }
                let pose = in_library(&burrow, &tally, &clock);
                burrow.remember(&tally, &clock, false);
                assert_eq!(pose, in_library(&burrow, &tally, &clock));
                assert!(!seen.iter().rev().take(7).any(|last| *last == pose));
                seen.push(pose);
            }
            assert!(seen.len() > 8);
        }
    }

    #[test]
    fn a_full_library_gives_some_away_and_every_book_still_shows() {
        let most = |name: &str| Layer::open(name).pixels.as_chunks::<2>().0.iter().map(|pixel| pixel[1]).max();
        assert_eq!(most("library-books"), Some(parts::LIBRARY as u8));
        for books in 0..300 {
            assert!(kept(books) != kept(books + 1) && kept(books + 1) <= parts::LIBRARY, "{books}");
        }
    }

    #[test]
    fn it_digs_until_there_is_a_room_and_then_carries_all_but_the_shelf_over() {
        let clock = Clock { year: 2027, month: 6, day: 11, hour: 12, minute: 0 };
        let tally = |finished| Tally { finished, ..Tally::default() };
        let mut burrow = Burrow { earned: 200, seen: DIGS, brought: Some(200), ..Burrow::default() };
        burrow.earned += 1;
        assert_eq!(does(&burrow, &tally(DIGS), &clock, false), "k-digs", "right after it swam");
        burrow.seen = OPENS - 1;
        burrow.visit(&tally(OPENS));
        assert_eq!(whereabouts(&burrow, &tally(OPENS), &clock), Room::Library);
        let mut rooms = vec![(here(&burrow, &tally(OPENS)), there(&burrow, &tally(OPENS)))];
        while is_moving(&burrow, &tally(OPENS)) {
            burrow.come_by();
            burrow.visit(&tally(OPENS));
            rooms.push((here(&burrow, &tally(OPENS)), there(&burrow, &tally(OPENS))));
        }
        assert_eq!(rooms, [(82, 8), (74, 16), (66, 24), (58, 32), (50, 40), (42, 48), (40, 50)]);
        assert_eq!((here(&burrow, &tally(95)), there(&burrow, &tally(95))), (40, 55), "new ones go there at once");
    }

    #[test]
    fn every_finished_book_has_its_place() {
        let mut high = [0; parts::PILES.len()];
        for (n, pile) in parts::GROWS.into_iter().enumerate() {
            high[pile] += 1;
            let books = parts::SHELF + n + 1;
            assert!((pile != 4 || books >= SEATED) && (pile != 2 || books >= CORNERED), "in the way at {books}");
        }
        for (high, (heights, _)) in high.into_iter().zip(parts::PILES) {
            assert_eq!(high, heights.len());
        }
    }

    #[test]
    fn passing_sights_wait_for_clear_skies() {
        let today = (1..100).find(|day| mix(day - 1, 5) % 10 < 2).unwrap();
        let mut sights = std::collections::HashSet::new();
        for visit in 0..256 {
            for sky in ["a-rain", "a-snow", "a-autumn"] {
                assert_eq!(passing(sky, visit, today), None);
            }
            for sky in ["a-day", "a-night"] {
                if let Some(sight) = passing(sky, visit, today) {
                    assert_eq!(sky == "a-night", sight == "s-meteor");
                    part(sight);
                    sights.insert(sight);
                }
            }
        }
        assert_eq!(sights.len(), 4);
    }

    #[test]
    fn milestones_leave_room_for_every_regular_book() {
        let mut regular = std::collections::HashSet::new();
        let mut special = std::collections::HashSet::new();
        for finished in 1..=19 {
            let pose = new_book(finished);
            part(pose);
            assert_eq!(held(pose), 1);
            if finished == 1 || finished % 5 == 0 {
                assert!(special.insert(pose));
            } else {
                regular.insert(pose);
            }
        }
        assert!(special.is_disjoint(&regular));
        assert_eq!(regular.len(), 14);
    }

    #[test]
    fn a_new_book_can_interrupt_the_parcel_story() {
        let clock = Clock { year: 2027, month: 6, day: 11, hour: 12, minute: 0 };
        let mut burrow = Burrow { ordered: Some(("radio".into(), 0)), seen: 2, ..Burrow::default() };
        for (finished, expected) in [(2, "k-unpacks"), (3, "k-carries-push"), (3, "k-box"), (3, "k-dances")] {
            let tally = Tally { finished, ..Tally::default() };
            burrow.come_by();
            burrow.visit(&tally);
            assert_eq!(does(&burrow, &tally, &clock, false), expected);
            burrow.remember(&tally, &clock, false);
            assert_eq!(does(&burrow, &tally, &clock, false), expected);
        }
        assert_eq!(wrapping(&burrow), None);
    }

    #[test]
    fn new_books_still_arrive_in_different_ways_after_the_move() {
        let burrow = Burrow { brought: Some(0), ..Burrow::default() };
        let clock = Clock { year: 2027, month: 6, day: 11, hour: 12, minute: 0 };
        let carry = |finished| does(&burrow, &Tally { finished, ..Tally::default() }, &clock, false);
        assert_ne!(carry(OPENS + 1), carry(OPENS + 2));
        for finished in OPENS..OPENS + 30 {
            let pose = carry(finished);
            assert_eq!(held(pose), 1);
            part(pose);
        }
    }

    #[test]
    fn a_book_it_carries_is_not_on_the_shelf_too() {
        assert!(IDEAS.iter().all(|pose| held(pose.part) <= pose.books.0));
        let clock = Clock { year: 2027, month: 6, day: 11, hour: 12, minute: 0 };
        let shelf = Layer::open("shelf");
        let at = part("shelf");
        let carries = Burrow { brought: Some(0), ..Burrow::default() };
        let draw = |finished| picture(&carries, &Tally { finished, ..Tally::default() }, &clock, Room::First, false, WIDE).gray;
        let empty = draw(0);
        let is_there = |there: &[u8], book: usize| {
            let mut places = shelf.pixels.as_chunks::<2>().0.iter().enumerate().filter(|(_, pixel)| usize::from(pixel[1]) == book);
            places.any(|(n, _)| {
                let n = (ROOF + at.y + n / shelf.wide) * WIDE + at.x + n % shelf.wide;
                there[n] != empty[n]
            })
        };
        let five = draw(5);
        assert!(is_there(&five, 4) && !is_there(&five, 5), "the fifth is on its back");
        assert!(is_there(&draw(6), 5), "and later on the shelf");
    }

    #[test]
    fn it_celebrates_on_the_right_days() {
        let on = |year, month, day| Clock { year, month, day, hour: 12, minute: 0 };
        for (year, month, d) in [(2026, 4, 5), (2027, 3, 28), (2028, 4, 16), (2029, 4, 1), (2030, 4, 21), (2038, 4, 25)] {
            assert_eq!(easter(year), day(&on(year, month, d)), "{year}");
        }
        let burrow = Burrow { met: Some((2026, 5, 9)), ..Burrow::default() };
        let what = |year, month, day| celebrates(&burrow, &on(year, month, day));
        assert_eq!([what(2026, 12, 31), what(2027, 1, 3), what(2027, 1, 4)], [Some("k-newyear"), Some("k-newyear"), None]);
        assert_eq!([what(2027, 2, 8), what(2028, 1, 28), what(2029, 2, 14)], [Some("k-lantern"); 3], "February 6, January 26 and February 13");
        assert_eq!([what(2026, 7, 10), what(2027, 6, 25), what(2028, 7, 14)], [Some("k-fire"); 3]);
        assert_eq!([what(2026, 5, 9), what(2027, 5, 9), what(2027, 5, 12)], [None, Some("k-birthday"), None]);
        assert_eq!([what(2027, 10, 31), what(2027, 11, 1), what(2027, 8, 1)], [Some("k-ghost"), None, None]);
    }

    #[test]
    fn what_it_paints_hangs_on_the_wall_next() {
        let clock = Clock { year: 2027, month: 6, day: 12, hour: 12, minute: 0 };
        let tally = Tally { finished: 3, ..Tally::default() };
        let mut burrow = Burrow { met: Some((2026, 5, 9)), seen: 3, ordered: Some(("paints".into(), 0)), ..Burrow::default() };
        let (mut easel, mut done) = (None::<String>, 0);
        for _ in 0..250 {
            burrow.come_by();
            burrow.visit(&tally);
            burrow.remember(&tally, &clock, false);
            let names = first(&burrow, &tally, &clock, true, false, true).names;
            let now = names.iter().find(|name| name.starts_with("e-")).cloned();
            assert_eq!(now.is_some(), names.iter().any(|name| name == "k-paints"));
            if let Some(now) = &now {
                assert!(!names.contains(&now.replacen("e-", "p-", 1)), "{now} hangs there already");
            } else if let Some(before) = easel.take().filter(|_| !burrow.is_making("paints")) {
                assert!(names.contains(&before.replacen("e-", "p-", 1)), "{before} is done, but only {names:?}");
                done += 1;
            }
            easel = now.or(easel);
        }
        assert!(done > 5, "{done}");
    }

    #[test]
    fn the_moon_is_the_one_in_the_sky() {
        let on = |year, month, day| moon(super::day(&Clock { year, month, day, hour: 22, minute: 0 }));
        assert_eq!(on(2026, 12, 24), "s-moon3", "full on December 24");
        assert_eq!(on(2027, 1, 9), "s-moon1", "new late on January 7");
    }
}
