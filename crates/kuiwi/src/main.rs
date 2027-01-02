//! Kuiwi on a computer.
//!
//! kuiwi FOLDER|BOOK... [--port 8780] [--screen 1264x1680@300] [--data DIR] [--font NAME] [--fonts DIR]... [--no-kerning]
//!
//! kuiwi --kindle
//!
//! runs on a Kindle's own screen, from the folder it is in.
//!
//! Shows a library of everything given, or opens it if it is one book. Opens in a web browser. With --do, runs steps instead and then ends:
//! tap:X,Y  hold:X,Y  drag:X,Y  drop  swipe:X,Y,X,Y  move:X,Y,X,Y  scroll:down  next  back  type:TEXT  key:enter  page:N  size:N  wait:MS  shot:FILE.pgm

mod backoff;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod backup;
mod before;
mod calibre;
mod catalog;
mod door;
mod extras;
mod fetch;
mod find;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod device;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod gestures;
mod history;
#[cfg(not(feature = "kobo"))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod kindle;
#[cfg(all(feature = "kobo", target_os = "linux"))]
mod kobo;
mod lookup;
mod machine;
mod receive;
mod report;
mod shelf;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod sort;
mod steps;
mod store;
mod sync;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod time;
mod twin;
mod update;
mod usb;
mod view;
mod web;
mod wireless;

use std::{io::Write, path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Datelike, Local, TimeDelta, TimeZone, Timelike};
use kuiwi_book::PageStyle;
use kuiwi_ui::{Blocked, Canvas, Clock, Lights, Shell, Six, Status, Wireless};
use machine::{Hardware, Machine, Places};
use wireless::Pretend;

struct Options {
    books: Vec<PathBuf>,
    port: u16,
    screen: (u32, u32, u32),
    data: PathBuf,
    /// Instead of the font in the settings.
    font: Option<String>,
    fonts: Vec<PathBuf>,
    kerning: bool,
    /// The drive of a Kindle, or a copy, and its library, to try taking over how far books were read.
    before: Option<(PathBuf, PathBuf)>,
    /// A drive whose folder to drop things into is looked at, as on a device.
    drive: Option<PathBuf>,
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
        before: None,
        drive: None,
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
            "--take-over" => found.before = Some((value()?.into(), value()?.into())),
            "--sort" => found.drive = Some(value()?.into()),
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

/// A computer standing in for a Kindle. The lights, Wi-Fi and Bluetooth only pretend.
struct Desktop {
    lights: Lights,
    airplane: bool,
    wireless: Pretend,
    ssh: bool,
    /// How far the pretend clock is from the real one.
    ahead: TimeDelta,
}

/// A clock's reading of a moment.
fn clock(now: DateTime<impl TimeZone>) -> Clock {
    Clock { year: now.year(), month: now.month(), day: now.day(), hour: now.hour(), minute: now.minute() }
}

impl Hardware for Desktop {
    fn status(&self) -> Status {
        Status {
            clock: clock(Local::now() + self.ahead),
            battery: std::env::var("KUIWI_BATTERY").ok().and_then(|percent| percent.parse().ok()).unwrap_or(80),
            // For seeing what that looks like.
            warmth_of_battery: std::env::var("KUIWI_HEAT").ok().and_then(|degrees| degrees.parse().ok()),
            airplane: self.airplane,
            online: self.wireless.is_online(),
            lights: self.lights,
            buttons: true,
            plugged: true,
            ssh: Some(self.ssh),
            unkindle: true,
            ..Status::default()
        }
    }

    fn save_report(&mut self) -> Result<String> {
        Ok("kuiwi-report.txt".into())
    }

    fn blocked(&self) -> Blocked {
        let programs = ["tmd", "rcm", "archive", "phd", "perfd", "demd"].map(str::to_string).to_vec();
        Blocked { offline: true, stopped: 1204, lookups: 1187, sent: 310_000, closed: true, six: Six::Off, programs, running: None }
    }

    fn start_ssh(&mut self) -> Result<()> {
        self.ssh = true;
        Ok(())
    }

    fn stop_ssh(&mut self) {
        self.ssh = false;
    }

