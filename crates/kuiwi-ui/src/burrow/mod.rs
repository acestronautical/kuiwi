//! The kiwi's burrow, which fills up as someone reads. Nothing in it ever runs out, gets sad or asks for anything.

mod parts;
mod scene;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use scene::{ROOF, Room, picture, whereabouts};
pub(crate) use scene::{Design, HIGH, Jacket, WIDE, decorate, edition, observation, with_cover};

use crate::Clock;

/// What someone has read since the kiwi moved in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub finished: usize,
    pub this_week: usize,
    pub this_month: usize,
    pub this_year: usize,
    /// In the last three months.
    pub lately: usize,
}

impl Tally {
    /// How much things cost, in percent, and how many treats there are between two of them. For some a book is a month, for others an
    /// evening, and there should be something new for everyone after a few books.
    fn pace(&self, owned: usize) -> (usize, usize) {
        match self.lately {
            0..=3 => (50, usize::from(owned > 0 && owned.is_multiple_of(3))),
            4..=8 => (75, usize::from(owned > 0 && owned.is_multiple_of(2))),
            9..=15 => (100, usize::from(owned > 0 && owned.is_multiple_of(2))),
            16..=30 => (125, 1),
            _ => (150, 1),
        }
    }
}

/// Something for the burrow.
pub struct Thing {
    /// What it is saved as.
    pub id: &'static str,
    pub name: &'static str,
    /// For those who do not read much.
    pub cost: usize,
}

const fn thing(id: &'static str, name: &'static str, cost: usize) -> Thing {
    Thing { id, name, cost }
}

/// In the order in which the kiwi wants them.
pub const THINGS: [Thing; 19] = [
    thing("rug", "A knitting set", 40),
    thing("fern", "A fern", 30),
    thing("paints", "Paint", 40),
    thing("armchair", "A better armchair", 60),
    thing("radio", "A radio", 50),
    thing("table", "A little table", 40),
    thing("cushion", "A cushion and a blanket", 40),
    thing("tea", "A tea set", 50),
    thing("flags", "Paper flags", 30),
    thing("kite", "A kite", 40),
    thing("umbrella", "An umbrella", 40),
    thing("weights", "Weights", 60),
    thing("telescope", "A telescope", 80),
    thing("music", "A xylophone", 70),
    thing("game", "A board game", 60),
    thing("nest", "A soft nest", 80),
    thing("tub", "A wash tub", 60),
    thing("gramophone", "A gramophone", 80),
    thing("typewriter", "A typewriter", 70),
];

/// What is gone the day after. These take turns, so there is always another one to look forward to.
pub const TREATS: [Thing; 4] = [thing("takeout", "Takeout", 10), thing("ice", "Ice cream", 10), thing("puzzle", "A puzzle", 20), thing("cake", "Cake", 20)];

const HOUSEPLANTS: [Thing; 2] = [thing("cactus", "A cactus", 30), thing("leafy", "A leafy plant", 40)];

/// Days pass for a plant, also between the visits of someone who reads every few days. While nobody reads for longer, it waits.
fn grow((days, last): &mut (i64, Option<i64>), today: i64) {
    *days += last.map(|last| today - last).filter(|gap| (0..=3).contains(gap)).unwrap_or(1);
    *last = Some(today);
}

fn find(id: &str) -> Option<&'static Thing> {
    THINGS.iter().chain(&TREATS).chain(&HOUSEPLANTS).find(|thing| thing.id == id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Burrow {
    /// Which kiwi it is. Those from before `BORN` have moved out.
    pub born: u32,
    pub owned: Vec<String>,
    /// What it wants next, and what that costs. It stays that way until it is bought.
    pub wish: Option<(String, usize)>,
    /// The visit that introduces the next wish, after any unpacking.
    pub saving_from: Option<i64>,
    /// All the coins that are gone.
    pub spent: usize,
    /// None until the old book-based savings have been carried over.
    pub coins: Option<usize>,
    /// New pages towards the next coin, independent of visits.
    pub coin_pages: u32,
    /// Count actual new pages, not savings carried over from book-based rewards.
    pub pages_read: u64,
    pub first_page_day: Option<i64>,
    /// How many pages that were on some of the last days, a week or more apart.
    pub marks: Vec<(i64, u64)>,
    /// How many coins someone has lately read together in a hundred days, once that is known.
    pub pace: Option<u64>,
    /// How many pages were read since it last came by, in any book. The same page only counts once.
    pub walked: u32,
    /// How often it came by or got a new book, and someone went to see. Nothing changes in between, and all that follows is counted in
    /// these.
    pub earned: i64,
    /// What is in the mail, and when it was ordered.
    pub ordered: Option<(String, i64)>,
    /// When the last parcel was unpacked.
    pub unpacked: Option<i64>,
    /// How many days the latest houseplant has grown, and when someone last looked in on it.
    pub potted: Option<(i64, Option<i64>)>,
    /// How many treats it has had, how many of them since the last parcel, and when the last one was.
    pub treats: usize,
    pub since: usize,
    pub treated: Option<i64>,
    /// How many books were finished when someone last looked in.
    pub seen: usize,
    /// Position in finish order and the visit when it picked the book up.
    pub reading_book: Option<(usize, i64)>,
    /// When it carried a new book home.
    pub brought: Option<i64>,
    /// When there was a new room.
    pub moved: Option<i64>,
    /// The day someone first came: the year, the month and the day.
    pub met: Option<(i32, u32, u32)>,
    /// When it planted its tree, and how many books were finished by then.
    pub planted: Option<(i64, usize)>,
    /// How many days that has grown, like `potted`. Nothing for trees from before that counted.
    pub rooted: Option<(i64, Option<i64>)>,
    /// When it last did what it does when nothing else is going on.
    pub did: BTreeMap<String, i64>,
    /// Cycle through small differences in posture and wording on each appearance.
    pub takes: BTreeMap<String, usize>,
    /// How many paintings it has begun. The first may not be counted yet.
    pub painted: usize,
    /// How often it was awake when someone came. Things pile up, wilt and grow only then.
    pub awake: i64,
    /// Awake visit when the current bunch came home.
    pub flowers: Option<i64>,
    /// How often it was asleep since it was last up at night, and when that was.
    pub asleep: usize,
    pub up: Option<i64>,
    /// The visit that `remember` saw last, and whether that was at night.
    pub noted: Option<(i64, bool)>,
    /// When a spider moved in, as `awake` counts, and when the kiwi carried it outside.
    pub spider: Option<(i64, Option<i64>)>,
    /// Where the snail is, and since when, as `awake` counts.
    pub snail: (Snail, i64),
    /// Its last meals at the table, and whether some of its popcorn is still on the floor.
    pub ate: Vec<String>,
    pub corn: bool,
    /// What the last scenes were made of, and what makes this one differ from them.
    pub scenes: Vec<u64>,
    pub dice: i64,
    /// When someone last saw something new here, in seconds since 1970.
    pub visited: u64,
    /// Pages read on each reader that shares this kiwi, and those on this one since they were last in step.
    pub walks: BTreeMap<String, u64>,
    pub unshared: u64,
}

/// The kiwi of 1.9 starts over, as so much is new for it.
pub const BORN: u32 = 1;

const PAINTS: &str = "k-paints";

/// It comes and goes, so that it stays something special.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Snail {
    #[default]
    Away,
    Inside,
    /// The kiwi has seen it, and takes it out once it is dry outside.
    Noticed,
    /// On the mailbox.
    Outside,
}

