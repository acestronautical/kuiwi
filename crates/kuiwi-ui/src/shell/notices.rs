//! Whole screens for when Kuiwi is not there to answer: asleep, restarting, or closed for a computer.

use super::Shell;
use crate::canvas::{Align, Canvas, Rect, WHITE, bold, plain};
use crate::kiwi::{self, Kiwi};
use crate::{Host, PowerChoice};

impl<H: Host> Shell<H> {
    /// The cover of the book being read, or a picture.
    pub fn draw_asleep(&mut self, c: &mut Canvas) {
        let settings = self.settings().clone();
        c.set_landscape(false);
        c.dark = false;
        let (w, h) = c.size();
        c.fill(Rect::new(0.0, 0.0, c.width(), c.height()), WHITE);
        let book = match &self.reader {
            Some((book, _)) => Some(book.clone()),
            None => self.library.current().map(|index| self.library.books[index].clone()),
        };
        let book = book.filter(|_| settings.cover_when_asleep);
        if let Some(cover) = book.and_then(|book| self.host.cover(&book, w, h)) {
            c.place(&cover, 0.0, 0.0);
            return;
        }
        kiwi::ASLEEP.draw(c, c.width() / 2.0, c.height() * 0.58, c.width() * 0.55);
    }

    /// What the screen shows while Kuiwi is closed for a computer, before that has the drive and after.
    pub fn draw_sharing(&mut self, c: &mut Canvas, connected: bool) {
        if connected {
            let copy = format!("Copy books to the drive called {}.", self.host.status().brand.drive());
            self.draw_notice_with(c, (kiwi::PULLING, 0.6), "Connected to your computer", [&copy, "Eject it to go back to reading."]);
        } else {
            self.draw_notice_with(c, (kiwi::PULLING, 0.6), "Connecting to your computer…", ["This takes a few seconds.", ""]);
        }
    }

    /// What the screen shows after a choice that closes Kuiwi.
    pub fn draw_leaving(&mut self, c: &mut Canvas, choice: PowerChoice) {
        if choice == PowerChoice::Stock {
            let title = format!("Opening {}’s software…", self.host.status().brand.maker());
            self.draw_notice_with(c, (kiwi::STOCK, 0.59), &title, ["This takes a minute or two.", ""]);
        } else {
            self.draw_notice(c, "Restarting…", ["This takes a minute or two.", ""]);
        }
    }

    /// While one Kuiwi makes way for another, which may be a new version.
    pub fn draw_reloading(&mut self, c: &mut Canvas, updating: bool) {
        let lines = ["This takes a few seconds.", ""];
        if updating {
            self.draw_notice_with(c, (kiwi::HATCHING, 0.62), "Updating Kuiwi…", lines);
        } else {
            self.draw_notice(c, "Reloading…", lines);
        }
    }

    /// Something to look at while Kuiwi is closed.
    fn draw_notice(&mut self, c: &mut Canvas, title: &str, lines: [&str; 2]) {
        self.draw_notice_with(c, (kiwi::READING, 0.4), title, lines);
    }

    /// Each kiwi comes with its share of the width. All stand on the same line.
    fn draw_notice_with(&mut self, c: &mut Canvas, (kiwi, wide): (Kiwi, f32), title: &str, lines: [&str; 2]) {
        c.set_landscape(false);
        c.dark = false;
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        kiwi.draw(c, w / 2.0, h * 0.24 + w * 0.4, w * wide);
        let top = h * 0.24 + w * 0.4 + 130.0;
        c.text(w / 2.0, top, title, bold(48.0), Align::Center);
        c.text(w / 2.0, top + 76.0, lines[0], plain(34.0), Align::Center);
        c.text(w / 2.0, top + 126.0, lines[1], plain(34.0), Align::Center);
        if self.settings().dark {
            c.invert(Rect::new(0.0, 0.0, w, h));
        }
    }
}
