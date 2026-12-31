//! Reading progress, phone transfers and Calibre connection screens.

use super::{Action, SettingsScreen};
use crate::canvas::{Align, BLACK, Canvas, LIGHT, Rect, WHITE, bold, plain};
use crate::{Arrival, Calibre, Receiving, Syncing, icons, widgets};

impl SettingsScreen {
    /// How it is going, and what it does.
    pub(super) fn draw_sync(&self, c: &mut Canvas) {
        let failed = match &self.syncing {
            Syncing::Off { failed, .. } | Syncing::On { failed, .. } => failed.clone(),
            Syncing::Busy => None,
        };
        let is_on = matches!(self.syncing, Syncing::On { .. });
        let text = failed.unwrap_or_else(|| {
            if is_on {
                "When you open a book, Kuiwi asks whether to go on where another device left off. Places are sent when you stop reading, or once Wi-Fi is on again.".into()
            } else {
                "Go on reading where you left off on another device with Kuiwi, in any format, or with KOReader, if it has the same file. The server is run by the makers of KOReader. It gets no titles, only how far you are.".into()
            }
        });
        let (w, h) = (c.width(), c.height());
        icons::info(c, 86.0, h - 193.0, BLACK);
        c.paragraph(137.0, h - 205.0, w - 200.0, 40.0, 5, &text, plain(29.0), None);
    }

    pub(super) fn draw_receive(&mut self, c: &mut Canvas) {
        let w = c.width();
        let Receiving::On { address, received, now } = &self.receiving else {
            let (title, text) = match &self.receiving {
                Receiving::Failed(why) => ("That did not work", why.as_str()),
                _ => ("Not receiving", "Files can only be sent while this page is open."),
            };
            c.text(65.0, 320.0, title, bold(44.0), Align::Left);
            let (lines, _) = c.paragraph(65.0, 392.0, w - 130.0, 50.0, 4, text, plain(33.0), None);
            let place = widgets::pill(c, 65.0, 392.0 + lines as f32 * 50.0, 44.0, "Start", None, true, true);
            self.touch.push((place, Action::Receive));
            return;
        };
        if now.is_some() || !received.is_empty() {
            self.draw_arrivals(c, address, received, now.as_ref());
            return;
        }
        c.text(w / 2.0, 310.0, "Scan this with your phone’s camera", bold(40.0), Align::Center);
        let side = 480.0;
        widgets::qr_code(c, address, Rect::new((w - side) / 2.0, 350.0, side, side));
        let shown = address.trim_start_matches("http://");
        c.text(w / 2.0, 890.0, "or open this address in a web browser:", plain(31.0), Align::Center);
        c.text(w / 2.0, 950.0, shown, bold(44.0), Align::Center);
        c.text(w / 2.0, 1010.0, "Use the same Wi-Fi, and keep this page open.", plain(29.0), Align::Center);
        let warning = "If your phone says the page is not secure, continue anyway. Files come straight here.";
        c.paragraph(105.0, 1066.0, w - 210.0, 42.0, 2, warning, plain(29.0), None);
    }

