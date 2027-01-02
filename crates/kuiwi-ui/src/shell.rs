//! Everything on the screen: the library or a book, with settings and Quick Actions over them.

mod dialogs;
mod downloads;
mod notices;
mod online;

use std::time::{Duration, Instant};

use anyhow::Result;
use kuiwi_book::Page;

use crate::canvas::{Canvas, Rect};
use crate::catalog::Catalog;
use crate::library::{self, Library};
use crate::quick;
use crate::settings::{self, SettingsScreen};
use crate::state::Settings;
use crate::web::Browser;
use crate::{BookInfo, Host, Input, Lights, Outcome, Reader, Receiving, Status, Syncing, Twin, Update, Upload, Way, widgets};
use dialogs::{Message, Question};
use online::Later;

pub use dialogs::{OWN_PASSWORD, PowerChoice, developer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Library,
    Book,
    Web,
    /// The kiwi's, whose large dark pictures leave traces. Nothing until it has been drawn.
    Burrow(Option<crate::burrow::Room>),
}

/// How the battery is, when it is too warm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Heat {
    Resting,
    Charging,
}

impl Heat {
    /// What batteries like these take: up to about 60 degrees in use, and 45 while they charge. This says so a little earlier, and
    /// stops once it is well below, so that it does not come and go.
    fn next(before: Option<Self>, degrees: i16, charging: bool) -> Option<Self> {
        match degrees {
            45.. if charging => Some(Self::Charging),
            52.. => before.or(Some(Self::Resting)),
            42.. => before,
            _ => None,
        }
    }
}

pub struct Shell<H: Host> {
    pub host: H,
    settings: Settings,
    unsaved: bool,
    retry_save: Option<Instant>,
    library: Library,
    reader: Option<(BookInfo, Reader)>,
    /// The book most likely to be opened next, ready to be.
    ready: Option<(BookInfo, Reader)>,
    /// One that could not be opened, and need not be tried again.
    not_ready: Option<std::path::PathBuf>,
    /// The web browser, over whatever was there before it.
    web: Option<Browser>,
    /// Books to download, over the settings.
    catalog: Option<Catalog>,
    settings_screen: Option<SettingsScreen>,
    quick: Option<Vec<(Rect, quick::Action)>>,
    message: Option<Message>,
    /// When it last thought about updates, and whether it has looked for one by itself.
    pub updates_looked: Option<Instant>,
    looks_itself: bool,
    /// The time on the screen, whether it says there is a network, and the lights.
    time: String,
    online: bool,
    charging: bool,
    shared: bool,
    /// Someone here has been asked about whoever is at the door.
    guest_answered: bool,
    lights: Lights,
    /// Whether it was night when last checked, for turning warm only once.
    night: Option<bool>,
    /// Only the buttons work.
    touch_off: bool,
    /// Someone asked for Kuiwi to close.
    pub leaving: bool,
    /// A new version is ready to take over.
    pub restarting: bool,
    /// What someone chose from the power menu.
    pub power: Option<PowerChoice>,
    /// Where a finger is being held down.
    held: Option<(f32, f32)>,
    /// When it last looked for new books.
    looked: Instant,
    /// For how long nothing had needed Wi-Fi when it last looked, and when that was.
    wifi_unused: Duration,
    wifi_looked: Instant,
    /// The last page of a book that was on the screen with nothing over it, to be kept for the next time.
    drawn: Option<Drawn>,
    /// What stands in for a book until it is open.
    early: Option<Page>,
    /// The place it was for, once the book is open. Its foot stays until the pages are counted, as the numbers there would
    /// go and come back otherwise.
    early_place: Option<String>,
    /// Whether the battery is too warm, and what someone was told about it.
    hot: Option<Heat>,
}

struct Drawn {
    book: BookInfo,
    place: Option<String>,
    page: Page,
}

const LOOK_EVERY: Duration = Duration::from_secs(3);
const WIFI_EVERY: Duration = Duration::from_secs(30);

fn seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

impl<H: Host> Shell<H> {
    pub fn new(mut host: H, settings: Settings) -> Self {
        let library = Library::new(host.books());
        let mut shell = Self { host, settings, unsaved: false, retry_save: None, library, reader: None, ready: None, not_ready: None, web: None, catalog: None, settings_screen: None, quick: None, message: None, updates_looked: None, looks_itself: false, time: String::new(), online: false, charging: false, shared: false, guest_answered: false, lights: Lights::default(), night: None, touch_off: false, leaving: false, restarting: false, power: None, held: None, looked: Instant::now(), wifi_unused: Duration::ZERO, wifi_looked: Instant::now(), drawn: None, early: None, early_place: None, hot: None };
        shell.stay_locked();
        shell
    }

    /// Opens a book straight away. Does nothing if it is not in the library.
    pub fn read(&mut self, path: &std::path::Path) -> Result<()> {
        match self.library.books.iter().position(|book| book.path == path) {
            Some(index) => self.open(index, false),
            None => Ok(()),
        }
    }

    pub fn reader(&mut self) -> Option<&mut Reader> {
        self.reader.as_mut().map(|(_, reader)| reader)
    }

    /// While a book is open, it holds the settings.
    pub fn settings(&self) -> &Settings {
        self.reader.as_ref().map_or(&self.settings, |(_, reader)| &reader.settings)
    }

    /// Changes the settings, and notes whether they need saving.
    fn change<T>(&mut self, change: impl FnOnce(&mut Self, &mut Settings) -> T) -> T {
        let before = self.settings().clone();
        let mut settings = before.clone();
        let answer = change(self, &mut settings);
        self.unsaved |= settings != before;
        match &mut self.reader {
            Some((_, reader)) => reader.settings = settings,
            None => self.settings = settings,
        }
        answer
    }

