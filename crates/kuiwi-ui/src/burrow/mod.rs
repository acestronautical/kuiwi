//! The kiwi's burrow, which fills up as someone reads. Nothing in it ever runs out, gets sad or asks for anything.

mod parts;
mod scene;

use serde::{Deserialize, Serialize};

pub use scene::{Room, picture};

use crate::Clock;

/// What finishing a book is worth.
pub const POINTS: usize = 10;

/// What someone has read since the kiwi moved in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub finished: usize,
    pub this_year: usize,
    /// The titles of those being read, the latest first.
    pub reading: Vec<String>,
}

/// Something for the burrow.
pub struct Thing {
    /// What it is saved as.
    pub id: &'static str,
    pub name: &'static str,
    pub cost: usize,
}

const fn thing(id: &'static str, name: &'static str, cost: usize) -> Thing {
    Thing { id, name, cost }
}

/// In the order in which the kiwi wants them.
pub const THINGS: [Thing; 10] = [
    thing("rug", "Yarn", 20),
    thing("fern", "A fern", 30),
    thing("paints", "Paint", 30),
    thing("cushion", "A cushion and a blanket", 40),
    thing("tea", "A tea set", 40),
    thing("flags", "Paper flags", 30),
    thing("weights", "Weights", 40),
    thing("music", "A xylophone", 60),
    thing("game", "A board game", 50),
    thing("nest", "A soft nest", 60),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Burrow {
    pub owned: Vec<String>,
    /// What is in the mail, and the day it was ordered.
    pub ordered: Option<(String, i64)>,
    /// The day the last parcel was unpacked, which takes until the next one.
    pub unpacked: Option<i64>,
}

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
        let ordered = self.ordered.iter().map(|(id, _)| id);
        let spent: usize = self.owned.iter().chain(ordered).filter_map(|id| THINGS.iter().find(|thing| thing.id == id)).map(|thing| thing.cost).sum();
        (tally.finished * POINTS).saturating_sub(spent)
    }

    /// What the kiwi would choose next, unless it has everything or still waits for a parcel.
    pub fn next(&self) -> Option<&'static Thing> {
        THINGS.iter().find(|thing| self.ordered.is_none() && !self.has(thing.id))
    }

    /// What it unpacked today.
    pub fn new_today(&self, clock: &Clock) -> Option<&'static Thing> {
        let last = self.owned.last().filter(|_| self.unpacked == Some(day(clock)))?;
        THINGS.iter().find(|thing| thing.id == last)
    }

    /// Yarn is not a rug yet, and paint is not a picture: whether it is still at work on what comes of the last parcel.
    pub fn is_making(&self, id: &str, clock: &Clock) -> bool {
        const DAYS: i64 = 3;
        self.owned.last().is_some_and(|last| last == id) && self.unpacked.is_some_and(|unpacked| (0..DAYS).contains(&(day(clock) - unpacked)))
    }

    /// Whether a parcel waits to be unpacked.
    pub fn has_mail(&self, clock: &Clock) -> bool {
        // A clock that was wrong must not keep it away.
        self.ordered.as_ref().is_some_and(|(_, ordered)| *ordered != day(clock))
    }

    /// Someone gives it a gift, and it chooses what. Returns whether there were enough points.
    pub fn give(&mut self, tally: &Tally, clock: &Clock) -> bool {
        let Some(next) = self.next().filter(|next| next.cost <= self.points(tally)) else { return false };
        self.ordered = Some((next.id.into(), day(clock)));
        true
    }

    /// Someone looks in, and what has come in the mail is unpacked. Returns whether there was anything.
    pub fn visit(&mut self, clock: &Clock) -> bool {
        if !self.has_mail(clock) {
            return false;
        }
        self.owned.extend(self.ordered.take().map(|(id, _)| id));
        self.unpacked = Some(day(clock));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_gift_takes_points_and_comes_the_next_day() {
        let mut burrow = Burrow::default();
        assert!(!burrow.give(&read(1), &on(1)), "not enough yet");
        assert!(!burrow.visit(&on(1)) && burrow.ordered.is_none(), "nobody gave anything");
        assert!(burrow.give(&read(2), &on(1)));
        assert_eq!(burrow.points(&read(2)), 0);
        assert!(!burrow.visit(&on(1)) && !burrow.give(&read(50), &on(1)), "one parcel at a time");
        assert!(burrow.visit(&on(2)) && burrow.has("rug"));
        assert_eq!(burrow.new_today(&on(2)).map(|thing| thing.id), Some("rug"));
        assert!(burrow.new_today(&on(3)).is_none());
        assert!(burrow.is_making("rug", &on(4)) && !burrow.is_making("rug", &on(5)));
        assert_eq!(burrow.points(&read(1)), 0, "a book that is unread again takes nothing away");
    }

    #[test]
    fn in_the_end_it_has_everything() {
        let mut burrow = Burrow::default();
        for day in 1..=THINGS.len() as u32 {
            assert!(burrow.give(&read(100), &on(day)) && burrow.visit(&on(day + 1)));
        }
        assert!(burrow.next().is_none() && !burrow.give(&read(100), &on(20)));
    }
}
