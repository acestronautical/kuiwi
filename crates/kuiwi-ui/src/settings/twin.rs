//! Another reader with Kuiwi: what to have in common, and how that goes.

use std::collections::BTreeSet;

use super::{Action, Page, Row, SettingsScreen, Value, Wish, gigabytes};
use crate::canvas::{Align, BLACK, Canvas, LIGHT, Rect, WHITE, bold, plain};
use crate::state::Settings;
use crate::{Share, Stays, Twin, widgets};

/// What someone does with the other reader.
#[derive(Default)]
pub struct Visit {
    /// As the host says.
    pub twin: Twin,
    /// It belongs to the same person.
    mine: bool,
    /// Books that come along, once they are on the screen.
    ticks: Option<BTreeSet<usize>>,
    /// Only those with these words.
    search: String,
}

/// As someone would say it.
fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 { gigabytes(bytes) } else { format!("{} MB", bytes.div_ceil(1_000_000)) }
}

fn books(n: usize) -> String {
    format!("{n} {}", if n == 1 { "book" } else { "books" })
}

impl SettingsScreen {
    pub fn is_twin(&self) -> bool {
        matches!(self.page(), Page::Twin | Page::TwinSearch)
    }

    pub(super) fn twin_title(&self) -> &'static str {
        if self.visit.mine { "Sync two readers" } else { "Browse another Kuiwi" }
    }

    /// What is on, in order.
    fn shares(settings: &Settings) -> Vec<Share> {
        Share::ALL.into_iter().filter(|share| settings.shared.contains(share)).collect()
    }

    pub(super) fn share_rows(settings: &Settings) -> Vec<Row> {
        let about = |share| match share {
            Share::Books => "Those that only one of them has",
            Share::Progress => "Also bookmarks, covers and your reading list",
            Share::Fonts | Share::Dictionaries => "Those you have added",
            Share::Reading => "Text, themes and how pages look",
            Share::SignIns => "Calibre, cloud drive, book server and sync",
            Share::Kiwi => "One for both",
        };
        Share::ALL.into_iter().map(|share| Row::switch(share.name(), about(share), settings.shared.contains(&share), Action::Share(share))).collect()
    }

    pub(super) fn draw_shares(&mut self, c: &mut Canvas, settings: &Settings) {
        let (w, h) = (c.width(), c.height());
        let text = "Open this page on both readers, and tap Start on both. Only what is on in both is synced.";
        c.paragraph(65.0, h - 226.0, w - 130.0, 42.0, 2, text, plain(30.0), None);
        if !Self::shares(settings).is_empty() {
            let place = widgets::pill(c, 65.0, h - 128.0, 60.0, "Start", None, true, true);
            self.touch.push((place, Action::StartTwin(true)));
        }
    }

    /// Books on the other reader that have the words someone looks for.
    fn found(&self) -> Vec<usize> {
        let Twin::Pick { books, .. } = &self.visit.twin else { return Vec::new() };
        let words: Vec<String> = self.visit.search.to_lowercase().split_whitespace().map(Into::into).collect();
        let has = |text: &str| words.iter().all(|word| text.contains(word.as_str()));
        books.iter().enumerate().filter(|(_, book)| has(&format!("{} {}", book.title, book.author).to_lowercase())).map(|(n, _)| n).collect()
    }

    pub(super) fn twin_rows(&mut self) -> Vec<Row> {
        let Twin::Pick { books, .. } = &self.visit.twin else {
            self.visit.ticks = None;
            return Vec::new();
        };
        if self.visit.ticks.is_none() {
            self.visit.ticks = Some(books.iter().enumerate().filter(|(_, book)| book.ticked).map(|(n, _)| n).collect());
        }
        let ticks = self.visit.ticks.clone().unwrap_or_default();
        let row = |n: usize| {
            let book = &books[n];
            let about = if book.author.is_empty() { size(book.size) } else { format!("{}, {}", book.author, size(book.size)) };
            Row { detail: about.into(), value: Value::Switch(ticks.contains(&n)), ..Row::more(&book.title, "", "", Action::Tick(n)) }
        };
        self.found().into_iter().map(row).collect()
    }

    pub(super) fn twin_act(&mut self, settings: &mut Settings, action: Action) -> Wish {
        match action {
            Action::Share(share) => {
                let on = &mut settings.shared;
                if on.contains(&share) {
                    on.retain(|other| *other != share && (share, *other) != (Share::Progress, Share::Kiwi));
                } else {
                    on.push(share);
                    if share == Share::Kiwi && !on.contains(&Share::Progress) {
                        on.push(Share::Progress);
                    }
                }
            }
            Action::StartTwin(mine) => {
                self.visit = Visit { mine, ..Visit::default() };
                if self.page() != Page::Twin {
                    self.open(Page::Twin);
                }
                return Wish::StartTwin(mine.then(|| Self::shares(settings)));
            }
            Action::AgreeTwin => return Wish::AgreeTwin,
            Action::LetBrowse => return Wish::LetBrowse,
            Action::Stays(stays) => return Wish::ChooseKiwi(stays),
            Action::Tick(n) => {
                let ticks = self.visit.ticks.get_or_insert_default();
                if !ticks.remove(&n) {
                    ticks.insert(n);
                }
            }
            Action::TickAll(on) => {
                let found = self.found();
                let ticks = self.visit.ticks.get_or_insert_default();
                for n in found {
                    if on { ticks.insert(n) } else { ticks.remove(&n) };
                }
            }
            Action::TwinSearch => {
                self.start_typing(Page::TwinSearch);
                self.typed.clone_from(&self.visit.search);
            }
            Action::TakeTicked => return Wish::PickTwin(self.visit.ticks.take().unwrap_or_default().into_iter().collect()),
            _ => {}
        }
        Wish::Redraw
    }

    pub(super) fn search_twin(&mut self) {
        self.visit.search = std::mem::take(&mut self.typed).trim().into();
        self.pages.pop();
        self.list.top = 0;
    }

    /// How many books come along, and whether they fit, under the list of them.
    fn draw_picked(&mut self, c: &mut Canvas) {
        let Twin::Pick { books: all, room, .. } = &self.visit.twin else { return };
        let (w, h) = (c.width(), c.height());
        let ticks = self.visit.ticks.clone().unwrap_or_default();
        let needed: u64 = ticks.iter().filter_map(|n| all.get(*n)).map(|book| book.size).sum();
        let fits = needed <= *room;
        let found = self.found();
        c.fill(Rect::new(0.0, h - 230.0, w, 3.0), BLACK);
        let says = match (ticks.len(), fits) {
            (0, _) => format!("{} that you do not have. There is room for {}.", books(all.len()), size(*room)),
            (n, true) => format!("{}, {}. There is room for {}.", books(n), size(needed), size(*room)),
            (n, false) => format!("{} are too large by {}. Take some out.", books(n), size(needed - room)),
        };
        let says = c.fit(&says, plain(31.0), w - 130.0);
        c.text(65.0, h - 176.0, &says, plain(31.0), Align::Left);
        let every = !found.is_empty() && found.iter().all(|n| ticks.contains(n));
        let copy = match ticks.len() {
            0 => "Copy none".to_string(),
            n => format!("Copy {n}"),
        };
        let find = if self.visit.search.is_empty() { "Find".to_string() } else { format!("“{}”", c.fit(&self.visit.search, plain(33.0), 220.0)) };
        let mut x = 65.0;
        for (name, on, action) in [(copy.as_str(), fits, Action::TakeTicked), (if every { "None" } else { "All" }, false, Action::TickAll(!every)), (find.as_str(), false, Action::TwinSearch)] {
            let enabled = on || action != Action::TakeTicked;
            let place = widgets::pill(c, x, h - 140.0, 44.0, name, None, on, enabled);
            x = place.x + place.w + 30.0;
            if enabled {
                self.touch.push((place, action));
            }
        }
    }

    pub(super) fn draw_twin(&mut self, c: &mut Canvas) {
        let w = c.width();
        let twin = self.visit.twin.clone();
        let say = |c: &mut Canvas, title: &str, text: &str| {
            let (lines, _) = c.paragraph(65.0, 320.0, w - 130.0, 56.0, 3, title, bold(44.0), None);
            let below = 320.0 + lines as f32 * 56.0 + 18.0;
            let (lines, _) = c.paragraph(65.0, below, w - 130.0, 50.0, 8, text, plain(33.0), None);
            below + lines as f32 * 50.0
        };
        let mut button = |c: &mut Canvas, y: f32, name: &str, on: bool, action: Action| {
            let place = widgets::pill(c, 65.0, y, 50.0, name, None, on, true);
            self.touch.push((place, action));
            place.y + place.h + 30.0
        };
        match twin {
            Twin::Pick { .. } => self.draw_picked(c),
            Twin::Off => {
                let y = say(c, "Not connected", "Both readers need this page open, on the same Wi-Fi.");
                button(c, y, "Start", true, Action::StartTwin(self.visit.mine));
            }
            Twin::Failed(why) => {
                let y = say(c, "That did not work", &why);
                button(c, y, "Try Again", true, Action::StartTwin(self.visit.mine));
            }
            Twin::Looking => {
                let text = if self.visit.mine {
                    "On the other reader, open Settings, Sync, Sync two readers, and tap Start. Both have to be on the same Wi-Fi. A phone’s hotspot does too."
                } else {
                    "On the other reader, open Settings, Add books, Browse another Kuiwi, and turn on Let others browse this one. Or look at each other’s, with Look at another reader on both. Both have to be on the same Wi-Fi. A phone’s hotspot does too."
                };
                say(c, "Looking for the other reader…", text);
            }
            Twin::Compare { name, sentence, .. } => {
                let y = say(c, &format!("Does the other {name} say the same?"), "If it says something else, someone else may be in between. Then close this page on both.");
                let middle = sentence.match_indices(' ').nth(1).map_or(sentence.len(), |(at, _)| at);
                for (line, y) in [(&sentence[..middle], y + 110.0), (sentence[middle..].trim_start(), y + 205.0)] {
                    c.text(w / 2.0, y, line, bold(80.0), Align::Center);
                }
                button(c, y + 290.0, "It Is the Same", true, Action::AgreeTwin);
            }
            Twin::Waiting { name } => {
                say(c, &format!("Waiting for the other {name}"), "It may be asking something.");
            }
            Twin::Kiwis { name, own, other } => {
                let text = format!("Each reader has a Kiwi with its own things. Only one can live on both, and the other one moves out. Pages you have read count for the one that stays.\nHere: {own}.\nOn the other {name}: {other}.\nChoose the same one on both readers.");
                let mut y = say(c, "Which Kiwi stays?", &text);
                for (name, stays) in [("The One Here", Stays::Own), ("The Other One", Stays::Other), ("Keep Both as They Are", Stays::Both)] {
                    y = button(c, y, name, false, Action::Stays(stays));
                }
            }
            Twin::Working { what, percent, left, .. } => {
                let time = match left {
                    Some(1) => "About a minute left. ".into(),
                    Some(minutes) => format!("About {minutes} minutes left. "),
                    None => String::new(),
                };
                let what = c.fit(&what, bold(34.0), w - 130.0);
                c.text(65.0, 330.0, &what, bold(34.0), Align::Left);
                let bar = Rect::new(65.0, 370.0, w - 130.0, 24.0);
                c.panel(bar, 12.0, 3.0, BLACK, WHITE);
                let full = bar.w * f32::from(percent) / 100.0;
                if full >= 24.0 {
                    c.panel(Rect::new(bar.x, bar.y, full, bar.h), 12.0, 3.0, BLACK, BLACK);
                }
                let text = format!("{time}Keep this page open. What is here already stays if you stop, and the rest comes the next time.");
                c.paragraph(65.0, 460.0, w - 130.0, 46.0, 4, &text, plain(31.0), None);
            }
            Twin::Done { lines } => {
                c.text(65.0, 320.0, "Done", bold(44.0), Align::Left);
                let mut y = 410.0;
                for (what, more) in lines {
                    if y > c.height() - 120.0 {
                        break;
                    }
                    c.fill(Rect::new(65.0, y - 50.0, w - 130.0, 2.0), LIGHT);
                    let (count, _) = c.paragraph(65.0, y, w - 130.0, 46.0, 2, &what, bold(33.0), None);
                    y += count as f32 * 46.0;
                    if !more.is_empty() {
                        let (count, _) = c.paragraph(65.0, y, w - 130.0, 42.0, 4, &more, plain(30.0), None);
                        y += count as f32 * 42.0;
                    }
                    y += 34.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OnOffer, Status};

    #[test]
    fn someone_finds_and_ticks_books_of_a_friend() {
        let mut c = Canvas::new(1264, 1680, 300);
        let (mut screen, mut settings) = (SettingsScreen::new(), Settings::default());
        assert_eq!(screen.twin_act(&mut settings, Action::StartTwin(false)), Wish::StartTwin(None));
        let book = |title: &str, size| OnOffer { title: title.into(), author: "Ann".into(), size, ticked: false };
        screen.visit.twin = Twin::Pick { name: "Kobo".into(), books: vec![book("Egg", 10), book("Nest", 20), book("The egg again", 500)], room: 100 };
        screen.draw(&mut c, &settings, &Status::default());
        screen.visit.search = "EGG".into();
        screen.twin_act(&mut settings, Action::TickAll(true));
        screen.draw(&mut c, &settings, &Status::default());
        let can_take = |screen: &SettingsScreen| screen.touch.iter().any(|(_, action)| *action == Action::TakeTicked);
        assert!(!can_take(&screen), "they do not fit");
        screen.twin_act(&mut settings, Action::Tick(2));
        screen.draw(&mut c, &settings, &Status::default());
        assert!(can_take(&screen));
        assert_eq!(screen.twin_act(&mut settings, Action::TakeTicked), Wish::PickTwin(vec![0]));
    }

    #[test]
    fn only_books_are_shared_at_first_and_the_kiwi_needs_what_was_read() {
        let (mut screen, mut settings) = (SettingsScreen::new(), Settings::default());
        assert_eq!(SettingsScreen::shares(&settings), [Share::Books]);
        screen.twin_act(&mut settings, Action::Share(Share::Kiwi));
        assert_eq!(SettingsScreen::shares(&settings), [Share::Books, Share::Progress, Share::Kiwi]);
        screen.twin_act(&mut settings, Action::Share(Share::Progress));
        assert_eq!(SettingsScreen::shares(&settings), [Share::Books]);
    }
}