    fn status(&self) -> Status {
        let status = self.host.status();
        Status { hot: self.hot.is_some(), has_web: self.host.has_web(), time: status.clock.time(self.settings().whole_day_clock), ..status }
    }

    /// Says once that the battery gets too warm, and once more when it is being charged like that. Returns whether that is new.
    fn follow_heat(&mut self) -> bool {
        let status = self.host.status();
        let Some(degrees) = status.warmth_of_battery else { return false };
        let before = self.hot;
        self.hot = Heat::next(before, degrees, status.charging);
        if self.hot > before {
            let name = status.brand.name();
            let text = if self.hot == Some(Heat::Charging) {
                format!("Unplug it and let your {name} cool down first. Charging while it is this warm wears the battery out.")
            } else {
                // Amazon's software for power does that. A Kobo's is not running.
                let sleep = if status.brand == crate::Brand::Kindle { " It may go to sleep by itself to protect the battery." } else { "" };
                format!("Let your {name} cool down, and do not charge it before that.{sleep}")
            };
            self.say_heat(text);
        }
        self.hot.is_some() != before.is_some() || self.hot > before
    }

    /// Turns the screen warm in the evening and back in the morning. Between those, the slider decides.
    fn follow_the_night(&mut self) {
        let (night, status) = (self.settings().night, self.host.status());
        let now = night.on.then(|| night.holds(status.clock.minutes()));
        if std::mem::replace(&mut self.night, now) != now
            && let Some(dark) = now
            && status.lights.warmth.is_some()
        {
            let warmth = if dark { night.warmth } else { 0 };
            self.host.set_lights(Lights { warmth: Some(warmth), ..status.lights });
        }
    }

    fn switch_auto(&mut self) {
        let lights = self.host.status().lights;
        self.set_lights(Lights { auto: lights.auto.map(|on| !on), ..lights });
    }

    fn set_lights(&mut self, lights: Lights) {
        self.host.set_lights(lights);
        // The warmth chosen at night is the one for every night.
        if let (Some(true), Some(warmth)) = (self.night, lights.warmth) {
            self.change(|_, settings| settings.night.warmth = warmth);
        }
    }

    fn open(&mut self, index: usize, again: bool) -> Result<()> {
        if !self.library.books[index].known {
            self.library.books[index] = self.host.look_into(&self.library.books[index]);
        }
        if !again && let Some(shown) = self.library.shown_for(index) {
            self.carry_on(shown, index)?;
        }
        let book = self.library.books[index].clone();
        let ready = self.ready.take().filter(|(ready, reader)| !again && ready.path == book.path && reader.suits(&self.settings));
        let mut reader = match ready {
            Some((_, mut reader)) => {
                reader.reopen(book.clone(), self.settings.clone());
                reader
            }
            None => self.host.open(&book, &self.settings, again)?,
        };
        reader.cover = self.library.cover_of(index);
        reader.dictionaries = self.host.dictionaries();
        self.library.opening = None;
        if !again {
            self.host.ask_elsewhere(&book);
        }
        self.reader = Some((book, reader));
        self.save()
    }

    /// Gets another format of a book ready, at the place where the one being read was left.
    fn carry_on(&mut self, from: usize, to: usize) -> Result<()> {
        let (from, to) = (self.library.books[from].clone(), self.library.books[to].clone());
        let ready = self.ready.take().filter(|(ready, _)| ready.path == from.path).map(|(_, reader)| reader);
        let left = if from.is_new() { None } else { ready.or_else(|| self.host.open(&from, &self.settings, false).ok()) };
        let text = left.map(|reader| reader.page_text()).unwrap_or_default();
        let mut reader = self.host.open(&to, &self.settings, false)?;
        if !from.is_new() {
            reader.carry_on(&from, &text)?;
            if let Some((_, state)) = reader.changes() {
                self.host.save_book(&to, state)?;
                reader.saved();
            }
        }
        self.ready = Some((to, reader));
        Ok(())
    }

    /// Deletes one format of a book. If that is the one being read, another takes over.
    fn delete_format(&mut self, index: usize) {
        let title = "This format cannot be deleted";
        if let Some(next) = self.library.next_format(index)
            && !self.library.books[index].is_new()
            && let Err(e) = self.carry_on(index, next)
        {
            let other = self.library.books[next].format();
            return self.say(title, format!("Your place could not be moved to the {other}: {e:#}."));
        }
        if let Err(e) = self.host.delete(&self.library.books[index]) {
            self.say(title, format!("{e:#}."));
        }
        self.look_again();
    }

    /// Marks a book as read or unread, with its copies.
    fn finish(&mut self, index: usize, finished: bool) -> Result<()> {
        self.ready = None;
        for index in self.library.with_copies(index) {
            self.host.set_finished(&self.library.books[index], finished)?;
        }
        self.look_again();
        Ok(())
    }

    fn leave_book(&mut self) -> Result<()> {
        self.close_book()?;
        // The kiwi carries the finished book home.
        if self.settings.kiwi && self.host.tally().finished > self.settings.burrow.seen {
            self.settings_screen = Some(SettingsScreen::burrow());
        }
        Ok(())
    }

    fn close_book(&mut self) -> Result<()> {
        // The page is kept in a quiet moment.
        if let Some((_, reader)) = &mut self.reader {
            reader.stop_here(false);
            reader.close();
        }
        self.save()?;
        self.leave_off();
        let closed = self.reader.take();
        self.early = None;
        if let Some((_, reader)) = &closed {
            self.settings = reader.settings.clone();
        }
        self.look_again();
        self.ready = closed;
        self.library.come_back();
        Ok(())
    }

