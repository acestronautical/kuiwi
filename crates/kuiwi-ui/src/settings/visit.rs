//! The burrow screen, its touch targets and parcel messages.

use super::{Action, SettingsScreen};
use crate::burrow::{self, Room};
use crate::canvas::{Align, BLACK, Canvas, Rect, Type, WHITE, bold, plain};
use crate::state::Settings;
use crate::{Status, icons};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Caption {
    Activity,
    Savings,
    Stats,
}

fn page_stats(burrow: &burrow::Burrow, today: i64) -> String {
    let pages = burrow.pages_read;
    let total = if pages == 1 { "1 page tracked".into() } else { format!("{pages} pages tracked") };
    match burrow.first_page_day {
        Some(first) if first <= today => {
            let average = pages as f64 / (today - first + 1) as f64;
            format!("{total}, {average:.1} per day")
        }
        _ => total,
    }
}

fn wishes(burrow: &burrow::Burrow, progress: bool) -> Option<String> {
    if let Some(parcel) = burrow.coming() {
        return Some(format!("On its way: {}.", parcel.name.to_lowercase()));
    }
    let (next, price) = burrow.next()?;
    let wish = next.name.to_lowercase();
    let coins = burrow.balance();
    if progress && coins >= price {
        Some(format!("{}: {price} coins. In the jar: {coins}.", next.name))
    } else if progress {
        Some(format!("Saving for {wish}: {coins} of {price} coins."))
    } else if burrow.is_unpacking() {
        None
    } else if coins >= price {
        Some(format!("Kiwi has enough for {wish}."))
    } else if burrow.saving_from == Some(burrow.earned) {
        Some(format!("Kiwi is saving up for {wish}."))
    } else {
        None
    }
}

impl SettingsScreen {
    pub(super) fn toggle_caption(&mut self, caption: Caption) {
        self.words = (self.words != Some(caption)).then_some(caption);
    }

    pub(crate) fn follow_book(&mut self, burrow: &burrow::Burrow, cover: impl FnOnce(usize, bool) -> Option<burrow::Design>) {
        let reading = burrow.reading_book.filter(|&(n, _)| n < self.tally.finished && self.trial.is_none());
        if self.jacket.as_ref().map(|(key, _)| *key) != reading {
            self.jacket = reading.map(|(n, since)| ((n, since), burrow::edition(n, since, |lettering| cover(n, lettering))));
            self.scene = None;
        }
    }

