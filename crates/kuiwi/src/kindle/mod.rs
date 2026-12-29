//! Kuiwi on a Kindle, started by Unkindle.

#[cfg(target_os = "linux")]
mod checks;
#[cfg(target_os = "linux")]
mod clock;
mod frame;
#[cfg(target_os = "linux")]
mod hardware;
mod hash;
#[cfg(target_os = "linux")]
mod input;
#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
mod ssh;

#[cfg(target_os = "linux")]
pub use app::run;

#[cfg(target_os = "linux")]
mod app {
    use std::{
        io::{ErrorKind, Read},
        os::fd::{AsRawFd, RawFd},
        process::{Child, Command, Stdio},
        time::{Duration, Instant},
    };

    use anyhow::{Context, Result};
    use kuiwi_book::PageStyle;
    use kuiwi_ui::{Calibre, Canvas, Host, Input, Place, PowerChoice, Receiving, Shell};

    use super::frame::{Area, Turn};
    use super::hardware::Kindle;
    use super::input::{Hand, Hands};
    use super::screen::{How, Screen};
    use super::ssh;
    use crate::gestures::Gestures;
    use crate::machine::{Hardware, Machine, Places};

    const BOOKS: &str = "/mnt/us/documents";
    /// Pages between flashes, which clear away what is left of the pages before.
    /// How often to look at the clock, the battery and the cable.
    const TICK: Duration = Duration::from_secs(1);
    /// How long the Kindle must be held another way before the page turns.
    const DWELL: Duration = Duration::from_millis(500);

    /// How long to hold the power button for its menu.
    const HOLD: Duration = Duration::from_secs(1);
    /// The Kindle may take letting go after a hold for a press, and go to sleep. It does so within this time.
    const AFTER_HOLD: Duration = Duration::from_millis(1500);

    /// Hears when the Kindle goes to sleep and wakes.
    struct Power {
        child: Child,
        text: String,
    }

