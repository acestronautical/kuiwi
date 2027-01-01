//! The lights, battery and sleep of a Kobo, straight from the kernel.

use std::{
    fs,
    io::{PipeWriter, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use kuiwi_ui::{BRIGHTEST, Blocked, Brand, Clock, Lights, Status, Wireless, state::Settings};

use super::{checks, shares_drive, wifi::Wifi};
use crate::{
    device::{Lately, Heat, Time, address, ssh, supply},
    machine::Hardware,
};

/// The warmest, for the chips that mix two colours of light.
const WARMEST: u8 = 10;

/// The files of the lights, which differ between models, and even between makes of one model.
struct Lamps {
    white: Option<PathBuf>,
    /// Goes from warm to cold.
    warmth: Option<PathBuf>,
}

fn number(path: &Path) -> Option<u8> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// How bright a step is, of 100. Low steps are closer together, as eyes see more of a difference there.
fn percent(step: u8) -> u8 {
    let part = f32::from(step.min(BRIGHTEST)) / f32::from(BRIGHTEST);
    ((100.0 * part.powf(1.5)).round() as u8).max(step)
}

impl Lamps {
    fn find() -> Self {
        let first = |folder: &str, file: &str| {
            let mut found: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path().join(file)).collect();
            found.retain(|path| path.exists());
            found.sort();
            found.into_iter().next()
        };
        let white = Path::new("/sys/class/backlight/mxc_msp430.0/brightness").to_path_buf();
        Self {
            white: Some(white).filter(|path| path.exists()).or_else(|| first("/sys/class/backlight", "brightness")),
            warmth: first("/sys/class/backlight", "color").or_else(|| first("/sys/class/leds", "color")),
        }
    }

    fn now(&self) -> Lights {
        let percent_now = self.white.as_deref().and_then(number);
        Lights {
            brightness: percent_now.map(|now| (0..=BRIGHTEST).min_by_key(|step| percent(*step).abs_diff(now)).unwrap_or_default()),
            auto: None,
            warmth: self.warmth.as_deref().and_then(number).map(|cold| ((WARMEST - cold.min(WARMEST)) * BRIGHTEST).div_ceil(WARMEST)),
        }
    }

    fn set(&self, lights: Lights) {
        let write = |path: &Option<PathBuf>, value: Option<u8>| {
            if let (Some(path), Some(value)) = (path, value)
                && let Err(e) = fs::write(path, value.to_string())
            {
                println!("light: {}: {e}", path.display());
            }
        };
        write(&self.white, lights.brightness.map(percent));
        let warm = |step: u8| (u16::from(step) * u16::from(WARMEST) / u16::from(BRIGHTEST)) as u8;
        write(&self.warmth, lights.warmth.map(|step| WARMEST - warm(step).min(WARMEST)));
    }
}

/// The small light beside the power button. It blinks from when a Kobo starts until something stops it. Kuiwi has it on while the
/// battery charges.
struct Signal {
    folder: Option<PathBuf>,
    on: Option<bool>,
}

impl Signal {
    fn find() -> Self {
        // As in KOReader.
        let names = ["LED", "GLED", "bd71828-green-led"];
        Self { folder: names.iter().map(|name| Path::new("/sys/class/leds").join(name)).find(|folder| folder.exists()), on: None }
    }

    fn set(&mut self, on: bool) {
        let Some(folder) = self.folder.as_ref().filter(|_| self.on != Some(on)) else { return };
        self.on = Some(on);
        for (file, value) in [("trigger", "none"), ("brightness", if on { "1" } else { "0" })] {
            if let Err(e) = fs::write(folder.join(file), value) {
                println!("signal light: {file}: {e}");
            }
        }
    }
}

/// How far it is with going to sleep.
enum Rest {
    Awake,
    /// Wi-Fi is being turned off, since then.
    Quieting(Instant, std::sync::mpsc::Receiver<bool>),
    /// Everything is ready, but only from then on.
    Ready(Instant),
}

pub struct Kobo {
    rest: Rest,
    wifi: Wifi,
    lamps: Lamps,
    lights: Lights,
    /// Where they are kept, as they are off after a restart, and what is there.
    lights_file: PathBuf,
    lights_kept: Lights,
    buttons: bool,
    battery: Option<PathBuf>,
    heat: Heat,
    cable: Option<PathBuf>,
    mass_storage: bool,
    plugged: Lately<bool>,
    mtp: Lately<bool>,
    ssh: Lately<bool>,
    signal: Signal,
    level: (u8, bool),
    online: bool,
    time: Time,
    /// The folder Kuiwi is in, if it comes with an SSH server.
    ssh_home: Option<PathBuf>,
    /// Tells `Power` to sleep, or to wake.
    say: PipeWriter,
    started: Instant,
}

impl Kobo {
    pub fn new(buttons: bool, data: &Path, say: PipeWriter) -> Self {
        let lamps = Lamps::find();
        let lights_file = data.join("lights");
        let mut lights = lamps.now();
        let kept = fs::read_to_string(&lights_file).unwrap_or_default();
        let step = |at: usize| kept.split_whitespace().nth(at)?.parse::<u8>().ok().map(|step| step.min(BRIGHTEST));
        lights.brightness = lights.brightness.map(|now| step(0).unwrap_or(now));
        lights.warmth = lights.warmth.map(|now| step(1).unwrap_or(now));
        lamps.set(lights);
        println!("lights: {lights:?}, {:?}, {:?}", lamps.white, lamps.warmth);
        let (battery, cable) = (supply(&["Battery"], "capacity"), supply(&["Mains", "USB", "USB_DCP", "USB_CDP"], "online"));
        println!("battery: {battery:?}, cable: {cable:?}");
        let wifi = Wifi::new(data);
        let mass_storage = std::env::var("UNKINDLE_USB_PRODUCT").as_deref() != Ok("unknown")
            && std::env::var_os("PLATFORM").is_some_and(|platform| crate::usb::kobo_storage(&Path::new("/drivers").join(platform)));
        let ssh_home = data.parent().filter(|home| ssh::program(home).is_file()).map(Path::to_path_buf);
        Self { rest: Rest::Awake, wifi, lamps, lights, lights_file, lights_kept: lights, buttons, battery, cable, mass_storage, plugged: Lately::new(), mtp: Lately::new(), ssh: Lately::new(), signal: Signal::find(), level: (100, false), heat: Heat::default(), online: false, time: Time::default(), ssh_home, say, started: Instant::now() }
    }

    /// Reads what changes by itself.
    pub fn refresh(&mut self) {
        self.plugged.forget();
        self.mtp.forget();
        self.ssh.forget();
        // Not for every step along a slider.
        if self.lights != self.lights_kept {
            self.lights_kept = self.lights;
            let step = |light: Option<u8>| light.map_or("-".into(), |step| step.to_string());
            if let Err(e) = fs::write(&self.lights_file, format!("{} {}\n", step(self.lights.brightness), step(self.lights.warmth))) {
                println!("the light will be forgotten: {e}");
            }
        }
        self.online = address().is_some();
        self.time.refresh(self.online);
        if let Some(battery) = &self.battery {
            let status = fs::read_to_string(battery.join("status")).unwrap_or_default();
            self.level = (number(&battery.join("capacity")).unwrap_or(100).min(100), status.trim() == "Charging");
            self.heat.read(battery);
        }
        self.signal.set(self.level.1);
    }

    pub fn has_cable(&self) -> bool {
        // Some say 2 for it.
        self.cable.as_ref().and_then(|cable| number(&cable.join("online"))).is_some_and(|online| online > 0)
    }

    /// The power button was pressed.
    pub fn pressed(&self) {
        // The press that started Kuiwi, or came before it, is none of its business.
        if self.started.elapsed().as_secs() > 1 {
            self.sleep();
        }
    }

    /// Sleeps, or wakes.
    pub fn sleep(&self) {
        let _ = (&self.say).write_all(b"!");
    }

    /// Goes further to sleep, and says how long until there is more to do. When something wakes it, this returns, and what that was
    /// is still to be read. The steps and the waits between them are as in KOReader.
    pub fn rest(&mut self) -> Option<Duration> {
        /// Tells the kernel that this is more than a nap.
        const DEEP: &str = "/sys/power/state-extended";
        let write = |path: &str, what: &str| fs::write(path, what).inspect_err(|e| println!("sleep: {path}: {e}")).is_ok();
        let now = Instant::now();
        match self.rest {
            Rest::Awake => {
                self.lamps.set(Lights { brightness: Some(0), auto: None, warmth: None });
                self.rest = Rest::Quieting(now, self.wifi.sleep());
            }
            Rest::Quieting(since, ref done) => {
                if done.try_recv() == Ok(true) || since.elapsed() > Duration::from_secs(15) {
                    write(DEEP, "1");
                    // The screen refuses until its power has drained, about ten seconds after the last picture.
                    self.rest = Rest::Ready(now.max(since + Duration::from_secs(8)) + Duration::from_secs(2));
                }
            }
            Rest::Ready(at) if now >= at => {
                // SAFETY: takes and returns nothing.
                unsafe { libc::sync() };
                let before = std::time::SystemTime::now();
                let slept = write("/sys/power/state", "mem");
                println!("slept: {slept}, {} seconds", before.elapsed().unwrap_or_default().as_secs());
                // After sleep, the wait is for a press to arrive, as something else may have woken it, such as the cable.
                self.rest = Rest::Ready(Instant::now() + Duration::from_secs(if slept { 10 } else { 2 }));
            }
            Rest::Ready(at) => return Some(at - now),
        }
        Some(Duration::from_millis(250))
    }

    pub fn wake(&mut self) {
        if matches!(std::mem::replace(&mut self.rest, Rest::Awake), Rest::Awake) {
            return;
        }
        let _ = fs::write("/sys/power/state-extended", "0");
        // The kernel needs a moment.
        std::thread::sleep(Duration::from_millis(100));
        self.lamps.set(self.lights);
        self.wifi.wake();
    }

    pub fn stay_awake(&self) {}

    pub fn follow_light(&mut self) {}
}

impl Hardware for Kobo {
    fn status(&self) -> Status {
        Status {
            brand: Brand::Kobo,
            unkindle: shares_drive(),
            clock: self.time.now(),
            battery: self.level.0,
            charging: self.level.1,
            warmth_of_battery: self.heat.degrees,
            plugged: shares_drive() && self.plugged.get(|| self.has_cable()),
            mass_storage: self.mass_storage,
            mtp: self.mtp.get(|| crate::usb::uses_mtp(Path::new("/sys"))),
            airplane: self.wifi.is_airplane(),
            ssh: self.ssh_home.as_ref().map(|_| self.ssh.get(ssh::is_on)),
            online: self.online,
            lights: self.lights,
            buttons: self.buttons,
            ..Status::default()
        }
    }

    fn set_lights(&mut self, lights: Lights) {
        self.lights = lights;
        self.lamps.set(lights);
    }

    fn needs_wifi(&self) -> bool {
        ssh::needs_wifi()
    }

    fn set_airplane(&mut self, on: bool) {
        self.wifi.set_airplane(on);
    }

    fn set_clock(&mut self, clock: Clock) -> Result<()> {
        self.time.set(clock)
    }

    fn follow(&mut self, settings: &Settings) {
        self.time.follow(settings);
    }

    fn wireless(&mut self) -> Wireless {
        self.wifi.now()
    }

    fn save_report(&mut self) -> Result<String> {
        let program = std::env::current_exe()?;
        checks::save_report(program.parent().unwrap_or(&program), self.buttons)
    }

    fn start_ssh(&mut self) -> Result<()> {
        self.ssh.forget();
        ssh::start(self.ssh_home.as_deref().context("the SSH server is not here")?)
    }

    fn stop_ssh(&mut self) {
        self.ssh.forget();
        ssh::stop();
    }

    fn ssh_login(&self) -> Option<(String, String)> {
        ssh::login()
    }

    fn blocked(&self) -> Blocked {
        checks::blocked()
    }

    fn scan(&mut self) {
        self.wifi.scan();
    }

    fn join(&mut self, name: &str, password: Option<&str>) {
        self.wifi.join(name, password);
    }

    fn forget_network(&mut self, name: &str) {
        self.wifi.forget(name);
    }
}