    pub(super) fn draw_burrow(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        let southern = settings.zone.as_deref().is_some_and(burrow::is_southern);
        if let Some((burrow, tally)) = &mut self.trial {
            burrow.plant(tally, &status.clock, southern);
            burrow.remember(tally, &status.clock, southern);
        }
        let (burrow, tally) = self.trial.clone().unwrap_or_else(|| (settings.burrow.clone(), self.tally.clone()));
        let burrow = &burrow;
        // Whoever looks in finds it, and can then look around.
        let room = match self.room {
            Some(room) if Room::is_dug(&tally) => room,
            _ => *self.room.insert(burrow::whereabouts(burrow, &tally, &status.clock)),
        };
        // Leave space below the room for the second line of the activity caption.
        let available = h - 76.0;
        let fit = burrow::WIDE as f32 * ((available - 130.0) / burrow::HIGH as f32).min(available / (burrow::HIGH + burrow::ROOF) as f32);
        let width = c.size().0.min((fit * c.scale()) as u32).max(1);
        let minute = status.clock.hour * 60 + status.clock.minute;
        let now = (burrow.clone(), tally.clone(), burrow::day(&status.clock), minute, room, width, southern);
        if self.scene.as_ref().is_none_or(|(then, _)| *then != now) {
            let jacket = self.jacket.as_ref().map(|(_, jacket)| jacket);
            let picture = burrow::with_cover(burrow, &tally, &status.clock, room, southern, width as usize, jacket);
            self.scene = Some((now, picture));
        }
        let Some((_, picture)) = &self.scene else { return };
        // What reaches up behind the title is on top of the rest.
        let wide = picture.width as f32 / c.scale();
        let left = (w - wide) / 2.0;
        let part = |x: f32| x * wide / burrow::WIDE as f32;
        let roof = part(burrow::ROOF as f32);
        let top = 130.0_f32.max(roof);
        let high = picture.height as f32 / c.scale() - roof;
        // The sky goes up behind the title. Below the burrow all is earth.
        let (sky, earth, light) = (picture.gray[picture.width as usize / 2], BLACK, WHITE);
        c.fill(Rect::new(0.0, 0.0, w, top), sky);
        c.fill(Rect::new(0.0, top + high - 2.0, w, h), earth);
        c.place(picture, left, top - roof);
        // Continue the silhouette to either side without stretching grass into stripes.
        let stride = c.size().0 as usize;
        if width < c.size().0 {
            let start = (left * c.scale()).round() as usize;
            let end = start + width as usize;
            let first = ((top - roof) * c.scale()).round() as usize;
            let horizon = (part(400.0) * c.scale()).round() as usize;
            let mut ground = [sky; 2];
            for (i, row) in c.gray.chunks_exact_mut(stride).skip(first).take(picture.height as usize).enumerate() {
                if i >= horizon {
                    for (shade, pixel) in ground.iter_mut().zip([row[start], row[end - 1]]) {
                        if pixel < 85 {
                            *shade = earth;
                        } else if *shade == sky && pixel.abs_diff(sky) >= 34 {
                            *shade = pixel;
                        }
                    }
                }
                row[..start].fill(ground[0]);
                row[end..].fill(ground[1]);
            }
        }
        // Behind everything else that can be tapped.
        self.touch.push((Rect::new(0.0, 212.0, w, h - 212.0), Action::Words));
        let on_earth = |t: Type<'static>| Type { gray: light, ..t };
        let mut y = top + high - (part(75.0) - 40.0).clamp(0.0, 36.0);
        if Room::is_dug(&tally) {
            let is_first = room == Room::First;
            let (x, tip) = if is_first { (w - 60.0, 10.0) } else { (60.0, -10.0) };
            c.lines(&[(x - tip, y - 30.0), (x + tip, y - 12.0), (x - tip, y + 6.0)], 4.0, light);
            self.touch.push((Rect::new(if is_first { w - 200.0 } else { 0.0 }, 212.0, 200.0, h - 212.0), Action::OtherRoom));
        }
        if room == Room::First {
            let area = |x, y, width, height| Rect::new(left + part(x), top + part(y), part(width), part(height));
            if burrow.next().is_some() {
                let note = burrow.wish_note().is_some();
                if note {
                    self.touch.push((area(560.0, 814.0, 105.0, 170.0), Action::Savings));
                }
                self.touch.push((area(420.0, 794.0, if note { 140.0 } else { 210.0 }, 190.0), Action::Savings));
            }
            self.touch.push((area(880.0, 200.0, 220.0, 200.0), Action::Mailbox));
            self.touch.push((area(740.0, 770.0, 180.0, 190.0), Action::Egg));
        }
        if self.trial.is_some() {
            for (n, icon) in [icons::clock, icons::calendar].into_iter().enumerate() {
                let x = w / 2.0 + if n == 0 { -70.0 } else { 70.0 };
                c.panel(Rect::new(x - 48.0, 110.0, 96.0, 96.0), 48.0, 3.0, BLACK, WHITE);
                icon(c, x, 158.0, BLACK);
                self.touch.push((Rect::new(x - 68.0, 97.0, 136.0, 115.0), [Action::TryVisit, Action::TryBook][n]));
            }
        }
        let mut line = |text: &str, mut style: Type<'static>| {
            let available = w - if Room::is_dug(&tally) { 180.0 } else { 64.0 };
            let width = c.text_width(text, style);
            if width > available {
                style.size *= available / width;
            }
            c.text(w / 2.0, y, text, on_earth(style), Align::Center);
            y += 54.0;
        };
        if self.words == Some(Caption::Stats) {
            line(&page_stats(&settings.burrow, burrow::day(&status.clock)), bold(38.0));
            line(&format!("Books finished: {} this week, {} this month", self.tally.this_week, self.tally.this_month), plain(33.0));
            return;
        }
        if self.words == Some(Caption::Activity) {
            line(burrow::observation(burrow, &tally, &status.clock, room, southern), bold(38.0));
        } else if room == Room::First && let Some(text) = wishes(burrow, self.words == Some(Caption::Savings)) {
            line(&text, plain(33.0));
        }
        if self.words != Some(Caption::Activity) {
            return;
        }
        let books = |n: usize| if n == 1 { "1 book".to_string() } else { format!("{n} books") };
        let finished = match (tally.finished, tally.this_year) {
            (0, _) => "Each book you finish gets added to the burrow.".into(),
            (all, year) if all == year || year == 0 => format!("{} finished", books(all)),
            (all, year) => format!("{} finished, {year} this year", books(all)),
        };
        line(&finished, plain(33.0));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_reread_can_change_the_binding_but_a_redraw_cannot() {
        use crate::burrow::{Burrow, Design};
        let mut screen = super::SettingsScreen::burrow();
        screen.tally.finished = 4;
        let mut kiwi = Burrow::default();
        let mut counts = [0; 3];
        for since in (1..6001).step_by(6) {
            kiwi.reading_book = Some((2, since));
            kiwi.earned = since;
            screen.follow_book(&kiwi, |_, lettering| {
                let page = kuiwi_book::Page { width: 1, height: 1, gray: vec![128], cover: true };
                Some(if lettering { Design::Lettering(page) } else { Design::Art(page) })
            });
            kiwi.earned += 5;
            screen.follow_book(&kiwi, |_, _| panic!("still reading the same edition"));
            match &screen.jacket.as_ref().unwrap().1.design {
                Design::Plain | Design::Tooled(_) => counts[0] += 1,
                Design::Art(_) => counts[1] += 1,
                Design::Lettering(_) => counts[2] += 1,
            }
        }
        assert!((450..550).contains(&counts[0]) && (150..250).contains(&counts[1]) && (250..350).contains(&counts[2]), "{counts:?}");
    }