    impl Power {
        fn listen() -> Result<Self> {
            let child = Command::new("lipc-wait-event")
                .args(["-m", "com.lab126.powerd", "goingToScreenSaver,outOfScreenSaver"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .context("cannot listen for the power button")?;
            let power = Self { child, text: String::new() };
            // SAFETY: sets a flag on our end of the pipe.
            unsafe { libc::fcntl(power.file(), libc::F_SETFL, libc::O_NONBLOCK) };
            Ok(power)
        }

        fn file(&self) -> RawFd {
            self.child.stdout.as_ref().map_or(-1, AsRawFd::as_raw_fd)
        }

        /// Whether it has gone to sleep since, or woken. The last one counts.
        fn read(&mut self) -> Result<Option<bool>> {
            let mut bytes = [0; 512];
            let ended = loop {
                let Some(stdout) = &mut self.child.stdout else { break true };
                match stdout.read(&mut bytes) {
                    Ok(0) => break true,
                    Ok(n) => self.text.push_str(&String::from_utf8_lossy(&bytes[..n])),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break false,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => break true,
                }
            };
            let mut asleep = None;
            while let Some((line, rest)) = self.text.split_once('\n') {
                if line.starts_with("goingToScreenSaver") {
                    asleep = Some(true);
                } else if line.starts_with("outOfScreenSaver") {
                    asleep = Some(false);
                }
                self.text = rest.to_string();
            }
            if ended {
                let _ = self.child.wait();
                // Not at once, in case it keeps ending.
                std::thread::sleep(Duration::from_secs(1));
                *self = Self::listen()?;
            }
            Ok(asleep)
        }
    }

    impl Drop for Power {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn wait(files: &[RawFd], most: Option<Duration>) {
        let mut files: Vec<_> = files.iter().map(|fd| libc::pollfd { fd: *fd, events: libc::POLLIN, revents: 0 }).collect();
        let most = most.map_or(-1, |most| most.as_micros().div_ceil(1000) as i32);
        // SAFETY: the list lives until the call ends. Being interrupted only means looking sooner.
        unsafe { libc::poll(files.as_mut_ptr(), files.len() as libc::nfds_t, most) };
    }

    struct App {
        shell: Shell<Machine<Kindle>>,
        canvas: Canvas,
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
        /// How many since the last flash.
        pages: u32,
        /// The next picture flashes, whatever the count.
        due: bool,
        chapter: Option<usize>,
        /// What was on the screen last, and whether it was only a page.
        place: Place,
        reading: bool,
    }

    impl App {
        /// Turns what has been drawn to match how the Kindle is held.
        fn turn_picture(&mut self, sideways: bool) {
            self.turn = Turn::new(sideways, self.flipped);
            let turned_over = self.screen.is_turned_over();
            if turned_over != self.turned_over {
                self.turned_over = turned_over;
                self.screen.forget();
            }
            let turn = if turned_over { self.turn.opposite() } else { self.turn };
            turn.apply(&self.canvas.gray, self.screen.size, &mut self.panel);
            let (w, h) = self.canvas.size();
            let (w, h, high) = (w as usize, h as usize, (60.0 * self.canvas.scale()) as usize);
            self.foot = turn.area(Area { x: 0, y: h - high, w, h: high }, self.screen.size);
        }

        fn draw(&mut self, moving: bool) -> Result<()> {
            let began = Instant::now();
            self.shell.draw(&mut self.canvas)?;
            let drawn = began.elapsed();
            let (w, h) = self.canvas.size();
            self.turn_picture(w > h);
            let whole = self.screen.size.0 * self.screen.size.1;
            let every = self.shell.settings().flash_every;
            let reading = self.shell.shows_page();
            let chapter = self.shell.chapter();
            let new_chapter = reading && std::mem::replace(&mut self.chapter, chapter) != chapter;
            let was_reading = std::mem::replace(&mut self.reading, reading);
            let place = self.shell.place();
            // Covers leave traces that only a flash takes away.
            let elsewhere = std::mem::replace(&mut self.place, place) != place;
            let (pages, due) = (&mut self.pages, &mut self.due);
            let area = self.screen.show(&self.panel, self.foot, |area| {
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
                }
                println!("drew {}x{} in {} + {} ms", area.w, area.h, drawn.as_millis(), (began.elapsed() - drawn).as_millis());
            }
            Ok(())
        }

        fn sleep(&mut self) -> Result<()> {
            self.shell.save_all()?;
            self.shell.host.receive(false);
            self.shell.draw_asleep(&mut self.canvas);
            self.turn_picture(false);
            self.screen.show(&self.panel, self.foot, |_| How::Flash)?;
            self.rough = None;
            // The Kindle stops soon after, which would leave half a picture.
            self.screen.wait();
            Ok(())
        }

        /// Leaves something to look at while the computer has the drive.
        fn share(&mut self) -> Result<()> {
            let unkindle = std::path::Path::new("/var/tmp/unkindle");
            // Older versions of Unkindle cannot change the picture once the computer has the drive.
            let changes = unkindle.join("show-picture").exists();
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

        /// Restarts the Kindle, or leaves it to Amazon's interface.
        fn leave(&mut self, choice: PowerChoice) -> Result<()> {
            self.shell.save_all()?;
            self.shell.draw_leaving(&mut self.canvas, choice);
            self.turn_picture(false);
            self.screen.show(&self.panel, self.foot, |_| How::Flash)?;
            self.screen.wait();
            println!("{choice:?} from the power menu");
            let command = if choice == PowerChoice::Amazon {
                // As seven presses of the power button do. Unkindle then closes Kuiwi.
                let _ = std::fs::write("/var/tmp/unkindle/drawn", "");
                "sync; kill -TERM $(cat /var/tmp/unkindle/pid)"
            } else {
                // Amazon's software is up for a minute before Unkindle can block it. Without Wi-Fi it can do nothing with that.
                // Unkindle turns it on again when it finds the file.
                "if [ \"$(lipc-get-prop com.lab126.cmd wirelessEnable)\" = 1 ] && grep -q wifi-was-on /mnt/us/unkindle/unkindle.sh; then
                    : >/mnt/us/unkindle/wifi-was-on
                    lipc-set-prop com.lab126.cmd wirelessEnable 0
                fi
                sync
                reboot || shutdown -r now"
            };
            let done = Command::new("/bin/sh").args(["-c", command]).status();
            anyhow::ensure!(done.is_ok_and(|status| status.success()), "{choice:?} did not work");
            // It is on its way down. Ending here would only have Kuiwi started again.
            std::thread::sleep(Duration::from_secs(60));
            Ok(())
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

    pub fn run() -> Result<()> {
        let home = std::env::current_exe()?.parent().context("Kuiwi has no folder")?.to_path_buf();
        let screen = Screen::open()?;
        let (w, h) = screen.size;
        let dpi = match w {
            600 => 167,
            758 => 212,
            _ => 300,
        };
        let mut hands = Hands::open(screen.size)?;
        let mut power = Power::listen()?;
        let places = Places {
            books: vec![BOOKS.into()],
            data: home.join("data"),
            extras: home.clone(),
            fonts: vec![home.join("assets/fonts")],
            dictionary: home.join("assets/dictionary/english.dict"),
            web: home.join("kuiwi-web"),
        };
        std::fs::create_dir_all(&places.data)?;
        let kindle = Kindle::new(hands.has_buttons(), &places.data);
        let mut host = Machine::new(kindle, &places, PageStyle::new(w as u32, h as u32, dpi), None)?;
        let settings = host.shelf.store.settings();
        host.device.follow(&settings);
        let mut app = App {
            shell: Shell::new(host, settings),
            canvas: Canvas::new(w as u32, h as u32, dpi),
            screen,
            panel: Vec::new(),
            flipped: hands.flipped(),
            turn: Turn::Up,
            turned_over: false,
            foot: Area { x: 0, y: h - 1, w, h: 1 },
            rough: None,
            // Whatever was there before goes with a flash.
            pages: 0,
            due: true,
            chapter: None,
            place: Place::Library,
            reading: false,
        };
        app.shell.host.device.refresh();
        app.draw(false)?;

        let mut gestures = Gestures::default();
        let (mut asleep, mut cable) = (false, app.shell.host.device.has_cable());
        let (mut touched, mut ticked, mut kept_awake) = (Instant::now(), Instant::now(), Instant::now());
        // Which way it is now held, since then.
        let mut turning: Option<(bool, Instant)> = None;
        let mut pause = Some(Duration::ZERO);
        // Since when the power button is down, whether that has brought up the menu, and when it was let go after that.
        let (mut pressed, mut holding, mut let_go): (Option<Instant>, bool, Option<Instant>) = (None, false, None);
        // A new version is kept once it has run for a while.
        let mut unproven = Some(Instant::now());
        loop {
            let mut files = hands.files();
            files.push(power.file());
            let hold = pressed.map(|since: Instant| HOLD.saturating_sub(since.elapsed()));
            wait(&files, [hold, pause.filter(|_| !asleep)].into_iter().flatten().min());
            let now = Instant::now();

            match power.read()? {
                Some(true) if !asleep && (holding || let_go.is_some_and(|at| at.elapsed() < AFTER_HOLD)) => {
                    println!("waking up again, for the power menu");
                    asleep = true;
                    app.shell.host.device.sleep();
                }
                Some(true) if !asleep => {
                    println!("going to sleep");
                    asleep = true;
                    gestures.clear();
                    app.sleep()?;
                }
                Some(false) if asleep => {
                    println!("waking up");
                    (asleep, touched) = (false, now);
                    app.shell.host.device.refresh();
                    app.wake()?;
                }
                _ => {}
            }

            let mut inputs = Vec::new();
            let mut held = false;
            for hand in hands.read()? {
                if let Hand::Held { sideways, flipped } = hand {
                    let (w, h) = app.canvas.size();
                    turning = (sideways == (w > h) && flipped != app.flipped).then_some((flipped, now));
                    continue;
                }
                if hand == Hand::PowerHeld {
                    // Unless the menu is there already.
                    held = !std::mem::replace(&mut holding, true);
                    continue;
                }
                if let Hand::Power { down } = hand {
                    pressed = down.then_some(now);
                    // Going down again starts afresh.
                    let_go = (std::mem::take(&mut holding) && !down).then_some(now);
                    continue;
                }
                if asleep {
                    continue;
                }
                touched = now;
                match hand {
                    Hand::Down(x, y) => gestures.down(app.turn.undo((x, y), app.screen.size), now),
                    Hand::Moved(x, y) => gestures.moved(app.turn.undo((x, y), app.screen.size)),
                    Hand::Up => inputs.extend(gestures.up()),
                    // Upside down, the lower button is the upper one.
                    Hand::Button { upper } => inputs.push(if upper != app.flipped { Input::Forward } else { Input::Back }),
                    Hand::Held { .. } | Hand::Power { .. } | Hand::PowerHeld => {}
                }
            }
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
            if asleep {
                continue;
            }
            let mut moving = false;
            if let Some(progress) = gestures.progress(now) {
                moving = matches!(progress, Input::Move { .. } | Input::Drag { .. });
                inputs.push(progress);
            }
            if turning.take_if(|(_, since)| now.duration_since(*since) >= DWELL).is_some_and(|(flipped, _)| {
                app.flipped = flipped;
                true
            }) {
                // All of the last picture is in the wrong place.
                app.due = true;
                app.draw(false)?;
            }
            let busy = !inputs.is_empty();
            let mut redraw = false;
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
                app.shell.draw_reloading(&mut app.canvas);
                app.turn_picture(false);
                app.screen.show(&app.panel, app.foot, |_| How::Flash)?;
                app.screen.wait();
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
                println!("closing for a computer");
                return Ok(());
            }
            if redraw {
                app.draw(moving)?;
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
                let device = &mut app.shell.host.device;
                device.refresh();
                let has_cable = device.has_cable();
                let turned = app.screen.is_turned_over() != app.turned_over;
                if has_cable != cable {
                    cable = has_cable;
                    if cable && !ssh::has_cable_network() {
                        app.shell.offer_to_share();
                        app.draw(false)?;
                    } else if app.shell.stop_offering() {
                        app.draw(false)?;
                    }
                }
                if turned {
                    app.draw(false)?;
                }
                // Sleep would cut off what is on its way.
                if app.shell.host.fetcher.is_busy()
                    || matches!(app.shell.host.calibre(), Calibre::Connected { now: Some(_), .. })
                    || matches!(app.shell.host.receiving(), Receiving::On { now: Some(_), .. })
                {
                    touched = now;
                }
                let limit = Duration::from_secs(60 * u64::from(app.shell.settings().sleep_after));
                if now.duration_since(touched) >= limit && ssh::is_used() {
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
                if let Some(rough) = app.rough.take() {
                    app.screen.redraw(rough, How::Quiet)?;
                }
                app.shell.save()?;
                let calm = if app.shell.settled() { TICK } else { Duration::from_millis(50) };
                let turn = turning.map_or(calm, |(_, since)| DWELL.saturating_sub(since.elapsed()));
                calm.min(turn).min(gestures.due(Instant::now()).unwrap_or(calm))
            });
        }
    }
}
