//! Kuiwi on a web page. The page gives it a drive in memory with books on it, tells it what hands do, and shows its screen.
//! Nothing here goes online, and nothing is kept once the page is closed. See `demo/worker.js`.

// The same files the Kindle version uses, less what needs hardware or the network.
#[allow(dead_code)]
#[path = "../../kuiwi/src/extras.rs"]
mod extras;
#[allow(dead_code)]
#[path = "../../kuiwi/src/gestures.rs"]
mod gestures;
#[allow(dead_code)]
#[path = "../../kuiwi/src/shelf.rs"]
mod shelf;
#[path = "../../kuiwi/src/steps.rs"]
mod steps;
#[allow(dead_code)]
#[path = "../../kuiwi/src/store.rs"]
mod store;
#[path = "../../kuiwi/src/wireless.rs"]
mod wireless;

use std::{
    cell::RefCell,
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use kuiwi_book::{Book, Family, Page, PageStyle};
use kuiwi_dict::Dictionaries;
use kuiwi_ui::state::{BookState, Settings};
use kuiwi_ui::web::{Ask, News};
use kuiwi_ui::{
    BookInfo, Calibre, Canvas, Clock, Extra, Host, Input, Lights, Offer, PowerChoice, Reader, Receiving, Shell, Status, Update, Wireless,
};

use extras::Extras;
use shelf::Shelf;
use store::Store;
use wireless::Pretend;

struct Demo {
    clock: Clock,
    lights: Lights,
    airplane: bool,
    wireless: Pretend,
    shelf: Shelf,
    extras: Extras,
    style: PageStyle,
    found: Option<Result<Vec<Offer>>>,
    calibre: Calibre,
    receiving: Receiving,
}

impl Host for Demo {
    fn status(&self) -> Status {
        Status {
            clock: self.clock,
            battery: 80,
            airplane: self.airplane,
            online: self.wireless.is_online(),
            lights: self.lights,
            buttons: true,
            demo: true,
            ..Status::default()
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

    fn set_clock(&mut self, _clock: Clock) -> Result<()> {
        bail!("the demo keeps the time of your computer")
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

    fn calibre(&self) -> Calibre {
        self.calibre.clone()
    }

    fn connect_calibre(&mut self, on: bool) {
        self.calibre = if on { Calibre::Failed("The demo does not go online.".into()) } else { Calibre::Off };
    }

    fn receiving(&self) -> Receiving {
        self.receiving.clone()
    }

    fn receive(&mut self, on: bool) {
        self.receiving = if on { Receiving::Failed("The demo does not go online.".into()) } else { Receiving::Off };
    }

    fn update(&self) -> Option<Update> {
        None
    }

    fn look_for_update(&mut self) {}

    fn get_update(&mut self) {}

    fn has_web(&self) -> bool {
        false
    }

    fn ask_web(&mut self, _ask: &Ask) -> Result<()> {
        bail!("the demo has no web browser")
    }

    fn web_news(&mut self) -> Option<News> {
        None
    }

    fn stop_web(&mut self) {}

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

    // The page says so instead, with "refresh".
    fn has_news(&mut self) -> bool {
        false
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

    fn find_details(&mut self, _book: &BookInfo, online: bool) {
        self.found = Some(if online { Err(anyhow::anyhow!("The demo does not go online")) } else { Ok(Vec::new()) });
    }

    fn found_details(&mut self) -> Option<Result<Vec<Offer>>> {
        self.found.take()
    }

    fn change_details(&mut self, book: &BookInfo, new: Option<&Offer>) -> Result<()> {
        self.shelf.change_details(&book.path, new)
    }

    fn open(&mut self, book: &BookInfo, settings: &Settings) -> Result<Reader> {
        let mut settings = settings.clone();
        // Those the page has not fetched yet.
        if !self.extras.families.iter().any(|family| family.name == settings.look.family) {
            settings.look.family = "Libron".into();
        }
        let mut style = self.style.clone();
        settings.look.apply(&mut style);
        if settings.landscape {
            (style.width, style.height) = (style.height, style.width);
        }
        let font = self.extras.families.iter().find(|family| family.name == style.family).context("the font is missing")?;
        let mut state = self.shelf.state(&book.path)?;
        state.opened = shelf::now();
        let pages = Book::open(&book.path, style, &font.files, state.place.as_deref())?;
        Reader::new(pages, book.clone(), self.families(), settings, state)
    }

    fn delete(&mut self, book: &BookInfo) -> Result<()> {
        self.shelf.delete(&book.path)
    }

    fn set_finished(&mut self, book: &BookInfo, finished: bool) -> Result<()> {
        let mut state = BookState { finished, ..self.shelf.state(&book.path)? };
        if !finished {
            (state.percent, state.place, state.opened) = (0, None, 0);
        }
        self.shelf.save(&book.path, &state)
    }

    fn join_books(&mut self, books: &[BookInfo], together: bool) -> Result<()> {
        self.shelf.join(books, together)
    }

    fn export(&mut self, _title: &str, _text: &str) -> Result<String> {
        bail!("the demo keeps no files")
    }

    fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        self.shelf.store.save_settings(settings)
    }

    fn save_book(&mut self, book: &BookInfo, state: &BookState) -> Result<()> {
        self.shelf.save(&book.path, state)
    }
}

struct App {
    shell: Shell<Demo>,
    canvas: Canvas,
    asleep: bool,
    touched: Instant,
}

const NOTHING: u32 = 0;
const DRAWN: u32 = 1;
/// Someone chose Restart in the power menu.
const RESTART: u32 = 2;

impl App {
    fn new(width: u32, height: u32, dpi: u32) -> Result<Self> {
        let extras = Extras::new(vec!["/assets/fonts".into()], "/assets/dictionary/english.dict".into(), Path::new("/extras"), Path::new("/data"))?;
        let shelf = Shelf::new(vec!["/documents".into()], Store::open(Path::new("/data"))?);
        let host = Demo {
            clock: Clock { year: 2026, month: 1, day: 1, hour: 12, minute: 0 },
            lights: Lights { brightness: Some(16), auto: Some(false), warmth: Some(4) },
            airplane: true,
            wireless: Pretend::new(),
            shelf,
            extras,
            style: PageStyle::new(width, height, dpi),
            found: None,
            calibre: Calibre::Off,
            receiving: Receiving::Off,
        };
        let settings = host.shelf.store.settings();
        Ok(Self { shell: Shell::new(host, settings), canvas: Canvas::new(width, height, dpi), asleep: false, touched: Instant::now() })
    }

    fn draw(&mut self) -> Result<u32> {
        self.shell.draw(&mut self.canvas)?;
        Ok(DRAWN)
    }

    fn sleep(&mut self) -> Result<u32> {
        self.asleep = true;
        self.shell.save()?;
        self.shell.draw_asleep(&mut self.canvas);
        Ok(DRAWN)
    }

    fn wake(&mut self) -> Result<u32> {
        self.asleep = false;
        if self.shell.is_touch_off() && !self.shell.has_power_menu() {
            self.shell.input(&self.canvas, Input::Power)?;
        }
        self.draw()
    }

    fn step(&mut self, step: &str) -> Result<u32> {
        if step != "refresh" {
            self.touched = Instant::now();
        }
        match (step, self.asleep) {
            ("power", false) => return self.sleep(),
            ("power:hold", true) => {
                self.shell.show_power_menu();
                return self.wake();
            }
            ("refresh", true) => {
                self.shell.look_again();
                return Ok(NOTHING);
            }
            // On a Kindle only the power button does this, but here not everyone finds it.
            (_, true) if step == "power" || step.starts_with("swipe") || step.starts_with("tap") => return self.wake(),
            (_, true) => return Ok(NOTHING),
            _ => {}
        }
        let mut redraw = match step {
            "power:hold" => {
                self.shell.show_power_menu();
                true
            }
            "refresh" => {
                self.shell.look_again();
                true
            }
            _ => false,
        };
        for input in steps::inputs(step)?.unwrap_or_default() {
            redraw |= self.shell.input(&self.canvas, input)?;
        }
        match self.shell.power.take() {
            Some(PowerChoice::ScreenOff) => return self.sleep(),
            Some(_) => {
                self.shell.draw_leaving(&mut self.canvas, PowerChoice::Restart);
                return Ok(DRAWN | RESTART);
            }
            None => {}
        }
        if redraw { self.draw() } else { Ok(NOTHING) }
    }

    fn idle(&mut self) -> Result<u32> {
        if self.asleep {
            return Ok(NOTHING);
        }
        let limit = Duration::from_secs(60 * u64::from(self.shell.settings().sleep_after));
        if !limit.is_zero() && self.touched.elapsed() >= limit {
            return self.sleep();
        }
        self.shell.save()?;
        if self.shell.idle()? { self.draw() } else { Ok(NOTHING) }
    }
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn with(act: impl FnOnce(&mut App) -> Result<u32>) -> u32 {
    APP.with_borrow_mut(|app| {
        let Some(app) = app else { return NOTHING };
        act(app).unwrap_or_else(|e| {
            eprintln!("{e:#}");
            NOTHING
        })
    })
}

/// Starts Kuiwi, once its drive is there. Returns 0 if it could not.
#[unsafe(no_mangle)]
pub extern "C" fn start(width: u32, height: u32, dpi: u32) -> u32 {
    match App::new(width, height, dpi) {
        Ok(app) => {
            APP.set(Some(app));
            with(App::draw)
        }
        Err(e) => {
            eprintln!("{e:#}");
            NOTHING
        }
    }
}

/// Room for the text of a step. It is there until the next one.
#[unsafe(no_mangle)]
pub extern "C" fn text(length: usize) -> *mut u8 {
    TEXT.with_borrow_mut(|text| {
        text.clear();
        text.resize(length, 0);
        text.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn step() -> u32 {
    let step = TEXT.with_borrow(|text| String::from_utf8_lossy(text).into_owned());
    with(|app| app.step(&step))
}

/// Does a little of what is waiting to be done.
#[unsafe(no_mangle)]
pub extern "C" fn idle() -> u32 {
    with(App::idle)
}

/// Whether there is nothing left to do until something happens.
#[unsafe(no_mangle)]
pub extern "C" fn settled() -> u32 {
    with(|app| Ok((app.asleep || app.shell.settled()).into()))
}

#[unsafe(no_mangle)]
pub extern "C" fn clock(year: i32, month: u32, day: u32, hour: u32, minute: u32) {
    with(|app| {
        app.shell.host.clock = Clock { year, month, day, hour, minute };
        Ok(NOTHING)
    });
}

/// One byte for each pixel.
#[unsafe(no_mangle)]
pub extern "C" fn screen() -> *const u8 {
    APP.with_borrow(|app| app.as_ref().map_or(std::ptr::null(), |app| app.canvas.gray.as_ptr()))
}

#[unsafe(no_mangle)]
pub extern "C" fn width() -> u32 {
    with(|app| Ok(app.canvas.size().0))
}

#[unsafe(no_mangle)]
pub extern "C" fn height() -> u32 {
    with(|app| Ok(app.canvas.size().1))
}

#[unsafe(no_mangle)]
pub extern "C" fn asleep() -> u32 {
    with(|app| Ok(app.asleep.into()))
}

/// Brightness and warmth, 8 bits each.
#[unsafe(no_mangle)]
pub extern "C" fn lights() -> u32 {
    with(|app| {
        let lights = app.shell.host.lights;
        Ok(u32::from(lights.brightness.unwrap_or(0)) << 8 | u32::from(lights.warmth.unwrap_or(0)))
    })
}
