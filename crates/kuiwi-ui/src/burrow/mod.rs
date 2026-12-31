//! The kiwi's burrow, which fills up as someone reads. Nothing in it ever runs out, gets sad or asks for anything.

mod parts;
mod scene;

use serde::{Deserialize, Serialize};

pub use scene::{Room, hours, picture, whereabouts};

use crate::Clock;

/// What finishing a book is worth.
pub const POINTS: usize = 10;

/// What someone has read since the kiwi moved in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub finished: usize,
    pub this_year: usize,
    /// In the last three months.
    pub lately: usize,
    /// The titles of those being read, the latest first.
    pub reading: Vec<String>,
}

impl Tally {
    /// How much things cost, in percent, and how many treats there are between two of them. For some a book is a month, for others an
    /// evening, and there should be something new for everyone after a few books.
    fn pace(&self, owned: usize) -> (usize, usize) {
        match self.lately {
            0..=3 => (50, usize::from(owned > 0 && owned.is_multiple_of(2))),
            4..=8 => (75, 1),
            9..=15 => (100, 1),
            16..=30 => (150, 3),
            _ => (250, 5),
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
pub const THINGS: [Thing; 13] = [
    thing("rug", "A knitting set", 40),
    thing("fern", "A fern", 40),
    thing("paints", "Paint", 50),
    thing("cushion", "A cushion and a blanket", 60),
    thing("tea", "A tea set", 80),
    thing("flags", "Paper flags", 40),
    thing("kite", "A kite", 70),
    thing("umbrella", "An umbrella", 60),
    thing("weights", "Weights", 100),
    thing("telescope", "A telescope", 150),
    thing("music", "A xylophone", 150),
    thing("game", "A board game", 120),
    thing("nest", "A soft nest", 150),
];

/// What is gone the day after. These take turns, so there is always another one to look forward to.
pub const TREATS: [Thing; 4] = [thing("takeout", "Takeout", 10), thing("ice", "Ice cream", 10), thing("puzzle", "A puzzle", 20), thing("cake", "Cake", 20)];

fn find(id: &str) -> Option<&'static Thing> {
    THINGS.iter().chain(&TREATS).find(|thing| thing.id == id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Burrow {
    pub owned: Vec<String>,
    /// What it wants next, and what that costs. It stays that way until it is bought.
    pub wish: Option<(String, usize)>,
    /// All the points that are gone.
    pub spent: usize,
    /// What is in the mail, and the day it was ordered.
    pub ordered: Option<(String, i64)>,
    /// The day the last parcel was unpacked, which takes until the next one.
    pub unpacked: Option<i64>,
    /// How many treats it has had, how many of them since the last parcel, and the day of the last one.
    pub treats: usize,
    pub since: usize,
    pub treated: Option<i64>,
    /// How many books were finished when someone last looked in, and the day of that.
    pub seen: usize,
    pub seen_on: i64,
    /// The hours in which it carries a new book home.
    pub brought: Option<i64>,
    /// The hours in which there is a new room.
    pub moved: Option<i64>,
    /// How much was read since it last came by, in any book, as `BookState` counts parts.
    pub walked: u32,
}

/// It comes by after a third of a book.
const WALK: u32 = u64::BITS / 3;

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

/// How many days it knits or paints.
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
    pub fn has(&self, id: &str) -> bool {
        self.owned.iter().any(|owned| owned == id)
    }

    /// Never below nothing, as a book can be marked as unread again.
    pub fn points(&self, tally: &Tally) -> usize {
        (tally.finished * POINTS).saturating_sub(self.spent)
    }

    /// What it wants, and for how much, unless it still waits for a parcel.
    pub fn next(&self) -> Option<(&'static Thing, usize)> {
        let (id, price) = self.wish.as_ref().filter(|_| self.ordered.is_none())?;
        Some((find(id)?, *price))
    }

    /// How full the jar is, in percent.
    pub fn savings(&self, tally: &Tally) -> usize {
        self.next().map_or(0, |(_, price)| (self.points(tally) * 100 / price.max(1)).min(100))
    }

    fn make_wish(&mut self, tally: &Tally) {
        let (percent, treats) = tally.pace(self.owned.len());
        let treat = &TREATS[self.treats % TREATS.len()];
        let wish = match THINGS.iter().find(|thing| self.since >= treats && !self.has(thing.id)) {
            Some(thing) => (thing, (thing.cost * percent / 100).next_multiple_of(10)),
            None => (treat, treat.cost),
        };
        self.wish = Some((wish.0.id.into(), wish.1));
    }

    /// How far it has come towards whoever reads, from 0 to 1.
    pub fn trail(&self) -> f32 {
        (self.walked as f32 / WALK as f32).min(1.0)
    }

    /// Whether it has come by.
    pub fn is_near(&self) -> bool {
        self.walked >= WALK
    }

    /// What it has with it when it comes by.
    pub fn news(&self, tally: &Tally, clock: &Clock) -> News {
        let made = self.unpacked.map(|unpacked| unpacked + MAKING - 1).filter(|made| (self.seen_on..day(clock)).contains(made));
        let is_maker = self.owned.last().is_some_and(|last| last == "rug" || last == "paints");
        match () {
            () if self.has_mail(clock) => News::Parcel,
            () if self.savings(tally) == 100 => News::Jar,
            () if made.is_some() && is_maker => News::Made,
            () if tally.finished / 10 > self.seen / 10 => News::Letter,
            () => News::Hello,
        }
    }

    /// The treat it is having.
    pub fn treat(&self, clock: &Clock) -> Option<&'static Thing> {
        let last = self.treats.checked_sub(1).filter(|_| self.treated == Some(day(clock)))?;
        Some(&TREATS[last % TREATS.len()])
    }

    /// What it unpacked today.
    pub fn new_today(&self, clock: &Clock) -> Option<&'static Thing> {
        find(self.owned.last().filter(|_| self.unpacked == Some(day(clock)))?)
    }

    /// Wool is not a rug yet, and paint is not a picture: whether it is still at work on what comes of the last parcel.
    pub fn is_making(&self, id: &str, clock: &Clock) -> bool {
        self.owned.last().is_some_and(|last| last == id) && self.unpacked.is_some_and(|unpacked| (0..MAKING).contains(&(day(clock) - unpacked)))
    }

    /// Whether a parcel waits to be unpacked.
    pub fn has_mail(&self, clock: &Clock) -> bool {
        // A clock that was wrong must not keep it away.
        self.ordered.as_ref().is_some_and(|(_, ordered)| *ordered != day(clock))
    }

    /// Someone buys what it wants. Returns whether there were enough points.
    pub fn give(&mut self, tally: &Tally, clock: &Clock) -> bool {
        let Some((next, price)) = self.next().filter(|(_, price)| *price <= self.points(tally)) else { return false };
        self.spent += price;
        self.wish = None;
        if TREATS.iter().any(|treat| treat.id == next.id) {
            // It comes at once, while it is warm.
            (self.treats, self.since, self.treated) = (self.treats + 1, self.since + 1, Some(day(clock)));
            self.make_wish(tally);
        } else {
            (self.ordered, self.since) = (Some((next.id.into(), day(clock))), 0);
        }
        true
    }

    /// Someone looks in, and what has come in the mail is unpacked. Returns whether anything is new.
    pub fn visit(&mut self, tally: &Tally, clock: &Clock) -> bool {
        let has_mail = self.has_mail(clock);
        if has_mail {
            self.owned.extend(self.ordered.take().map(|(id, _)| id));
            self.unpacked = Some(day(clock));
        }
        let is_idle = self.ordered.is_none() && self.wish.is_none();
        if is_idle {
            self.make_wish(tally);
        }
        // A new book is carried home first.
        let is_new = tally.finished > self.seen;
        if is_new {
            self.brought = Some(scene::hours(clock));
            if Room::is_dug(tally) && !Room::is_dug(&Tally { finished: self.seen, ..tally.clone() }) {
                self.moved = self.brought;
            }
        }
        let is_later = (self.seen, self.seen_on) != (tally.finished, day(clock));
        (self.seen, self.seen_on) = (tally.finished, day(clock));
        // Looking in early does not send it back to the start.
        let is_near = self.is_near();
        if is_near {
            self.walked = 0;
        }
        has_mail || is_idle || is_new || is_later || is_near
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::BookState;

    fn on(day: u32) -> Clock {
        Clock { year: 2027, month: 3, day, hour: 12, minute: 0 }
    }

    fn read(finished: usize) -> Tally {
        Tally { finished, ..Tally::default() }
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
        burrow.visit(&read(0), &on(1));
        for page in 0..600 {
            let (book, page_there) = (page / 10 % 2, page / 20 * 10 + page % 10);
            burrow.walked += books[book].read_between(page_there as f32 / 300.0, (page_there + 1) as f32 / 300.0);
            let trail = burrow.trail();
            burrow.visit(&read(0), &on(1));
            if trail == 1.0 {
                came.push(page / 100);
            }
            assert_eq!(burrow.trail(), if trail == 1.0 { 0.0 } else { trail }, "only once it is there");
        }
        assert_eq!(came, [0, 1, 2, 3, 4, 5], "three times in every book");
        assert_eq!(books[0].read_between(0.0, 1.0), 0, "the same pages do not count twice");
    }

    #[test]
    fn a_gift_takes_points_and_comes_the_next_day() {
        let mut burrow = Burrow::default();
        assert!(burrow.visit(&read(1), &on(1)) && !burrow.visit(&read(1), &on(1)));
        assert!(!burrow.give(&read(1), &on(1)), "not enough yet");
        assert_eq!((burrow.savings(&read(1)), burrow.news(&read(1), &on(1))), (50, News::Hello));
        assert_eq!(burrow.news(&read(2), &on(1)), News::Jar);
        assert!(burrow.give(&read(2), &on(1)));
        assert_eq!(burrow.points(&read(2)), 0);
        burrow.visit(&read(50), &on(1));
        assert_eq!((burrow.news(&read(50), &on(1)), burrow.news(&read(50), &on(2))), (News::Hello, News::Parcel));
        assert!(!burrow.give(&read(50), &on(1)), "one parcel at a time");
        assert!(burrow.visit(&read(2), &on(2)) && burrow.has("rug"));
        assert_eq!(burrow.new_today(&on(2)).map(|thing| thing.id), Some("rug"));
        assert!(burrow.new_today(&on(3)).is_none());
        assert!(burrow.is_making("rug", &on(4)) && !burrow.is_making("rug", &on(5)));
        assert_eq!(burrow.points(&read(1)), 0, "a book that is unread again takes nothing away");
    }

    #[test]
    fn a_treat_comes_at_once_and_is_gone_the_next_day() {
        let mut burrow = Burrow { owned: vec!["rug".into(), "fern".into()], ..Burrow::default() };
        burrow.visit(&read(9), &on(1));
        assert!(burrow.give(&read(9), &on(1)) && burrow.ordered.is_none());
        assert_eq!(burrow.treat(&on(1)).map(|treat| treat.id), Some("takeout"));
        assert_eq!(burrow.points(&read(9)), 80);
        assert!(burrow.treat(&on(2)).is_none());
        assert_eq!(burrow.next().map(|(next, price)| (next.id, price)), Some(("paints", 30)));
    }

    #[test]
    fn those_who_read_more_pay_more_and_get_more_treats_but_never_for_what_it_already_wants() {
        let much = Tally { finished: 90, lately: 40, ..Tally::default() };
        let mut burrow = Burrow::default();
        burrow.visit(&read(1), &on(1));
        burrow.visit(&much, &on(2));
        assert_eq!(burrow.next().map(|(_, price)| price), Some(20));
        let mut wishes = Vec::new();
        for day in 2..12 {
            burrow.visit(&much, &on(day));
            wishes.extend(burrow.next().map(|(next, price)| (next.id, price)));
            assert!(burrow.give(&much, &on(day)));
        }
        assert_eq!(wishes[..7], [("rug", 20), ("takeout", 10), ("ice", 10), ("puzzle", 20), ("cake", 20), ("takeout", 10), ("fern", 100)]);
    }

    #[test]
    fn it_brings_what_is_new() {
        let mut burrow = Burrow::default();
        let book = |finished| Tally { finished, ..Tally::default() };
        burrow.visit(&book(0), &on(1));
        assert_eq!(burrow.news(&book(0), &on(6)), News::Hello);
        burrow = Burrow { wish: Some(("nest".into(), 900)), seen: 9, seen_on: day(&on(1)), ..Burrow::default() };
        assert_eq!(burrow.news(&book(10), &on(2)), News::Letter);
        assert!(burrow.visit(&book(10), &on(2)) && burrow.brought.is_some());
        assert_eq!(burrow.news(&book(10), &on(3)), News::Hello);
        burrow = Burrow { owned: vec!["rug".into()], unpacked: Some(day(&on(1))), seen_on: day(&on(2)), wish: Some(("nest".into(), 900)), ..Burrow::default() };
        assert_eq!((burrow.news(&book(0), &on(3)), burrow.news(&book(0), &on(4))), (News::Hello, News::Made));
    }

    #[test]
    fn it_takes_everyone_about_as_long() {
        for a_year in [12, 24, 50, 100, 200] {
            let (mut burrow, mut days) = (Burrow::default(), 0);
            while burrow.owned.len() < THINGS.len() {
                days += 1;
                let clock = Clock { year: 2027 + days / 360, month: (days / 30 % 12 + 1) as u32, day: (days % 30 + 1) as u32, hour: 12, minute: 0 };
                let tally = Tally { finished: (days * a_year / 360) as usize, lately: (days.min(90) * a_year / 360) as usize, ..Tally::default() };
                burrow.visit(&tally, &clock);
                burrow.give(&tally, &clock);
            }
            let years = f64::from(days) / 360.0;
            let every = f64::from(days) / (burrow.owned.len() + burrow.treats) as f64;
            println!("{a_year} books a year: {years:.1} years, something new every {every:.0} days");
            assert!((1.5..8.0).contains(&years) && every < 120.0, "{years} years, every {every} days, at {a_year} books a year");
        }
    }

    #[test]
    fn there_is_always_something_to_look_forward_to() {
        let burrow = Burrow { owned: THINGS.iter().map(|thing| thing.id.into()).collect(), ..Burrow::default() };
        for treats in 0..9 {
            let mut burrow = Burrow { treats, since: treats, ..burrow.clone() };
            burrow.visit(&read(9), &on(1));
            assert_eq!(burrow.next().map(|(next, _)| next.id), Some(TREATS[treats % TREATS.len()].id));
        }
    }
}
