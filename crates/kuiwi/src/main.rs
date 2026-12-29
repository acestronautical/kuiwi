//! Kuiwi on a computer.
//!
//! kuiwi FOLDER|BOOK... [--port 8780] [--screen 1264x1680@300] [--data DIR] [--font NAME] [--fonts DIR]... [--no-kerning]
//!
//! Shows a library of everything given, or opens it if it is one book. Opens in a web browser. With --do, runs steps instead and then ends:
//! tap:X,Y  hold:X,Y  drag:X,Y  drop  swipe:X,Y,X,Y  move:X,Y,X,Y  scroll:down  next  back  type:TEXT  key:enter  page:N  wait:MS  shot:FILE.pgm

mod extras;
mod lookup;
mod shelf;
mod store;
mod view;
mod wireless;

use std::{io::Write, path::PathBuf, rc::Rc, time::Duration};

use anyhow::{Context, Result, bail};
use chrono::{Datelike, Local, TimeDelta, TimeZone, Timelike};
use extras::Extras;
use kuiwi_book::{Book, Family, Page, PageStyle};
use kuiwi_ui::state::{BookState, Settings};
use kuiwi_dict::Dictionaries;
use kuiwi_ui::{BookInfo, Canvas, Clock, Extra, Host, Input, Key, Lights, Offer, Reader, Shell, Status, Way, Wireless};
use shelf::Shelf;
use store::Store;
use wireless::Pretend;

/// How far a finger may slip and still tap, in pixels.
const SLOP: f32 = 28.0;

struct Options {
    books: Vec<PathBuf>,
    port: u16,
    screen: (u32, u32, u32),
    data: PathBuf,
    /// Instead of the font in the settings.
    font: Option<String>,
    fonts: Vec<PathBuf>,
    kerning: bool,
    steps: Vec<String>,
}

fn options() -> Result<Options> {
    let mut found = Options {
        books: Vec::new(),
        port: 8780,
        screen: (1264, 1680, 300),
        data: std::env::var_os("HOME").map_or_else(|| ".kuiwi".into(), |home| PathBuf::from(home).join(".kuiwi")),
        font: None,
        fonts: vec![PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts"))],
        kerning: true,
        steps: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--port" => found.port = value()?.parse()?,
            "--screen" => {
                let text = value()?;
                let numbers: Vec<u32> = text.split(['x', '@']).filter_map(|n| n.parse().ok()).collect();
                let [w, h, dpi] = numbers[..] else { bail!("--screen looks like 1264x1680@300") };
                found.screen = (w, h, dpi);
            }
            "--data" => found.data = value()?.into(),
            "--font" => found.font = Some(value()?),
            "--fonts" => found.fonts.push(value()?.into()),
            "--no-kerning" => found.kerning = false,
            "--do" => found.steps.push(value()?),
            _ if arg.starts_with("--") => bail!("there is no option {arg}"),
            _ => found.books.push(arg.into()),
        }
    }
    if found.books.is_empty() {
        bail!("usage: kuiwi FOLDER|BOOK... [--port 8780] [--screen 1264x1680@300] [--font NAME] [--fonts DIR]");
    }
    Ok(found)
}

fn finger(from: (f32, f32), to: (f32, f32)) -> Input {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs().max(dy.abs()) < SLOP {
        return Input::Tap { x: from.0, y: from.1 };
    }
    let way = match (dx.abs() > dy.abs(), dx > 0.0, dy > 0.0) {
        (true, true, _) => Way::Right,
        (true, false, _) => Way::Left,
        (false, _, true) => Way::Down,
        (false, _, false) => Way::Up,
    };
    Input::Swipe { way, from, to }
}

/// A computer standing in for a Kindle. The lights, Wi-Fi and Bluetooth only pretend.
struct Desktop {
    shelf: Shelf,
    extras: Extras,
    style: PageStyle,
    font: Option<String>,
    lights: Lights,
    airplane: bool,
    wireless: Pretend,
    lookup: Option<lookup::Search>,
    /// How far the pretend clock is from the real one.
    ahead: TimeDelta,
}

impl Host for Desktop {
    fn status(&self) -> Status {
        let now = Local::now() + self.ahead;
        Status {
            clock: Clock { year: now.year(), month: now.month(), day: now.day(), hour: now.hour(), minute: now.minute() },
            time: String::new(),
            storage: self.shelf.storage(),
            battery: 80,
            charging: false,
            airplane: self.airplane,
            online: self.wireless.is_online(),
            lights: self.lights,
            buttons: true,
        }
    }

    fn set_lights(&mut self, lights: Lights) {
        // As if the room were well lit.
        let brightness = if lights.auto == Some(true) { Some(16) } else { lights.brightness };
        self.lights = Lights { brightness, ..lights };
    }

