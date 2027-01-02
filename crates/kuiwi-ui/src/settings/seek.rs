//! Finds a setting by its name, or by what else people call it.

use super::{Action, Page, Row, SettingsScreen, Value, Wish};
use crate::Status;
use crate::state::Settings;

/// Pages with settings on them, in the order of the menu.
const ALL: [Page; 13] = [
    Page::Main, Page::Wireless, Page::Reading, Page::Extras, Page::Screen, Page::Books, Page::Calibre, Page::Syncs, Page::Device, Page::Time, Page::Kiwi, Page::Help, Page::Developer,
];

/// Other words for what has this name.
const WORDS: [(&str, &str); 31] = [
    ("Wi-Fi", "internet network wireless wlan password"),
    ("Bluetooth", "headphones keyboard remote"),
    ("Airplane mode", "flight offline"),
    ("Automatic airplane mode", "flight offline battery"),
    ("Page refresh", "ghosting flash flicker traces"),
    ("Page-turn buttons", "swap keys direction"),
    ("Show time left in chapter", "speed minutes progress"),
    ("Highlights and bookmarks", "notes annotations mark underline"),
    ("More font sizes", "text smaller larger bigger"),
    ("Fonts", "typeface text letters download"),
    ("Dictionaries", "words lookup translate language download"),
    ("Reading list", "history finished goodreads stats"),
    ("Show book cover while asleep", "screensaver lock screen wallpaper picture"),
    ("Appearance", "dark mode night black white invert theme"),
    ("Brightness", "light lamp backlight frontlight"),
    ("Brightness and warmth", "light lamp backlight frontlight blue amber night"),
    ("Warmth schedule", "night blue light amber evening"),
    ("Rotation lock", "orientation turn upside down landscape"),
    ("Send from phone", "upload transfer computer files import"),
    ("Calibre", "computer library transfer import"),
    ("Book server", "opds calibre-web kavita komga import"),
    ("Cloud drive", "nextcloud webdav import"),
    ("Project Gutenberg", "free classics download import"),
    ("Browse another Kuiwi", "friend share swap borrow reader import"),
    ("Sync two readers", "copy transfer second kindle kobo device share"),
    ("Sync your place", "account progress koreader"),
    ("Date and time", "clock zone hour"),
    ("Sleep timer", "standby screen off minutes power"),
    ("Let Kuiwi check for updates", "upgrade version new"),
    ("About Kuiwi", "update upgrade version license"),
    ("Restart", "reboot power off"),
];

impl SettingsScreen {
    /// Everything that has the words someone looks for, and the page it is on. What opens something does so, and a switch only shows
    /// where it is, so that nobody turns off something by looking for it.
    pub(super) fn found_rows(&mut self, settings: &Settings, status: &Status) -> Vec<Row> {
        let wanted: Vec<String> = self.sought.to_lowercase().split_whitespace().map(Into::into).collect();
        let mut found: Vec<(bool, Row)> = Vec::new();
        for page in ALL {
            self.pages.push(page);
            let rows = self.rows(settings, status);
            self.pages.pop();
            for row in rows {
                let others = WORDS.iter().find(|(name, _)| *name == row.name).map_or("", |(_, words)| words);
                let name = row.name.to_lowercase();
                let all = format!("{name} {} {others}", row.detail.to_lowercase());
                let begins = |text: &str, word: &str| text.split(|c: char| !c.is_alphanumeric()).any(|part| part.starts_with(word));
                let is_there = !matches!(row.value, Value::Missing) && row.action != Action::Nothing;
                if is_there && wanted.iter().all(|word| begins(&all, word) || all.contains(word.as_str()) && word.len() > 3) && !found.iter().any(|(_, known)| known.name == row.name) {
                    let action = if matches!(row.value, Value::More(_)) { row.action } else { Action::Open(page) };
                    let place = if page == Page::Main { "Settings".into() } else { format!("In {}", page.name()) };
                    found.push((wanted.iter().all(|word| begins(&name, word)), Row { icon: None, detail: place.into(), value: Value::More(String::new()), action, ..row }));
                }
            }
        }
        // Its own name counts more than what else it is called.
        found.sort_by_key(|(is_name, _)| !is_name);
        found.into_iter().map(|(_, row)| row).collect()
    }

    pub(super) fn seek(&mut self) -> Wish {
        self.sought = std::mem::take(&mut self.typed).trim().into();
        self.pages.pop();
        self.open(Page::Found);
        Wish::Redraw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lights, canvas::Canvas};

    fn screen(words: &str) -> Vec<(String, String)> {
        let mut screen = SettingsScreen::new();
        screen.sought = words.into();
        let status = Status { buttons: true, has_web: true, flipped: Some(false), lights: Lights { brightness: Some(3), warmth: Some(2), auto: None }, ..Status::default() };
        screen.found_rows(&Settings::default(), &status).into_iter().map(|row| (row.name, row.detail.into_owned())).collect()
    }

    #[test]
    fn people_find_settings_by_what_they_call_them() {
        for (words, name) in [
            ("ghosting", "Page refresh"), ("dark", "Appearance"), ("friend", "Browse another Kuiwi"), ("blue light", "Brightness and warmth"), ("upgrade", "Let Kuiwi check for updates"),
            ("wallpaper", "Show book cover while asleep"), ("font", "Fonts and dictionaries"), ("opds", "Book server"), ("clock", "Date and time"), ("rotation", "Rotation lock"),
        ] {
            assert!(screen(words).iter().any(|(found, _)| found == name), "{words}: {:?}", screen(words));
        }
        assert_eq!(screen("rotation"), [("Rotation lock".into(), "In Screen and light".into())]);
        assert!(screen("zebra").is_empty());
    }

    #[test]
    fn other_words_belong_to_something_that_is_there() {
        let all: Vec<String> = screen("").into_iter().map(|(name, _)| name).collect();
        let sometimes = ["Brightness", "Airplane mode", "Bluetooth"];
        for (name, _) in WORDS {
            assert!(all.iter().any(|known| known == name) || sometimes.contains(&name), "{name} in {all:?}");
        }
    }

    #[test]
    fn the_menu_fits_a_voyage_without_scrolling() {
        let mut c = Canvas::new(1072, 1448, 300);
        let mut screen = SettingsScreen::new();
        screen.draw(&mut c, &Settings::default(), &Status { has_web: true, ..Status::default() });
        assert!(c.find_said("About Kuiwi").is_some());
    }
}
