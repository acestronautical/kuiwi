//! What there is to see in the burrow at some hour, put together from its parts.

mod layers;
mod books;
mod observations;
pub(crate) use observations::observation;
pub(crate) use books::{Design, Jacket, decorate, edition};

use kuiwi_book::Page;
use layers::{Picture, grays};

use std::hash::{Hash, Hasher};

use super::{GROWN_FERN, Burrow, SNAIL_INSIDE, Snail, Tally, day, parts};
use crate::Clock;

pub(crate) const WIDE: usize = 1264;
pub(crate) const HIGH: usize = parts::BURROW + 843;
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
pub(super) const BRINGS_FLOWERS: &str = "k-flowers";
const WILTS: i64 = 4;

pub(super) fn wilted(burrow: &Burrow) -> bool {
    burrow.flowers.is_some_and(|at| burrow.awake - at >= 3 * WILTS)
}
/// How many visits long the spider makes its web larger, before the kiwi takes it out.
const WEB: i64 = 9;
pub const CARRIES_SPIDER: &str = "k-spider";
pub const NOTICES_SNAIL: &str = "k-snail";
pub const CARRIES_SNAIL: &str = "k-snail-out";
/// What it does at night, when it cannot sleep.
const QUIET: [&str; 20] = ["k-chairreads", "k-reads-belly", "k-tea", "k-tea-table", "k-telescope", "k-coffee", "k-coffee-sits", "k-dreams", "k-sky", "k-paints", "k-types", "k-behind", "k-looks", DINES, "k-slurps", POPCORN, "k-idles", "k-folds", "k-nest-reads", "k-nest-coffee"];
/// Where the snail can be.
const SNAILS: [&str; 6] = ["snail-floor", "snail-shelf", "snail-frame", "snail-chair", "snail-wall", "snail-lamp"];
/// From how many books on one of the piles is as high as it gets, and good to sleep on.
const HIGH_PILE: usize = 78;

const IDEAS: [Pose; 87] = [
    pose("k-listens", "", 0, ALWAYS, When::Rain),
    pose("k-idles", "", 0, ALWAYS, When::Any),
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
    pose("k-watering-can", "leafy", 0, EARLY, When::Any),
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
    pose("k-nest-reads", "nest", 1, ALWAYS, When::Any),
    pose("k-nest-coffee", "nest", 0, ALWAYS, When::Any),
    pose("k-nest-dozes", "nest", 1, ALWAYS, When::Any),
    pose("k-dozes", "", 1, ALWAYS, When::Any),
    pose("k-grass-reads", "", 1, ALWAYS, When::Sun),
    pose("k-brush-reads", "", 1, ALWAYS, When::Washing),
    pose("k-stones", "", 0, EARLY, When::Any),
    pose("k-bubbles-sits", "", 0, EARLY, When::Any),
    pose("k-folds-boat", "", 0, EARLY, When::Any),
    pose("k-dances-ribbon", "radio", 0, EARLY, When::Any),
    pose("k-shelf-reads", "", 1, EARLY, When::Any),
    pose("k-spines-reads", "", 1, EARLY, When::Any),
    pose("k-foot-reads", "", 1, EARLY, When::Any),
    pose("k-tome-reads", "", 1, EARLY, When::Any),
    pose("k-bank-reads", "", 1, ALWAYS, When::Sun),
    pose("k-snail-reads", "", 1, ALWAYS, When::Sun),
    pose("k-daisy-reads", "", 1, ALWAYS, When::Sun),
    pose("k-dandelion", "", 0, ALWAYS, When::Sun),
    pose("k-pinwheel", "", 0, ALWAYS, When::Sun),
    pose("k-umbrella-walk", "umbrella", 0, ALWAYS, When::Rain),
    pose("k-splash", "", 0, ALWAYS, When::Rain),
    pose("k-snowball", "", 0, ALWAYS, When::Snow),
    pose("k-snowflake", "", 0, ALWAYS, When::Snow),
    pose("k-chair-lap", "", 1, SEATED - 1, When::Any),
    pose("k-chair-star", "", 1, SEATED - 1, When::Any),
    pose("k-chair-turns", "", 1, SEATED - 1, When::Any),
    pose("k-chair-dozes", "", 1, SEATED - 1, When::Any),
    pose("k-map", "", 1, EARLY, When::Any),
    pose("k-atlas", "", 1, EARLY, When::Any),
    pose("k-page-turn", "", 1, EARLY, When::Any),
    pose("k-fern-reads", "fern", 1, EARLY, When::Any),
];

/// Where it sits in the chair, whose near arm is in front of it.
const IN_CHAIR: [&str; 8] = [
    "k-chairreads", "k-sleeps", "k-sleeps-melts", "k-upside", "k-chair-lap", "k-chair-star", "k-chair-turns", "k-chair-dozes",
];

/// All the ways in which it can sleep in the first room now.
pub fn ways_to_sleep(burrow: &Burrow, tally: &Tally, clock: &Clock) -> Vec<&'static str> {
    let books = here(burrow, tally);
    let has_tree = has_tree(books, clock);
    // Later the chair is full of books.
    let nest = if matches!(burrow.snail.0, Snail::Inside | Snail::Noticed) { "k-nest-snail" } else { "k-nest" };
    let all = [
        ("k-sleeps", books < SEATED), ("k-sleeps-ball", true), ("k-sleeps-melts", books < SEATED), ("k-sleeps-back", true),
        ("k-sleeps-standing", true), ("k-sleeps-pillow", true), ("k-sleeps-cap", true), ("k-sleeps-sitting", true),
        ("k-sleepwalks", burrow.has("cushion")), (nest, burrow.has("nest")), ("k-pile", books >= HIGH_PILE),
        ("k-dozes", books > 0), ("k-nest-dozes", books > 0 && burrow.has("nest")),
    ];
    all.into_iter().filter(|(way, can)| *can && (!has_tree || beside_tree(way) != 0 || !meet(way, "w-tree"))).map(|(way, _)| way).collect()
}