/// How many visits long the snail is away, inside without being noticed, and on the mailbox.
const SNAIL_FIRST: i64 = 24;
const SNAIL_AWAY: i64 = 72;
pub const SNAIL_INSIDE: i64 = 8;
const SNAIL_OUTSIDE: i64 = 4;

/// A spider moves in after so many visits, if nothing hangs in its corner yet.
const SPIDER: i64 = 8;
/// How many scenes it remembers, so that none comes again soon.
const SCENES: usize = 40;

/// It plants a tree once so many books are finished.
const PLANTS: usize = 5;
/// After how many days a fern has all its fronds.
const GROWN_FERN: i64 = 46;
/// After how many more of them the tree has grown again.
const GROWN: [usize; 5] = [2, 6, 12, 20, 30];
/// It also takes so many days, however much someone reads.
const GROWING: [i64; 5] = [20, 60, 120, 200, 300];

/// How many tracks it leaves on its way to whoever reads, and how many pages someone reads for each.
pub const TRACKS: usize = 5;
const PAGES: u32 = 5;
const WALK: u32 = TRACKS as u32 * PAGES;

/// Why the kiwi comes by while someone reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Parcel,
    /// There is enough in the jar.
    Jar,
    /// It has made something.
    Made,
    Letter,
    /// Nothing but itself.
    Hello,
}

/// How many visits long it knits or paints.
const MAKING: i64 = 3;

/// Days since some day long ago.
pub fn day(clock: &Clock) -> i64 {
    let (year, month) = if clock.month > 2 { (clock.year, clock.month) } else { (clock.year - 1, clock.month + 12) };
    let year = i64::from(year);
    365 * year + year / 4 - year / 100 + year / 400 + i64::from((153 * (month - 3) + 2) / 5) + i64::from(clock.day)
}

/// Whether it is winter in July there.
pub fn is_southern(zone: &str) -> bool {
    ["Pacific/Auckland", "Australia/", "America/Sao_Paulo", "America/Argentina", "America/Santiago", "Africa/Johannesburg"].iter().any(|south| zone.starts_with(south))
}

impl Burrow {
    pub fn can_move_in(&self) -> bool {
        self.born == BORN && self.coins.is_some() && self.coin_pages < WALK
    }

    pub fn has(&self, id: &str) -> bool {
        self.owned.iter().any(|owned| owned == id)
    }

    pub fn carry_savings(&mut self, finished: usize) {
        self.coins.get_or_insert(finished.saturating_mul(10).saturating_sub(self.spent));
    }

    pub fn balance(&self) -> usize {
        self.coins.unwrap_or_default()
    }

    pub(crate) fn read_pages(&mut self, pages: u32) {
        self.pages_read = self.pages_read.saturating_add(u64::from(pages));
        self.unshared = self.unshared.saturating_add(u64::from(pages));
        self.walked = self.walked.saturating_add(pages);
        let total = self.coin_pages.saturating_add(pages);
        self.coins = Some(self.balance().saturating_add((total / WALK) as usize));
        self.coin_pages = total % WALK;
    }

    /// Someone moved one over by hand, before they shared it.
    fn is_copy(&self, other: &Self) -> bool {
        self.walks.is_empty() && other.walks.is_empty() && self.met.is_some() && self.met == other.met
    }

    fn has_met(&self, other: &Self) -> bool {
        self.is_copy(other) || self.walks.keys().any(|reader| other.walks.contains_key(reader))
    }

    /// Whether something would be lost if only one of the two stayed: each is a kiwi of its own, or has things the other one lacks.
    pub fn has_diverged(&self, other: &Self) -> bool {
        let has_more = |a: &Self, b: &Self| a.owned.iter().any(|id| !b.has(id));
        if self.has_met(other) { has_more(self, other) && has_more(other, self) } else { self.earned > 0 && other.earned > 0 }
    }

    /// What someone wants to know to choose one: when they first met, how many things it has, and the pages it has seen.
    pub fn in_short(&self) -> String {
        let since = self.met.map(|(year, month, day)| format!(", here since {} {day}, {year}", Clock { month, ..Clock::default() }.month_name())).unwrap_or_default();
        let things = if self.owned.len() == 1 { "1 thing".into() } else { format!("{} things", self.owned.len()) };
        format!("{things}, {} coins{since}", self.balance())
    }

    /// Counts what was read here as read on this reader. Before it shared its kiwi, that is everything.
    fn note_walks(&mut self, reader: &str) {
        if self.walks.is_empty() {
            self.unshared = self.pages_read;
        }
        *self.walks.entry(reader.into()).or_default() += std::mem::take(&mut self.unshared);
    }