    #[test]
    fn a_quiet_visit_has_separate_taps_for_kiwi_and_the_jar() {
        let mut screen = super::SettingsScreen::burrow();
        let mut settings = super::Settings::default();
        screen.tally.finished = 1;
        settings.burrow.visit(&screen.tally);
        settings.burrow.come_by();
        settings.burrow.visit(&screen.tally);
        let before = settings.burrow.clone();
        let mut canvas = super::Canvas::new(1264, 1680, 300);
        let status = super::Status::default();
        screen.draw(&mut canvas, &settings, &status);
        let quiet = canvas.gray.clone();
        let mut tap = |x, y| {
            screen.input(&canvas, &mut settings, crate::Input::Tap { x, y });
            screen.draw(&mut canvas, &settings, &status);
            canvas.gray.clone()
        };
        let activity = tap(630.0, 1200.0);
        assert_ne!(activity, quiet);
        assert_eq!(tap(630.0, 1200.0), quiet);
        let stats = tap(630.0, 1200.0);
        assert!(stats != quiet && stats != activity);
        assert_eq!(tap(630.0, 1200.0), quiet);
        let savings = tap(495.0, 984.0);
        assert_ne!(savings, quiet);
        assert_ne!(savings, activity);
        assert_eq!(tap(495.0, 984.0), quiet);
        assert_eq!(settings.burrow, before);
    }

    #[test]
    fn page_averages_include_today_and_days_without_reading() {
        let mut b = crate::burrow::Burrow::default();
        b.carry_savings(20);
        assert_eq!(super::page_stats(&b, 100), "0 pages tracked");
        b.first_page_day = Some(100);
        b.read_pages(25);
        assert_eq!(super::page_stats(&b, 100), "25 pages tracked, 25.0 per day");
        assert_eq!(super::page_stats(&b, 102), "25 pages tracked, 8.3 per day");
    }

