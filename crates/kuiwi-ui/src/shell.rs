//! Everything on the screen: the library or a book, with settings and Quick Actions over them.

use anyhow::Result;

use crate::canvas::{Canvas, Rect};
use crate::library::{self, Library};
use crate::quick;
use crate::settings::{self, SettingsScreen};
use crate::state::Settings;
use crate::{BookInfo, Host, Input, Key, Lights, Outcome, Reader, Status, Way, widgets};

struct Message {
    title: String,
    text: String,
    close: Rect,
}

pub struct Shell<H: Host> {
    pub host: H,
    settings: Settings,
    unsaved: bool,
    library: Library,
    reader: Option<(BookInfo, Reader)>,
    settings_screen: Option<SettingsScreen>,
    quick: Option<Vec<(Rect, quick::Action)>>,
    message: Option<Message>,
    /// The time on the screen.
    time: String,
    /// Whether it was night when last checked, for turning warm only once.
    night: Option<bool>,
    /// Only the buttons work.
    touch_off: bool,
}

impl<H: Host> Shell<H> {
    pub fn new(mut host: H, settings: Settings) -> Self {
        let library = Library::new(host.books());
        Self { host, settings, unsaved: false, library, reader: None, settings_screen: None, quick: None, message: None, time: String::new(), night: None, touch_off: false }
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
    fn settings(&self) -> &Settings {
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
        Status { time: status.clock.time(self.settings().whole_day_clock), ..status }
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
        let book = self.library.books[index].clone();
        let mut reader = self.host.open(&book, &self.settings)?;
        reader.cover = self.library.cover_of(index);
        reader.dictionaries = self.host.dictionaries();
        self.library.opening = None;
        self.reader = Some((book, reader));
        self.save()
    }

    fn close_book(&mut self) -> Result<()> {
        self.save()?;
        if let Some((_, reader)) = self.reader.take() {
            self.settings = reader.settings;
        }
        self.look_again();
        self.library.reset();
        Ok(())
    }

    /// Finds books, fonts and dictionaries that have come or gone.
    pub fn look_again(&mut self) {
        self.library.books = self.host.books();
        if let Some((_, reader)) = &mut self.reader {
            reader.families = self.host.families();
            reader.dictionaries = self.host.dictionaries();
        }
    }

    fn say(&mut self, title: &str, text: String) {
        self.message = Some(Message { title: title.into(), text, close: Rect::new(0.0, 0.0, 0.0, 0.0) });
    }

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
            if let Err(e) = self.open(index) {
                self.library.opening = None;
                self.say("This book cannot be opened", format!("It may be damaged, protected with DRM, or in a format Kuiwi does not know. ({e:#})"));
            }
            return Ok(true);
        }
        self.follow_the_night();
        let more = match &mut self.reader {
            Some((_, reader)) => reader.idle()?,
            None => self.library.idle(&mut self.host),
        };
        if !more && self.reader.is_none() && self.library.settled() {
            self.host.dictionaries().prepare();
        }
        let reading = self.quick.is_none() && self.settings_screen.is_none();
        let hides_time = reading && self.reader.as_ref().is_some_and(|(_, reader)| !reader.shows_time());
        Ok(more || !hides_time && self.status().time != self.time)
    }

    /// Whether nothing on the screen is still to come.
    pub fn settled(&self) -> bool {
        self.library.opening.is_none()
            && self.reader.as_ref().map_or_else(|| self.library.settled(), |(_, reader)| reader.settled())
    }

    pub fn input(&mut self, c: &Canvas, input: Input) -> Result<bool> {
        let input = match input {
            Input::Forward if self.settings().reverse_buttons => Input::Back,
            Input::Back if self.settings().reverse_buttons => Input::Forward,
            other => other,
        };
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
            match wish {
                settings::Wish::Quick => self.quick = Some(Vec::new()),
                settings::Wish::SetClock(clock) => {
                    if let Err(e) = self.host.set_clock(clock) {
                        self.say("The time could not be set", format!("{e:#}."));
                    }
                }
                _ => {}
            }
            if wish != settings::Wish::Close {
                self.settings_screen = Some(screen);
            }
            return Ok(wish != settings::Wish::Nothing);
        }
        if let Some((_, reader)) = &mut self.reader {
            match reader.input(c, input)? {
                Outcome::Nothing => return Ok(false),
                Outcome::Redraw => {}
                Outcome::Library => self.close_book()?,
                Outcome::Quick => self.quick = Some(Vec::new()),
                Outcome::Settings => self.settings_screen = Some(SettingsScreen::new()),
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
            library::Wish::Redraw | library::Wish::Read(_) => {}
            library::Wish::Finish(index) => {
                let book = &self.library.books[index];
                self.host.set_finished(book, !book.finished)?;
                self.look_again();
            }
            library::Wish::Delete(index) => {
                if let Err(e) = self.host.delete(&self.library.books[index]) {
                    self.say("This book cannot be deleted", format!("{e:#}."));
                }
                self.look_again();
            }
            library::Wish::LookAgain => self.look_again(),
            library::Wish::Quick => self.quick = Some(Vec::new()),
            library::Wish::Settings => self.settings_screen = Some(SettingsScreen::new()),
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
            quick::Action::Brightness(start, length) => {
                self.set_lights(Lights { brightness: Some(quick::step(x, start, length)), ..lights });
            }
            quick::Action::Warmth(start, length) => {
                self.set_lights(Lights { warmth: Some(quick::step(x, start, length)), ..lights });
            }
        }
        true
    }

    pub fn draw(&mut self, c: &mut Canvas) -> Result<()> {
        let status = self.status();
        self.time.clone_from(&status.time);
        let settings = self.settings().clone();
        c.set_landscape(self.reader.is_some() && settings.landscape);
        c.dark = settings.dark;
        if let Some(screen) = &mut self.settings_screen {
            screen.dictionaries = self.host.dictionaries().names();
            screen.draw(c, &settings, &status);
        } else if let Some((_, reader)) = &mut self.reader {
            reader.draw(c, &status)?;
        } else {
            self.library.draw(c, &settings, &status);
        }
        if let Some(touch) = &mut self.quick {
            *touch = quick::draw(c, &settings, &status);
        }
        if let Some(message) = &mut self.message {
            let (_, places) = widgets::dialog(c, &message.title, &message.text, &["OK"]);
            message.close = places[0];
        }
        if settings.dark {
            c.invert(Rect::new(0.0, 0.0, c.width(), c.height()));
        }
        Ok(())
    }
}