    /// Opens the current book ahead of time. Returns whether there was anything to do.
    fn get_ready(&mut self) -> bool {
        let Some(book) = self.library.current().map(|index| self.library.books[index].clone()) else {
            return false;
        };
        if self.ready.as_ref().is_some_and(|(ready, _)| ready.path == book.path) || self.not_ready.as_ref() == Some(&book.path) {
            return false;
        }
        // Kuiwi would stand still for as long, without anyone having asked for it.
        if book.slow {
            return false;
        }
        self.ready = None;
        match self.host.open(&book, &self.settings, false) {
            Ok(reader) => self.ready = Some((book, reader)),
            // It says why when it is opened.
            Err(_) => self.not_ready = Some(book.path),
        }
        true
    }

    /// Finds books, fonts and dictionaries that have come or gone.
    pub fn look_again(&mut self) {
        self.library.books = self.host.books();
        for (_, reader) in self.reader.iter_mut().chain(&mut self.ready) {
            // One that is gone stays until the book is closed, if reading it again fails.
            let _ = reader.set_extras(self.host.families(), self.host.dictionaries());
        }
    }

    /// Whether there is only a page of a book on the screen.
    pub fn shows_page(&self) -> bool {
        let covered = self.quick.is_some() || self.settings_screen.is_some() || self.message.is_some();
        !covered
            && match &self.web {
                Some(web) => web.shows_page(),
                None => self.reader.as_ref().is_some_and(|(_, reader)| reader.shows_page()),
            }
    }

    /// Whether there are covers on the screen, which leave more behind than text.
    pub fn shows_covers(&self) -> bool {
        self.place() == Place::Library && self.settings_screen.is_none() && self.settings().shelf.view != crate::state::View::Compact
    }

    /// The file of the book that is open or about to be.
    pub fn open_book(&self) -> Option<std::path::PathBuf> {
        let opening = self.library.opening.and_then(|(index, _)| self.library.books.get(index));
        opening.or(self.reader.as_ref().map(|(book, _)| book)).map(|book| book.path.clone())
    }

