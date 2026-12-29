//! Everything on the screen: the library or a book, with settings and Quick Actions over them.

use std::time::{Duration, Instant};

use anyhow::Result;
use kuiwi_book::Page;

use crate::canvas::{Align, Canvas, Rect, WHITE, bold, plain};
use crate::library::{self, Library};
use crate::quick;
use crate::settings::{self, SettingsScreen};
use crate::state::Settings;
use crate::web::{self, Browser};
use crate::{Blocked, BookInfo, Host, Input, Key, Lights, Outcome, Reader, Receiving, Six, Status, Update, Way, widgets};

struct Message {
    title: String,
    text: String,
    close: Rect,
    /// What agreeing does, for a question, and where to agree.
    question: Option<Question>,
    yes: Rect,
    /// Where each choice of the power menu is. Nothing is for closing it.
    choices: Vec<(Rect, Option<PowerChoice>)>,
}

enum Question {
    /// Whether to give the drive to a computer.
    Share,
    /// Whether to open a book.
    Read(std::path::PathBuf),
    /// The power menu.
    Power,
    /// What the power menu keeps out of the way.
    Advanced,
    /// Whether to turn on SSH.
    Ssh,
    /// The same for a cable, which takes the USB drive away.
    SshCable,
    /// How to reach it, and whether to turn it off.
    SshOn,
    /// What was found.
    Blocked(Blocked),
}

