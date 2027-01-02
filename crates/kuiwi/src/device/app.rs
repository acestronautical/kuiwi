use std::{
    os::fd::RawFd,
    process::Command,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use kuiwi_book::PageStyle;
use kuiwi_ui::{Calibre, Canvas, Host, Input, Place, PowerChoice, Receiving, Shell};

use super::clock::since_start;
use super::drive::{Asked, Driver};
use super::frame::{Area, Turn, clean};
use super::guard;
use super::input::{Hand, Hands};
use super::screen::{How, Screen};
use crate::backoff::lull;
use crate::gestures::Gestures;
use crate::machine::{Hardware, Machine, Places};
#[cfg(not(feature = "kobo"))]
use crate::kindle as ours;
#[cfg(feature = "kobo")]
use crate::kobo as ours;

/// How often to look at the clock, the battery and the cable.
const TICK: Duration = Duration::from_secs(1);
/// After dragging, how long until it is over.
const CALM: Duration = Duration::from_millis(300);
/// How long it must be held another way before the page turns.
const DWELL: Duration = Duration::from_millis(500);
/// People tap again when nothing happens for this long, and that would do something on the next screen.
const STUCK: Duration = Duration::from_secs(1);

/// How long to hold the power button for its menu.
const HOLD: Duration = Duration::from_secs(1);
/// A Kindle may take letting go after a hold for a press, and go to sleep. It does so within this time.
const AFTER_HOLD: Duration = Duration::from_millis(1500);

fn wait(files: &[RawFd], most: Option<Duration>) {
    let mut files: Vec<_> = files.iter().map(|fd| libc::pollfd { fd: *fd, events: libc::POLLIN, revents: 0 }).collect();
    let most = most.map_or(-1, |most| most.as_micros().div_ceil(1000) as i32);
    // SAFETY: the list lives until the call ends. Being interrupted only means looking sooner.
    unsafe { libc::poll(files.as_mut_ptr(), files.len() as libc::nfds_t, most) };
}

struct App {
    shell: Shell<Machine<ours::Device>>,
    canvas: Canvas,
    cursor: Option<(f32, f32)>,
    screen: Screen,
    panel: Vec<u8>,
    flipped: bool,
    turn: Turn,
    /// The screen turns everything over by itself.
    turned_over: bool,
    /// Where the foot of the page is on the panel.
    foot: Area,
    /// Drawn quickly, and still to be tidied.
    rough: Option<Area>,
    /// How many of those there were, and when the last was.
    quick: (u32, Instant),
    /// How many since the last flash.
    pages: u32,
    /// The next picture flashes, whatever the count.
    due: bool,
    chapter: Option<usize>,
    /// The book that is open, as `guard` was told.
    open: Option<std::path::PathBuf>,
    /// What was on the screen last, and whether it was only a page.
    place: Place,
    reading: bool,
}

/// What a step from SSH comes to.
enum Driven {
    Inputs(Vec<Input>),
    Says(Vec<u8>),
    Awake(Option<Instant>),
}

impl App {
    /// Turns what has been drawn to match how it is held.
    fn turn_picture(&mut self, sideways: bool) {
        self.turn = Turn::new(sideways, self.flipped);
        let turned_over = self.screen.is_turned_over();
        if turned_over != self.turned_over {
            self.turned_over = turned_over;
            self.screen.forget();
        }
        let turn = if turned_over { self.turn.opposite() } else { self.turn };
        turn.apply(&self.canvas.gray, self.screen.view.size, &mut self.panel);
        clean(&mut self.panel);
        let (w, h) = self.canvas.size();
        let (w, h, high) = (w as usize, h as usize, (60.0 * self.canvas.scale()) as usize);
        self.foot = turn.area(Area { x: 0, y: h - high, w, h: high }, self.screen.view.size);
    }

    fn draw(&mut self, moving: bool) -> Result<()> {
        let began = Instant::now();
        self.shell.draw(&mut self.canvas)?;
        if let Some((x, y)) = &mut self.cursor {
            let (w, h) = self.canvas.size();
            *x = x.min(w as f32 - 1.0);
            *y = y.min(h as f32 - 1.0);
            let (x, y) = (*x / self.canvas.scale(), *y / self.canvas.scale());
            for (width, gray) in [(8.0, 255), (4.0, 0)] {
                self.canvas.lines(&[(x - 16.0, y), (x + 16.0, y)], width, gray);
                self.canvas.lines(&[(x, y - 16.0), (x, y + 16.0)], width, gray);
            }
        }
        let drawn = began.elapsed();
        let (w, h) = self.canvas.size();
        self.turn_picture(w > h);
        let whole = self.screen.view.size.0 * self.screen.view.size.1;
        let every = self.shell.settings().flash_every;
        let reading = self.shell.shows_page();
        let chapter = self.shell.chapter();
        let new_chapter = reading && std::mem::replace(&mut self.chapter, chapter) != chapter;
        let was_reading = std::mem::replace(&mut self.reading, reading);
        let place = self.shell.place();
        // Covers leave traces that only a flash takes away.
        let elsewhere = std::mem::replace(&mut self.place, place) != place;
        let tried = self.shell.refresh();
        let (pages, due) = (&mut self.pages, &mut self.due);
        let shown = Instant::now();
        let area = self.screen.show(&self.panel, self.foot, |area| {
            if let Some(tried) = tried {
                return tried.into();
            }
            if elsewhere {
                (*pages, *due) = (0, false);
                return How::Flash;
            }
            if moving {
                return How::Quick;
            }
            if area.size() * 2 < whole {
                return How::Quiet;
            }
            *pages += 1;
            let enough = match every {
                0 => new_chapter,
                1 => reading,
                _ => *pages > every,
            };
            if enough || *due {
                (*pages, *due) = (0, false);
                How::Flash
            } else if reading && was_reading {
                How::Page
            } else {
                // Pictures and menus need every gray.
                How::Quiet
            }
        })?;
        if let Some(area) = area {
            if moving {
                self.rough = Some(self.rough.map_or(area, |rough| rough.both(area)));
                self.quick = (self.quick.0 + 1, Instant::now());
            }
            println!("drew {}x{} in {} + {} ms", area.w, area.h, drawn.as_millis(), (began.elapsed() - drawn).as_millis());
        }
        if tried.is_some() {
            self.screen.wait();
            self.shell.refreshed(shown.elapsed().as_millis());
            return self.draw(false);
        }
        Ok(())
    }

    fn sleep(&mut self) -> Result<()> {
        let began = Instant::now();
        self.shell.draw_asleep(&mut self.canvas);
        self.turn_picture(false);
        let drawn = began.elapsed();
        let shown = self.screen.show(&self.panel, self.foot, |_| How::Flash);
        self.rough = None;
        // While the screen is busy with that, so that nobody waits for it.
        self.shell.save_all()?;
        shown?;
        self.shell.host.receive(false);
        self.shell.host.stop_twin();
        self.shell.stop_guests();
        let saved = began.elapsed();
        // It stops soon after, which would leave half a picture.
        self.screen.wait();
        println!("the sleep picture was there after {} ms, drawn in {}, with the rest done at {}", began.elapsed().as_millis(), drawn.as_millis(), saved.as_millis());
        Ok(())
    }

    /// What someone at the other end of SSH wants.
    fn drive(&mut self, step: &str, asleep: bool) -> Result<Driven> {
        let (what, rest) = step.split_once(':').unwrap_or((step, ""));
        let (w, h) = self.canvas.size();
        let s = self.canvas.scale();
        match what {
            "sleep" | "wake" => {
                if asleep == (what == "wake") {
                    self.shell.host.device.sleep();
                }
                return Ok(Driven::Inputs(Vec::new()));
            }
            "state" => {
                let status = self.shell.host.status();
                let book = self.shell.open_book().map(|book| book.display().to_string());
                let state = serde_json::json!({
                    "version": env!("CARGO_PKG_VERSION"), "asleep": asleep, "place": format!("{:?}", self.shell.place()), "book": book,
                    "screen": [w, h], "battery": status.battery, "charging": status.charging, "online": status.online, "airplane": status.airplane,
                    "twin": format!("{:?}", self.shell.host.twins.state()), "guest": self.shell.host.guest().map(|guest| format!("{guest:?}")),
                });
                return Ok(Driven::Says(format!("{state:#}\n").into_bytes()));
            }
            // For so many minutes, or no longer.
            "awake" => {
                let minutes: u64 = rest.parse().context("for how many minutes?")?;
                return Ok(Driven::Awake((minutes > 0).then(|| Instant::now() + Duration::from_secs(60 * minutes))));
            }
            _ if asleep => anyhow::bail!("it is asleep"),
            "shot" => {
                let mut picture = format!("P5\n{w} {h}\n255\n").into_bytes();
                picture.extend_from_slice(&self.canvas.gray);
                return Ok(Driven::Says(picture));
            }
            // Everything on the screen that has words, and where to tap it.
            "read" => {
                let lines: String = self.canvas.said.iter().map(|(text, (x, y))| format!("{x:.0},{y:.0}\t{text}\n")).collect();
                return Ok(Driven::Says(lines.into_bytes()));
            }
            _ => {}
        }
        let at = match what {
            "press" => self.canvas.find_said(rest).with_context(|| format!("nothing here says {rest:?}"))?,
            // The arrow and the cross at the top of most screens, and the handle that opens the quick panel.
            "leave" => (58.0 * s, 158.0 * s),
            "close" => (w as f32 - 57.0 * s, 158.0 * s),
            "menu" => (w as f32 / 2.0, 28.0 * s),
            _ => return crate::steps::inputs(step)?.map(Driven::Inputs).with_context(|| format!("there is no step {step:?}")),
        };
        Ok(Driven::Inputs(vec![Input::Tap { x: at.0, y: at.1 }]))
    }

    /// Leaves something to look at while the computer has the drive.
    fn share(&mut self) -> Result<()> {
        let unkindle = std::path::Path::new(ours::RUN);
        // Older versions of Unkindle cannot change the picture once the computer has the drive.
        let changes = !self.screen.about.sunxi && !self.screen.about.five_way() && unkindle.join("show-picture").exists();
        self.shell.draw_sharing(&mut self.canvas, !changes);
        self.turn_picture(false);
        self.screen.show(&self.panel, self.foot, |_| How::Flash)?;
        self.screen.wait();
        // Without this, Unkindle writes a message of its own over it.
        let _ = std::fs::write(unkindle.join("drawn"), "");
        if changes {
            self.shell.draw_sharing(&mut self.canvas, true);
            self.turn_picture(false);
            let _ = std::fs::write(unkindle.join("connected"), self.screen.leave(&self.panel));
        }
        Ok(())
    }

    /// Restarts the device, or leaves it to the maker's software.
    fn leave(&mut self, choice: PowerChoice) -> Result<()> {
        self.shell.save_all()?;
        self.shell.draw_leaving(&mut self.canvas, choice);
        self.turn_picture(false);
        self.screen.show(&self.panel, self.foot, |_| How::Flash)?;
        self.screen.wait();
        println!("{choice:?} from the power menu");
        guard::done();
        let command = ours::leaving(choice);
        let done = Command::new("/bin/sh").args(["-c", command]).status();
        anyhow::ensure!(done.is_ok_and(|status| status.success()), "{choice:?} did not work");
        // It is on its way down. Ending here would only have Kuiwi started again.
        std::thread::sleep(Duration::from_secs(60));
        Ok(())
    }

    /// Leaves a picture for Unkindle to show when seven presses of the power button go back to Kobo's software, as Kuiwi is not
    /// asked about those. Amazon's interface has one of its own.
    #[cfg(feature = "kobo")]
    fn prepare_leaving(&mut self) {
        self.shell.draw_leaving(&mut self.canvas, PowerChoice::Stock);
        self.turn_picture(false);
        let _ = std::fs::write(std::path::Path::new(ours::RUN).join("leaving"), self.screen.leave(&self.panel));
        self.due = true;
    }

    fn wake(&mut self) -> Result<()> {
        if self.shell.is_touch_off() && !self.shell.has_power_menu() {
            self.shell.input(&self.canvas, Input::Power)?;
        }
        self.screen.forget();
        self.due = true;
        self.draw(false)
    }
}

/// Whether a cable makes a network instead of a drive.
pub fn has_cable_network() -> bool {
    ours::has_cable_network()
}

pub fn start() -> Result<()> {
    let home = std::env::current_exe()?.parent().context("Kuiwi has no folder")?.to_path_buf();
    let screen = Screen::open()?;
    let (w, h) = screen.view.size;
    let dpi = match (screen.about.dpi, screen.view.panel.0) {
        (0, 600) => 167,
        (0, 758) => 212,
        (0, _) => 300,
        (dpi, _) => u32::from(dpi),
    };
    let mut hands = Hands::open(screen.view, screen.about)?;
        let places = Places {
        books: vec![ours::BOOKS.into()],
        data: home.join("data"),
        extras: ours::DRIVE.into(),
        home: home.clone(),
        fonts: vec![home.join("assets/fonts")],
        dictionary: home.join("assets/dictionary/english.dict"),
        web: home.join("kuiwi-web"),
    };
    std::fs::create_dir_all(&places.data)?;
    for folder in ours::INNER {
        super::hidden::hide(std::path::Path::new(folder));
    }
    let model = String::from_utf8_lossy(&screen.about.name);
    let (device, mut power) = ours::open(hands.has_buttons(), &places.data, model.trim_end_matches('\0'))?;
    let style = PageStyle { fallbacks: kuiwi_book::fallbacks(&home.join("assets/symbols")), ..PageStyle::new(w as u32, h as u32, dpi) };
    let mut canvas = Canvas::new(w as u32, h as u32, dpi);
    canvas.add_fallbacks(&style.fallbacks);
    let mut host = Machine::new(device, &places, style, None)?;
    host.set_model(model.trim_end_matches('\0'));
    host.shelf.take_over(ours::before());
    if let Some(fonts) = ours::STOCK_FONTS {
        host.extras.use_stock(std::path::Path::new(fonts));
    }
    host.sort(std::path::Path::new(ours::DRIVE), &places.data);
    let settings = host.shelf.store.settings();
    host.device.follow(&settings);
    let flipped = settings.rotation_lock.unwrap_or_else(|| hands.flipped());
    host.flipped = hands.feels_turns().then_some(flipped);
    let mut app = App {
        shell: Shell::new(host, settings),
        canvas,
        cursor: screen.about.five_way().then_some((w as f32 / 2.0, h as f32 / 2.0)),
        screen,
        panel: Vec::new(),
        flipped,
        turn: Turn::Up,
        turned_over: false,
        foot: Area { x: 0, y: h - 1, w, h: 1 },
        rough: None,
        quick: (0, Instant::now()),
        // Whatever was there before goes with a flash.
        pages: 0,
        due: true,
        chapter: None,
        open: None,
        place: Place::Library,
        reading: false,
    };
    app.shell.host.device.refresh();
    #[cfg(feature = "kobo")]
    // Unkindle cannot replay a refresh that refers to our process's ION layer.
    if !app.screen.about.sunxi && !app.screen.about.five_way() {
        app.prepare_leaving();
    }
    if let Some(accident) = guard::start(std::path::Path::new(ours::RUN)) {
        println!("Kuiwi ended by accident");
        app.shell.tell_of_accident(accident.book.as_deref());
    }
    // It may have been started again in its sleep, by an update or after an accident.
    let mut asleep = power.is_asleep();
    if asleep {
        println!("started while asleep");
        app.sleep()?;
    } else {
        app.draw(false)?;
    }

    let mut gestures = Gestures::default();
    let mut cable = app.shell.host.device.has_cable();
    let mut slept_from = since_start();
    let (mut touched, mut ticked, mut kept_awake) = (Instant::now(), Instant::now(), Instant::now());
    // When the battery and the network were last looked at, and when the cable last changed.
    let (mut refreshed, mut plugged) = (Instant::now(), Instant::now());
    // Which way it is now held, since then.
    let mut turning = (hands.flipped() != flipped).then(|| (!flipped, Instant::now()));
    let mut stuck = false;
    // Someone at the other end of SSH, and until when they want it awake.
    let driver = Driver::listen();
    let (mut asked, mut awake): (Option<Asked>, Option<Instant>) = (None, None);
    let mut pause = Some(Duration::ZERO);
    // Since when the power button is down, whether that has brought up the menu, and when it was let go after that.
    let (mut pressed, mut holding, mut let_go): (Option<Instant>, bool, Option<Instant>) = (None, false, None);
    // A new version is kept once it has run for a while.
    let mut unproven = Some(Instant::now());
    loop {
        let mut files = hands.files();
        files.push(power.file());
        files.extend(driver.file());
        let hold = pressed.map(|since: Instant| HOLD.saturating_sub(since.elapsed()));
        // Not while the power button is down, as that may be to wake it.
        let rest = if asleep && pressed.is_none() { app.shell.host.device.rest() } else { None };
        guard::waiting();
        wait(&files, [hold, rest, pause.filter(|_| !asleep)].into_iter().flatten().min());
        guard::working();
        let now = Instant::now();

        match power.read()? {
            Some(true) if !asleep && (holding || let_go.is_some_and(|at| at.elapsed() < AFTER_HOLD)) => {
                println!("waking up again, for the power menu");
                (asleep, slept_from) = (true, since_start());
                app.shell.host.device.sleep();
            }
            Some(true) if !asleep => {
                println!("going to sleep with the battery at {}%", app.shell.host.status().battery);
                (asleep, slept_from) = (true, since_start());
                gestures.clear();
                app.sleep()?;
            }
            Some(false) if asleep => {
                let slept = since_start().saturating_sub(slept_from);
                // Before Wi-Fi comes back, as it may not have to.
                app.shell.slept(slept);
                app.shell.host.device.wake();
                (asleep, touched) = (false, now);
                app.shell.host.device.refresh();
                println!("waking up after {} minutes with the battery at {}%", slept.as_secs() / 60, app.shell.host.status().battery);
                app.wake()?;
            }
            _ => {}
        }

        let mut inputs = Vec::new();
        let mut cursor_moved = false;
        let mut held = false;
        for hand in hands.read()? {
            if let Hand::Held { sideways, flipped } = hand {
                // Whatever the model is said to have.
                app.shell.host.flipped.get_or_insert(app.flipped);
                if app.shell.host.device.is_flat() {
                    continue;
                }
                let (w, h) = app.canvas.size();
                // Some say the same again and again in an unsteady hand.
                let since = turning.filter(|(way, _)| *way == flipped).map_or(now, |(_, since)| since);
                turning = (sideways == (w > h) && flipped != app.flipped).then_some((flipped, since));
                continue;
            }
            if let Hand::Cover { closed } = hand {
                if closed != asleep {
                    app.shell.host.device.sleep();
                }
                continue;
            }
            if hand == Hand::PowerHeld {
                // Unless the menu is there already.
                held = !std::mem::replace(&mut holding, true);
                continue;
            }
            if let Hand::Power { down } = hand {
                pressed = down.then_some(now);
                let was_held = std::mem::take(&mut holding);
                if down {
                    // This starts afresh.
                    let_go = None;
                } else if was_held {
                    let_go = Some(now);
                } else if let_go.is_none_or(|at| at.elapsed() >= AFTER_HOLD) {
                    // Some say twice that it was let go, of which the second is no press.
                    let_go = None;
                    app.shell.host.device.pressed();
                }
                continue;
            }
            if asleep {
                #[cfg(feature = "kobo")]
                if matches!(hand, Hand::Down(..) | Hand::Moved(..) | Hand::Up | Hand::Two(..) | Hand::Apart) {
                    app.shell.host.device.touched_asleep();
                }
                continue;
            }
            touched = now;
            // Meant for what was on the screen before.
            if stuck && matches!(hand, Hand::Down(..) | Hand::Moved(..) | Hand::Up | Hand::Two(..) | Hand::Apart) {
                continue;
            }
            match hand {
                Hand::Pad { dx, dy } => {
                    if let Some((x, y)) = &mut app.cursor {
                        let (w, h) = app.canvas.size();
                        let step = (24.0 * app.canvas.scale()).max(1.0);
                        *x = (*x + step * f32::from(dx)).clamp(0.0, w as f32 - 1.0);
                        *y = (*y + step * f32::from(dy)).clamp(0.0, h as f32 - 1.0);
                        if gestures.is_down() {
                            gestures.moved((*x, *y));
                        }
                        cursor_moved = true;
                    }
                }
                Hand::Select(down) => {
                    if let Some(at) = app.cursor {
                        if down { gestures.down(at, now); } else { inputs.extend(gestures.up()); }
                    }
                }
                Hand::Down(x, y) => gestures.down(app.turn.undo((x, y), app.screen.view.size), now),
                Hand::Moved(x, y) => gestures.moved(app.turn.undo((x, y), app.screen.view.size)),
                Hand::Up => inputs.extend(gestures.up()),
                Hand::Two(a, b) => gestures.two(app.turn.undo(a, app.screen.view.size), app.turn.undo(b, app.screen.view.size)),
                Hand::Apart => inputs.extend(gestures.apart()),
                // Upside down, the lower button is the upper one.
                Hand::Button { upper } => inputs.push(if upper != app.flipped { Input::Forward } else { Input::Back }),
                Hand::Held { .. } | Hand::Power { .. } | Hand::PowerHeld | Hand::Cover { .. } => {}
            }
        }
        stuck = false;
        let long = pressed.take_if(|since| now.duration_since(*since) >= HOLD).is_some() && !holding;
        if long || held {
            println!("the power button is held");
            holding |= long;
            touched = now;
            gestures.clear();
            app.shell.show_power_menu();
            if asleep {
                // This is the button too, so it wakes, and then draws the menu.
                app.shell.host.device.sleep();
            } else {
                app.draw(false)?;
            }
        }
        if asked.is_none() {
            asked = driver.next();
            if let Some(what) = &asked {
                match app.drive(&what.step, asleep) {
                    // The answer comes once the screen has come to rest.
                    Ok(Driven::Inputs(steps)) => {
                        inputs.extend(steps);
                        touched = now;
                    }
                    Ok(Driven::Awake(until)) => awake = until,
                    Ok(Driven::Says(with)) => asked.take().into_iter().for_each(|what| what.answer(Ok(with.clone()))),
                    Err(e) => asked.take().into_iter().for_each(|what| what.answer(Err(anyhow::anyhow!("{e:#}")))),
                }
            }
        }
        if asleep {
            // Putting it to sleep, or waking it, is done by now.
            asked.take_if(|what| what.is_late()).into_iter().for_each(|what| what.answer(Ok(Vec::new())));
            continue;
        }
        let mut moving = false;
        if let Some(progress) = gestures.progress(now) {
            moving = matches!(progress, Input::Move { .. } | Input::Drag { .. });
            inputs.push(progress);
        }
        let locked = app.shell.settings().rotation_lock.is_some();
        if !locked && let Some((flipped, _)) = turning.take_if(|(_, since)| now.duration_since(*since) >= DWELL) {
            println!("turned {}", if flipped { "upside down" } else { "upright" });
            app.flipped = flipped;
            app.shell.host.flipped = Some(flipped);
            // All of the last picture is in the wrong place.
            app.due = true;
            app.draw(false)?;
        }
        let busy = !inputs.is_empty();
        let mut redraw = cursor_moved;
        for input in inputs {
            let began = Instant::now();
            redraw |= app.shell.input(&app.canvas, input)?;
            // What someone types is nobody's business.
            if began.elapsed() > Duration::from_millis(60) && !matches!(input, Input::Key(_)) {
                println!("answered {input:?} in {} ms", began.elapsed().as_millis());
            }
        }
        if app.shell.restarting {
            app.shell.save_all()?;
            println!("starting again");
            let updating = app.shell.host.update() == Some(kuiwi_ui::Update::Restart);
            app.shell.draw_reloading(&mut app.canvas, updating);
            app.turn_picture(false);
            app.screen.show(&app.panel, app.foot, |_| How::Flash)?;
            app.screen.wait();
            guard::done();
            // Unkindle starts it again, and does not count this as a crash.
            std::process::exit(143);
        }
        match app.shell.power.take() {
            Some(choice) => app.leave(choice)?,
            None => {}
        }
        if app.shell.leaving {
            app.shell.save_all()?;
            app.share()?;
            guard::done();
            println!("closing for a computer");
            return Ok(());
        }
        if redraw {
            app.draw(moving)?;
        }
        if busy && now.elapsed() > STUCK {
            println!("stood still for {} ms", now.elapsed().as_millis());
            stuck = true;
            gestures.clear();
        }
        if busy {
            pause = Some(Duration::ZERO);
            continue;
        }

        if now.duration_since(ticked) >= TICK {
            ticked = now;
            if unproven.take_if(|since| now.duration_since(*since) > Duration::from_secs(15)).is_some()
                && let Some(updater) = &app.shell.host.updater
            {
                updater.confirm();
            }
            let has_cable = app.shell.host.device.has_cable();
            if has_cable != cable {
                plugged = now;
            }
            let status = app.shell.host.status();
            // Wi-Fi may be about to connect, and a Kobo's light follows the room only when it is looked at.
            let changing = !status.airplane && !status.online || cfg!(feature = "kobo") && status.lights.auto == Some(true);
            if changing || app.shell.host.needs_wifi() || now.duration_since(refreshed) >= lull(now.duration_since(touched.max(plugged))) {
                refreshed = now;
                app.shell.host.device.refresh();
            }
            let turned = app.screen.is_turned_over() != app.turned_over;
            if has_cable != cable {
                cable = has_cable;
                if (cable && ours::shares_drive() && app.shell.offer_to_share()) || (!cable && app.shell.stop_offering()) {
                    app.draw(false)?;
                }
            }
            if turned {
                app.draw(false)?;
            }
            // Sleep would cut off what is on its way.
            if app.shell.host.fetcher.is_busy()
                || app.shell.host.uploads.is_busy()
                || matches!(app.shell.host.calibre(), Calibre::Connected { now: Some(_), .. })
                || matches!(app.shell.host.receiving(), Receiving::On { now: Some(_), .. })
                || app.shell.host.twins.is_busy()
                || awake.is_some_and(|until| now < until)
            {
                touched = now;
            }
            let limit = Duration::from_secs(60 * u64::from(app.shell.settings().sleep_after));
            if now.duration_since(touched) >= limit && ours::is_in_use() {
                touched = now;
            }
            if now.duration_since(touched) >= limit {
                app.shell.host.device.sleep();
                // Until the answer comes.
                touched = now;
            } else if now.duration_since(kept_awake) >= Duration::from_secs(60) {
                kept_awake = now;
                app.shell.host.device.stay_awake();
                app.shell.host.device.follow_light();
            }
        }

        // Before it opens, as that is when most goes wrong.
        let open = app.shell.open_book();
        if open != app.open {
            guard::reading(open.as_deref());
            app.open = open;
        }
        let began = Instant::now();
        let news = app.shell.idle()?;
        let took = began.elapsed();
        if took > Duration::from_millis(400) {
            println!("worked for {} ms", took.as_millis());
        }
        if news {
            app.draw(false)?;
        }
        pause = Some(if news || took > Duration::from_millis(3) {
            Duration::ZERO
        } else {
            // Several covers on top of each other only go away with a flash, which waits until nobody is dragging any more.
            let mixed = app.quick.0 > 2 && app.shell.shows_covers();
            let wait = if mixed && app.rough.is_some() { CALM.saturating_sub(app.quick.1.elapsed()) } else { Duration::ZERO };
            if wait.is_zero()
                && !(mixed && gestures.is_down())
                && let Some(rough) = app.rough.take()
            {
                app.quick.0 = 0;
                let how = if mixed { How::Flash } else { How::Quiet };
                if app.screen.show(&app.panel, app.foot, |_| how)?.is_none() {
                    app.screen.redraw(rough, how)?;
                }
            }
            if app.shell.autosave() {
                app.draw(false)?;
            }
            if asked.as_ref().is_some_and(|what| app.shell.settled() && app.rough.is_none() || what.is_late()) {
                asked.take().into_iter().for_each(|what| what.answer(Ok(Vec::new())));
            }
            let calm = if app.shell.settled() && app.rough.is_none() { TICK } else { Duration::from_millis(50) };
            let turn = turning.filter(|_| app.shell.settings().rotation_lock.is_none()).map_or(calm, |(_, since)| DWELL.saturating_sub(since.elapsed()));
            calm.min(turn).min(gestures.due(Instant::now()).unwrap_or(calm))
        });
    }
}