    /// One kiwi for two readers, which both come to the same. The burrow that someone saw last stays, with the pages from the other
    /// reader that it does not know of yet. Where two kiwis meet for the first time, the one with more things stays. Someone may also
    /// have chosen the reader whose kiwi stays.
    pub fn join(mine: (&str, &Self), theirs: (&str, &Self), chosen: Option<&str>) -> Self {
        let copied = mine.1.is_copy(theirs.1);
        let met = mine.1.has_met(theirs.1);
        let order = |(reader, burrow): (&str, &Self)| (if met { (burrow.visited, 0) } else { (burrow.owned.len() as u64, burrow.pages_read) }, std::cmp::Reverse(reader.to_string()));
        let (stays, goes) = if chosen.map_or_else(|| order(mine) > order(theirs), |chosen| chosen == mine.0) { (mine, theirs) } else { (theirs, mine) };
        let (mut stays, mut goes) = ((stays.0, stays.1.clone()), (goes.0, goes.1.clone()));
        stays.1.note_walks(stays.0);
        goes.1.note_walks(goes.0);
        let mut pages = 0;
        for (reader, walked) in goes.1.walks {
            let known = stays.1.walks.entry(reader).or_default();
            pages += walked.saturating_sub(*known);
            *known = walked.max(*known);
        }
        if !copied {
            stays.1.read_pages(pages.try_into().unwrap_or(u32::MAX));
            stays.1.unshared = 0;
        }
        stays.1
    }

    /// Looks at how fast someone has read in the last two months, which the next price depends on.
    pub fn keep_pace(&mut self, today: i64) {
        // The clock may have been wrong.
        if self.marks.last().is_some_and(|(day, _)| *day > today) {
            self.marks.clear();
        }
        if self.marks.last().is_none_or(|(day, _)| today - day >= 7) {
            self.marks.push((today, self.pages_read));
        }
        while self.marks.get(1).is_some_and(|(day, _)| today - day >= 60) {
            self.marks.remove(0);
        }
        if let Some((day, pages)) = self.marks.first().filter(|(day, _)| today - day >= 7) {
            self.pace = Some(self.pages_read.saturating_sub(*pages) * 100 / u64::from(WALK) / (today - day) as u64);
        }
    }

    /// Set once, when the note goes up. Everyone saves for about as many days, however much they read.
    fn price(&self, thing: &Thing, percent: usize) -> usize {
        // For what costs 100, that is six weeks.
        const DAYS: usize = 42;
        match self.pace {
            // The note has room for three digits.
            Some(pace) => (thing.cost * DAYS * pace.min(10_000) as usize / 10_000).next_multiple_of(5).clamp(10, 995),
            None => (thing.cost * percent / 100).next_multiple_of(10),
        }
    }

    /// What it wants, and for how much, unless it still waits for a parcel.
    pub fn next(&self) -> Option<(&'static Thing, usize)> {
        let (id, price) = self.wish.as_ref().filter(|_| self.ordered.is_none())?;
        Some((find(id)?, *price))
    }

    /// How full the jar is, in percent.
    pub fn savings(&self) -> usize {
        self.next().map_or(0, |(_, price)| (self.balance().saturating_mul(100) / price.max(1)).min(100))
    }

    fn make_wish(&mut self, tally: &Tally) {
        let (percent, treats) = tally.pace(self.owned.len());
        let treat = &TREATS[self.treats % TREATS.len()];
        let plants = HOUSEPLANTS.iter().filter(|plant| match plant.id {
            "cactus" => self.did.contains_key("k-compost"),
            _ => self.has("cactus") && self.plant_age() >= 30,
        });
        let wish = match plants.chain(&THINGS).find(|thing| self.since >= treats && !self.has(thing.id)) {
            Some(thing) => (thing, self.price(thing, percent)),
            None => (treat, treat.cost),
        };
        self.wish = Some((wish.0.id.into(), wish.1));
        self.saving_from = Some(self.earned + i64::from(self.is_unpacking()));
    }

    /// How far it has come towards whoever reads, from 0 to 1.
    pub fn trail(&self) -> f32 {
        (self.walked as f32 / WALK as f32).min(1.0)
    }

    /// As if someone had read enough for it.
    pub fn come_by(&mut self) {
        self.walked = WALK;
    }

    /// Whether it has come by.
    pub fn is_near(&self) -> bool {
        self.walked >= WALK
    }

    /// What it has with it when it comes by.
    pub fn news(&self, tally: &Tally) -> News {
        let is_made = self.unpacked == Some(self.earned + 1 - MAKING);
        let is_maker = self.owned.last().is_some_and(|last| last == "rug" || last == "paints");
        match () {
            () if self.ordered.is_some() => News::Parcel,
            () if self.savings() == 100 => News::Jar,
            () if is_made && is_maker => News::Made,
            () if tally.finished / 10 > self.seen / 10 => News::Letter,
            () => News::Hello,
        }
    }

