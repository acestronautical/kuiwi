//! The burrow screen, its touch targets and parcel messages.

use super::{Action, SettingsScreen};
use crate::burrow::{self, Room};
use crate::canvas::{Align, BLACK, Canvas, Rect, Type, WHITE, bold, plain};
use crate::state::Settings;
use crate::{Status, icons};

/// What the kiwi has got and wants. What it unpacks comes first, as that is what the picture shows.
fn wishes(burrow: &burrow::Burrow, points: usize, is_peek: bool) -> String {
    let wish = burrow.next().map(|(next, price)| (next.name.to_lowercase(), price));
    if let Some(arrived) = burrow.arrived() {
        let arrived = format!("Just arrived: {}", arrived.name.to_lowercase());
        return match (burrow.coming(), wish) {
            (Some(coming), _) => format!("{arrived}. On its way: {}", coming.name.to_lowercase()),
            (None, Some((wish, price))) if price <= points && !is_peek => format!("{arrived}. Tap the jar to buy {wish} next."),
            _ => arrived,
        };
    }
    match wish {
        _ if burrow.ordered.is_some() => "A parcel is on its way".into(),
        Some((wish, price)) if price <= points && is_peek => format!("Enough for {wish}"),
        Some((wish, price)) if price <= points => format!("Enough for {wish}. Tap the jar to buy it."),
        Some((wish, price)) => format!("Saving up for {wish}: {points} of {price} points"),
        None => String::new(),
    }
}

impl SettingsScreen {
    pub(super) fn draw_burrow(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        let southern = settings.zone.as_deref().is_some_and(burrow::is_southern);
        if let Some((burrow, tally)) = &mut self.trial {
            burrow.plant(tally, &status.clock, southern);
            burrow.remember(tally, &status.clock, southern);
        }
        let (burrow, tally) = self.trial.clone().unwrap_or_else(|| (settings.burrow.clone(), self.tally.clone()));
        let burrow = &burrow;
        // What is tried out can be bought too.
        let is_peek = self.peeking && self.trial.is_none();
        // Whoever looks in finds it, and can then look around.
        let room = match self.room {
            Some(room) if Room::is_dug(&tally) => room,
            _ => *self.room.insert(burrow::whereabouts(burrow, &tally, &status.clock)),
        };
        let now = (burrow.clone(), tally.clone(), burrow::day(&status.clock), status.clock.hour, room, c.size().0, southern);
        if self.scene.as_ref().is_none_or(|(then, _)| *then != now) {
            let picture = burrow::picture(burrow, &tally, &status.clock, room, southern, c.size().0 as usize);
            self.scene = Some((now, picture));
        }
        let Some((_, picture)) = &self.scene else { return };
        // What reaches up behind the title is on top of the rest.
        let roof = burrow::ROOF as f32 * w / 1264.0;
        let high = picture.height as f32 / c.scale() - roof;
        // The sky goes up behind the title. Below the burrow all is earth.
        let top = 130.0;
        let (sky, earth, light) = (picture.gray[picture.width as usize / 2], BLACK, WHITE);
        c.fill(Rect::new(0.0, 0.0, w, top), sky);
        c.fill(Rect::new(0.0, top + high - 2.0, w, h), earth);
        c.place(picture, 0.0, top - roof);
        // Behind everything else that can be tapped.
        self.touch.push((Rect::new(0.0, 212.0, w, h - 212.0), Action::Words));
        let on_earth = |t: Type<'static>| Type { gray: light, ..t };
        let mut y = top + high - 36.0;
        if Room::is_dug(&tally) {
            let is_first = room == Room::First;
            let (x, tip) = if is_first { (w - 60.0, 10.0) } else { (60.0, -10.0) };
            c.lines(&[(x - tip, y - 30.0), (x + tip, y - 12.0), (x - tip, y + 6.0)], 4.0, light);
            self.touch.push((Rect::new(if is_first { w - 200.0 } else { 0.0 }, 212.0, 200.0, h - 212.0), Action::OtherRoom));
        }
        let points = burrow.points(&tally);
        let is_full = burrow.next().is_some_and(|(_, price)| price <= points);
        if room == Room::First {
            let part = |x: f32| x * w / 1264.0;
            if is_full && !is_peek {
                self.touch.push((Rect::new(part(420.0), top + high - part(543.0), part(210.0), part(190.0)), Action::Gift));
            }
            self.touch.push((Rect::new(part(880.0), top + part(200.0), part(220.0), part(200.0)), Action::Mailbox));
            self.touch.push((Rect::new(part(740.0), top + part(770.0), part(180.0), part(190.0)), Action::Egg));
        }
        if self.trial.is_some() {
            for (n, icon) in [icons::clock, icons::calendar].into_iter().enumerate() {
                let x = w / 2.0 + if n == 0 { -70.0 } else { 70.0 };
                c.panel(Rect::new(x - 48.0, 110.0, 96.0, 96.0), 48.0, 3.0, BLACK, WHITE);
                icon(c, x, 158.0, BLACK);
                self.touch.push((Rect::new(x - 68.0, 97.0, 136.0, 115.0), [Action::TryVisit, Action::TryBook][n]));
            }
        }
        // The first time it has to be said.
        let is_first_time = is_full && burrow.spent == 0 && !is_peek;
        if !self.words && tally.finished > 0 && !is_first_time {
            return;
        }
        let books = |n: usize| if n == 1 { "1 book".to_string() } else { format!("{n} books") };
        let finished = match (tally.finished, tally.this_year) {
            (0, _) => "Each book you finish gets added to the burrow.".into(),
            (all, year) if all == year || year == 0 => format!("{} finished", books(all)),
            (all, year) => format!("{} finished, {year} this year", books(all)),
        };
        let line = wishes(burrow, points, is_peek);
        c.text(w / 2.0, y, &finished, on_earth(bold(38.0)), Align::Center);
        y += 58.0;
        c.text(w / 2.0, y, &line, on_earth(plain(33.0)), Align::Center);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_tree_and_controls_keep_their_contrast_in_dark_mode() {
        let mut screen = super::SettingsScreen::burrow();
        screen.tally.finished = 40;
        let mut settings = super::Settings::default();
        settings.burrow.planted = Some((1, 5));
        let clock = crate::Clock { year: 2027, month: 6, day: 11, hour: 12, minute: 0 };
        let status = super::Status { clock, ..Default::default() };
        let mut c = super::Canvas::new(1264, 1680, 300);
        screen.draw(&mut c, &settings, &status);
        let header = c.gray[..212 * 1264].to_vec();
        c.dark = true;
        screen.draw(&mut c, &settings, &status);
        assert!(header.iter().zip(&c.gray).all(|(day, dark)| *day == 255 - *dark));
    }

    #[test]
    fn the_words_are_about_the_parcel_it_opens() {
        let tally = |finished| crate::burrow::Tally { finished, ..Default::default() };
        let mut burrow = crate::burrow::Burrow::default();
        burrow.visit(&tally(9));
        assert_eq!(super::wishes(&burrow, burrow.points(&tally(9)), false), "Enough for a knitting set. Tap the jar to buy it.");
        assert!(burrow.give(&tally(9)));
        burrow.come_by();
        burrow.visit(&tally(9));
        assert_eq!(super::wishes(&burrow, burrow.points(&tally(9)), false), "Just arrived: a knitting set. Tap the jar to buy a fern next.");
        assert!(burrow.give(&tally(9)));
        assert_eq!(super::wishes(&burrow, burrow.points(&tally(9)), false), "Just arrived: a knitting set. On its way: a fern");
    }
}