    fn set_airplane(&mut self, on: bool) {
        self.airplane = on;
        self.wireless.airplane(on);
    }

    fn wireless(&mut self) -> Wireless {
        self.wireless.now(self.airplane)
    }

    fn scan(&mut self) {
        self.wireless.scan();
    }

    fn join(&mut self, name: &str, password: Option<&str>) {
        self.wireless.join(name, password);
    }

    fn leave(&mut self) {
        self.wireless.leave();
    }

    fn forget_network(&mut self, name: &str) {
        self.wireless.forget(name);
    }

    fn set_bluetooth(&mut self, on: bool) {
        self.wireless.bluetooth(on);
    }

    fn search_devices(&mut self) {
        self.wireless.search();
    }

    fn link_device(&mut self, id: &str, on: bool) {
        self.wireless.link_device(id, on);
    }

    fn forget_device(&mut self, id: &str) {
        self.wireless.forget_device(id);
    }

    fn set_clock(&mut self, clock: Clock) -> Result<()> {
        let time = Local.with_ymd_and_hms(clock.year, clock.month, clock.day, clock.hour, clock.minute, 0).earliest();
        self.ahead = time.context("there is no such time")? - Local::now();
        Ok(())
    }

    fn families(&self) -> Vec<Family> {
        self.extras.families.clone()
    }

    fn dictionaries(&self) -> Rc<Dictionaries> {
        self.extras.dictionaries.clone()
    }

    fn extras(&self) -> Vec<Extra> {
        self.extras.list()
    }

    fn delete_extra(&mut self, extra: &Extra) -> Result<()> {
        self.extras.delete(extra)
    }

    fn has_news(&mut self) -> bool {
        self.shelf.has_news() || self.extras.has_news()
    }

    fn export(&mut self, title: &str, text: &str) -> Result<String> {
        let path = self.shelf.store.export(title, text)?;
        Ok(path.display().to_string())
    }

    fn books(&mut self) -> Vec<BookInfo> {
        self.extras.refresh();
        self.shelf.books()
    }

    fn look_into(&mut self, book: &BookInfo) -> BookInfo {
        self.shelf.look_into(&book.path)
    }

    fn cover(&mut self, book: &BookInfo, width: u32, height: u32) -> Option<Page> {
        self.shelf.cover(&book.path, width, height)
    }

    fn find_details(&mut self, book: &BookInfo, online: bool) {
        self.lookup = Some(if online {
            lookup::Search::online(&book.title, &book.author, &book.language)
        } else {
            lookup::Search::inside(book.path.clone())
        });
    }

    fn found_details(&mut self) -> Option<Result<Vec<Offer>>> {
        let answer = self.lookup.as_ref()?.answer();
        if answer.is_some() {
            self.lookup = None;
        }
        answer
    }

    fn change_details(&mut self, book: &BookInfo, new: Option<&Offer>) -> Result<()> {
        self.shelf.change_details(&book.path, new)
    }

    fn open(&mut self, book: &BookInfo, settings: &Settings) -> Result<Reader> {
        let mut settings = settings.clone();
        if let Some(font) = &self.font {
            settings.look.family.clone_from(font);
        }
        // A font that has been taken away should not stop the book opening.
        if self.font.is_none() && !self.extras.families.iter().any(|family| family.name == settings.look.family) {
            settings.look.family = "Literata".into();
        }
        let mut style = self.style.clone();
        settings.look.apply(&mut style);
        if settings.landscape {
            (style.width, style.height) = (style.height, style.width);
        }
        let font = self
            .extras
            .families
            .iter()
            .find(|family| family.name == style.family)
            .with_context(|| format!("there is no font called {}", style.family))?;
        let mut state = self.shelf.state(&book.path)?;
        state.opened = shelf::now();
        let pages = Book::open(&book.path, style, &font.files)?;
        Reader::new(pages, book.clone(), self.families(), settings, state)
    }

    fn delete(&mut self, book: &BookInfo) -> Result<()> {
        self.shelf.delete(&book.path)
    }

    fn set_finished(&mut self, book: &BookInfo, finished: bool) -> Result<()> {
        let mut state = BookState { finished, ..self.shelf.state(&book.path)? };
        // It starts over, and is no longer the book being read. Highlights and notes stay.
        if !finished {
            (state.percent, state.place, state.opened) = (0, None, 0);
        }
        self.shelf.save(&book.path, &state)
    }

    fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        self.shelf.store.save_settings(settings)
    }

    fn save_book(&mut self, book: &BookInfo, state: &BookState) -> Result<()> {
        self.shelf.save(&book.path, state)
    }
}