    /// The treat it is having.
    pub fn treat(&self) -> Option<&'static Thing> {
        let last = self.treats.checked_sub(1).filter(|_| self.treated == Some(self.earned))?;
        Some(&TREATS[last % TREATS.len()])
    }

    /// Whether it unpacks something.
    pub fn is_unpacking(&self) -> bool {
        self.unpacked == Some(self.earned)
    }

    fn plant_age(&self) -> i64 {
        self.potted.map_or(GROWN_FERN, |(days, _)| days)
    }

    /// What it unpacks.
    pub fn arrived(&self) -> Option<&'static Thing> {
        find(self.owned.last().filter(|_| self.is_unpacking())?)
    }

    /// What is in the mail.
    pub fn coming(&self) -> Option<&'static Thing> {
        find(&self.ordered.as_ref()?.0)
    }

    fn ordering(&self) -> bool {
        self.ordered.as_ref().is_some_and(|(_, when)| *when == self.earned)
    }

    fn busy(&self) -> bool {
        self.is_carrying() || self.ordering() || self.is_unpacking() || self.treat().is_some()
    }

    /// Whether it carries a new book.
    pub fn is_carrying(&self) -> bool {
        self.brought == Some(self.earned)
    }

    /// Wool is not a rug yet, and paint is not a picture: whether it is still at work on what comes of the last parcel.
    pub fn is_making(&self, id: &str) -> bool {
        self.owned.last().is_some_and(|last| last == id) && self.unpacked.is_some_and(|unpacked| (0..MAKING).contains(&(self.earned - unpacked)))
    }

    fn variant(&self, pose: &str) -> usize {
        let offset = scene::mix(pose.bytes().map(i64::from).sum(), 50);
        offset.wrapping_add(self.takes.get(pose).copied().unwrap_or_default())
    }

    fn record(&mut self, pose: &str) -> bool {
        if self.did.insert(pose.into(), self.earned) == Some(self.earned) {
            return false;
        }
        *self.takes.entry(pose.into()).or_default() += 1;
        true
    }

    /// Remembers what it does, so that it does something else for a while. Returns whether that is new.
    pub fn remember(&mut self, tally: &Tally, clock: &Clock, southern: bool) -> bool {
        let is_night = scene::is_night(clock);
        let previous = self.reading_book;
        if tally.finished == 0 {
            self.reading_book = None;
        } else if self.reading_book.is_none_or(|(index, _)| index >= tally.finished) {
            self.reading_book = Some((tally.finished - 1, self.earned));
        }
        if self.noted == Some((self.earned, is_night)) {
            return previous != self.reading_book;
        }
        let is_new = self.noted.is_none_or(|(visit, _)| visit != self.earned);
        self.noted = Some((self.earned, is_night));
        if let Some((index, since)) = self.reading_book
            && self.earned.saturating_sub(since) >= 6 && !self.is_carrying() && !is_night && tally.finished > 1
        {
            let step = 1 + scene::mix(self.earned, 44) % (tally.finished - 1);
            // Every so often it goes back to its very first book.
            let reread = index != 0 && scene::mix(self.earned, 49) % 5 == 0;
            self.reading_book = Some((if reread { 0 } else { (index + step) % tally.finished }, self.earned));
        }
        if whereabouts(self, tally, clock) != Room::First {
            let pose = scene::in_library(self, tally, clock);
            self.record(pose);
            return true;
        }
        let is_busy = self.busy();
        // It wakes up once someone has seen all the ways in which it sleeps.
        if is_night && is_new && !is_busy && self.asleep >= scene::ways_to_sleep(self, tally, clock).len() {
            (self.up, self.asleep) = (Some(self.earned), 0);
        }
        let is_up = !is_night || is_busy || self.up == Some(self.earned);
        if is_up && is_new {
            self.awake += 1;
            // Ferns already in older saves start fully grown.
            let today = day(clock);
            if self.has("fern") {
                grow(self.potted.get_or_insert((GROWN_FERN, None)), today);
            }
            if let Some(size) = self.tree(tally) {
                // A tree that is already there stays as big as it is.
                let days = size.checked_sub(2).map_or(0, |n| GROWING[n]);
                grow(self.rooted.get_or_insert((days, None)), today);
            }
            let spider_due = match self.spider {
                None => self.awake >= SPIDER && self.paintings() == 0,
                Some((_, Some(out))) => self.earned - out >= 120 && scene::mix(self.awake, 58) % 32 == 0,
                Some((_, None)) => false,
            };
            if spider_due && self.snail.0 == Snail::Away {
                self.spider = Some((self.awake, None));
            }
            let since = self.awake - self.snail.1;
            let away = if self.snail.1 == 0 { SNAIL_FIRST } else { SNAIL_AWAY };
            match self.snail.0 {
                // One guest at a time.
                Snail::Away if since >= away && self.spider.is_none_or(|(_, out)| out.is_some()) => self.snail = (Snail::Inside, self.awake),
                Snail::Outside if since >= SNAIL_OUTSIDE => self.snail = (Snail::Away, self.awake),
                _ => {}
            }
        }
        let does = scene::does(self, tally, clock, southern);
        let is_first = self.record(does);
        if is_first && does == PAINTS && !self.is_making("paints") {
            self.painted = self.painted.max(1) + 1;
        }
        self.asleep += usize::from(!is_up);
        if let Some((_, out)) = self.spider.as_mut().filter(|_| does == scene::CARRIES_SPIDER) {
            *out = Some(self.earned);
        }
        match does {
            scene::BRINGS_FLOWERS if is_first => self.flowers = Some(self.awake),
            scene::NOTICES_SNAIL => self.snail = (Snail::Noticed, self.awake),
            scene::CARRIES_SNAIL => self.snail = (Snail::Outside, self.awake),
            _ => {}
        }
        if does == scene::DINES && is_first {
            // It has something else each time.
            let dish = scene::dish(self, clock.hour);
            self.ate.push(dish.into());
            let old = self.ate.len().saturating_sub(4);
            self.ate.drain(..old);
        }
        self.corn = does == scene::POPCORN || self.corn && does != "k-trash";
        // Where things are changes until it looks like none of the last scenes.
        for dice in 0..60 {
            self.dice = dice;
            let made_of = scene::made_of(self, tally, clock, southern);
            if !self.scenes.contains(&made_of) {
                self.scenes.push(made_of);
                break;
            }
        }
        let old = self.scenes.len().saturating_sub(SCENES);
        self.scenes.drain(..old);
        true
    }

    /// How many paintings are finished, which is also the number of the one it does next. The first takes it a few visits.
    pub fn paintings(&self) -> usize {
        if !self.has("paints") || self.is_making("paints") {
            return 0;
        }
        self.painted.saturating_sub(usize::from(self.did.get(PAINTS) == Some(&self.earned))).max(1)
    }

    /// When it is dry it plants a tree, if there is nothing else to do. Returns whether it does.
    pub fn plant(&mut self, tally: &Tally, clock: &Clock, southern: bool) -> bool {
        let plants = self.planted.is_none() && tally.finished >= PLANTS && !self.busy() && scene::can_plant(clock, southern);
        if plants {
            self.planted = Some((self.earned, tally.finished));
            self.rooted = Some((0, Some(day(clock))));
        }
        plants
    }

    /// Whether it plants its tree just now.
    pub fn is_planting(&self) -> bool {
        self.planted.is_some_and(|(planted, _)| planted == self.earned)
    }

    /// How big the tree is, from 1 to 6.
    pub fn tree(&self, tally: &Tally) -> Option<usize> {
        let (_, books) = self.planted?;
        let days = self.rooted.map_or(i64::MAX, |(days, _)| days);
        Some(1 + GROWN.iter().zip(GROWING).filter(|(grown, growing)| tally.finished >= books + **grown && days >= *growing).count())
    }

    fn shop(&mut self, tally: &Tally) {
        let Some((next, price)) = self.next().filter(|(_, price)| *price <= self.balance()) else { return };
        self.coins = Some(self.balance() - price);
        self.spent = self.spent.saturating_add(price);
        self.wish = None;
        if TREATS.iter().any(|treat| treat.id == next.id) {
            // It comes at once, while it is warm.
            self.brought = None;
            (self.treats, self.since, self.treated) = (self.treats + 1, self.since + 1, Some(self.earned));
            self.make_wish(tally);
        } else {
            (self.ordered, self.since) = (Some((next.id.into(), self.earned)), 0);
        }
    }

    /// The first visit is something to remember. Returns whether this is it.
    pub fn meet(&mut self, clock: &Clock) -> bool {
        // Not while the clock is wrong.
        let is_first = self.met.is_none() && clock.year >= 2026;
        if is_first {
            self.met = Some((clock.year, clock.month, clock.day));
        }
        is_first
    }

    /// Someone looks in. Only after some reading is anything new. Returns whether it is.
    pub fn visit(&mut self, tally: &Tally) -> bool {
        let is_new = tally.finished > self.seen;
        let is_near = self.is_near();
        if is_near {
            self.walked = 0;
        }
        if is_near || is_new {
            if ["k-sweeps", "k-sweeps-table"].iter().any(|pose| self.did.get(*pose) == Some(&self.earned)) {
                self.corn = false;
                if scene::wilted(self) {
                    self.flowers = None;
                }
            }
            self.earned += 1;
        }
        if is_new {
            self.brought = Some(self.earned);
            if Room::is_dug(tally) && !Room::is_dug(&Tally { finished: self.seen, ..tally.clone() }) {
                self.moved = self.brought;
            }
        }
        // A new book is carried home first.
        let has_mail = !self.is_carrying() && self.ordered.as_ref().is_some_and(|(_, ordered)| *ordered != self.earned);
        if has_mail {
            if self.ordered.as_ref().is_some_and(|(id, _)| matches!(id.as_str(), "fern" | "cactus" | "leafy")) {
                self.potted = Some((0, None));
            }
            self.owned.extend(self.ordered.take().map(|(id, _)| id));
            self.unpacked = Some(self.earned);
        }
        // Only an earned visit advances an existing wish, never a redraw or a newly chosen wish.
        if is_near || is_new {
            self.shop(tally);
        }
        let is_idle = self.ordered.is_none() && self.wish.is_none();
        if is_idle {
            self.make_wish(tally);
        }
        let is_other = self.seen != tally.finished;
        self.seen = tally.finished;
        has_mail || is_idle || is_near || is_other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readers_share_a_kiwi_and_every_page_counts_once() {
        let kiwi = |owned: &[&str], pages: u32| {
            let mut burrow = Burrow { born: BORN, coins: Some(0), owned: owned.iter().map(|id| (*id).into()).collect(), ..Burrow::default() };
            burrow.read_pages(pages);
            burrow
        };
        let share = |a: &Burrow, b: &Burrow| {
            let both = Burrow::join(("a", a), ("b", b), None);
            assert_eq!(both, Burrow::join(("b", b), ("a", a), None), "both come to the same");
            both
        };
        let both = share(&kiwi(&["rug", "lamp"], 50), &kiwi(&["rug"], 75));
        assert_eq!((both.owned.len(), both.balance(), both.pages_read), (2, 5, 125));
        assert_eq!(share(&both, &both), both);
        // Each is read on, and one is visited, where something is bought.
        let (mut a, mut b) = (both.clone(), both.clone());
        a.read_pages(25);
        b.read_pages(50);
        (b.coins, b.visited) = (Some(1), 9);
        b.owned.push("paints".into());
        let next = share(&a, &b);
        assert_eq!((next.owned.len(), next.balance(), next.pages_read), (3, 2, 200));
        // The line was cut before the other one had it.
        assert_eq!(share(&next, &b), next);
        // One that was moved over by hand has nothing to add.
        let moved = Burrow { met: Some((2026, 12, 31)), ..kiwi(&["rug"], 100) };
        assert_eq!(share(&moved, &moved).pages_read, 100);
    }
    use crate::state::BookState;

    /// It has come by, and someone goes with it.
    fn come(burrow: &mut Burrow, tally: &Tally) {
        burrow.walked = WALK;
        assert!(burrow.visit(tally));
    }

    fn read(finished: usize) -> Tally {
        Tally { finished, ..Tally::default() }
    }

    #[test]
    fn an_existing_kiwi_picks_a_book_without_an_extra_visit() {
        let clock = Clock { year: 2027, month: 5, day: 11, hour: 12, minute: 0 };
        let mut kiwi = Burrow { earned: 12, noted: Some((12, false)), ..Burrow::default() };
        assert!(kiwi.remember(&read(3), &clock, false));
        assert_eq!(kiwi.reading_book, Some((2, 12)));
        assert!(!kiwi.remember(&read(3), &clock, false));
        assert!(kiwi.remember(&read(0), &clock, false));
        assert_eq!(kiwi.reading_book, None);
        assert_eq!(kiwi.awake, 0);
    }

    #[test]
    fn a_new_arrival_does_not_interrupt_the_book_in_progress() {
        let clock = Clock { year: 2027, month: 5, day: 11, hour: 12, minute: 0 };
        let mut kiwi = Burrow::default();
        kiwi.remember(&read(0), &clock, false);
        assert_eq!(kiwi.reading_book, None);
        for visit in 1..=8 {
            kiwi.earned = visit;
            let count = if visit == 1 { 1 } else { 2 };
            kiwi.brought = (visit == 2 || visit == 7).then_some(visit);
            kiwi.remember(&read(count), &clock, false);
            assert_eq!(kiwi.reading_book, Some(if visit < 8 { (0, 1) } else { (1, 8) }));
        }
    }

    #[test]
    fn days_follow_each_other() {
        let at = |year, month, day| super::day(&Clock { year, month, day, hour: 0, minute: 0 });
        assert_eq!(at(2027, 1, 1) - at(2026, 12, 31), 1);
        assert_eq!(at(2028, 3, 1) - at(2028, 2, 28), 2);
        assert_eq!(at(2028, 1, 1) - at(2027, 1, 1), 365);
    }

    #[test]
    fn every_book_brings_it_closer() {
        let (mut burrow, mut books, mut came) = (Burrow::default(), [BookState::default(), BookState::default()], Vec::new());
        burrow.visit(&read(0));
        for page in 0..600 {
            let (book, page_there) = (page / 10 % 2, page / 20 * 10 + page % 10);
            if books[book].turn_page(page_there as f32 / 300.0, (page_there + 1) as f32 / 300.0) {
                burrow.read_pages(1);
            }
            let trail = burrow.trail();
            burrow.visit(&read(0));
            if trail == 1.0 {
                came.push(page + 1);
            }
            assert_eq!(burrow.trail(), if trail == 1.0 { 0.0 } else { trail }, "only once it is there");
        }
        assert!(came.iter().copied().eq((1..=24).map(|n| n * 25)), "every 25 pages, whichever book they are in: {came:?}");
        assert_eq!(books[0].paged.len(), 1);
        assert_eq!((burrow.balance(), burrow.spent), (4, 20));
        // The same pages again, and then in a larger font.
        assert!((0..300).all(|page| !books[0].turn_page(page as f32 / 300.0, (page + 1) as f32 / 300.0)));
        assert!((0..450).all(|page| !books[0].turn_page(page as f32 / 450.0, (page + 1) as f32 / 450.0)));
    }

    #[test]
    fn coins_follow_new_pages_even_between_visits() {
        let mut b = Burrow { walked: 17, spent: 20, ..Burrow::default() };
        b.carry_savings(3);
        b.read_pages(24);
        b.visit(&read(4));
        assert_eq!(b.balance(), 10);
        b.carry_savings(4);
        b.read_pages(76);
        assert_eq!(b.balance(), 14);
        b.read_pages(9900);
        b.visit(&read(5));
        assert_eq!((b.balance(), b.spent), (390, 40));
    }

    #[test]
    fn it_does_something_else_once_someone_has_read_and_not_before() {
        let look = |burrow: &Burrow, hour: u32| {
            let clock = Clock { year: 2027, month: 6, day: 1, hour, minute: 0 };
            picture(burrow, &read(2), &clock, whereabouts(burrow, &read(2), &clock), false, scene::WIDE).gray
        };
        let mut burrow = Burrow::default();
        burrow.read_pages(500);
        let morning = Clock { year: 2027, month: 6, day: 1, hour: 9, minute: 0 };
        burrow.visit(&read(2));
        let before = scene::does(&burrow, &read(2), &morning, false);
        assert!(burrow.is_carrying() && !burrow.visit(&read(2)));
        assert_eq!(scene::does(&burrow, &read(2), &morning, false), before, "looking again does not interrupt the new book");
        for _ in 0..8 {
            let before = look(&burrow, 9);
            burrow.visit(&read(2));
            assert!(look(&burrow, 9) == before);
            let later = look(&burrow, 17);
            let ground = (scene::ROOF + parts::BURROW) * scene::WIDE;
            assert!(later[ground..] == before[ground..], "time alone does not change the room");
            assert_eq!(scene::does(&burrow, &read(2), &morning, false), scene::does(&burrow, &read(2), &Clock { hour: 17, ..morning }, false));
            come(&mut burrow, &read(2));
            burrow.remember(&read(2), &morning, false);
            assert!(look(&burrow, 9) != before);
        }
        assert!(burrow.has("rug"));
    }

    #[test]
    fn kiwi_orders_an_affordable_wish_once_and_waits_for_delivery() {
        let mut burrow = Burrow::default();
        burrow.read_pages(250);
        assert!(burrow.visit(&read(1)) && !burrow.visit(&read(1)));
        assert_eq!((burrow.savings(), burrow.news(&read(1))), (50, News::Hello));
        burrow.read_pages(250);
        assert_eq!(burrow.news(&read(2)), News::Jar);
        assert!(burrow.visit(&read(2)) && !burrow.visit(&read(2)));
        assert_eq!((burrow.balance(), burrow.news(&read(2))), (0, News::Parcel));
        assert!(burrow.visit(&read(3)) && !burrow.visit(&read(3)) && burrow.ordered.is_some(), "it carries the third book home first");
        assert_eq!(burrow.spent, 20);
        come(&mut burrow, &read(3));
        assert!(burrow.has("rug") && burrow.is_unpacking());
        come(&mut burrow, &read(3));
        assert!(!burrow.is_unpacking() && burrow.is_making("rug") && burrow.news(&read(3)) == News::Hello);
        come(&mut burrow, &read(3));
        assert_eq!(burrow.news(&read(3)), News::Made);
        come(&mut burrow, &read(3));
        assert!(!burrow.is_making("rug"));
        assert_eq!(burrow.balance(), 0);
    }

    #[test]
    fn a_treat_comes_at_once_and_is_gone_the_next_time() {
        let mut burrow = Burrow { owned: vec!["rug".into(), "fern".into(), "paints".into()], ..Burrow::default() };
        burrow.read_pages(2250);
        burrow.visit(&read(9));
        come(&mut burrow, &read(9));
        assert!(burrow.ordered.is_none());
        assert_eq!(burrow.treat().map(|treat| treat.id), Some("takeout"));
        assert_eq!(burrow.balance(), 80);
        assert!(!burrow.visit(&read(9)));
        assert_eq!(burrow.balance(), 80);
        assert_eq!(burrow.next().map(|(next, price)| (next.id, price)), Some(("armchair", 30)));
        come(&mut burrow, &read(9));
        assert!(burrow.treat().is_none());
        assert_eq!(burrow.balance(), 50);
    }

    #[test]
    fn those_who_read_more_pay_more_and_get_more_treats_but_never_for_what_it_already_wants() {
        let much = Tally { finished: 90, lately: 40, ..Tally::default() };
        let mut burrow = Burrow::default();
        burrow.read_pages(22500);
        burrow.visit(&read(1));
        assert_eq!(burrow.next().map(|(_, price)| price), Some(20));
        let mut wishes = Vec::new();
        for _ in 0..16 {
            wishes.extend(burrow.next().map(|(next, price)| (next.id, price)));
            come(&mut burrow, &much);
        }
        assert_eq!(wishes[..7], [("rug", 20), ("takeout", 10), ("fern", 50), ("ice", 10), ("paints", 60), ("puzzle", 20), ("armchair", 90)]);
    }

    #[test]
    fn plants_wait_while_nobody_reads() {
        let mut plant = (0, None);
        for (today, days) in [(100, 1), (100, 1), (101, 2), (104, 5), (400, 6), (401, 7), (300, 8)] {
            grow(&mut plant, today);
            assert_eq!(plant.0, days, "{today}");
        }
        let at = |day| Clock { year: 2027, month: 6, day, hour: 12, minute: 0 };
        let mut burrow = Burrow { owned: vec!["fern".into()], potted: Some((5, None)), ..Burrow::default() };
        come(&mut burrow, &read(1));
        burrow.remember(&read(1), &at(1), false);
        let before = burrow.clone();
        // Looking in without having read changes nothing.
        for day in 2..28 {
            burrow.visit(&read(1));
            burrow.remember(&read(1), &at(day), false);
        }
        assert_eq!((burrow.potted, burrow.awake, burrow.earned), (before.potted, before.awake, before.earned));
    }

    #[test]
    fn it_plants_a_tree_that_grows_with_every_few_books() {
        let at = |month, hour| Clock { year: 2027, month, day: 11, hour, minute: 0 };
        let mut burrow = Burrow { met: Some((2026, 5, 9)), ..Burrow::default() };
        burrow.visit(&read(5));
        assert!(!burrow.plant(&read(5), &at(6, 12), false), "it carries a book");
        come(&mut burrow, &read(5));
        assert!(!burrow.plant(&read(4), &at(6, 12), false) && !burrow.plant(&read(5), &at(6, 23), false) && burrow.tree(&read(5)).is_none());
        assert!(burrow.plant(&read(5), &at(6, 12), false) && burrow.is_planting() && !burrow.plant(&read(5), &at(6, 12), false));
        come(&mut burrow, &read(5));
        assert!(!burrow.is_planting());
        assert_eq!(burrow.tree(&read(900)), Some(1), "not in a day");
        burrow.rooted = Some((130, None));
        assert_eq!([6, 900].map(|books| burrow.tree(&read(books))), [1, 4].map(Some));
        let mut old = Burrow { rooted: None, ..burrow.clone() };
        old.remember(&read(25), &at(6, 12), false);
        assert_eq!((old.tree(&read(25)), old.rooted.map(|(days, _)| days)), (Some(5), Some(201)), "it does not shrink");
        burrow.rooted = Some((300, None));
        assert_eq!([0, 5, 7, 11, 17, 25, 35, 900].map(|books| burrow.tree(&read(books))), [1, 1, 2, 3, 4, 5, 6, 6].map(Some));
        let all: Vec<_> = [1, 4, 6, 10].map(|month| picture(&burrow, &read(35), &at(month, 12), Room::First, false, 1264).gray).into();
        assert!((1..4).all(|n| all[n] != all[n - 1]));
    }

    #[test]
    fn it_does_not_repeat_itself_soon_and_goes_on_while_nobody_reads() {
        let at = |month, hour| Clock { year: 2027, month, day: 11, hour, minute: 0 };
        let (mut burrow, mut before) = (Burrow { met: Some((2026, 5, 9)), ..Burrow::default() }, Vec::new());
        burrow.visit(&read(3));
        for n in 0..60 {
            come(&mut burrow, &read(3));
            let clock = at(n % 12 + 1, [9, 13, 20][n as usize % 3]);
            burrow.remember(&read(3), &clock, false);
            let does = scene::does(&burrow, &read(3), &clock, false);
            burrow.remember(&read(3), &clock, false);
            assert_eq!(scene::does(&burrow, &read(3), &clock, false), does);
            assert!(!before.iter().rev().take(7).any(|did| *did == does), "{does} again, visit {n}");
            before.push(does);
        }
    }

    #[test]
    fn a_painting_hangs_once_it_is_done_and_only_counts_once() {
        let clock = Clock { year: 2027, month: 6, day: 11, hour: 12, minute: 0 };
        let mut burrow = Burrow { owned: vec!["paints".into()], earned: 20, met: Some((2026, 5, 9)), ..Burrow::default() };
        assert_eq!((burrow.paintings(), Burrow::default().paintings()), (1, 0));
        let mut shown = vec![1];
        for _ in 0..200 {
            come(&mut burrow, &read(3));
            for _ in 0..3 {
                burrow.remember(&read(3), &clock, false);
            }
            let is_painting = scene::does(&burrow, &read(3), &clock, false) == PAINTS;
            assert_eq!(burrow.paintings(), (burrow.painted - usize::from(is_painting && burrow.painted > 0)).max(1));
            shown.push(burrow.paintings());
        }
        assert!(shown.windows(2).all(|two| two[1] - two[0] <= 1) && *shown.last().unwrap() > 3, "{shown:?}");
    }

    #[test]
    fn at_night_it_sleeps_in_every_way_before_it_wakes_and_still_shows_what_is_new() {
        let night = Clock { year: 2027, month: 6, day: 11, hour: 23, minute: 30 };
        let mut burrow = Burrow { met: Some((2026, 5, 9)), seen: 3, ..Burrow::default() };
        let mut nights = Vec::new();
        let ways = scene::ways_to_sleep(&burrow, &read(3), &night);
        let cycle = ways.len() + 1;
        for _ in 0..2 * cycle {
            come(&mut burrow, &read(3));
            assert!(burrow.remember(&read(3), &night, false) && !burrow.remember(&read(3), &night, false));
            nights.push(scene::does(&burrow, &read(3), &night, false));
        }
        for visits in nights.chunks_exact(cycle) {
            assert!(ways.iter().all(|way| visits[..ways.len()].contains(way)), "{visits:?}");
            assert!(!ways.contains(&visits[ways.len()]));
        }
        assert_eq!(burrow.awake, 2, "nothing piles up while it sleeps");
        burrow.visit(&read(4));
        burrow.remember(&read(4), &night, false);
        assert!(scene::does(&burrow, &read(4), &night, false).starts_with("k-carries"));
    }

    #[test]
    fn the_spider_stays_out_for_a_while_and_no_scene_comes_twice() {
        let noon = Clock { year: 2027, month: 6, day: 12, hour: 12, minute: 0 };
        assert!(scene::can_plant(&noon, false));
        let mut burrow = Burrow { met: Some((2026, 5, 9)), seen: 3, ..Burrow::default() };
        let mut out = 0;
        for _ in 0..120 {
            come(&mut burrow, &read(3));
            burrow.remember(&read(3), &noon, false);
            out += usize::from(scene::does(&burrow, &read(3), &noon, false) == scene::CARRIES_SPIDER);
            let mut scenes = burrow.scenes.clone();
            scenes.sort_unstable();
            scenes.dedup();
            assert_eq!(scenes.len(), burrow.scenes.len());
            assert!(burrow.scenes.contains(&scene::made_of(&burrow, &read(3), &noon, false)));
        }
        assert!(out == 1 && burrow.spider.is_some_and(|(_, out)| out.is_some()) && burrow.scenes.len() == SCENES);
        let first = burrow.did[scene::CARRIES_SPIDER];
        for _ in 0..300 {
            come(&mut burrow, &read(3));
            burrow.remember(&read(3), &noon, false);
            if burrow.did[scene::CARRIES_SPIDER] != first {
                break;
            }
        }
        assert!(burrow.did[scene::CARRIES_SPIDER] - first >= 120);
    }

    #[test]
    fn the_snail_comes_is_noticed_carried_out_and_comes_again_later() {
        for hour in [12, 23] {
            let clock = Clock { year: 2027, month: 6, day: 12, hour, minute: 30 };
            let mut burrow = Burrow { met: Some((2026, 5, 9)), seen: 3, owned: vec!["paints".into()], ..Burrow::default() };
            let mut story = vec![Snail::Away];
            let mut left = None;
            let cycle = if hour == 23 { scene::ways_to_sleep(&burrow, &read(3), &clock).len() + 1 } else { 1 };
            for _ in 0..150 * cycle {
                come(&mut burrow, &read(3));
                burrow.remember(&read(3), &clock, false);
                let does = scene::does(&burrow, &read(3), &clock, false);
                assert_eq!(does == scene::NOTICES_SNAIL, burrow.snail.0 == Snail::Noticed && story.last() == Some(&Snail::Inside));
                if story.last() != Some(&burrow.snail.0) {
                    if burrow.snail.0 == Snail::Away {
                        left = Some(burrow.awake);
                    } else if burrow.snail.0 == Snail::Inside && let Some(at) = left {
                        assert!(burrow.awake - at >= 72);
                    }
                    story.push(burrow.snail.0);
                    if story.len() == 9 {
                        break;
                    }
                }
            }
            assert!(story.len() > 8 && story.iter().zip([Snail::Away, Snail::Inside, Snail::Noticed, Snail::Outside].iter().cycle()).all(|(is, should)| is == should), "{story:?}");
        }
    }

    #[test]
    fn a_letter_comes_for_every_ten_books() {
        let burrow = Burrow { wish: Some(("nest".into(), 900)), seen: 9, ..Burrow::default() };
        assert_eq!((burrow.news(&read(9)), burrow.news(&read(10))), (News::Hello, News::Letter));
    }

    #[test]
    fn furnishing_the_burrow_at_different_reading_paces() {
        // Books have more pages on a small screen or in large type.
        for (a_year, pages) in [(12, 300), (24, 300), (50, 300), (100, 300), (200, 300), (200, 450)] {
            let (mut burrow, mut days, mut visits, mut furnished) = (Burrow::default(), 0, 0, None);
            while furnished.is_none() || burrow.plant_age() < scene::GROWN_VINE || !burrow.has("leafy") {
                days += 1;
                let tally = Tally { finished: (days * a_year / 360) as usize, lately: (days.min(90) * a_year / 360) as usize, ..Tally::default() };
                let (mut date, mut month) = ((days - 1) % 365, 1);
                for long in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
                    if date < long {
                        break;
                    }
                    (date, month) = (date - long, month + 1);
                }
                let clock = Clock { year: 2027 + ((days - 1) / 365) as i32, month, day: date as u32 + 1, hour: 15, minute: 0 };
                burrow.keep_pace(days);
                // Whoever reads much looks in several times a day.
                for _ in 0..(days * a_year * pages / 360 - (days - 1) * a_year * pages / 360) {
                    burrow.read_pages(1);
                    if burrow.is_near() {
                        burrow.visit(&tally);
                        burrow.remember(&tally, &clock, false);
                        visits += 1;
                    }
                }
                if furnished.is_none() && THINGS.iter().all(|thing| burrow.has(thing.id)) {
                    furnished = Some(days);
                }
                assert!(days < 3600, "{a_year} books a year: {:?}", burrow.owned);
            }
            let years = |days: i64| days as f64 / 360.0;
            let (things, all) = (years(furnished.unwrap_or(days)), years(days));
            let every = days as f64 / (burrow.owned.len() + burrow.treats) as f64;
            println!("{a_year} books of {pages} pages a year: all things in {things:.1} years, the vine grown in {all:.1}, something new every {every:.0} days, {visits} visits");
            assert_eq!(burrow.balance() + burrow.spent, (days * a_year * pages / 360 / 25) as usize);
            // New things for more than a year, and not for too many.
            assert!((1.05..3.0).contains(&things) && (1.05..3.0).contains(&all) && every < 60.0);
        }
    }

    #[test]
    fn there_is_always_something_to_look_forward_to() {
        let burrow = Burrow { owned: THINGS.iter().map(|thing| thing.id.into()).collect(), ..Burrow::default() };
        for treats in 0..9 {
            let mut burrow = Burrow { treats, since: treats, ..burrow.clone() };
            burrow.visit(&read(9));
            assert_eq!(burrow.next().map(|(next, _)| next.id), Some(TREATS[treats % TREATS.len()].id));
        }
    }
}