    /// The page once something has come: that first, and the code smaller below it.
    fn draw_arrivals(&self, c: &mut Canvas, address: &str, received: &[Arrival], now: Option<&(String, u8)>) {
        const ROW: f32 = 122.0;
        let (w, h) = (c.width(), c.height());
        let books = received.iter().all(|file| file.kind.is_none());
        let title = match (now, received.len()) {
            (Some(_), _) => "Receiving…".to_string(),
            (None, 1) => format!("1 {} received", if books { "book" } else { "file" }),
            (None, count) => format!("{count} {} received", if books { "books" } else { "files" }),
        };
        c.text(65.0, 320.0, &title, bold(44.0), Align::Left);
        let mut y = 370.0;
        if let Some((name, percent)) = now {
            let name = c.fit(name, bold(34.0), w - 280.0);
            c.text(65.0, y + 50.0, &name, bold(34.0), Align::Left);
            c.text(w - 65.0, y + 50.0, &format!("{percent}%"), plain(31.0), Align::Right);
            c.panel(Rect::new(65.0, y + 76.0, w - 130.0, 18.0), 9.0, 3.0, BLACK, WHITE);
            let full = (w - 130.0) * f32::from(*percent) / 100.0;
            if full >= 18.0 {
                c.panel(Rect::new(65.0, y + 76.0, full, 18.0), 9.0, 3.0, BLACK, BLACK);
            }
            y += ROW + 10.0;
        }
        let foot = h - 380.0;
        let room = ((foot - 20.0 - y) / ROW).max(1.0) as usize;
        // The last line says how many more there are.
        let shown = if received.len() > room { room - 1 } else { received.len() };
        for file in received.iter().rev().take(shown) {
            c.fill(Rect::new(65.0, y, w - 130.0, 2.0), LIGHT);
            let name = c.fit(&file.name, bold(34.0), w - 130.0);
            c.text(65.0, y + 54.0, &name, bold(34.0), Align::Left);
            let about = c.fit(&file.about(), plain(29.0), w - 130.0);
            c.text(65.0, y + 96.0, &about, plain(29.0), Align::Left);
            y += ROW;
        }
        if shown < received.len() {
            c.fill(Rect::new(65.0, y, w - 130.0, 2.0), LIGHT);
            c.text(65.0, y + 54.0, &format!("And {} more", received.len() - shown), plain(31.0), Align::Left);
        }
        c.fill(Rect::new(65.0, foot, w - 130.0, 2.0), BLACK);
        widgets::qr_code(c, address, Rect::new(65.0, foot + 50.0, 270.0, 270.0));
        c.text(385.0, foot + 100.0, "Send more", bold(38.0), Align::Left);
        c.text(385.0, foot + 158.0, "Scan the code, or open this address:", plain(31.0), Align::Left);
        c.text(385.0, foot + 214.0, address.trim_start_matches("http://"), bold(36.0), Align::Left);
        c.text(385.0, foot + 290.0, "Keep this page open.", plain(29.0), Align::Left);
    }

    pub(super) fn draw_calibre(&mut self, c: &mut Canvas) {
        let w = c.width();
        let connected = matches!(self.calibre, Calibre::Connected { .. });
        let (title, text, button) = match &self.calibre {
            Calibre::Off => ("Get books over Wi-Fi", String::new(), ("Connect", true)),
            Calibre::Looking => ("Looking for Calibre…", String::new(), ("Stop", false)),
            Calibre::Connected { name, received, now } => {
                let text = match (now, received) {
                    (Some(title), _) => format!("Receiving {title}…"),
                    (None, 0) => format!("To Calibre on {name}. Send books to the device from there."),
                    (None, 1) => format!("To Calibre on {name}. 1 book received."),
                    (None, count) => format!("To Calibre on {name}. {count} books received."),
                };
                ("Connected", text, ("Disconnect", false))
            }
            Calibre::Failed(why) => ("Not connected", why.clone(), ("Try Again", true)),
        };
        c.text(65.0, 320.0, title, bold(44.0), Align::Left);
        let mut y = 392.0;
        if !text.is_empty() {
            let (lines, _) = c.paragraph(65.0, y, w - 130.0, 50.0, 6, &text, plain(33.0), None);
            y += lines as f32 * 50.0 + 10.0;
        }
        let place = widgets::pill(c, 65.0, y - 20.0, 44.0, button.0, None, true, true);
        self.touch.push((place, Action::Calibre(button.1)));
        y += 160.0;
        let steps: &[&str] = if connected {
            &["You can leave this page. The connection ends when Kuiwi sleeps."]
        } else {
            &[
                "1.  Put the computer on the same Wi-Fi as Kuiwi.",
                "2.  In Calibre, choose Connect/share, then Start wireless device connection. Leave the password empty.",
                "3.  Tap Connect here. Calibre then shows Kuiwi as a device.",
            ]
        };
        for step in steps {
            let (lines, _) = c.paragraph(65.0, y, w - 130.0, 48.0, 4, step, plain(33.0), None);
            y += lines as f32 * 48.0 + 26.0;
        }
    }
}