impl Question {
    fn buttons(&self) -> &'static [&'static str] {
        match self {
            Self::Share => &["NOT NOW", "CONNECT"],
            Self::Read(_) => &["LATER", "READ NOW"],
            Self::Power | Self::Advanced | Self::SshOn | Self::Blocked(_) => &[],
            Self::Ssh | Self::SshCable => &["CANCEL", "TURN ON"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerChoice {
    Restart,
    /// The rest of them.
    Advanced,
    /// Give the drive to a computer.
    Connect,
    /// Back to Amazon's interface, until the next restart.
    Amazon,
    /// For people who work on Kuiwi.
    Ssh,
    SshCable,
    SshOff,
    /// Only Kuiwi, and not the device.
    Again,
    Report,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Library,
    Book,
    Web,
}

pub struct Shell<H: Host> {
    pub host: H,
    settings: Settings,
    unsaved: bool,
    library: Library,
    reader: Option<(BookInfo, Reader)>,
    /// The book most likely to be opened next, ready to be.
    ready: Option<(BookInfo, Reader)>,
    /// One that could not be opened, and need not be tried again.
    not_ready: Option<std::path::PathBuf>,
    /// The web browser, over whatever was there before it.
    web: Option<Browser>,
    settings_screen: Option<SettingsScreen>,
    quick: Option<Vec<(Rect, quick::Action)>>,
    message: Option<Message>,
    /// The time on the screen, whether it says there is a network, and the lights.
    time: String,
    online: bool,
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
    /// The last page of a book that was on the screen with nothing over it, to be kept for the next time.
    drawn: Option<Drawn>,
    /// What stands in for a book until it is open.
    early: Option<Page>,
    /// The place it was for, once the book is open. Its foot stays until the pages are counted, as the numbers there would
    /// go and come back otherwise.
    early_place: Option<String>,
}

struct Drawn {
    book: BookInfo,
    place: Option<String>,
    page: Page,
}

/// What to say about each thing that was looked at. One that is not as it should be says what to do.
fn blocked_rows(found: &Blocked, ssh: bool) -> Vec<(String, String)> {
    const AGAIN: &str = "Restart the Kindle, and look here again.";
    let row = |name: &str, about: String| (name.to_string(), about);
    let size = if found.sent < 1_000_000 { format!("{} KB", found.sent.div_ceil(1000)) } else { format!("{:.1} MB", found.sent as f64 / 1e6) };
    let mut rows = Vec::new();
    rows.push(match (found.offline, found.stopped) {
        (false, _) => row("Amazon’s software is not blocked", AGAIN.into()),
        (true, 0) => row("Amazon’s software is offline", "It has not tried since the Kindle started.".into()),
        (true, count) if found.lookups > 0 => row("Amazon’s software is offline", format!("{count} tries stopped, {} only to look up an address.", found.lookups)),
        (true, count) => row("Amazon’s software is offline", format!("{count} tries stopped since the Kindle started.")),
    });
    rows.push(row("Kuiwi can go online", format!("It has sent {size} since the Kindle started.")));
    rows.push(match (found.closed, ssh) {
        (false, _) => row("Others may be able to connect", AGAIN.into()),
        (true, true) => row("Computers nearby can connect", "Because SSH is on. They need the password or a key.".into()),
        (true, false) => row("Nobody can connect to the Kindle", "Except to send books, while you have that open.".into()),
    });
    if !found.programs.is_empty() {
        let some = found.programs.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        let more = found.programs.len().saturating_sub(4);
        let names = if more > 0 { format!("{some} and {more} more.") } else { format!("{some}.") };
        rows.push(row(&format!("{} of Amazon’s programs are stopped", found.programs.len()), names));
    }
    rows.push(match found.six {
        Six::Off => row("IPv6 is off", "Nothing can get around the block that way.".into()),
        Six::Blocked => row("IPv6 is blocked too", "Nothing can get around the block that way.".into()),
        Six::Open => row("IPv6 is not blocked", AGAIN.into()),
    });
    rows
}

const LOOK_EVERY: Duration = Duration::from_secs(3);

impl<H: Host> Shell<H> {
    pub fn new(mut host: H, settings: Settings) -> Self {
        let library = Library::new(host.books());
        Self { host, settings, unsaved: false, library, reader: None, ready: None, not_ready: None, web: None, settings_screen: None, quick: None, message: None, time: String::new(), online: false, lights: Lights::default(), night: None, touch_off: false, leaving: false, restarting: false, power: None, held: None, looked: Instant::now(), drawn: None, early: None, early_place: None }
    }

    /// Opens a book straight away. Does nothing if it is not in the library.
    pub fn read(&mut self, path: &std::path::Path) -> Result<()> {
        match self.library.books.iter().position(|book| book.path == path) {
            Some(index) => self.open(index),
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
        Status { has_web: self.host.has_web(), time: status.clock.time(self.settings().whole_day_clock), ..status }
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

    fn open(&mut self, index: usize) -> Result<()> {
        if !self.library.books[index].known {
            self.library.books[index] = self.host.look_into(&self.library.books[index]);
        }
        if let Some(shown) = self.library.shown_for(index) {
            self.carry_on(shown, index)?;
        }
        let book = self.library.books[index].clone();
        let ready = self.ready.take().filter(|(ready, reader)| ready.path == book.path && reader.suits(&self.settings));
        let mut reader = match ready {
            Some((_, mut reader)) => {
                reader.reopen(book.clone(), self.settings.clone());
                reader
            }
            None => self.host.open(&book, &self.settings)?,
        };
        reader.cover = self.library.cover_of(index);
        reader.dictionaries = self.host.dictionaries();
        self.library.opening = None;
        self.reader = Some((book, reader));
        self.save()
    }

    /// Gets another format of a book ready, at the place where the one being read was left.
    fn carry_on(&mut self, from: usize, to: usize) -> Result<()> {
        let (from, to) = (self.library.books[from].clone(), self.library.books[to].clone());
        let ready = self.ready.take().filter(|(ready, _)| ready.path == from.path).map(|(_, reader)| reader);
        let left = if from.is_new() { None } else { ready.or_else(|| self.host.open(&from, &self.settings).ok()) };
        let text = left.map(|reader| reader.page_text()).unwrap_or_default();
        let mut reader = self.host.open(&to, &self.settings)?;
        if !from.is_new() {
            reader.carry_on(&from, &text)?;
            if let Some((_, state)) = reader.changes() {
                self.host.save_book(&to, state)?;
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

    fn close_book(&mut self) -> Result<()> {
        // The page is kept in a quiet moment.
        self.save()?;
        let closed = self.reader.take();
        self.early = None;
        if let Some((_, reader)) = &closed {
            self.settings = reader.settings.clone();
        }
        self.look_again();
        self.ready = closed;
        self.library.reset();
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
        self.ready = None;
        match self.host.open(&book, &self.settings) {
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

    fn say(&mut self, title: &str, text: String) {
        self.message = Some(Message { title: title.into(), text, close: Rect::new(0.0, 0.0, 0.0, 0.0), question: None, yes: Rect::new(0.0, 0.0, 0.0, 0.0), choices: Vec::new() });
    }

    /// Asks whether to give the drive to a computer. If so, `leaving` turns true.
    pub fn offer_to_share(&mut self) {
        let text = "Connect to copy books. Kuiwi closes until you eject the Kindle on the computer. It charges either way.";
        self.say("Connect to a computer?", text.into());
        if let Some(message) = &mut self.message {
            message.question = Some(Question::Share);
        }
    }

    /// Says so if there is no network.
    fn has_network(&mut self) -> bool {
        let status = self.host.status();
        if !status.online {
            let first = if status.airplane { "Turn off airplane mode" } else { "Connect to Wi-Fi" };
            self.say("There is no network", format!("{first} in Settings first."));
        }
        status.online
    }

    /// What holding the power button brings up.
    pub fn show_power_menu(&mut self) {
        self.ask("Power", String::new(), Question::Power);
    }

    fn show_ssh(&mut self) {
        self.ask("SSH is on", String::new(), Question::SshOn);
    }

    fn ask(&mut self, title: &str, text: String, question: Question) {
        self.say(title, text);
        if let Some(message) = &mut self.message {
            message.question = Some(question);
        }
    }

    pub fn has_power_menu(&self) -> bool {
        self.message.as_ref().is_some_and(|message| matches!(message.question, Some(Question::Power | Question::Advanced | Question::SshOn | Question::Blocked(_))))
    }

    /// Takes the question back, as when the cable has gone.
    pub fn stop_offering(&mut self) -> bool {
        self.message.take_if(|message| matches!(message.question, Some(Question::Share))).is_some()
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

    /// Which chapter of a book is on the screen.
    pub fn chapter(&self) -> Option<usize> {
        self.reader.as_ref().and_then(|(_, reader)| reader.chapter_here())
    }

    pub fn place(&self) -> Place {
        if self.web.is_some() {
            Place::Web
        } else if self.reader.is_some() || self.library.opening.is_some() && self.early.is_some() {
            Place::Book
        } else {
            Place::Library
        }
    }

    fn open_web(&mut self) {
        self.settings_screen = None;
        self.web.get_or_insert_with(Browser::new);
    }

    /// Does what the web browser wants. Returns whether the screen should be drawn again.
    fn do_for_web(&mut self, wish: web::Wish) -> bool {
        match wish {
            web::Wish::Nothing => return false,
            web::Wish::Redraw => {}
            web::Wish::Close => {
                self.web = None;
                self.host.stop_web();
                self.look_again();
            }
            web::Wish::Quick => self.quick = Some(Vec::new()),
            web::Wish::Stop => self.host.stop_web(),
            web::Wish::Saved(name) => {
                self.look_again();
                let found = self.library.books.iter().position(|book| book.path.file_name().is_some_and(|file| file == name.as_str()));
                let Some(index) = found else {
                    self.say("Added to your library", format!("{name} is in your library."));
                    return true;
                };
                let book = self.host.look_into(&self.library.books[index]);
                self.say("Added to your library", format!("{} is in your library. Do you want to read it now?", book.title));
                if let Some(message) = &mut self.message {
                    message.question = Some(Question::Read(book.path.clone()));
                }
                self.library.books[index] = book;
            }
            web::Wish::Say(title, text) => {
                self.look_again();
                self.say(title, text);
            }
            web::Wish::Ask(ask) => {
                let status = self.host.status();
                let opening = matches!(ask, web::Ask::Open { .. });
                let problem = if opening && !status.online {
                    let first = if status.airplane { "Turn off airplane mode" } else { "Connect to Wi-Fi" };
                    Some(format!("{first} in Settings first."))
                } else {
                    self.host.ask_web(&ask).err().map(|e| format!("{e:#}."))
                };
                match (problem, &mut self.web) {
                    (Some(why), Some(web)) => {
                        let wish = web.hear(web::News::Failed { why });
                        return self.do_for_web(wish);
                    }
                    _ => return opening,
                }
            }
        }
        true
    }

    /// Leaves the web browser for a book that it downloaded.
    fn read_from_web(&mut self, path: &std::path::Path) -> Result<()> {
        self.web = None;
        self.host.stop_web();
        if self.reader.is_some() {
            self.close_book()?;
        }
        self.look_again();
        // It opens once the library has been drawn.
        self.library.opening = self.library.books.iter().position(|book| book.path == path);
        Ok(())
    }

    /// Takes in what the web browser has loaded.
    fn follow_web(&mut self) -> bool {
        let mut redraw = false;
        // Only as much as can be shown at once.
        while !redraw && let Some(news) = self.host.web_news() {
            let Some(web) = &mut self.web else { break };
            let wish = web.hear(news);
            redraw = self.do_for_web(wish);
        }
        redraw
    }

    pub fn is_touch_off(&self) -> bool {
        self.touch_off
    }

    /// What the screen shows while asleep: the cover of the book being read, or a picture.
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
        let size = w * 3 / 5;
        if let Some(icon) = kuiwi_book::fit_cover(crate::ICON, size, size) {
            c.place(&icon, c.width() * 0.2, c.height() * 0.3);
        }
    }

    /// What the screen shows while Kuiwi is closed for a computer, before that has the drive and after.
    pub fn draw_sharing(&mut self, c: &mut Canvas, connected: bool) {
        if connected {
            let lines = ["Add or remove books on the drive called Kindle.", "Eject it there when you are done, and you are back to reading."];
            self.draw_notice(c, "Connected to your computer", lines);
        } else {
            self.draw_notice(c, "Connecting to your computer…", ["This takes a few seconds.", ""]);
        }
    }

    /// What the screen shows after a choice that closes Kuiwi.
    pub fn draw_leaving(&mut self, c: &mut Canvas, choice: PowerChoice) {
        if choice == PowerChoice::Amazon {
            self.draw_notice(c, "Opening Amazon’s interface…", ["This takes a minute or two.", "Restart the Kindle to come back to Kuiwi."]);
        } else {
            self.draw_notice(c, "Restarting…", ["Amazon’s startup screens show first.", "Kuiwi is back in a minute or two."]);
        }
    }

    /// Something to look at while Kuiwi is closed.
    fn draw_notice(&mut self, c: &mut Canvas, title: &str, lines: [&str; 2]) {
        c.set_landscape(false);
        c.dark = false;
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        let size = c.size().0 * 2 / 5;
        if let Some(icon) = kuiwi_book::fit_cover(crate::ICON, size, size) {
            c.place(&icon, w * 0.3, h * 0.24);
        }
        let top = h * 0.24 + w * 0.4 + 130.0;
        c.text(w / 2.0, top, title, bold(48.0), Align::Center);
        c.text(w / 2.0, top + 76.0, lines[0], plain(34.0), Align::Center);
        c.text(w / 2.0, top + 126.0, lines[1], plain(34.0), Align::Center);
        if self.settings().dark {
            c.invert(Rect::new(0.0, 0.0, w, h));
        }
    }

    /// Saves everything, before Kuiwi stops or the Kindle sleeps.
    pub fn save_all(&mut self) -> Result<()> {
        self.save()?;
        self.keep_page();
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

    /// Saves what has changed. Quick, as it follows every page.
    pub fn save(&mut self) -> Result<()> {
        if let Some((book, reader)) = &mut self.reader
            && let Some((settings, state)) = reader.changes()
        {
            self.host.save_book(book, state)?;
            self.host.save_settings(settings)?;
            self.unsaved = false;
        }
        if std::mem::take(&mut self.unsaved) {
            let settings = self.settings().clone();
            self.host.save_settings(&settings)?;
        }
        Ok(())
    }

    /// Work for quiet moments. Returns whether the screen should be drawn again.
    pub fn idle(&mut self) -> Result<bool> {
        if let Some(index) = self.library.opening {
            // The screen has said so by now.
            let opened = self.open(index);
            self.early_place = self.reader.as_ref().and_then(|(_, reader)| reader.place());
            if self.early_place.is_none() || self.settings().clock {
                self.early = None;
            }
            if let Err(e) = opened {
                self.early = None;
                self.library.opening = None;
                self.say("This book cannot be opened", format!("It may be damaged, protected with DRM, or in a format Kuiwi does not know. ({e:#})"));
            }
            return Ok(true);
        }
        if self.reader.is_none() {
            self.keep_page();
        }
        self.follow_the_night();
        if self.host.has_fetched() {
            self.look_again();
            return Ok(true);
        }
        self.restarting = self.host.update() == Some(Update::Restart);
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
            Some(screen) if wireless && screen.is_wireless() => screen.wireless != self.host.wireless(),
            Some(screen) if wireless && screen.is_receiving() => screen.receiving != self.host.receiving(),
            Some(screen) if wireless && screen.is_offering() => screen.offered != self.host.offered(),
            Some(screen) if wireless && screen.is_calibre() => screen.calibre != self.host.calibre(),
            Some(screen) if wireless && screen.is_about() => screen.update != self.host.update(),
            _ => false,
        };
        Ok(more || faded || news || !hides_time && (status.time != self.time || status.online != self.online))
    }

    /// Whether nothing on the screen is still to come.
    pub fn settled(&self) -> bool {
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
        if let Some(message) = &self.message {
            let s = c.scale();
            if let Input::Tap { x, y } = input
                && message.question.is_some()
                && message.yes.contains(x / s, y / s)
            {
                match self.message.take().and_then(|message| message.question) {
                    Some(Question::Share) => self.leaving = true,
                    Some(Question::Power | Question::Advanced | Question::SshOn | Question::Blocked(_)) => {}
                    Some(Question::Ssh) => match self.host.start_ssh() {
                        Ok(()) => self.show_ssh(),
                        Err(e) => self.say("SSH did not start", format!("{e:#}")),
                    },
                    Some(Question::SshCable) => match self.host.start_ssh().and_then(|()| self.host.start_ssh_cable()) {
                        Ok(()) => {
                            let password = self.host.ssh_login().map(|(_, password)| password).unwrap_or_default();
                            let text = format!("Wait ten seconds, then plug in the cable. The Kindle is at 192.168.15.244, and the password for root is {password}. The computer needs an address beside it, such as 192.168.15.1.");
                            self.say("Turning on SSH", text);
                        }
                        Err(e) => self.say("SSH did not start", format!("{e:#}")),
                    },
                    Some(Question::Read(path)) => self.read_from_web(&path)?,
                    None => {}
                }
                return Ok(true);
            }
            if let (Input::Tap { x, y }, Some(Question::Power | Question::Advanced | Question::SshOn | Question::Blocked(_))) = (input, &message.question)
                && let Some(chosen) = widgets::hit(&message.choices, x / s, y / s)
            {
                self.message = None;
                let status = self.host.status();
                match chosen {
                    Some(PowerChoice::Again) => self.restarting = true,
                    Some(PowerChoice::Report) => match self.host.save_report() {
                        Ok(name) => {
                            let text = format!("It is {name}, on the Kindle’s drive. Nothing is sent. To get help, attach it to an issue at github.com/acestronautical/kuiwi, which everyone can read. So look through it first. Titles, web addresses and what you typed are taken out, but it says which Kindle you have and when you used it.");
                            self.say("The report is saved", text);
                        }
                        Err(e) => self.say("The report could not be saved", format!("{e:#}")),
                    },
                    Some(PowerChoice::Blocked) => self.ask("What is blocked", String::new(), Question::Blocked(self.host.blocked())),
                    Some(PowerChoice::SshOff) => {
                        self.host.stop_ssh();
                        self.say("SSH is off", "Nobody can connect any more.".into());
                    }
                    Some(PowerChoice::Ssh) if status.ssh == Some(true) => self.show_ssh(),
                    Some(PowerChoice::Ssh) => {
                        if self.has_network() {
                            let text = "Anyone with the password can change everything on the Kindle, so only do this on a network you trust. It stays on until you turn it off or restart.";
                            self.ask("Turn on SSH?", text.into(), Question::Ssh);
                        }
                    }
                    Some(PowerChoice::SshCable) if status.ssh_cable => {
                        let password = self.host.ssh_login().map(|(_, password)| password).unwrap_or_default();
                        let text = format!("The Kindle is at 192.168.15.244, and the password for root is {password}. The cable cannot copy books while this is on. Restart the Kindle to have the USB drive back.");
                        self.say("SSH over the cable is on", text);
                    }
                    Some(PowerChoice::SshCable) if status.plugged => {
                        self.say("Unplug the cable first", "This can only be turned on without it. Then choose it again.".into());
                    }
                    Some(PowerChoice::SshCable) => {
                        let text = "The USB drive will not work until you restart the Kindle, so you cannot copy books with a cable, by hand or with Calibre. Sending books over Wi-Fi still works.";
                        self.ask("Turn on SSH over the cable?", text.into(), Question::SshCable);
                    }
                    Some(PowerChoice::Advanced) => self.ask("Advanced", String::new(), Question::Advanced),
                    // As when someone agrees to it once the cable goes in.
                    Some(PowerChoice::Connect) => self.leaving = true,
                    chosen => self.power = chosen,
                }
                return Ok(true);
            }
            let closed = match input {
                Input::Tap { x, y } => message.close.contains(x / s, y / s),
                Input::Forward | Input::Back | Input::Power | Input::Key(Key::Enter) => true,
                _ => false,
            };
            if closed {
                self.message = None;
            }
            return Ok(closed);
        }
        if self.library.opening.is_some() {
            return Ok(false);
        }
        if self.quick.is_some() {
            return Ok(self.quick_input(c, input));
        }
        if let Some(mut screen) = self.settings_screen.take() {
            let wish = self.change(|_, settings| screen.input(c, settings, input));
            let (closed, moved) = (wish == settings::Wish::Close, wish != settings::Wish::Nothing);
            match wish {
                settings::Wish::AutoBrightness => self.switch_auto(),
                settings::Wish::Airplane => self.host.set_airplane(!self.host.status().airplane),
                settings::Wish::Scan => self.host.scan(),
                settings::Wish::Join { name, password } => self.host.join(&name, password.as_deref()),
                settings::Wish::ForgetNetwork(name) => self.host.forget_network(&name),
                settings::Wish::Bluetooth(on) => self.host.set_bluetooth(on),
                settings::Wish::Search => self.host.search_devices(),
                settings::Wish::DeviceLink { id, on } => self.host.link_device(&id, on),
                settings::Wish::ForgetDevice(id) => self.host.forget_device(&id),
                settings::Wish::Quick => self.quick = Some(Vec::new()),
                settings::Wish::Calibre(on) if !on || self.has_network() => self.host.connect_calibre(on),
                settings::Wish::Receive if self.has_network() => self.host.receive(true),
                settings::Wish::Fetch(index) => {
                    if self.has_network()
                        && let Some(wanted) = self.host.offered().get(index)
                    {
                        self.host.fetch(wanted.kind, &wanted.name);
                    }
                }
                settings::Wish::Calibre(_) | settings::Wish::Receive => {}
                settings::Wish::Power => self.show_power_menu(),
                settings::Wish::LookForUpdate => self.host.look_for_update(),
                settings::Wish::GetUpdate => self.host.get_update(),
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
                Outcome::Library => self.close_book()?,
                Outcome::Quick => self.quick = Some(Vec::new()),
                Outcome::Settings => self.settings_screen = Some(SettingsScreen::new()),
                Outcome::Export => {
                    let text = reader.notes_as_markdown();
                    match self.host.export(&book.title, &text) {
                        Ok(path) => self.say("Notes exported", format!("They are in {path}.")),
                        Err(e) => self.say("The notes could not be exported", format!("{e:#}.")),
                    }
                }
                Outcome::TouchOff => {
                    self.touch_off = true;
                    let text = "The page buttons still turn pages. Press the power button to use the touchscreen again.";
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
                    self.open(index)?;
                }
            }
            library::Wish::FindDetails(index, online) => {
                let status = self.host.status();
                if online && !status.online {
                    let first = if status.airplane { "Turn off airplane mode" } else { "Connect to Wi-Fi" };
                    self.library.show_offers(Err(anyhow::anyhow!("{first} in Settings to search online")));
                } else {
                    self.host.find_details(&self.library.books[index], online);
                }
            }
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
                self.ready = None;
                for index in self.library.with_copies(index) {
                    self.host.set_finished(&self.library.books[index], finished)?;
                }
                self.look_again();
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
            quick::Action::Airplane => self.host.set_airplane(!self.host.status().airplane),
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

    pub fn draw(&mut self, c: &mut Canvas) -> Result<()> {
        let status = self.status();
        self.time.clone_from(&status.time);
        (self.online, self.lights) = (status.online, status.lights);
        let settings = self.settings().clone();
        let opening = self.library.opening;
        if let Some(index) = opening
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
        if let Some(screen) = &mut self.settings_screen {
            screen.extras = self.host.extras();
            screen.offered = self.host.offered();
            screen.wireless = self.host.wireless();
            screen.update = self.host.update();
            screen.calibre = self.host.calibre();
            screen.receiving = self.host.receiving();
            screen.draw(c, &settings, &status);
        } else if let Some(web) = &mut self.web {
            web.draw(c, &settings, &status);
        } else if let Some((_, reader)) = &mut self.reader {
            reader.draw(c, &status)?;
        } else {
            self.library.draw(c, &settings, &status);
        }
        if let Some(touch) = &mut self.quick {
            *touch = quick::draw(c, &settings, &status);
        }
        if self.message.as_ref().is_some_and(|message| matches!(message.question, Some(Question::SshOn))) {
            let (address, password) = self.host.ssh_login().unwrap_or_default();
            let (address, password) = (format!("ssh root@{address}"), format!("Password: {password}"));
            let rows = [
                (address.as_str(), "For a terminal on the same network."),
                (password.as_str(), "It is another one each time SSH is turned on."),
                ("Turn Off", ""),
                ("Close", "SSH stays on, but only answers while the Kindle is awake."),
            ];
            let places = widgets::choices(c, "SSH is on", &rows);
            if let Some(message) = &mut self.message {
                message.choices = places.into_iter().skip(2).zip([Some(PowerChoice::SshOff), None]).collect();
            }
        } else if let Some(Question::Blocked(found)) = self.message.as_ref().and_then(|message| message.question.as_ref()) {
            let rows = blocked_rows(found, status.ssh == Some(true));
            let mut words: Vec<(&str, &str)> = rows.iter().map(|(name, about)| (name.as_str(), about.as_str())).collect();
            words.push(("Close", ""));
            let places = widgets::choices(c, "What is blocked", &words);
            if let Some(message) = &mut self.message {
                message.choices = places.last().map(|close| (*close, None)).into_iter().collect();
            }
        } else if self.has_power_menu() {
            let restart = if status.plugged { "Unplug the cable first, or Kuiwi may not start." } else { "Takes a minute or two." };
            let advanced = self.message.as_ref().is_some_and(|message| matches!(message.question, Some(Question::Advanced)));
            let ssh = if status.ssh == Some(true) { "On. See the password, or turn it off." } else { "For working on Kuiwi and the Kindle." };
            let cable = if status.ssh_cable { "On, in place of the USB drive. Restart to turn it off." } else { "For when Wi-Fi does not work. Takes the place of the USB drive." };
            let mut rows = if advanced {
                vec![
                    (Some(PowerChoice::Ssh), "SSH over Wi-Fi", ssh),
                    (Some(PowerChoice::SshCable), "SSH over the Cable", cable),
                    (Some(PowerChoice::Again), "Restart Kuiwi", "Takes a few seconds. Your place is kept."),
                    (Some(PowerChoice::Report), "Save a Report", "To send along with a problem."),
                    (Some(PowerChoice::Blocked), "Check What Is Blocked", "Whether Amazon’s software is offline."),
                    (Some(PowerChoice::Amazon), "Amazon’s Interface", "Kuiwi comes back at the next restart."),
                ]
            } else {
                let more = if status.ssh.is_some() { "SSH, reports and Amazon’s interface" } else { "Amazon’s interface" };
                vec![
                    (Some(PowerChoice::Restart), "Restart", restart),
                    (Some(PowerChoice::Connect), "Connect to Computer", "Add or remove books with the cable."),
                    (Some(PowerChoice::Advanced), "Advanced", more),
                ]
            };
            rows.push((None, "Cancel", ""));
            rows.retain(|(choice, ..)| match choice {
                Some(PowerChoice::Connect) => status.plugged && !status.ssh_cable,
                Some(PowerChoice::Ssh | PowerChoice::SshCable) => status.ssh.is_some(),
                Some(PowerChoice::Again | PowerChoice::Report | PowerChoice::Blocked) => status.unkindle,
                _ => true,
            });
            let words: Vec<(&str, &str)> = rows.iter().map(|(_, name, about)| (*name, *about)).collect();
            let places = widgets::choices(c, if advanced { "Advanced" } else { "Power" }, &words);
            if let Some(message) = &mut self.message {
                message.choices = places.into_iter().zip(rows.iter().map(|(choice, ..)| *choice)).collect();
            }
        } else if let Some(message) = &mut self.message {
            let buttons = message.question.as_ref().map_or(&["OK"][..], Question::buttons);
            let (_, places) = widgets::dialog(c, &message.title, &message.text, buttons);
            message.close = places[0];
            if let Some(yes) = places.get(1) {
                message.yes = *yes;
            }
        }
        if settings.dark {
            c.invert(Rect::new(0.0, 0.0, c.width(), c.height()));
        }
        if self.web.is_none()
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