/// A little farther left on the rug in December, between the table and the presents.
fn beside_tree(pose: &str) -> isize {
    match pose {
        "k-brings-fern" | "k-brings-cactus" | "k-brings-leafy" | "k-compost" => -38,
        "k-carries-home" | "k-carries-unties" | "k-carries-cherish" => 0,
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

const READING: [&str; 26] = [
    "k-page-turn", "k-fern-reads",
    "k-reads", "k-reads2", "k-reads3", "k-reads-belly", "k-chairreads", "k-back", "k-nest-reads", "k-nest-dozes", "k-dozes", "k-grass-reads", "k-brush-reads",
    "k-shelf-reads", "k-spines-reads", "k-foot-reads", "k-tome-reads", "k-bank-reads", "k-snail-reads", "k-daisy-reads",
    "k-chair-lap", "k-chair-star", "k-chair-turns", "k-chair-dozes", "k-map", "k-atlas",
];

fn reading_awake(part: &str) -> bool {
    READING.contains(&part) && !matches!(part, "k-back" | "k-nest-dozes" | "k-dozes" | "k-chair-dozes")
}

/// Different ways to do the same do not follow each other.
fn family(part: &str) -> &str {
    if READING.contains(&part) || matches!(part, "k-shelves" | "l-reads" | "l-turns" | "l-dusts" | "l-bookmark") {
        return "reading";
    }
    if part == "k-nest-coffee" {
        return "k-coffee";
    }
    if is_meal(part) {
        return "meal";
    }
    ["k-dances", "k-coffee", "k-yoga", "k-bubbles", "k-folds", "k-umbrella"].into_iter().find(|family| part.starts_with(family)).unwrap_or(part)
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
        "k-reads2" => 2,
        "k-reads3" => 3,
        _ if READING.contains(&part) => 1,
        "l-turns" | "l-dusts" | "l-dozes" | "l-bookmark" => 1,
        "k-hero" | "k-shelves" | "l-ladder" | "l-naps" | "l-reads" => 1,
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
    meet_at(a, (0, 0), b)
}

fn size(part: &parts::Part) -> (usize, usize) {
    let file = part.file;
    // Every PNG begins with its size, and unpacking one takes a while.
    let number = |at: usize| u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as usize;
    (number(16), number(20))
}

fn meet_at(a: &str, (dx, dy): (isize, isize), b: &str) -> bool {
    let (a, b) = (part(a), part(b));
    let ((aw, ah), (bw, bh)) = (size(a), size(b));
    let (x, y) = (a.x.saturating_add_signed(dx), a.y.saturating_add_signed(dy));
    x + 10 < b.x + bw && b.x + 10 < x + aw && y + 10 < b.y + bh && b.y + 10 < y + ah
}

/// Where the vase goes while something to eat or drink is on the table: how far from its usual place, down on the floor.
fn vase_on_floor(pose: &str, has_tree: bool) -> Option<(isize, isize)> {
    match pose {
        _ if !AT_TABLE.contains(&pose) => None,
        // By the chair, where neither the tree nor the hedgehog is.
        "k-tea-table" => Some((432, 100)),
        _ if has_tree => Some((432, 100)),
        _ => Some((305, 84)),
    }
}

fn on_rug(burrow: &Burrow, pose: &str) -> (isize, isize) {
    if !matches!(pose, "k-idles" | "k-looks" | "k-folds" | "k-scratches" | "k-stones" | "k-bubbles" | "k-coffee" | "k-coffee-sits"
        | "k-slurps" | "k-slurps-salad" | "k-slurps-worms" | "k-reads" | "k-reads-belly" | "k-folds-boat") {
        return (0, 0);
    }
    // Plant the feet at different depths on the rug, between the table and the chair.
    let at = part(pose);
    let (wide, high) = size(at);
    let room = 272_usize.saturating_sub(wide);
    let (left, bottom) = match burrow.variant(pose) % 4 {
        0 => (566, 1160),
        1 => (566 + room, 1192),
        2 => (566 + room / 5, 1203),
        _ => (566 + room * 4 / 5, 1168),
    };
    (left as isize - at.x as isize, bottom - (at.y + high) as isize)
}

/// Chooses the same all the time for the same number, but without a pattern.
pub(super) fn mix(seed: i64, salt: u64) -> usize {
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
    let is_busy = is_night(clock) && there(burrow, tally) < held("l-naps") || burrow.is_planting() || burrow.busy();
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
    with_cover(burrow, tally, clock, room, southern, wide, None)
}

pub(crate) fn with_cover(burrow: &Burrow, tally: &Tally, clock: &Clock, room: Room, southern: bool, wide: usize, cover: Option<&Jacket>) -> Page {
    let is_here = whereabouts(burrow, tally, clock) == room;
    let mut p = if room == Room::Library { library(burrow, tally, clock, is_here, cover) } else { first(burrow, tally, clock, is_here, southern, false, cover) };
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

fn library(burrow: &Burrow, tally: &Tally, clock: &Clock, is_here: bool, cover: Option<&Jacket>) -> Picture {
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
        p.kiwi(burrow, kiwi, (if kiwi.starts_with("k-") { -54 } else { 0 }, 0), cover);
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

/// After how many days the vine has reached as far as it goes.
#[cfg(test)]
pub(super) const GROWN_VINE: i64 = 301;

fn houseplant(burrow: &Burrow) -> Option<&'static str> {
    let age = burrow.plant_age();
    if burrow.arrived().is_some_and(|thing| matches!(thing.id, "fern" | "cactus" | "leafy")) {
        return None;
    }
    if burrow.has("leafy") {
        return Some(match age {
            ..=12 => "vine1",
            13..=28 => "vine2",
            29..=48 => "vine3",
            49..=72 => "vine4",
            73..=100 => "vine5",
            101..=132 => "vine6",
            133..=168 => "vine7",
            169..=208 => "vine8",
            209..=252 => "vine9",
            253..=300 => "vine10",
            _ => "vine11",
        });
    }
    if burrow.has("cactus") {
        return Some("cactus");
    }
    if !burrow.has("fern") || burrow.did.contains_key("k-compost") {
        return None;
    }
    Some(match age {
        ..=20 => "fern-sprout",
        21..=45 => "fern-curl",
        46..=100 => "fern",
        101..=110 => "fern-droops",
        _ => "fern-dry",
    })
}

fn is_on_stump(burrow: &Burrow, books: usize) -> bool {
    books >= CORNERED && !burrow.has("leafy") && houseplant(burrow).is_some()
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
            When::Sun => is_fine(clock, southern) && match (above, pose.part) {
                // The low sun crosses the left bank first and the pinwheel on its way down.
                ("a-day" | "a-spring", "k-dandelion") => clock.hour >= 9,
                ("a-day" | "a-spring", "k-pinwheel") => clock.hour < 15,
                _ => true,
            },
            When::Stars => is_dark,
            When::Rain => above == "a-rain",
            When::Snow => above == "a-snow",
            When::Autumn => above == "a-autumn",
            When::Morning => goes_on(pose) || (7..11).contains(&clock.hour),
            When::Washing => goes_on(pose) || ((7..10).contains(&clock.hour) || clock.hour >= 21)
                && ["k-brushes", "k-brush-reads"].iter().all(|name| burrow.did.get(*name).is_none_or(|at| burrow.earned - at >= 40)),
        };
        is_time
            && (pose.needs.is_empty() || burrow.has(pose.needs))
            && (pose.books.0..=pose.books.1).contains(&books)
            && !(has_tree && meet(pose.part, "w-tree"))
            && !((on_stump || has_table) && ON_STUMP.contains(&pose.part))
            && !(on_stump && AT_TABLE.contains(&pose.part))
            && !(burrow.flowers.is_some() && matches!(pose.part, "k-waters" | "k-tent"))
            && (pose.part != "k-tunnel" || Room::is_dug(tally))
            && (pose.part != "k-snail-reads" || burrow.snail.0 == Snail::Outside)
            && (pose.part != "k-tea-table" || burrow.has("tea"))
            && (pose.part != "k-waters" || !burrow.has("leafy") && houseplant(burrow).is_some() && (burrow.has("cactus") || burrow.plant_age() < 90))
            && (pose.part != "k-fern-reads" || burrow.plant_age() >= GROWN_FERN || burrow.did.contains_key("k-compost"))
    };
    // It goes on until someone has read again.
    if let Some(pose) = IDEAS.iter().find(|pose| goes_on(pose) && fits(pose)) {
        return Some(pose.part);
    }
    let last = |pose: &Pose| burrow.did.get(pose.part).copied().unwrap_or(-1);
    let was_like = |pose: &Pose| {
        let kind = family(pose.part);
        burrow.did.iter().any(|(did, at)| {
            // It can carry on reading in a different spot without repeating a pose.
            if kind == "reading" && did != pose.part && reading_awake(pose.part) && reading_awake(did) {
                return false;
            }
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
    if !burrow.did.contains_key("k-waters") && can.iter().any(|(_, pose)| pose.part == "k-waters") {
        return Some("k-waters");
    }
    // Try out a new present while it is still new, even if the first visit was busy.
    if let Some(opened) = burrow.unpacked.filter(|at| (1..=6).contains(&(burrow.earned - at)))
        && let Some(gift) = burrow.owned.last()
    {
        let uses = |pose: &Pose| pose.needs == gift || gift == "tea" && pose.part == "k-tea-table"
            || gift == "cactus" && pose.part == "k-waters";
        if !IDEAS.iter().any(|pose| uses(pose) && last(pose) > opened)
            && let Some((_, pose)) = can.iter().find(|(_, pose)| uses(pose))
        {
            return Some(pose.part);
        }
    }
    // Its first day travels with it in a backup, so its little habits do too.
    if let Some((year, month, date)) = burrow.met {
        let first_day = day(&Clock { year, month, day: date, hour: 0, minute: 0 });
        if books <= parts::SHELF && !has_tree {
            let age = day(clock) - first_day;
            let new_blanket = burrow.owned.last().is_some_and(|id| id == "cushion") && burrow.unpacked.is_some_and(|at| burrow.earned - at < 24);
            if age >= 120 && burrow.has("cushion") && !new_blanket && mix(burrow.earned, 47) % 32 == 0
                && burrow.did.get("k-mends").is_none_or(|&at| at == burrow.earned)
            {
                return Some("k-mends");
            }
        }
        if !is_hungry && mix(burrow.earned, 45) % 16 == 0 {
            let ways = ["k-looks", "k-coffee-sits", "k-folds", "k-yoga", "k-reads-belly", "k-chairreads", "k-idles"];
            let favorite = ways[mix(first_day, 46) % ways.len()];
            if can.iter().any(|(_, pose)| pose.part == favorite && !was_like(pose)) {
                return Some(favorite);
            }
        }
    }
    // Give short windows (snow, morning, etc.) a turn before the regular reading bias.
    if let Some((_, pose)) = can.iter().filter(|(_, pose)| {
        pose.when != When::Any && !was_like(pose) && (last(pose) < 0 || burrow.earned - last(pose) >= 80)
    }).min_by_key(|(_, pose)| last(pose)) {
        return Some(pose.part);
    }
    // Leave room for a new painting even when most visits are spent reading.
    if let Some((_, pose)) = can.iter().find(|(_, pose)| pose.part == "k-paints" && burrow.earned - last(pose) >= 40) {
        return Some(pose.part);
    }
    if !is_hungry && mix(burrow.earned, 53) % 3 != 0
        && let Some((_, pose)) = can.iter().filter(|(_, pose)| reading_awake(pose.part) && pose.when != When::Washing && !was_like(pose)).min_by_key(|(_, pose)| last(pose))
    {
        return Some(pose.part);
    }
    can.sort_by_key(|(n, pose)| (was_like(pose), !(is_hungry && is_meal(pose.part)), last(pose), mix(*n as i64, 4)));
    let few = can.iter().take(4).take_while(|(_, pose)| !was_like(pose)).count();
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
    let opened_as = |pose: &str| burrow.did.get(pose) == Some(&opened);
    let play = match () {
        () if opened_as("k-unpacks-small") => "k-bow",
        () if opened_as("k-unpacks-long") => "k-sailor",
        () if opened_as("k-unpacks-big") => "k-castle",
        () if opened_as("k-unpacks") => "k-box",
        () => return None,
    };
    burrow.did.get(play).is_none_or(|at| *at <= opened || *at == burrow.earned).then_some(play)
}

fn new_book(finished: usize) -> &'static str {
    const MILESTONES: [&str; 4] = ["k-carries-jump", "k-carries-sprig", "k-carries-crown", "k-carries-gift"];
    const WAYS: [&str; 20] = [
        "k-carries", "k-carries-push", "k-carries-back", "k-carries-beak", "k-carries-heart", "k-carries-unties",
        "k-carries-hug", "k-carries-tome", "k-carries-home", "k-carries-star", "k-carries-loop", "k-carries-head",
        "k-carries-ribbon", "k-carries-moon", "k-carries-cherish", "k-carries-daisy", "k-carries-stripes", "k-carries-music",
        "k-carries-crescent", "k-carries-bow",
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

fn rug(burrow: &Burrow) -> (&'static str, &'static str, &'static str) {
    if burrow.has("rug") && !burrow.is_making("rug") {
        ("rug", "k-wash-rug", "k-dry-rug")
    } else {
        ("rug-old", "k-wash-old", "k-dry-old")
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
    let (_, wash, dry) = rug(burrow);
    match () {
        // What is new comes first, also at night.
        () if burrow.is_carrying() => {
            let way = new_book(tally.finished);
            match way {
                "k-carries-crescent" if books > EARLY || has_tree => "k-carries-beak",
                "k-carries-bow" if books > EARLY || has_tree => "k-carries",
                "k-carries-back" if books > EARLY || has_tree => "k-carries-hug",
                "k-carries-loop" if books > EARLY || has_tree => "k-carries-heart",
                "k-carries-unties" if books > EARLY => "k-carries-ribbon",
                "k-carries-cherish" if books > EARLY => "k-carries-tome",
                "k-carries-home" if above == "a-rain" => "k-carries",
                "k-carries-push" | "k-carries-moon" if has_tree => "k-carries-head",
                _ => way,
            }
        }
        () if burrow.ordering() => {
            let poses = ["k-order", "k-roll", "k-post", "k-helmet", "k-pay", "k-shop", "k-receipt"];
            match poses[burrow.owned.len() % poses.len()] {
                "k-shop" if !is_fine(clock, southern) => "k-post",
                pose => pose,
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
            Some("fern") => "k-brings-fern",
            Some("cactus") => "k-brings-cactus",
            Some("leafy") => "k-brings-leafy",
            Some("tea" | "flags" | "paints") => "k-unpacks-small",
            Some("telescope" | "umbrella" | "kite") => "k-unpacks-long",
            Some("weights" | "nest" | "tub" | "gramophone" | "table" | "armchair") => "k-unpacks-big",
            _ => "k-unpacks",
        },
        () if is_night && burrow.up != Some(slot) => sleeps(burrow, tally, clock),
        () if is_night => guests.or_else(|| idea(burrow, tally, clock, southern)).unwrap_or("k-looks"),
        () if burrow.is_planting() && can_plant(clock, southern) => "k-plants",
        () if guests.is_some() => guests.unwrap_or("k-looks"),
        () if burrow.did.get("k-compost") == Some(&slot) || houseplant(burrow) == Some("fern-dry") && burrow.plant_age() >= 120 => "k-compost",
        () if is_fine(clock, southern) && recent(wash, 3) && !recent(dry, 3) => dry,
        () if is_fine(clock, southern) && !burrow.is_making("rug") && !recent(wash, MESSY) && mix(slot, 57) % 24 == 0 => wash,
        () if (mess == MESSY - 1 || wilted(burrow))
            && books < CORNERED && !has_tree && !recent("k-sweeps-table", 7) => if has_table { "k-sweeps-table" } else { "k-sweeps" },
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
        // Leave time to play with the box and try the present.
        () if burrow.unpacked.is_some_and(|at| (1..=6).contains(&(slot - at))) => idea(burrow, tally, clock, southern).unwrap_or("k-looks"),
        () if burrow.did.get(BRINGS_FLOWERS) == Some(&slot) || has_table && books < CORNERED && !has_tree
            && burrow.flowers.is_none() && !recent(BRINGS_FLOWERS, 60) && is_fine(clock, southern) && mix(slot, 59) % 32 == 0 => BRINGS_FLOWERS,
        // Sometimes it takes a few books off its shelf at once.
        () if books > 0 && !has_tree && mix(slot, 3) % 7 == 0 && !has_just_read => match mix(slot, 43) % books.min(3) {
            0 => "k-reads",
            1 => "k-reads2",
            _ => "k-reads3",
        },
        () => idea(burrow, tally, clock, southern).unwrap_or("k-looks"),
    }
}

/// A number for all there is to see in the first room, but for what changes by itself, such as the moon and what is in the jar.
pub fn made_of(burrow: &Burrow, tally: &Tally, clock: &Clock, southern: bool) -> u64 {
    let plan = first(burrow, tally, clock, true, southern, true, None);
    let mut hasher = std::hash::DefaultHasher::new();
    let is_small = |name: &&String| ["jar", "s-", "n-", "g-", "a-flag"].iter().any(|start| name.starts_with(start));
    plan.names.iter().filter(|name| !is_small(name)).for_each(|name| name.hash(&mut hasher));
    hasher.finish()
}

fn hang_jar(p: &mut Picture, burrow: &Burrow) {
    p.put(match (burrow.next(), burrow.balance(), burrow.savings()) {
        (None, _, _) | (_, 0, _) => "jar-empty",
        (_, _, 100) => "jar",
        (_, 1, _) => "jar-one",
        (_, _, 0..10) => "jar-few",
        (_, _, 10..25) => "jar-some",
        (_, _, 25..40) => "jar-quarter",
        (_, _, 40..55) => "jar-half",
        (_, _, 55..70) => "jar-rising",
        (_, _, 70..85) => "jar-most",
        _ => "jar-brim",
    });
}

fn hang_wish(p: &mut Picture, burrow: &Burrow) {
    if let Some((next, price)) = burrow.next() {
        let note = format!("n-{}", next.id);
        if parts::PARTS.iter().any(|part| part.name == note) {
            p.price(price);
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

/// Daylight starts at seven and moonlight at nineteen, so midnight is partway across.
fn sky_position(clock: &Clock) -> (usize, usize) {
    let minutes = ((clock.hour + 5) % 12 * 60 + clock.minute) as f32;
    let t = minutes / 360.0 - 1.0;
    ((632.0 + 270.0 * t).round() as usize, (78.0 + 92.0 * t * t).round() as usize)
}

fn swimming(burrow: &Burrow, books: usize) -> bool {
    books == DIGS && burrow.is_carrying() && burrow.treat().is_none()
}

fn first(burrow: &Burrow, tally: &Tally, clock: &Clock, is_here: bool, southern: bool, is_plan: bool, cover: Option<&Jacket>) -> Picture {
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
    let swims = swimming(burrow, books);
    let is = |name: &str| kiwi == Some(name);
    let shift = kiwi.map_or((0, 0), |pose| {
        if has_tree { (beside_tree(pose), 0) } else if books <= EARLY { on_rug(burrow, pose) } else { (0, 0) }
    });
    // Where things are, from visit to visit.
    let roll = slot + burrow.dice * 7919;
    let is_outside = burrow.spider.is_some_and(|(_, out)| out.is_some_and(|out| (1..=8).contains(&(slot - out))));
    let vase = burrow.flowers.filter(|_| has_table && !is(BRINGS_FLOWERS)).map(|at| ["flowers1", "flowers2", "flowers3"][((burrow.awake - at - 1) / WILTS).clamp(0, 2) as usize]);
    let on_floor = vase.zip(kiwi.and_then(|kiwi| vase_on_floor(kiwi, has_tree)));
    let is_free = |place: &str| kiwi.is_none_or(|kiwi| !meet_at(kiwi, shift, place)) && on_floor.is_none_or(|(vase, to)| !meet_at(vase, to, place));

    let room = match (swims, is_dark, is_night) {
        (true, _, true) => "sea-sleeps-dark",
        (true, true, _) => "sea-swims-dark",
        (true, false, _) => "sea-swims",
        (false, true, _) => "night",
        (false, false, _) => "day",
    };
    let mut p = Picture::open(room, above, is_plan);
    let sky = sky_position(clock);
    let sunny = (above == "a-day" || above == "a-spring") && !is("k-kite");
    if is_dark {
        p.put_around(moon(today), sky);
    } else if sunny {
        p.put_around("s-sun", sky);
    }
    if let Some(stage) = burrow.tree(tally).filter(|_| !is("k-plants")) {
        p.grow(&format!("{stage}-{}", season(stage, month)), is_dark);
    }
    if let Some(sight) = passing(above, slot, today)
        && is_free(sight)
        && (!sunny || sky.0 + 54 < part(sight).x)
    {
        p.put(sight);
    }
    // The flag is up while something is on its way.
    if burrow.ordered.is_some() {
        p.put("a-flag");
    }
    if swims {
        hang_jar(&mut p, burrow);
        hang_wish(&mut p, burrow);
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
    if burrow.snail.0 == Snail::Outside && !is(CARRIES_SNAIL) && !is("k-snail-reads") {
        p.put("snail-mail");
    }

    // It digs for a while before there is a way through.
    match books {
        _ if Room::is_dug(tally) => p.put_wall("tunnel", is_dark),
        _ if books >= (DIGS + OPENS) / 2 => p.put_wall("tunnel2", is_dark),
        _ if books >= DIGS => p.put_wall("tunnel1", is_dark),
        _ => {}
    }
    let (floor, wash, dry) = rug(burrow);
    if is(wash) || is(dry) {
        p.put("bare-floor");
    } else {
        p.put(floor);
    }
    let plant = houseplant(burrow).filter(|_| !is("k-compost"));
    if !on_stump && !is("k-waters") && let Some(plant) = plant {
        p.put(plant);
    }
    if burrow.has("leafy") && burrow.has("cactus") {
        p.put_moved("cactus", (38, 28));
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
    if !is("k-roll") && !is("k-helmet") && !is("k-shop") {
        hang_jar(&mut p, burrow);
    }
    hang_wish(&mut p, burrow);
    // The stump is where it is needed, and out of the way when it sweeps.
    let can_move = books <= parts::SHELF && !has_tree;
    // Slide the whole setting clear of the bookcase, including anything on top.
    let slide = match kiwi {
        Some("k-brings-fern" | "k-brings-cactus" | "k-brings-leafy" | "k-compost") if has_tree => (-36, 0),
        Some("k-map") => (120, 0),
        Some("k-atlas") => (96, 0),
        Some("k-shelf-reads" | "k-spines-reads" | "k-carries-unties" | "k-carries-cherish") => (48, 0),
        _ => (0, 0),
    };
    let by_shelf = slide.0 != 0;
    let is_aside = can_move && !by_shelf && (is("k-sweeps") || mix(roll, 14) % 3 == 0 && !on_stump && kiwi.is_none_or(|kiwi| !ON_STUMP.contains(&kiwi)) && is_free("stumpside") && !is("k-waters") && !is("k-letter"));
    match () {
        // These bring their own.
        () if ["k-eats", "k-standson", "k-stumpcoffee", "k-tea"].iter().any(|name| is(name)) => {}
        () if has_table => {
            // Now and then it stands in the middle, while nobody needs that.
            let is_middle = !by_shelf && burrow.flowers.is_none() && !is("k-waters") && !on_stump && has_room && mix(roll, 17) % 3 == 0 && is_free("table-middle") && !has_tree;
            p.put_moved(if is_middle { "table-middle" } else { "table" }, slide);
            let is_bare = !(has_tree && shift.0 != 0) && !is_middle && !on_stump && has_room && !kiwi.is_some_and(|kiwi| AT_TABLE.contains(&kiwi));
            if burrow.flowers.is_some() {
                if let Some(vase) = vase.filter(|_| on_floor.is_none()) {
                    // Nearer the edge while the kiwi is in the way.
                    let aside = if by_shelf || is_free(vase) { (0, 0) } else { (-18, -5) };
                    p.put_moved(vase, (slide.0 + aside.0, slide.1 + aside.1));
                }
            } else if is_bare && !is("k-waters") && is_free("m-box") && mess < MESSY - 1 {
                let coffee = ["k-coffee", "k-coffee-sits", "k-morning", "k-tea-table", "k-nest-coffee"];
                let just_had_one = coffee.iter().any(|name| burrow.did.get(*name).is_some_and(|at| (1..=mess.min(2)).contains(&(slot - at))));
                if (mess >= 8 || just_had_one) && !coffee.iter().any(|name| is(name)) && !is("k-dreams") && !is("k-brushes") && !is("k-brush-reads") && is_free("m-mug") {
                    p.put_moved("m-mug", slide);
                }
                if mess >= 20 {
                    p.put_moved("m-box", slide);
                }
            }
        }
        () if is_aside => p.put("stumpside"),
        () if is("k-sweeps") => {}
        () => p.put_moved("stump", slide),
    }
    if (on_stump || is("k-waters")) && let Some(plant) = plant {
        let offset = if has_table { (22, 30) } else { (0, 0) };
        if plant == "fern" {
            p.put_moved("fern-stump", offset);
        } else {
            p.put_moved(plant, (322 + offset.0, -85 + offset.1));
        }
    }
    let fell = mix(roll, 6) % 6;
    let resting = kiwi.filter(|pose| books > 0 && cover.is_some() && held(pose) == 0 && has_room && !has_tree).and_then(|_| {
        // After reading, leave the book in the same place for a couple of visits.
        let read = READING.iter().filter_map(|name| burrow.did.get(*name).copied()).max();
        let place = match read.filter(|at| (1..=2).contains(&(slot - at))) {
            Some(at) if !has_table && mix(at, 42) % 2 == 0 => 2,
            Some(_) => 1,
            None => mix(slot / 2, 42) % 4,
        };
        let spot = match place {
            1 if !burrow.has("cushion") || fell > 1 => "book-rest",
            2 if p.names.iter().any(|name| name == "stump") => "book-stump",
            _ => return None,
        };
        is_free(spot).then_some(spot)
    });
    let stored = books.saturating_sub(kiwi.map_or(0, held) + usize::from(resting.is_some()));
    p.shelve("shelf", stored);
    if is_holiday {
        p.put("w-lights");
    }
    // It is content with an old one for a while.
    let (chair, arm) = if burrow.has("armchair") { ("chair", "chair-arm") } else { ("chair-old", "chair-old-arm") };
    p.put(chair);
    // Where the cushion and the blanket are changes from time to time.
    let mut blanket = None;
    if burrow.has("cushion") && !is("k-tent") {
        let (cushion_fell, blanket_fell) = (fell == 0 && has_room && is_free("t-cushion"), fell == 1 && has_room && is_free("t-blanket") && !is("k-hero") && !is("k-sleepwalks"));
        blanket = match fell {
            // It wears the blanket.
            _ if is("k-hero") || is("k-sleepwalks") || is("k-mends") || blanket_fell => None,
            2 | 3 => Some("chair-blanketback"),
            _ => Some("chair-blanketarm"),
        };
        p.put(if cushion_fell { "t-cushion" } else { "chair-cushion" });
        p.put(arm);
        blanket.into_iter().for_each(|blanket| p.put(blanket));
        if blanket_fell && !is("k-mends") {
            p.put("t-blanket");
        }
    }
    if let Some(spot) = resting {
        p.with_book(spot, (0, 0), cover);
    }
    let piled = stored.saturating_sub(parts::SHELF);
    p.pile(piled, false, burrow.has("leafy"));
    if piled == 0 && !is("k-perches") && is_free("crane") && burrow.did.get("k-folds").is_some_and(|at| (1..=8).contains(&(slot - at))) {
        p.put("crane");
    }
    if burrow.has("radio") && !(burrow.is_unpacking() && burrow.owned.last().is_some_and(|last| last == "radio")) {
        // It stands on the books on top of the shelf, and makes room for whoever wants to sit there.
        let high = parts::GROWS.iter().take(piled).filter(|pile| **pile == 1).count();
        let under = high.checked_sub(1).map_or(0, |high| parts::PILES[1].0[high].3);
        let offset = if is("k-perches") { (-102, 1) } else if under > 0 { (31, 2 - under as isize) } else { (0, 0) };
        p.put_moved("radio", offset);
        if kiwi.is_some_and(|pose| pose.starts_with("k-dances")) {
            p.put_moved("radio-notes", offset);
        }
    }
    let snail_inside = matches!(burrow.snail.0, Snail::Inside | Snail::Noticed);
    if snail_inside && !is(NOTICES_SNAIL) && !is("k-nest-snail") {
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
    } else if has_room && burrow.has("weights") && slide.0 <= 48 && is_free("t-barbell") && !is_aside && !is("k-lifts") && mix(roll, 7) % 3 == 0 {
        p.put("t-barbell");
    }
    if burrow.has("music") && !is("k-music") && (by_shelf || is_free("t-xylophone")) && books <= parts::SHELF && mix(roll, 8) % 3 == 0 {
        p.put_moved("t-xylophone", if by_shelf { (0, 22) } else { (0, 0) });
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
                p.put_moved(thing, if by_shelf && thing == "m-paper1" { (-72, 46) } else { (0, 0) });
            }
        }
    }
    if is_digging(tally) {
        p.put("heap");
    }
    if let Some((vase, to)) = on_floor {
        p.put_moved(vase, to);
    }
    if let Some(kiwi) = kiwi {
        p.kiwi(burrow, kiwi, shift, cover);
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
    if burrow.did.contains_key("k-mends") {
        match blanket {
            Some("chair-blanketarm") => p.put("blanket-patch"),
            Some("chair-blanketback") => p.put_moved("blanket-patch", (-9, -168)),
            _ if p.names.iter().any(|n| n == "t-blanket") => p.put_moved("blanket-patch", (-169, 69)),
            _ => {}
        }
    }
    p.pile(piled, true, burrow.has("leafy"));
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use layers::Layer;
    use crate::burrow::THINGS;

    #[test]
    fn plants_grow_and_move_only_as_their_story_progresses() {
        let mut b = Burrow::default();
        let tally = Tally::default();
        let mut stages = Vec::new();
        let mut orders = Vec::new();
        for n in 0..1600 {
            // Twice on each day, which does not make them grow any faster.
            let clock = Clock { year: 2027 + n / 2, month: 7, day: 12, hour: 15, minute: 0 };
            b.read_pages(25);
            b.come_by();
            b.visit(&tally);
            b.remember(&tally, &clock, false);
            if let Some(thing) = b.coming().filter(|thing| matches!(thing.id, "fern" | "cactus" | "leafy")) {
                orders.push(thing.id);
            }
            let pose = does(&b, &tally, &clock, false);
            let plan = first(&b, &tally, &clock, true, false, true, None).names;
            let has = |name: &str| plan.iter().any(|part| part == name);
            if b.has("leafy") {
                assert!(has("cactus"));
            }
            let stage = match pose {
                "k-compost" | "k-brings-fern" | "k-brings-cactus" | "k-brings-leafy" => {
                    assert!(has(pose) && houseplant(&b).is_none());
                    pose
                }
                _ => {
                    let Some(plant) = houseplant(&b) else { continue };
                    assert!(has(plant) || plant == "fern" && has("fern-stump"), "{pose}: {plant}");
                    plant
                }
            };
            if stages.last() != Some(&stage) {
                stages.push(stage);
            }
            assert!(!b.remember(&tally, &clock, false));
            if b.has("leafy") && b.plant_age() >= GROWN_VINE {
                break;
            }
        }
        assert_eq!(orders, ["fern", "cactus", "leafy"]);
        assert_eq!(stages, [
            "k-brings-fern", "fern-sprout", "fern-curl", "fern", "fern-droops", "fern-dry", "k-compost",
            "k-brings-cactus", "cactus", "k-brings-leafy", "vine1", "vine2", "vine3",
            "vine4", "vine5", "vine6", "vine7", "vine8", "vine9", "vine10", "vine11",
        ]);
    }

    #[test]
    fn the_vine_grows_around_the_jar_and_the_wish() {
        let solid = |name: &str| {
            let (at, layer) = (part(name), Layer::open(name));
            let pixels = layer.pixels.as_chunks::<2>().0.iter().enumerate().filter(|(_, pixel)| pixel[1] > 128);
            pixels.map(|(n, _)| (at.x + n % layer.wide, at.y + n / layer.wide)).collect::<std::collections::HashSet<_>>()
        };
        for vine in parts::PARTS.iter().filter(|part| part.name.starts_with("vine")).map(|part| solid(part.name)) {
            for thing in parts::PARTS.iter().filter(|part| part.name.starts_with("jar") || part.name.starts_with("n-") && part.name != "n-price") {
                assert!(vine.is_disjoint(&solid(thing.name)), "{}", thing.name);
            }
        }
    }

    #[test]
    fn reading_spots_leave_room_for_furniture_and_floor_piles() {
        let clock = Clock { year: 2027, month: 7, day: 12, hour: 15, minute: 0 };
        let tally = Tally { finished: parts::SHELF, ..Default::default() };
        let crowded = Tally { finished: parts::SHELF + 12, ..Default::default() };
        for pose in ["k-shelf-reads", "k-spines-reads", "k-foot-reads", "k-tome-reads", "k-map", "k-atlas", "k-page-turn", "k-fern-reads"] {
            let mut b = Burrow { earned: 12, awake: 17, seen: tally.finished, ..Default::default() };
            b.record(pose);
            if pose == "k-fern-reads" {
                assert_ne!(idea(&b, &tally, &clock, false), Some(pose));
                b.owned.push("fern".into());
            }
            assert_eq!(idea(&b, &tally, &clock, false), Some(pose));
            assert_ne!(idea(&b, &crowded, &clock, false), Some(pose));
            let plan = |b: &Burrow| first(b, &tally, &clock, true, false, true, None).names;
            assert!(plan(&b).iter().any(|n| n == "stump" || n == "stumpside"));
            b.owned.push("table".into());
            b.flowers = Some(16);
            let names = plan(&b);
            for name in [pose, "table", "flowers1", "chair-old"] {
                assert!(names.iter().any(|n| n == name), "{pose}: missing {name}");
            }
        }
    }

    #[test]
    fn a_coffee_break_can_face_either_way_without_changing_on_redraw() {
        let mut b = Burrow::default();
        let pose = "k-coffee";
        let at = part(pose);
        let (wide, high) = size(at);
        let draw = |b: &Burrow| {
            let mut p = Picture { pixels: vec![255; WIDE * HIGH], names: Vec::new() };
            p.kiwi(b, pose, (0, 0), None);
            p.pixels.as_chunks::<WIDE>().0.iter().skip(at.y).take(high).flat_map(|row| row[at.x..at.x + wide].iter().copied()).collect::<Vec<_>>()
        };
        let mut views = Vec::new();
        for visit in 1..=15 {
            b.earned = visit;
            b.record(pose);
            let view = draw(&b);
            assert_eq!(view, draw(&b));
            views.push(view);
        }
        let mut reversed = views[0].clone();
        for row in reversed.chunks_exact_mut(wide) {
            row.reverse();
        }
        assert_ne!(reversed, views[0]);
        assert!(views.contains(&reversed));
    }

    #[test]
    fn visits_move_the_same_drawing_across_the_rug_without_resizing_it() {
        let mut b = Burrow::default();
        let mut spots = std::collections::HashSet::new();
        let mut bounds = std::collections::HashSet::new();
        for visit in 1..=4 {
            b.earned = visit;
            b.record("k-looks");
            let spot = on_rug(&b, "k-looks");
            b.record("k-looks");
            assert_eq!(spot, on_rug(&b, "k-looks"));
            assert!(!meet_at("k-looks", spot, "table") && !meet_at("k-looks", spot, "chair"));
            let mut p = Picture { pixels: vec![255; WIDE * HIGH], names: Vec::new() };
            p.kiwi(&b, "k-looks", spot, None);
            let top = p.pixels.iter().position(|&g| g < 128).unwrap() / WIDE;
            let bottom = p.pixels.iter().rposition(|&g| g < 128).unwrap() / WIDE;
            bounds.insert((top as isize - spot.1, bottom as isize - spot.1));
            assert!((1150..=1203).contains(&bottom));
            spots.insert(spot);
        }
        assert_eq!(bounds.len(), 1);
        assert_eq!(spots.len(), 4);
        assert!(spots.iter().any(|&(x, y)| x < 0 && y < 0));
        assert!(spots.iter().any(|&(x, y)| x > 0 && y > 0));
        assert_eq!(on_rug(&b, "k-chair-lap"), (0, 0));
    }

    #[test]
    fn reading_together_takes_the_snail_off_the_mailbox() {
        let clock = (1..=31).map(|day| Clock { year: 2027, month: 7, day, hour: 15, minute: 0 }).find(|clock| is_fine(clock, false)).unwrap();
        let tally = Tally { finished: 1, ..Default::default() };
        let mut b = Burrow { earned: 12, awake: 17, seen: 1, snail: (Snail::Outside, 16), ..Default::default() };
        b.record("k-snail-reads");
        let names = first(&b, &tally, &clock, true, false, true, None).names;
        assert!(names.iter().any(|n| n == "k-snail-reads"));
        assert!(!names.iter().any(|n| n.starts_with("snail-")));
        b.snail.0 = Snail::Inside;
        assert_ne!(idea(&b, &tally, &clock, false), Some("k-snail-reads"));
    }

    #[test]
    fn the_first_coin_shows_even_for_a_large_wish() {
        let mut kiwi = Burrow { wish: Some(("nest".into(), 120)), ..Default::default() };
        let jar = |b: &Burrow| {
            let mut p = Picture::open("day", "a-day", true);
            hang_jar(&mut p, b);
            p.names.into_iter().find(|name| name.starts_with("jar")).unwrap()
        };
        kiwi.read_pages(24);
        assert_eq!(jar(&kiwi), "jar-empty");
        kiwi.read_pages(1);
        assert_eq!(jar(&kiwi), "jar-one");
        kiwi.read_pages(118 * 25);
        assert_eq!(jar(&kiwi), "jar-brim");
        kiwi.read_pages(25);
        assert_eq!(jar(&kiwi), "jar");
    }

    #[test]
    fn the_wish_stays_on_the_wall_between_saving_and_ordering() {
        let mut burrow = Burrow::default();
        let tally = Tally::default();
        let notes = |b: &Burrow| {
            first(b, &tally, &Clock::default(), true, false, true, None).names
                .into_iter().filter(|name| name.starts_with("n-")).collect::<Vec<_>>()
        };
        burrow.read_pages(25);
        burrow.visit(&tally);
        burrow.read_pages(25);
        burrow.visit(&tally);
        assert_eq!(notes(&burrow), ["n-price", "n-rug"]);
        burrow.read_pages(18 * 25);
        burrow.visit(&tally);
        assert!(burrow.ordered.is_some());
        assert!(notes(&burrow).is_empty());
    }

    #[test]
    fn revisiting_a_pose_changes_the_drawing_and_caption_but_redrawing_does_not() {
        let clock = Clock { year: 2027, month: 6, day: 12, hour: 15, minute: 0 };
        let mut b = Burrow::default();
        let show = |b: &Burrow| {
            let pose = does(b, &Tally::default(), &clock, false);
            let mut p = Picture { pixels: vec![255; WIDE * HIGH], names: Vec::new() };
            p.kiwi(b, pose, (0, 0), None);
            (p.pixels, observation(b, &Tally::default(), &clock, Room::First, false))
        };
        b.record("k-idles");
        let (drawing, words) = show(&b);
        b.record("k-idles");
        let (same, again) = show(&b);
        assert!(drawing == same && words == again);
        b.earned += 1;
        b.record("k-idles");
        let (next, other) = show(&b);
        assert!(drawing != next && words != other);
    }

    #[test]
    fn a_fixed_morning_still_has_variety() {
        let clock = Clock { year: 2027, month: 6, day: 12, hour: 8, minute: 0 };
        let tally = Tally { finished: 10, ..Default::default() };
        let mut b = Burrow { seen: 10, owned: THINGS.iter().map(|thing| thing.id.into()).collect(), ..Default::default() };
        let mut brushes = Vec::new();
        for _ in 0..500 {
            b.come_by();
            b.visit(&tally);
            b.remember(&tally, &clock, false);
            let pose = does(&b, &tally, &clock, false);
            if pose.starts_with("k-brush") {
                brushes.push(b.earned);
            }
            let plan = first(&b, &tally, &clock, true, false, true, None);
            assert_eq!(plan.names.iter().any(|n| n == "radio-notes"), pose.starts_with("k-dances"));
        }
        assert!(brushes.windows(2).all(|pair| pair[1] - pair[0] >= 40), "{brushes:?}");
        for pose in [
            "k-brushes", "k-brush-reads", "k-dances", "k-dances-leap", "k-dances-broom", "k-waters", "k-morning", "k-grass-reads",
            "k-dances-ribbon", "k-stones", "k-folds-boat", "k-bubbles-sits", "k-pinwheel",
            "k-shelf-reads", "k-spines-reads", "k-foot-reads", "k-tome-reads", "k-bank-reads", "k-daisy-reads",
            "k-chair-lap", "k-chair-star", "k-chair-turns", "k-chair-dozes", "k-map", "k-atlas",
            "k-page-turn", "k-fern-reads",
        ] {
            assert!(b.did.contains_key(pose), "{pose}");
        }
    }

    #[test]
    fn flowers_make_way_for_food_on_the_table() {
        for pose in AT_TABLE {
            let to = vase_on_floor(pose, false).unwrap();
            for vase in ["flowers1", "flowers2", "flowers3"] {
                assert!(!meet_at(vase, to, "table") && !meet_at(vase, to, pose), "{pose}: {vase}");
            }
        }
        let clock = Clock { year: 2027, month: 6, day: 12, hour: 8, minute: 0 };
        let b = Burrow { owned: vec!["table".into()], flowers: Some(4), awake: 5, earned: 5, treats: 1, treated: Some(5), ..Default::default() };
        assert_eq!(does(&b, &Tally::default(), &clock, false), "k-eats-table");
        let names = first(&b, &Tally::default(), &clock, true, false, true, None).names;
        assert_eq!(names.iter().filter(|name| name.starts_with("flowers")).count(), 1);
    }

    #[test]
    fn flowers_stay_until_the_sweep_after_wilting() {
        let clock = Clock { year: 2027, month: 6, day: 12, hour: 15, minute: 0 };
        let tally = Tally::default();
        let mut b = Burrow { owned: vec!["table".into()], ..Default::default() };
        let mut story = Vec::new();
        for _ in 0..400 {
            b.come_by();
            b.visit(&tally);
            b.remember(&tally, &clock, false);
            let pose = does(&b, &tally, &clock, false);
            let plan = first(&b, &tally, &clock, true, false, true, None);
            let flowers = plan.names.iter().find(|name| name.starts_with("flowers")).map(String::as_str);
            let stage = if pose == BRINGS_FLOWERS {
                assert!(flowers.is_none());
                pose
            } else if pose == "k-sweeps-table" && flowers == Some("flowers3") {
                pose
            } else {
                flowers.unwrap_or("bare")
            };
            if story.last().map(String::as_str) != Some(stage) {
                story.push(stage.to_owned());
            }
            if story.len() == 7 {
                break;
            }
        }
        assert_eq!(story, ["bare", BRINGS_FLOWERS, "flowers1", "flowers2", "flowers3", "k-sweeps-table", "bare"]);
    }

    #[test]
    fn only_the_wrapping_actually_opened_becomes_a_toy() {
        let mut b = Burrow { earned: 12, unpacked: Some(11), ..Default::default() };
        assert_eq!(wrapping(&b), None);
        for (parcel, toy) in [("k-unpacks-long", "k-sailor"), ("k-unpacks-small", "k-bow"), ("k-unpacks-big", "k-castle"), ("k-unpacks", "k-box")] {
            b.did.clear();
            b.did.insert(parcel.into(), 11);
            assert_eq!(wrapping(&b), Some(toy));
            b.did.insert(toy.into(), 12);
            b.earned = 13;
            assert_eq!(wrapping(&b), None);
            b.earned = 12;
        }
    }

    #[test]
    fn arriving_books_get_their_own_captions() {
        let clock = Clock { year: 2027, month: 6, day: 12, hour: 15, minute: 0 };
        let mut b = Burrow::default();
        let mut words = std::collections::HashSet::new();
        for finished in 1..=30 {
            let tally = Tally { finished, ..Default::default() };
            b.visit(&tally);
            b.remember(&tally, &clock, false);
            let line = observation(&b, &tally, &clock, Room::First, false);
            assert!(!line.contains("moving") && (line.contains("new") || line.contains("book")), "{line}");
            words.insert(line);
        }
        assert!(words.len() >= 6);
    }

    #[test]
    fn wet_weather_games_need_the_right_weather_and_equipment() {
        let tally = Tally::default();
        for (month, sky, poses) in [(7, "a-rain", ["k-splash", "k-umbrella-walk"]), (1, "a-snow", ["k-snowflake", "k-snowball"])] {
            let days = || (1..=31).map(|day| Clock { year: 2027, month, day, hour: 14, minute: 0 });
            let wet = days().find(|clock| above(clock, false).0 == sky).unwrap();
            let dry = days().find(|clock| is_fine(clock, false)).unwrap();
            let mut b = Burrow { owned: vec!["umbrella".into()], ..Default::default() };
            for _ in 0..100 {
                b.come_by();
                b.visit(&tally);
                b.remember(&tally, &wet, false);
            }
            for pose in poses {
                assert!(b.did.contains_key(pose), "{pose}");
                b.earned += 1;
                b.record(pose);
                assert_ne!(idea(&b, &tally, &dry, false), Some(pose));
                if pose == "k-umbrella-walk" {
                    b.owned.clear();
                    assert_ne!(idea(&b, &tally, &wet, false), Some(pose));
                }
            }
        }
    }

    #[test]
    fn tall_outdoor_poses_keep_clear_of_the_low_sun() {
        let tally = Tally { finished: 1, ..Default::default() };
        let noon = (1..=31).map(|day| Clock { year: 2027, month: 7, day, hour: 12, minute: 0 }).find(|clock| is_fine(clock, false)).unwrap();
        for (pose, hour) in [("k-dandelion", 7), ("k-pinwheel", 18)] {
            let mut b = Burrow { seen: 1, earned: 12, ..Default::default() };
            b.record(pose);
            assert_eq!(idea(&b, &tally, &noon, false), Some(pose));
            assert_ne!(idea(&b, &tally, &Clock { hour, ..noon }, false), Some(pose));
        }
    }

    #[test]
    fn reading_outdoors_and_while_brushing_needs_a_book_and_the_right_time() {
        let tally = Tally { finished: 1, ..Default::default() };
        for (pose, hour) in [("k-grass-reads", 15), ("k-bank-reads", 15), ("k-daisy-reads", 15), ("k-brush-reads", 8)] {
            let clock = (1..=31).map(|day| Clock { year: 2027, month: 7, day, hour, minute: 0 }).find(|clock| is_fine(clock, false)).unwrap();
            let mut kiwi = Burrow { seen: 1, ..Default::default() };
            assert!((0..300).any(|_| {
                kiwi.come_by();
                kiwi.visit(&tally);
                kiwi.remember(&tally, &clock, false);
                does(&kiwi, &tally, &clock, false) == pose
            }), "{pose}");
            kiwi.did.remove(pose);
            assert_ne!(idea(&kiwi, &Tally::default(), &clock, false), Some(pose));
            assert_ne!(idea(&kiwi, &tally, &Clock { hour: 20, ..clock }, false), Some(pose));
            assert_eq!(held(pose), 1);
        }
    }

    #[test]
    fn three_years_of_visits_keep_books_and_savings_consistent() {
        let end = Clock { year: 2029, month: 12, day: 31, hour: 12, minute: 0 };
        for books in [6_u32, 12, 24, 50, 100, 200] {
            let mut kiwi = Burrow::default();
            let mut previous = Vec::new();
            let (mut repeats, mut recent, mut library) = (0, 0, 0);
            let mut pages = 0;
            let mut year_start = 0;
            for day in 1..=1096 {
                let mut clock = end.days_ago(1096 - day);
                if clock.month == 1 && clock.day == 1 {
                    year_start = pages / 300;
                }
                let target = day * books * 900 / 1096;
                while pages < target {
                    let count = (target - pages).min(40);
                    kiwi.read_pages(count);
                    pages += count;
                    let tally = Tally {
                        finished: (pages / 300) as usize,
                        this_year: (pages / 300 - year_start) as usize,
                        lately: (pages / 300 - day.saturating_sub(90) * books * 3 / 1096) as usize,
                        ..Default::default()
                    };
                    if !kiwi.is_near() && tally.finished == kiwi.seen {
                        continue;
                    }
                    clock.hour = [8, 13, 16, 20, 23][previous.len() % 5];
                    kiwi.meet(&clock);
                    kiwi.visit(&tally);
                    kiwi.remember(&tally, &clock, false);
                    assert_eq!(kiwi.reading_book.is_some(), tally.finished > 0);
                    assert!(kiwi.reading_book.is_none_or(|(index, _)| index < tally.finished));
                    let pose = if whereabouts(&kiwi, &tally, &clock) == Room::Library {
                        library += 1;
                        in_library(&kiwi, &tally, &clock)
                    } else {
                        does(&kiwi, &tally, &clock, false)
                    };
                    repeats += usize::from(previous.last() == Some(&pose));
                    recent += usize::from(previous.iter().rev().take(7).any(|last| *last == pose));
                    previous.push(pose);
                    assert_eq!(kiwi.balance() + kiwi.spent, (pages / 25) as usize);
                }
            }
            println!("{books}/year: {} visits, {library} library, {repeats} consecutive, {recent} within seven", previous.len());
            assert_eq!(repeats, 0, "{books} books per year");
            assert_eq!(kiwi.seen, (books * 3) as usize);
            assert_eq!(library > 0, books >= 50);
        }
    }

    #[test]
    fn reading_is_a_regular_part_of_the_day() {
        let clock = Clock { year: 2027, month: 5, day: 11, hour: 15, minute: 0 };
        for (finished, owned) in [(8, vec![]), (40, THINGS.iter().map(|thing| thing.id.into()).collect())] {
            let tally = Tally { finished, ..Default::default() };
            let mut kiwi = Burrow { seen: finished, owned, ..Default::default() };
            let mut reading = 0;
            for _ in 0..300 {
                kiwi.come_by();
                kiwi.visit(&tally);
                kiwi.remember(&tally, &clock, false);
                reading += usize::from(reading_awake(does(&kiwi, &tally, &clock, false)));
            }
            println!("{finished} books: {reading} reading visits out of 300");
            assert!((151..240).contains(&reading), "{reading} reading visits out of 300");
        }
    }

    #[test]
    fn the_snail_can_share_the_nest_but_not_be_in_two_places() {
        let clock = Clock { year: 2027, month: 5, day: 11, hour: 23, minute: 0 };
        let mut b = Burrow { earned: 24, snail: (Snail::Inside, 4), ..Default::default() };
        let tally = Tally::default();
        let ways = |b: &Burrow| ways_to_sleep(b, &tally, &clock);
        assert!(!ways(&b).contains(&"k-nest-snail"));
        b.owned.push("nest".into());
        assert!(!ways(&b).contains(&"k-nest-dozes"));
        b.did.insert("k-nest-snail".into(), b.earned);
        let plan = first(&b, &tally, &clock, true, false, true, None);
        assert!(plan.names.iter().any(|name| name == "k-nest-snail"));
        assert!(!plan.names.iter().any(|name| name.starts_with("snail-")));
        b.snail.0 = Snail::Away;
        assert!(!ways(&b).contains(&"k-nest-snail"));
        assert!(ways(&b).contains(&"k-nest"));
    }

    #[test]
    fn observations_follow_the_sky_and_the_last_meal() {
        let clock = Clock { year: 2027, month: 1, day: 11, hour: 20, minute: 0 };
        let tally = Tally::default();
        let mut b = Burrow { earned: 24, awake: 4, ..Default::default() };
        b.did.insert("k-sky".into(), b.earned);
        let words = |b: &Burrow, south| observation(b, &tally, &clock, Room::First, south);
        assert_ne!(words(&b, false), words(&b, true));
        b.awake = MESSY - 2;
        b.corn = true;
        b.remember(&tally, &clock, false);
        assert!(words(&b, false).contains("popcorn"));
        b.come_by();
        b.visit(&tally);
        assert!(!b.corn);
        assert!(!words(&b, false).contains("popcorn"));
    }

    #[test]
    fn a_repair_happens_once_and_the_patch_stays() {
        let clock = Clock { year: 2027, month: 5, day: 11, hour: 15, minute: 0 };
        let tally = Tally::default();
        let mut kiwi = Burrow { met: Some((2026, 8, 1)), owned: vec!["cushion".into()], ..Burrow::default() };
        let plan = |b: &Burrow| first(b, &tally, &clock, true, false, true, None).names;
        kiwi.earned = (1..500).find(|&n| {
            let b = Burrow { earned: n, ..kiwi.clone() };
            does(&b, &tally, &clock, false) == "k-mends"
        }).unwrap();
        assert!(!plan(&kiwi).iter().any(|n| n.contains("blanket")));
        kiwi.remember(&tally, &clock, false);
        assert_eq!(does(&kiwi, &tally, &clock, false), "k-mends");
        kiwi.earned += 1;
        kiwi.did.insert("k-looks".into(), kiwi.earned);
        assert!(plan(&kiwi).iter().any(|name| name == "blanket-patch"));
        for _ in 0..500 {
            kiwi.earned += 1;
            assert_ne!(does(&kiwi, &tally, &clock, false), "k-mends");
        }
    }

    #[test]
    fn coffee_and_reading_leave_traces_on_quiet_visits() {
        let clock = Clock { year: 2027, month: 5, day: 11, hour: 15, minute: 0 };
        let tally = Tally { finished: 2, ..Tally::default() };
        let cover = edition(0, 1, |_| None);
        let mut kiwi = Burrow { owned: vec!["table".into()], ..Burrow::default() };
        kiwi.did.insert("k-chairreads".into(), 2);
        kiwi.did.insert("k-coffee".into(), 2);
        for visit in 3..=5 {
            kiwi.earned = visit;
            kiwi.awake = visit;
            kiwi.did.insert("k-looks".into(), visit);
            let names = (0..60).map(|dice| {
                kiwi.dice = dice;
                first(&kiwi, &tally, &clock, true, false, true, Some(&cover)).names
            }).find(|names| names.iter().any(|name| name == "table")).unwrap();
            assert_eq!(names.iter().any(|name| name == "m-mug"), visit <= 4);
            if visit <= 4 {
                assert!(names.iter().any(|name| name == "book-rest"));
            }
        }
    }

    #[test]
    fn a_book_left_out_comes_off_the_shelf_and_is_never_also_held() {
        let clock = Clock { year: 2027, month: 5, day: 11, hour: 12, minute: 0 };
        let tally = Tally { finished: 1, ..Tally::default() };
        let cover = edition(0, 1, |_| None);
        let mut resting = None;
        for earned in 1..80 {
            let burrow = Burrow { earned, awake: earned, ..Burrow::default() };
            let plan = first(&burrow, &tally, &clock, true, false, true, Some(&cover));
            if plan.names.iter().any(|n| matches!(n.as_str(), "book-rest" | "book-stump")) {
                assert_eq!(held(does(&burrow, &tally, &clock, false)), 0);
                resting = Some(burrow);
            }
        }
        let burrow = resting.unwrap();
        let draw = |cover| first(&burrow, &tally, &clock, true, false, false, cover).pixels;
        let (out, stored) = (draw(Some(&cover)), draw(None));
        let shelf = part("shelf");
        let layer = Layer::open("shelf");
        assert!(layer.pixels.as_chunks::<2>().0.iter().enumerate().any(|(n, pixel)| {
            let at = (shelf.y + n / layer.wide) * WIDE + shelf.x + n % layer.wide;
            pixel[1] == 1 && out[at] != stored[at]
        }));
    }

    #[test]
    fn every_hour_has_the_parts_for_its_picture() {
        let all = Burrow { owned: THINGS.iter().map(|thing| thing.id.into()).collect(), ..Burrow::default() };
        let empty = Burrow::default();
        let shelf = parts::SHELF;
        for (n, books) in [0, 1, shelf - 1, shelf, shelf + 1, DIGS - 1, DIGS, DIGS + 1, OPENS - 1, OPENS, OPENS + 1, 900].into_iter().enumerate() {
            let tally = Tally { finished: books, this_year: books, lately: books, ..Default::default() };
            for hour in 0..24 {
                let clock = Clock { year: 2027, month: n as u32 + 1, day: 11, hour, minute: 0 };
                for burrow in [&all, &empty] {
                    let is_here = whereabouts(burrow, &tally, &clock) == Room::First;
                    for name in first(burrow, &tally, &clock, is_here, false, true, None).names {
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
        for finished in 1..=26 {
            let pose = new_book(finished);
            part(pose);
            assert_eq!(held(pose), 1);
            if finished == 1 || finished % 5 == 0 {
                special.insert(pose);
            } else {
                regular.insert(pose);
            }
        }
        assert!(special.is_disjoint(&regular));
        assert_eq!(special.len(), 4);
        assert_eq!(regular.len(), 20);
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
            let names = first(&burrow, &tally, &clock, true, false, true, None).names;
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
    fn the_rug_goes_out_to_wash_and_dry_then_comes_back() {
        let tally = Tally::default();
        let clock = (1..=30).map(|day| Clock { year: 2027, month: 6, day, hour: 12, minute: 0 }).find(|c| is_fine(c, false)).unwrap();
        let earned = (10..500).find(|&slot| mix(slot, 57) % 24 == 0).unwrap();
        for (owned, poses) in [(vec![], ["k-wash-old", "k-dry-old", "rug-old"]), (vec!["rug".into()], ["k-wash-rug", "k-dry-rug", "rug"])] {
            let mut b = Burrow { owned, earned, ..Default::default() };
            for pose in poses {
                b.remember(&tally, &clock, false);
                let scene = first(&b, &tally, &clock, true, false, true, None);
                let has = |name: &str| scene.names.iter().any(|n| n == name);
                assert!(has(pose));
                assert_eq!(has("bare-floor"), pose != poses[2]);
                assert_eq!(has("rug") || has("rug-old"), pose == poses[2]);
                b.come_by();
                b.visit(&tally);
            }
        }
        let knitting = Burrow { owned: vec!["rug".into()], earned, unpacked: Some(earned - 1), ..Default::default() };
        assert_eq!(rug(&knitting).0, "rug-old");
        assert!(!does(&knitting, &tally, &clock, false).starts_with("k-wash-"));
    }

    #[test]
    fn sky_crosses_midnight_without_starting_over() {
        let at = |hour, minute| sky_position(&Clock { year: 2027, month: 1, day: 1, hour, minute });
        for start in [7, 19] {
            let mut last = at(start, 0);
            for minute in 1..720 {
                let next = at((start + minute / 60) % 24, minute % 60);
                assert!((last.0..=last.0 + 1).contains(&next.0));
                assert!(if minute <= 360 { next.1 <= last.1 } else { next.1 >= last.1 });
                last = next;
            }
            assert!(at(start, 0).0 < WIDE / 3 && last.0 > 2 * WIDE / 3);
            assert!(at((start + 6) % 24, 0).1 < last.1);
        }
    }

    #[test]
    fn the_moon_is_the_one_in_the_sky() {
        let on = |year, month, day| moon(super::day(&Clock { year, month, day, hour: 22, minute: 0 }));
        assert_eq!(on(2026, 12, 24), "s-moon3", "full on December 24");
        assert_eq!(on(2027, 1, 9), "s-moon1", "new late on January 7");
    }
}