    fn ssh_login(&self) -> Option<(String, String)> {
        self.ssh.then(|| ("192.168.0.23".into(), "otter-maple-drum".into()))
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

    fn set_clock(&mut self, clock: Clock) -> Result<()> {
        let time = Local.with_ymd_and_hms(clock.year, clock.month, clock.day, clock.hour, clock.minute, 0).earliest();
        self.ahead = time.context("there is no such time")? - Local::now();
        Ok(())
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
}

struct App {
    shell: Shell<Machine<Desktop>>,
    canvas: Canvas,
}

impl App {
    fn new(options: &Options) -> Result<Self> {
        let (width, height, dpi) = options.screen;
        let mut canvas = Canvas::new(width, height, dpi);
        let mut style = PageStyle::new(width, height, dpi);
        style.fallbacks = kuiwi_book::fallbacks(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/symbols").as_ref());
        canvas.add_fallbacks(&style.fallbacks);
        style.kerning = options.kerning;
        let lights = Lights { brightness: Some(12), auto: Some(false), warmth: Some(8) };
        // In hours, to see another time of day or year.
        let ahead = std::env::var("KUIWI_AHEAD").ok().and_then(|hours| hours.parse().ok()).map_or(TimeDelta::zero(), TimeDelta::hours);
        let device = Desktop { lights, airplane: true, wireless: Pretend::new(), ssh: std::env::var_os("KUIWI_SSH").is_some(), ahead };
        let places = Places {
            books: options.books.clone(),
            data: options.data.clone(),
            extras: options.data.clone(),
            home: options.data.clone(),
            fonts: options.fonts.clone(),
            dictionary: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/dictionary/english.dict").into(),
            web: concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/target/release/kuiwi-web").into(),
        };
        let mut host = Machine::new(device, &places, style, options.font.clone())?;
        if let Some(fonts) = std::env::var_os("KUIWI_STOCK_FONTS") {
            host.extras.use_stock(std::path::Path::new(&fonts));
        }
        if let Some((drive, library)) = &options.before {
            let marks = drive.join("system/fmcache/fmcache.db");
            host.shelf.take_over(before::kindle(library.clone(), marks, options.data.join("before"), drive.clone()));
        }
        if let Some(drive) = &options.drive {
            host.sort(drive, &options.data);
        }
        let settings = host.shelf.store.settings();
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
        let to = self.shell.host.extras.folders(self.shell.host.shelf.folder()).place(name)?;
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
        if let Some(inputs) = steps::inputs(step)? {
            let mut redraw = false;
            for input in inputs {
                redraw |= self.shell.input(&self.canvas, input)?;
            }
            return Ok(redraw);
        }
        let (what, rest) = step.split_once(':').unwrap_or((step, ""));
        match (what, &steps::numbers(rest)[..]) {
            // "newer:1.7.0" is as if that version had been found.
            ("newer", _) => {
                let updater = self.shell.host.updater.as_ref().context("there is no kuiwi-start in the data folder")?;
                updater.pretend(kuiwi_ui::Update::Newer { version: rest.into(), size: 48_000_000, notes: vec!["Something new".into()] });
                self.shell.updates_looked = None;
                self.shell.idle()
            }
            ("power", _) if rest == "hold" => {
                self.shell.show_power_menu();
                Ok(true)
            }
            ("refresh", _) => {
                self.shell.look_again();
                Ok(true)
            }
            ("wait", [milliseconds]) => {
                std::thread::sleep(Duration::from_millis(*milliseconds as u64));
                Ok(true)
            }
            ("size", [n]) => {
                let reader = self.shell.reader().context("no book is open")?;
                let began = std::time::Instant::now();
                reader.set_size(*n as usize)?;
                println!("changed the size in {} ms", began.elapsed().as_millis());
                Ok(true)
            }
            ("page", [n]) => {
                let reader = self.shell.reader().context("no book is open")?;
                reader.go_to(*n as usize).map(|()| true)
            }
            // "shot:connecting=FILE" and "shot:connected=FILE" are what is on the screen while Kuiwi is closed for a computer, and
            // "shot:updating=FILE" while a new version takes over, and "shot:asleep=FILE" while the device sleeps.
            ("shot", _) => {
                let rest = match rest.split_once('=') {
                    Some((when @ ("connecting" | "connected"), file)) => {
                        self.shell.draw_sharing(&mut self.canvas, when == "connected");
                        file
                    }
                    Some(("asleep", file)) => {
                        self.shell.draw_asleep(&mut self.canvas);
                        file
                    }
                    Some(("updating", file)) => {
                        self.shell.draw_reloading(&mut self.canvas, true);
                        file
                    }
                    _ => rest,
                };
                let mut file = std::fs::File::create(rest)?;
                let (width, height) = self.canvas.size();
                write!(file, "P5\n{width} {height}\n255\n")?;
                file.write_all(&self.canvas.gray)?;
                println!("{rest}");
                Ok(false)
            }
            _ => bail!("unknown step {step:?}"),
        }
    }

    /// Waits until everything has been drawn.
    fn settle(&mut self) -> Result<()> {
        self.draw()?;
        loop {
            if self.shell.idle()? {
                // Or it would say so again and again, as when the minute changes.
                self.draw()?;
            } else if self.shell.settled() {
                break;
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.draw()
    }
}

fn main() -> Result<()> {
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).as_deref() == Some(if cfg!(feature = "kobo") { "--kobo" } else { "--kindle" }) {
        return device::start();
    }
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).as_deref() == Some("--drive") {
        return device::drive::ask(std::env::args().skip(2));
    }
    let options = options()?;
    let mut app = App::new(&options)?;
    if options.steps.is_empty() {
        return view::serve(&mut app, options.port);
    }
    if let Some(book) = std::env::var_os("KUIWI_ACCIDENT") {
        app.shell.tell_of_accident(Some(book.as_ref()));
    }
    app.settle()?;
    for step in &options.steps {
        app.step(step)?;
        app.settle()?;
    }
    app.shell.save_all()
}