    #[test]
    fn checking_the_wish_never_spends_the_full_jar() {
        for (w, h, dpi) in [(600, 800, 200), (800, 600, 200), (1264, 1680, 300), (1680, 1264, 300), (1860, 2480, 300)] {
            let mut screen = super::SettingsScreen::burrow();
            let mut settings = super::Settings::default();
            settings.burrow.wish = Some(("nest".into(), 120));
            settings.burrow.coins = Some(121);
            let mut canvas = super::Canvas::new(w, h, dpi);
            screen.draw(&mut canvas, &settings, &super::Status::default());
            let picture = &screen.scene.as_ref().unwrap().1;
            let scale = picture.width as f32 / 1264.0;
            let left = (w - picture.width) as f32 / 2.0;
            let top = (130.0 * canvas.scale()).max(crate::burrow::ROOF as f32 * scale);
            let bottom = top + picture.height as f32 - crate::burrow::ROOF as f32 * scale;
            assert!(bottom + 30.0 * canvas.scale() <= h as f32, "{w}x{h}: burrow ends at {bottom}");
            let tap = |x: f32, y: f32| crate::Input::Tap { x: left + x * scale, y: top + y * scale };
            let note = tap(599.0, 940.0);
            let jar = tap(505.0, 866.0);
            screen.input(&canvas, &mut settings, note);
            assert!(screen.words == Some(super::Caption::Savings));
            assert_eq!(settings.burrow.balance(), 121);
            assert_eq!(super::wishes(&settings.burrow, true).as_deref(), Some("A soft nest: 120 coins. In the jar: 121."));
            screen.input(&canvas, &mut settings, jar);
            assert!(screen.words.is_none());
            assert_eq!(settings.burrow.balance(), 121);
            assert!(settings.burrow.ordered.is_none());
        }
    }

    #[test]
    fn landscape_visit_has_room_for_both_caption_lines() {
        let mut screen = super::SettingsScreen::burrow();
        let mut canvas = super::Canvas::new(800, 600, 200);
        let settings = super::Settings::default();
        let status = super::Status::default();
        screen.draw(&mut canvas, &settings, &status);
        let quiet = canvas.gray.clone();
        screen.words = Some(super::Caption::Activity);
        screen.draw(&mut canvas, &settings, &status);
        let changed = |rows: std::ops::Range<usize>| {
            let pixels = rows.start * 800..rows.end * 800;
            canvas.gray[pixels.clone()] != quiet[pixels]
        };
        assert!(changed(520..555));
        assert!(changed(555..595));
        assert!(!changed(595..600));
    }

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
    fn the_jar_speaks_at_milestones_and_on_request() {
        let tally = |finished| crate::burrow::Tally { finished, ..Default::default() };
        let mut burrow = crate::burrow::Burrow::default();
        let words = |b: &crate::burrow::Burrow| super::wishes(b, false);
        burrow.read_pages(250);
        burrow.visit(&tally(1));
        assert_eq!(words(&burrow).as_deref(), Some("Kiwi is saving up for a knitting set."));
        burrow.come_by();
        burrow.visit(&tally(1));
        assert_eq!(words(&burrow), None);
        assert_eq!(super::wishes(&burrow, true).as_deref(), Some("Saving for a knitting set: 10 of 20 coins."));
        burrow.read_pages(2000);
        burrow.visit(&tally(9));
        assert_eq!(words(&burrow).as_deref(), Some("On its way: a knitting set."));
        burrow.come_by();
        burrow.visit(&tally(9));
        assert_eq!(words(&burrow), None);
        burrow.come_by();
        burrow.visit(&tally(9));
        assert_eq!(words(&burrow).as_deref(), Some("On its way: a fern."));
    }
}