    /// Kuiwi ended by accident before, while this book was open.
    pub fn tell_of_accident(&mut self, book: Option<&std::path::Path>) {
        let title = book.map(|path| {
            let known = self.library.books.iter().find(|book| book.path == path).map(|book| book.title.clone());
            known.unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned())
        });
        let when = title.map_or(String::new(), |title| format!(" while “{title}” was open"));
        let text = format!("Something went wrong{when}. Your place is kept. If this happens again, open Settings, Device, Developer and save a problem report.");
        self.say_dizzy("Kuiwi had to start again", text);
    }

    /// Which chapter of a book is on the screen.
    pub fn chapter(&self) -> Option<usize> {
        self.reader.as_ref().and_then(|(_, reader)| reader.chapter_here())
    }

    /// How to redraw next, where someone tries that out.
    pub fn refresh(&mut self) -> Option<crate::Refresh> {
        self.settings_screen.as_mut()?.lab.due.take()
    }

    /// How many milliseconds that took.
    pub fn refreshed(&mut self, took: u128) {
        if let Some(screen) = &mut self.settings_screen {
            screen.lab.took = Some(took);
        }
    }

    pub fn place(&self) -> Place {
        if let Some(screen) = self.settings_screen.as_ref().filter(|screen| screen.is_burrow()) {
            Place::Burrow(screen.room())
        } else if self.web.is_some() {
            Place::Web
        } else if self.reader.is_some() || self.library.opening.is_some() && self.early.is_some() {
            Place::Book
        } else {
            Place::Library
        }
    }

    pub fn is_touch_off(&self) -> bool {
        self.touch_off
    }

    /// Saves everything, before Kuiwi stops or the Kindle sleeps.
    pub fn save_all(&mut self) -> Result<()> {
        if let Some((_, reader)) = &mut self.reader {
            reader.stop_here(false);
        }
        self.save()?;
        self.leave_off();
        self.keep_page();
        self.follow_count(true);
        Ok(())
    }

    fn keep_page(&mut self) {
        let Some(Drawn { book, place, page }) = self.drawn.take() else { return };
        let settings = self.settings().clone();
        // Without it, the book only takes longer to show.
        if let Err(e) = self.host.keep_page(&book, &settings, place.as_deref(), &page) {
            eprintln!("cannot keep a page: {e:#}");
        }
    }

    /// A failed background write should not restart the reader. Explicit saves never wait.
    pub fn autosave(&mut self) -> bool {
        if self.retry_save.is_some_and(|time| time > Instant::now()) {
            return false;
        }
        if let Err(e) = self.save() {
            eprintln!("cannot save: {e:#}");
            let first = self.retry_save.is_none();
            self.retry_save = Some(Instant::now() + Duration::from_secs(5));
            if first {
                self.say("Changes not saved", "Kuiwi will try again. Check the free space before closing the book or restarting.".into());
                return true;
            }
        }
        false
    }

    /// Saves what has changed. Quick, as it follows every page.
    pub fn save(&mut self) -> Result<()> {
        if let Some((book, reader)) = &mut self.reader
            && let Some((settings, state)) = reader.changes()
        {
            self.host.save_book(book, state)?;
            self.host.save_settings(settings)?;
            reader.saved();
            self.unsaved = false;
        }
        if self.unsaved {
            let settings = self.settings().clone();
            self.host.save_settings(&settings)?;
            self.unsaved = false;
        }
        self.retry_save = None;
        Ok(())
    }

    /// Keeps how far the pages of a book are counted, and finds what was counted before.
    fn follow_count(&mut self, at_once: bool) {
        let Some((book, reader)) = self.reader.as_mut().or(self.ready.as_mut()) else { return };
        if let Some(count) = reader.wants_count().and_then(|style| self.host.count(book, &style)) {
            reader.use_count(&count);
        }
        if let Some((style, count)) = reader.take_count(at_once)
            && let Err(e) = self.host.keep_count(book, &style, &count)
        {
            // It is only counted again.
            eprintln!("cannot keep a count: {e:#}");
        }
    }

    /// Turns airplane mode on once nothing has used Wi-Fi for as long as the settings say.
    fn rest_wifi(&mut self) {
        // Asking the system takes a moment, and it does not have to be exact.
        let since = self.wifi_looked.elapsed();
        if since >= WIFI_EVERY {
            self.wifi_unused_for(since);
        }
    }

    /// It has woken up. Clocks that count stand still while it sleeps, so this has to be told.
    pub fn slept(&mut self, time: Duration) {
        self.wifi_unused_for(time);
    }

    fn wifi_unused_for(&mut self, time: Duration) {
        self.wifi_looked = Instant::now();
        self.wifi_unused += time;
        self.stay_locked();
        let online = self.web.is_some() || self.catalog.is_some() || self.settings_screen.as_ref().is_some_and(SettingsScreen::is_online);
        if online || self.host.status().airplane || self.host.needs_wifi() {
            self.wifi_unused = Duration::ZERO;
        } else if let Some(minutes) = self.settings().airplane_after
            && self.wifi_unused >= Duration::from_secs(60 * u64::from(minutes))
        {
            println!("nothing has used Wi-Fi for {minutes} minutes");
            self.host.set_airplane(true);
        }
    }

    /// How the book whose details are on the screen is doing on its way to someone's drive.
    fn uploaded(&self) -> Option<Upload> {
        let drive = &self.settings().cloud.drive;
        self.library.shown().filter(|_| drive.is_known()).and_then(|book| self.host.uploaded(book, drive))
    }

    /// Tells other devices where the book on the screen was left.
    fn leave_off(&mut self) {
        if let Some((book, reader)) = &self.reader
            && matches!(self.host.syncing(), Syncing::On { .. })
        {
            self.host.left_off(book, reader.here());
        }
    }

    /// Asks whether to go on where another device left off, if that was later than here. Returns whether it did.
    fn follow_others(&mut self) -> bool {
        // Less than this is where one page ends and the other begins.
        const FAR: f32 = 0.01;
        self.host.follow_sync();
        if self.message.is_none() && let Some(result) = self.host.transferred_kiwi() {
            match result {
                Ok(None) => self.say("Kiwi sent", "The copy on this account was checked. Choose Receive Kiwi on your other reader.".into()),
                Ok(Some(copy)) => self.ask("Bring Kiwi here?", format!("Saved {}, with {} books for Kiwi. Replace this burrow and its coins? Reading lists will be combined. Your places stay as they are.", copy.day, copy.books), Question::ReceiveKiwi),
                Err(e) => self.say("Kiwi transfer failed", format!("{e:#}.")),
            }
            return true;
        }
        let Some((path, there)) = self.host.elsewhere() else { return false };
        let Some((book, reader)) = self.reader.as_ref().filter(|(book, _)| book.path == path) else { return false };
        let here = reader.share();
        if there.when <= book.opened || (there.share - here).abs() < FAR || self.message.is_some() {
            return false;
        }
        let percent = |share: f32| (share * 100.0).round();
        let device = if there.device.is_empty() { "Another device".into() } else { format!("Your {}", there.device) };
        let text = format!("{device} is at {}% of this book. Here, you are at {}%.", percent(there.share), percent(here));
        self.ask("Go on from there?", text, Question::Elsewhere(there));
        true
    }

    /// Whether someone is only looking at the library.
    fn is_calm(&self) -> bool {
        self.place() == Place::Library && self.settings_screen.is_none() && self.catalog.is_none() && self.quick.is_none() && self.library.is_calm()
    }

    /// Looks for a newer Kuiwi once a day, and says so while nobody is reading. Never turns Wi-Fi on for it.
    fn follow_updates(&mut self) -> bool {
        const DAY: u64 = 24 * 60 * 60;
        if self.updates_looked.is_some_and(|looked| looked.elapsed() < Duration::from_secs(20)) {
            return false;
        }
        self.updates_looked = Some(Instant::now());
        let plan = self.settings().updates.clone();
        if !plan.check {
            return false;
        }
        let now = seconds();
        // A clock that was wrong may have left something far ahead.
        let is_past = |time: u64, most: u64| now >= time || time - now > most;
        match self.host.update() {
            // One that went wrong before is for people to try again.
            Some(Update::Failed(_)) if !self.looks_itself => {}
            Some(Update::Unknown | Update::Latest | Update::Failed(_)) => {
                if is_past(plan.looked + DAY, DAY) && self.host.status().online {
                    self.updates_mut().looked = now;
                    self.looks_itself = true;
                    self.host.look_for_update();
                }
            }
            Some(Update::Newer { version, size, .. }) if version != plan.skip && is_past(plan.quiet_until, 7 * DAY) && self.is_calm() && self.host.status().can_update() => {
                // Closing it in any way is enough for today.
                self.updates_mut().quiet_until = now + DAY;
                self.offer_newer(&version, size);
                return true;
            }
            _ => {}
        }
        false
    }

    fn updates_mut(&mut self) -> &mut crate::state::Updates {
        self.unsaved = true;
        match &mut self.reader {
            Some((_, reader)) => &mut reader.settings.updates,
            None => &mut self.settings.updates,
        }
    }

    fn answer_newer(&mut self, answer: dialogs::Newer, version: String) {
        match answer {
            dialogs::Newer::Get => {
                self.settings_screen = Some(SettingsScreen::about());
                self.online(Later::Settings(settings::Wish::GetUpdate));
            }
            dialogs::Newer::Show => self.settings_screen = Some(SettingsScreen::about()),
            dialogs::Newer::InAWeek => self.updates_mut().quiet_until = seconds() + 7 * 24 * 60 * 60,
            dialogs::Newer::Never => self.updates_mut().skip = version,
        }
    }

    /// Work for quiet moments. Returns whether the screen should be drawn again.
    pub fn idle(&mut self) -> Result<bool> {
        if let Some((index, again)) = self.library.opening {
            // The screen has said so by now.
            let opened = self.open(index, again);
            self.early_place = self.reader.as_ref().and_then(|(_, reader)| reader.place());
            if self.early_place.is_none() || self.settings().clock {
                self.early = None;
            }
            if let Err(e) = opened {
                self.early = None;
                self.library.opening = None;
                self.say("This book cannot be opened", format!("It may be damaged, locked with DRM, or in an unknown format. ({e:#})"));
            }
            return Ok(true);
        }
        if self.reader.is_none() {
            self.keep_page();
        }
        self.follow_the_night();
        if self.follow_waiting() {
            return Ok(true);
        }
        if self.message.is_none() && self.follow_heat() {
            return Ok(true);
        }
        if self.message.is_none()
            && let Some(text) = self.host.sorted()
        {
            self.look_again();
            self.say("Your new files", text);
            return Ok(true);
        }
        if self.message.is_none() && self.follow_updates() {
            return Ok(true);
        }
        if self.follow_others() {
            return Ok(true);
        }
        self.rest_wifi();
        self.follow_count(false);
        if self.host.has_fetched() {
            self.look_again();
            return Ok(true);
        }
        let mut heard = false;
        while let Some(catalog) = &mut self.catalog
            && let Some(news) = self.host.catalog_news()
        {
            let wish = catalog.hear(news);
            heard |= self.do_for_catalog(wish)?;
        }
        if heard {
            return Ok(true);
        }
        self.restarting = self.host.update() == Some(Update::Restart);
        if let Some(joined) = self.host.follow_twin(&self.settings) {
            match joined {
                Ok(settings) => self.settings = settings,
                Err(e) => self.say("Not everything could be saved", format!("{e:#}. Check the free space, and sync again.")),
            }
            self.ready = None;
            self.library.forget_covers();
            self.look_again();
            return Ok(true);
        }
        if !self.settings_screen.as_ref().is_some_and(SettingsScreen::is_twin) && self.host.twin() != Twin::Off {
            self.host.stop_twin();
        }
        if self.follow_guests() {
            return Ok(true);
        }
        // Nobody can see the code any more.
        if !self.settings_screen.as_ref().is_some_and(SettingsScreen::is_receiving) && self.host.receiving() != Receiving::Off {
            self.host.receive(false);
        }
        if self.library.is_searching()
            && let Some(found) = self.host.found_details()
        {
            self.library.show_offers(found);
            return Ok(true);
        }
        if self.web.is_some() && self.message.is_none() && self.follow_web() {
            return Ok(true);
        }
        let more = match &mut self.reader {
            _ if self.web.is_some() => false,
            Some((_, reader)) => reader.idle()?,
            None => self.library.idle(&mut self.host),
        };
        if !more && self.web.is_none() && self.reader.is_none() && self.library.settled() && !self.library.is_busy() {
            if self.settings_screen.is_none() && self.quick.is_none() && self.get_ready() {
                return Ok(false);
            }
            if let Some((_, reader)) = &mut self.ready {
                reader.count()?;
            }
            self.host.dictionaries().prepare();
            if self.looked.elapsed() >= LOOK_EVERY {
                let news = self.host.has_news();
                self.looked = Instant::now();
                if news {
                    self.look_again();
                    return Ok(true);
                }
            }
        }
        let reading = self.quick.is_none() && self.settings_screen.is_none() && self.web.is_none();
        let hides_time = reading && self.reader.as_ref().is_some_and(|(_, reader)| !reader.shows_time());
        let status = self.status();
        // The light may follow the room while its slider is on the screen.
        let faded = self.quick.is_some() && status.lights != self.lights;
        let wireless = self.quick.is_none() && self.message.is_none();
        let news = match &self.settings_screen {
            _ if self.catalog.is_some() => false,
            Some(screen) if wireless && screen.is_wireless() => screen.wireless != self.host.wireless(),
            Some(screen) if wireless && screen.is_receiving() => screen.receiving != self.host.receiving(),
            Some(screen) if wireless && screen.is_twin() => screen.visit.twin != self.host.twin(),
            Some(screen) if wireless && screen.is_syncing() => screen.syncing != self.host.syncing(),
            Some(screen) if wireless && screen.is_offering() => screen.offered != self.host.offered(),
            Some(screen) if wireless && screen.is_calibre() => screen.calibre != self.host.calibre(),
            Some(screen) if wireless && screen.is_about() => screen.update != self.host.update(),
            None if wireless && self.place() == Place::Library => self.library.upload != self.uploaded(),
            _ => false,
        };
        Ok(more || faded || news || !hides_time && (status.time != self.time || status.online != self.online || status.charging != self.charging || status.shared != self.shared))
    }

    /// Whether nothing on the screen is still to come.
    pub fn settled(&self) -> bool {
        if self.catalog.as_ref().is_some_and(Catalog::is_busy) {
            return false;
        }
        // The library behind the web browser waits until it is on the screen again.
        if let Some(web) = &self.web {
            return !web.is_busy();
        }
        self.library.opening.is_none()
            && !self.library.is_searching()
            && self.reader.as_ref().map_or_else(|| self.library.settled(), |(_, reader)| reader.settled())
    }

    pub fn input(&mut self, c: &Canvas, input: Input) -> Result<bool> {
        // Held sideways, the upper button is the one on the right, and that goes on.
        let upper_goes_back = self.settings().upper_goes_back && c.width() <= c.height();
        let input = match input {
            Input::Forward if upper_goes_back => Input::Back,
            Input::Back if upper_goes_back => Input::Forward,
            other => other,
        };
        match input {
            Input::Hold { x, y } => self.held = Some((x, y)),
            Input::Drag { x, y } => {
                // Resting on a slider before moving it is still moving it.
                if let Some(from) = self.held
                    && self.input(c, Input::Move { from, to: (x, y) })?
                {
                    return Ok(true);
                }
            }
            Input::Move { .. } => {}
            _ => self.held = None,
        }
        if self.touch_off && self.message.is_none() {
            match input {
                Input::Forward | Input::Back => {}
                Input::Power => {
                    self.touch_off = false;
                    self.say("The touchscreen is on", "You can tap and swipe again.".into());
                    return Ok(true);
                }
                _ => return Ok(false),
            }
        }
        if self.message.is_some() {
            return self.message_input(c, input);
        }
        if self.library.opening.is_some() {
            return Ok(false);
        }
        if self.quick.is_some() {
            return Ok(self.quick_input(c, input));
        }
        // It covers the settings it was opened from.
        if let Some(mut catalog) = self.catalog.take() {
            let books = std::mem::take(&mut self.library.books);
            let wish = self.change(|_, settings| catalog.input(c, settings, &books, input));
            self.library.books = books;
            self.catalog = Some(catalog);
            return self.do_for_catalog(wish);
        }
        if let Some(mut screen) = self.settings_screen.take() {
            let wish = self.change(|_, settings| screen.input(c, settings, input));
            self.stay_locked();
            let (closed, moved) = (wish == settings::Wish::Close, wish != settings::Wish::Nothing);
            match wish {
                settings::Wish::AutoBrightness => self.switch_auto(),
                settings::Wish::Airplane => self.switch_airplane(),
                settings::Wish::Scan => self.host.scan(),
                settings::Wish::Join { name, password } => self.host.join(&name, password.as_deref()),
                settings::Wish::ForgetNetwork(name) => self.host.forget_network(&name),
                settings::Wish::Bluetooth(on) => self.host.set_bluetooth(on),
                settings::Wish::Search => self.host.search_devices(),
                settings::Wish::DeviceLink { id, on } => self.host.link_device(&id, on),
                settings::Wish::ForgetDevice(id) => self.host.forget_device(&id),
                settings::Wish::Quick => self.quick = Some(Vec::new()),
                settings::Wish::Calibre(false) => self.host.connect_calibre(false),
                settings::Wish::Fetch(index) if self.host.offered().get(index).is_some_and(|wanted| wanted.size == 0) => {
                    let wanted = self.host.offered().swap_remove(index);
                    self.host.fetch(wanted.kind, &wanted.name);
                }
                settings::Wish::Calibre(_) | settings::Wish::Receive | settings::Wish::Fetch(_) | settings::Wish::LookForUpdate | settings::Wish::GetUpdate | settings::Wish::SyncSignIn { .. } | settings::Wish::Cloud | settings::Wish::CloudAddress | settings::Wish::Server | settings::Wish::ServerAddress | settings::Wish::Gutenberg | settings::Wish::Library => {
                    self.online(Later::Settings(wish));
                }
                settings::Wish::Power(choice) => self.choose_in_settings(choice),
                settings::Wish::SyncSignOut => self.host.sync_sign_out(),
                settings::Wish::StartTwin(_) => {
                    // What it is about must not change meanwhile.
                    if self.reader.is_some() {
                        self.close_book()?;
                    }
                    self.ready = None;
                    self.save()?;
                    self.online(Later::Settings(wish));
                }
                settings::Wish::LetBrowse if self.host.guest().is_some() => self.stop_guests(),
                settings::Wish::LetBrowse | settings::Wish::Visit => self.online(Later::Settings(wish)),
                settings::Wish::AgreeTwin => self.host.agree_twin(),
                settings::Wish::ChooseKiwi(stays) => self.host.choose_kiwi(stays),
                settings::Wish::PickTwin(books) => self.host.pick_twin(books),
                settings::Wish::SendKiwi => self.ask("Send Kiwi?", "Replace the copy on your sync account? The server can read your burrow and reading list, including titles, authors and dates.".into(), Question::SendKiwi),
                settings::Wish::ReceiveKiwi => self.online(Later::Settings(wish)),
                settings::Wish::SyncServer(address) => self.host.set_sync_server(&address),
                settings::Wish::ForgetPast(n) => self.host.forget_past(n),
                settings::Wish::ExportPast => match self.host.export_history() {
                    Ok(name) => self.say("Your reading list is ready", format!("It is on the drive as {name}. To save it on a phone or a computer without a cable, open Settings, Add books, Send from phone.")),
                    Err(e) => self.say("The list could not be saved", format!("{e:#}.")),
                },
                settings::Wish::KeepKiwi => match self.host.keep_kiwi() {
                    Ok(name) => self.say("The kiwi is saved", format!("It is on the drive as {name}. To save it on a phone or a computer without a cable, open Settings, Add books, Send from phone.")),
                    Err(e) => self.say("The kiwi could not be saved", format!("{e:#}.")),
                },
                settings::Wish::BringKiwi => match self.host.bring_kiwi() {
                    Ok(burrow) => {
                        self.change(|_, settings| settings.burrow = burrow);
                        self.say("The kiwi has moved in", "It has brought all its things and your books.".into());
                    }
                    Err(e) => self.say("The kiwi could not move in", format!("{e:#}.")),
                },
                settings::Wish::LibraryAddress => self.catalog = Some(Catalog::address(self.settings())),
                settings::Wish::Web => {
                    self.open_web();
                    return Ok(true);
                }
                settings::Wish::Delete(index) => {
                    if let Some(extra) = self.host.extras().get(index)
                        && let Err(e) = self.host.delete_extra(extra)
                    {
                        self.say("This could not be deleted", format!("{e:#}."));
                    }
                    if let Some((_, reader)) = &mut self.reader {
                        reader.set_extras(self.host.families(), self.host.dictionaries())?;
                    }
                }
                settings::Wish::SetClock(clock) => {
                    if let Err(e) = self.host.set_clock(clock) {
                        self.say("The time could not be set", format!("{e:#}."));
                    }
                }
                _ => {}
            }
            if !closed {
                self.settings_screen = Some(screen);
            }
            return Ok(moved);
        }
        if let Some(mut web) = self.web.take() {
            let wish = self.change(|_, settings| web.input(c, settings, input));
            self.web = Some(web);
            return Ok(self.do_for_web(wish));
        }
        if let Some((book, reader)) = &mut self.reader {
            match reader.input(c, input)? {
                Outcome::Nothing => return Ok(false),
                Outcome::Redraw => {}
                Outcome::Library => {
                    if !book.document && reader.may_be_finished() {
                        // While the book is still there. The answer leaves it.
                        let text = "It looks like you finished this book. This will only be asked once. Turning the last page of a book always marks it as read.";
                        self.ask("Mark as Read?", text.into(), Question::Finished);
                    } else {
                        self.leave_book()?;
                    }
                }
                Outcome::Quick => self.quick = Some(Vec::new()),
                Outcome::Settings => self.settings_screen = Some(SettingsScreen::new()),
                Outcome::Burrow => self.settings_screen = Some(SettingsScreen::burrow()),
                Outcome::Peek => self.settings_screen = Some(SettingsScreen::peek()),
                Outcome::Export => {
                    let text = reader.notes_as_markdown();
                    match self.host.export(&book.title, &text) {
                        Ok(path) => self.say("Notes exported", format!("They are in {path}.")),
                        Err(e) => self.say("The notes could not be exported", format!("{e:#}.")),
                    }
                }
                Outcome::TouchOff => {
                    self.touch_off = true;
                    let text = "Page buttons still work. Press the power button to turn it on again.";
                    self.say("The touchscreen is off", text.into());
                }
            }
            return Ok(true);
        }
        let wish = self.change(|shell, settings| shell.library.input(c, settings, input));
        match wish {
            library::Wish::Nothing => return Ok(false),
            // Opening waits until the screen has been drawn.
            library::Wish::Redraw => {}
            library::Wish::Read(index) => {
                // One that is ready takes no time.
                if self.ready.as_ref().is_some_and(|(ready, reader)| ready.path == self.library.books[index].path && reader.suits(&self.settings)) {
                    self.open(index, false)?;
                }
            }
            library::Wish::Upload(index) => {
                self.online(Later::Upload(self.library.books[index].path.clone()));
            }
            library::Wish::FindDetails(index, true) => self.online(Later::Details(self.library.books[index].path.clone())),
            library::Wish::FindDetails(index, false) => self.host.find_details(&self.library.books[index], false),
            library::Wish::ChangeDetails(index, new) => {
                // Copies are told by their title and author, so those must stay the same.
                for index in self.library.with_copies(index) {
                    if let Err(e) = self.host.change_details(&self.library.books[index], new.as_ref()) {
                        self.say("The details could not be saved", format!("{e:#}."));
                    }
                    self.library.forget_cover(index);
                }
                self.look_again();
            }
            library::Wish::Finish(index, finished) => {
                self.finish(index, finished)?;
            }
            library::Wish::Delete(index) => {
                self.ready = None;
                for index in self.library.with_copies(index) {
                    if let Err(e) = self.host.delete(&self.library.books[index]) {
                        self.say("This book cannot be deleted", format!("{e:#}."));
                    }
                }
                self.look_again();
            }
            library::Wish::DeleteFormat(index) => self.delete_format(index),
            library::Wish::Quick => self.quick = Some(Vec::new()),
            library::Wish::Web => self.open_web(),
            library::Wish::Settings => self.settings_screen = Some(SettingsScreen::new()),
            library::Wish::Help => self.settings_screen = Some(SettingsScreen::help()),
        }
        Ok(true)
    }

    fn quick_input(&mut self, c: &Canvas, input: Input) -> bool {
        let s = c.scale();
        let touch = self.quick.as_deref().unwrap_or_default();
        let lights = self.host.status().lights;
        let (action, x) = match input {
            Input::Tap { x, y } => (widgets::hit(touch, x / s, y / s), x / s),
            Input::Swipe { way, from, to } => match widgets::hit(touch, from.0 / s, from.1 / s) {
                Some(slide @ (quick::Action::Brightness(..) | quick::Action::Warmth(..))) => (Some(slide), to.0 / s),
                _ => ((way == Way::Up).then_some(quick::Action::Close), 0.0),
            },
            Input::Move { from, to } => match widgets::hit(touch, from.0 / s, from.1 / s) {
                Some(slide @ (quick::Action::Brightness(..) | quick::Action::Warmth(..))) => (Some(slide), to.0 / s),
                _ => return false,
            },
            _ => return false,
        };
        match action.unwrap_or(quick::Action::Nothing) {
            quick::Action::Nothing => return false,
            quick::Action::Close => self.quick = None,
            quick::Action::Airplane => self.switch_airplane(),
            quick::Action::Dark => self.change(|_, settings| settings.dark = !settings.dark),
            quick::Action::Settings => {
                self.quick = None;
                self.settings_screen = Some(SettingsScreen::new());
            }
            quick::Action::Night => {
                self.quick = None;
                self.settings_screen = Some(SettingsScreen::night());
            }
            quick::Action::Set(lights) => self.set_lights(lights),
            quick::Action::AutoBrightness => self.switch_auto(),
            quick::Action::Brightness(start, length) => {
                self.set_lights(lights.at(quick::step(x, start, length)));
            }
            quick::Action::Warmth(start, length) => {
                self.set_lights(Lights { warmth: Some(quick::step(x, start, length)), ..lights });
            }
        }
        !matches!(input, Input::Move { .. }) || self.host.status().lights != lights
    }

    /// When someone looks in on the kiwi, what has come in the mail is unpacked.
    fn visit_burrow(&mut self, clock: &crate::Clock) {
        if self.settings_screen.as_ref().is_some_and(|screen| screen.is_burrow() && !screen.peeking) {
            let tally = self.host.tally();
            let mut burrow = self.settings().burrow.clone();
            let is_first = burrow.meet(clock);
            let southern = self.settings().zone.as_deref().is_some_and(crate::burrow::is_southern);
            if clock.year >= 2026 {
                burrow.keep_pace(crate::burrow::day(clock));
            }
            let is_new = burrow.visit(&tally) || is_first;
            if is_new {
                burrow.plant(&tally, clock, southern);
            }
            // It also goes to bed while nobody reads.
            if burrow.remember(&tally, clock, southern) || is_new {
                burrow.visited = seconds();
                self.change(|_, settings| settings.burrow = burrow);
            }
        }
    }

    pub fn draw(&mut self, c: &mut Canvas) -> Result<()> {
        c.said.clear();
        let status = self.status();
        self.visit_burrow(&status.clock);
        self.time.clone_from(&status.time);
        (self.online, self.charging, self.lights, self.shared) = (status.online, status.charging, status.lights, status.shared);
        let settings = self.settings().clone();
        let opening = self.library.opening;
        if let Some((_, true)) = opening {
            self.early = None;
            self.early_place = None;
        } else if let Some((index, false)) = opening
            && (self.early.is_none() || self.early_place.is_some())
        {
            self.early_place = None;
            self.early = self.host.kept_page(&self.library.books[index], &settings);
        }
        c.set_landscape((self.reader.is_some() || opening.is_some() && self.early.is_some()) && self.web.is_none() && settings.landscape);
        c.dark = settings.dark;
        if opening.is_some()
            && let Some(page) = &self.early
            && (page.width, page.height) == c.size()
        {
            c.gray.clone_from(&page.gray);
            return Ok(());
        }
        if let Some(catalog) = &mut self.catalog {
            catalog.draw(c, &settings, &self.library.books, &status);
            self.ask_for_catalog();
        } else if let Some(screen) = &mut self.settings_screen {
            screen.extras = self.host.extras();
            screen.offered = self.host.offered();
            screen.wireless = self.host.wireless();
            screen.update = self.host.update();
            screen.calibre = self.host.calibre();
            screen.receiving = self.host.receiving();
            screen.syncing = self.host.syncing();
            screen.visit.twin = self.host.twin();
            if screen.is_past() {
                screen.past = self.host.history();
            }
            if screen.is_burrow() || screen.is_backup() || screen.is_help() {
                screen.tally = self.host.tally();
            }
            if screen.is_burrow() {
                screen.follow_book(&settings.burrow, |index, lettering| {
                    let book = self.host.kiwi_book(&self.library.books, index)?;
                    let cover = self.host.cover(book, 72, 108);
                    crate::burrow::decorate(&book.title, lettering, cover, || self.host.families())
                });
            }
            if screen.is_backup() {
                screen.kept = self.host.kept_kiwi();
            }
            screen.draw(c, &settings, &status);
        } else if let Some(web) = &mut self.web {
            web.draw(c, &settings, &status);
        } else if let Some((_, reader)) = &mut self.reader {
            let tally = self.host.tally();
            reader.has_finished = tally.finished > 0;
            reader.news = reader.has_visitor().then(|| settings.burrow.news(&tally));
            reader.draw(c, &status)?;
        } else {
            self.library.upload = self.uploaded();
            self.library.draw(c, &settings, &status);
        }
        if let Some(touch) = &mut self.quick {
            *touch = quick::draw(c, &settings, &status);
        }
        self.draw_message(c, &status);
        if settings.dark {
            c.invert(Rect::new(0.0, 0.0, c.width(), c.height()));
        }
        // The page as a whole is what a book opens with the next time.
        if self.reader.as_ref().is_some_and(|(_, reader)| reader.is_closer()) {
            self.drawn = None;
        } else if self.web.is_none()
            && self.shows_page()
            && let Some((book, reader)) = &self.reader
        {
            let stays = !reader.is_counted() && reader.place() == self.early_place;
            self.early = self.early.take().filter(|page| stays && (page.width, page.height) == c.size());
            if let Some(page) = &self.early {
                let from = c.gray.len() - (60.0 * c.scale()) as usize * page.width as usize;
                c.gray[from..].copy_from_slice(&page.gray[from..]);
            }
            // The memory is used again, as this happens with every page.
            let mut gray = self.drawn.take().map(|drawn| drawn.page.gray).unwrap_or_default();
            gray.clone_from(&c.gray);
            let (width, height) = c.size();
            self.drawn = Some(Drawn { book: book.clone(), place: reader.place(), page: Page { width, height, gray, cover: false } });
        }
        Ok(())
    }
}

#[cfg(test)]
mod heat_tests {
    use super::Heat;

    #[test]
    fn heat_is_told_once_and_until_it_has_cooled_down() {
        let mut heat = None;
        let mut at = |degrees, charging| {
            heat = Heat::next(heat, degrees, charging);
            heat
        };
        assert_eq!([at(21, true), at(47, false)], [None, None]);
        assert_eq!([at(53, false), at(49, false)], [Some(Heat::Resting); 2]);
        assert_eq!([at(49, true), at(43, false)], [Some(Heat::Charging); 2]);
        assert_eq!([at(41, false), at(44, true), at(-5, false)], [None; 3]);
    }
}