struct App {
    shell: Shell<Desktop>,
    canvas: Canvas,
}

impl App {
    fn new(options: &Options) -> Result<Self> {
        let (width, height, dpi) = options.screen;
        let canvas = Canvas::new(width, height, dpi);
        let dictionary = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/dictionary/english.dict");
        let extras = Extras::new(options.fonts.clone(), dictionary.into(), &options.data)?;
        let mut style = PageStyle::new(width, height, dpi);
        style.kerning = options.kerning;
        let shelf = Shelf::new(options.books.clone(), Store::open(&options.data)?);
        let settings = shelf.store.settings();
        let lights = Lights { brightness: Some(12), auto: Some(false), warmth: Some(8) };
        let host = Desktop { shelf, extras, style, font: options.font.clone(), lights, airplane: true, wireless: Pretend::new(), lookup: None, ahead: TimeDelta::zero() };
        let mut shell = Shell::new(host, settings);
        if let [book] = &options.books[..]
            && !book.is_dir()
        {
            if !book.is_file() {
                bail!("there is no book at {}", book.display());
            }
            shell.read(book)?;
        }
        Ok(Self { shell, canvas })
    }

    /// Puts a file someone gave Kuiwi where it belongs. It shows up after a "refresh" step.
    fn add(&mut self, name: &str, file: &mut impl std::io::Read) -> Result<()> {
        let to = self.shell.host.extras.place(name, self.shell.host.shelf.folder())?;
        if to.exists() {
            bail!("there is one with that name already");
        }
        let part = to.with_extension("part");
        let copied = std::fs::File::create(&part).and_then(|mut out| std::io::copy(file, &mut out));
        if let Err(e) = copied.and_then(|_| std::fs::rename(&part, &to)) {
            let _ = std::fs::remove_file(&part);
            return Err(e.into());
        }
        Ok(())
    }

    fn draw(&mut self) -> Result<()> {
        self.shell.draw(&mut self.canvas)
    }

    /// Does one step. Returns whether the screen should be drawn again.
    fn step(&mut self, step: &str) -> Result<bool> {
        let (what, rest) = step.split_once(':').unwrap_or((step, ""));
        let numbers: Vec<f32> = rest.split(',').filter_map(|n| n.parse().ok()).collect();
        let input = match (what, &numbers[..]) {
            ("tap", [x, y]) => Input::Tap { x: *x, y: *y },
            ("swipe", [x, y, to_x, to_y]) => finger((*x, *y), (*to_x, *to_y)),
            ("move", [x, y, to_x, to_y]) => Input::Move { from: (*x, *y), to: (*to_x, *to_y) },
            ("hold", [x, y]) => Input::Hold { x: *x, y: *y },
            ("drag", [x, y]) => Input::Drag { x: *x, y: *y },
            ("drop", _) => Input::Drop,
            ("scroll", _) => Input::Scroll(rest == "down"),
            ("key", _) => Input::Key(match rest {
                "enter" => Key::Enter,
                "backspace" => Key::Backspace,
                _ => bail!("unknown key {rest:?}"),
            }),
            ("type", _) => {
                let mut redraw = false;
                for letter in rest.chars() {
                    redraw |= self.shell.input(&self.canvas, Input::Key(Key::Char(letter)))?;
                }
                return Ok(redraw);
            }
            ("next", _) => Input::Forward,
            ("back", _) => Input::Back,
            ("power", _) => Input::Power,
            ("refresh", _) => {
                self.shell.look_again();
                return Ok(true);
            }
            ("wait", [milliseconds]) => {
                std::thread::sleep(Duration::from_millis(*milliseconds as u64));
                return Ok(true);
            }
            ("page", [n]) => {
                let reader = self.shell.reader().context("no book is open")?;
                return reader.go_to(*n as usize).map(|()| true);
            }
            ("shot", _) => {
                let mut file = std::fs::File::create(rest)?;
                let (width, height) = self.canvas.size();
                write!(file, "P5\n{width} {height}\n255\n")?;
                file.write_all(&self.canvas.gray)?;
                println!("{rest}");
                return Ok(false);
            }
            _ => bail!("unknown step {step:?}"),
        };
        self.shell.input(&self.canvas, input)
    }

    /// Waits until everything has been drawn.
    fn settle(&mut self) -> Result<()> {
        self.draw()?;
        while self.shell.idle()? || !self.shell.settled() {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.draw()
    }
}

fn main() -> Result<()> {
    let options = options()?;
    let mut app = App::new(&options)?;
    if options.steps.is_empty() {
        return view::serve(&mut app, options.port);
    }
    app.settle()?;
    for step in &options.steps {
        app.step(step)?;
        app.settle()?;
    }
    app.shell.save()
}
