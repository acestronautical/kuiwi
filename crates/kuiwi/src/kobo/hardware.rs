//! The lights, battery and sleep of a Kobo, straight from the kernel.

use std::{
    fs,
    io::{PipeWriter, Write},
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use kuiwi_ui::{BRIGHTEST, Blocked, Brand, Clock, Lights, Status, Wireless, state::Settings};

use super::{checks, shares_drive, turning::Turning, wifi::Wifi};
use crate::{
    backoff::Backoff,
    device::{Lately, Heat, Time, accessories, address, kobo_light::{self, Channels, mixer}, ssh, supply},
    machine::Hardware,
};

/// The warmest, for the chips that mix two colours of light.
const WARMEST: u8 = 10;

/// The files of the lights, which differ between models, and even between makes of one model.
struct Lamps {
    white: Option<PathBuf>,
    legacy: Option<fs::File>,
    warmth: Option<PathBuf>,
    sage: bool,
    channels: Option<Channels>,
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
    fn find(model: &str) -> Self {
        let sage = model == "Sage";
        match Channels::open(Path::new("/sys/class/backlight"), model) {
            Ok(Some(channels)) => return Self { white: None, legacy: None, warmth: None, sage, channels: Some(channels) },
            Ok(None) => {}
            Err(e) => {
                println!("light: incomplete {model} frontlight controls: {e}");
                return Self { white: None, legacy: None, warmth: None, sage, channels: None };
            }
        }
        let first = |folder: &str, file: &str| {
            let mut found: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path().join(file)).collect();
            found.retain(|path| path.exists());
            found.sort();
            found.into_iter().next()
        };
        let white = Path::new("/sys/class/backlight/mxc_msp430.0/brightness").to_path_buf();
        let white = Some(white).filter(|path| path.exists()).or_else(|| first("/sys/class/backlight", "brightness"));
        let legacy = if white.is_none() && kobo_light::legacy_light(model) {
            fs::File::options().write(true).open("/dev/ntx_io").inspect_err(|e| println!("light: /dev/ntx_io: {e}")).ok()
        } else {
            None
        };
        Self {
            sage,
            channels: None,
            white, legacy,
            warmth: first("/sys/class/backlight", "color").or_else(|| first("/sys/class/leds", "color")),
        }
    }

    fn now(&self) -> Lights {
        let (percent_now, warmth) = if let Some(channels) = &self.channels {
            match channels.read() {
                Ok((brightness, warmth)) => (Some(brightness), Some((u16::from(warmth) * u16::from(BRIGHTEST)).div_ceil(100) as u8)),
                Err(e) => {
                    println!("light: cannot read frontlight channels: {e}");
                    (None, None)
                }
            }
        } else {
            (self.white.as_deref().and_then(number), self.warmth.as_deref().and_then(number).map(|raw| (mixer(self.sage, raw) * BRIGHTEST).div_ceil(WARMEST)))
        };
        Lights {
            brightness: percent_now.map(|now| (0..=BRIGHTEST).min_by_key(|step| percent(*step).abs_diff(now)).unwrap_or_default())
                .or_else(|| self.legacy.as_ref().map(|_| 0)),
            auto: None,
            warmth,
        }
    }

    fn set(&self, lights: Lights) {
        if let Some(channels) = &self.channels {
            if let Some(step) = lights.brightness {
                let warmth = u16::from(lights.warmth.unwrap_or(0)) * 100 / u16::from(BRIGHTEST);
                if let Err(e) = channels.set(percent(step), warmth as u8) {
                    println!("light: cannot set frontlight channels: {e}");
                }
            }
            return;
        }
        let write = |path: &Option<PathBuf>, value: Option<u8>| {
            if let (Some(path), Some(value)) = (path, value)
                && let Err(e) = fs::write(path, value.to_string())
            {
                println!("light: {}: {e}", path.display());
            }
        };
        write(&self.white, lights.brightness.map(percent));
        if let (Some(file), Some(step)) = (&self.legacy, lights.brightness) {
            // SAFETY: NTX frontlight request 241 takes a scalar percentage, not a pointer.
            if unsafe { libc::ioctl(file.as_raw_fd(), 241, i32::from(percent(step))) } < 0 {
                println!("light: NTX intensity: {}", std::io::Error::last_os_error());
            }
        }
        let warm = |step: u8| (u16::from(step) * u16::from(WARMEST) / u16::from(BRIGHTEST)) as u8;
        write(&self.warmth, lights.warmth.map(|step| mixer(self.sage, warm(step))));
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
    Dimming(Instant),
    /// Wi-Fi is being turned off, since then.
    Quieting(Instant, std::sync::mpsc::Receiver<bool>),
    /// Everything is ready, but only from then on.
    Ready(Instant),
}

pub struct Kobo {
    model: String,
    cover_battery: Option<u8>,
    rest: Rest,
    /// For when it cannot sleep, or is woken at once.
    restless: Backoff,
    wifi: Wifi,
    lamps: Lamps,
    lights: Lights,
    ambient_reference: Option<(u16, u8)>,
    /// Where they are kept, as they are off after a restart, and what is there.
    lights_file: PathBuf,
    lights_kept: Lights,
    buttons: bool,
    turning: Turning,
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
    pub fn new(buttons: bool, data: &Path, say: PipeWriter, model: &str) -> Self {
        let lamps = Lamps::find(model);
        let lights_file = data.join("lights");
        let mut lights = lamps.now();
        let kept = fs::read_to_string(&lights_file).unwrap_or_default();
        let step = |at: usize| kept.split_whitespace().nth(at)?.parse::<u8>().ok().map(|step| step.min(BRIGHTEST));
        lights.brightness = lights.brightness.map(|now| step(0).unwrap_or(now));
        lights.warmth = lights.warmth.map(|now| step(1).unwrap_or(now));
        if lights.brightness.is_some() && kobo_light::ambient(Path::new("/sys"), model)
            .inspect_err(|e| println!("ambient light: {e}")).ok().flatten().is_some()
        {
            lights.auto = Some(false);
        }
        if (lamps.channels.is_none() && lamps.legacy.is_none()) || step(0).is_some() {
            lamps.set(lights);
        }
        println!("lights: {lights:?}, {:?}, {:?}, {:?}", lamps.white, lamps.warmth, lamps.channels);
        let (battery, cable) = (supply(&["Battery"], "capacity"), supply(&["Mains", "USB", "USB_DCP", "USB_CDP"], "online"));
        println!("battery: {battery:?}, cable: {cable:?}");
        let turning = Turning::find(Path::new("/sys"));
        // It only tells when that changes, and may be on already.
        turning.listen(false);
        turning.listen(true);
        let wifi = Wifi::new(data);
        let mass_storage = std::env::var("UNKINDLE_USB_PRODUCT").as_deref() != Ok("unknown")
            && std::env::var_os("PLATFORM").is_some_and(|platform| crate::usb::kobo_storage(&Path::new("/drivers").join(platform)));
        let ssh_home = data.parent().filter(|home| ssh::program(home).is_file()).map(Path::to_path_buf);
        Self { model: model.into(), ambient_reference: None, cover_battery: accessories::cover_level(Path::new("/sys"), model),
            rest: Rest::Awake, restless: Backoff::new(Duration::from_secs(2), Duration::from_secs(5 * 60)), turning, wifi, lamps, lights, lights_file, lights_kept: lights, buttons, battery, cable, mass_storage, plugged: Lately::new(), mtp: Lately::new(), ssh: Lately::new(), signal: Signal::find(), level: (100, false), heat: Heat::default(), online: false, time: Time::default(), ssh_home, say, started: Instant::now() }
    }

    /// Reads what changes by itself.
    pub fn refresh(&mut self) {
        if let Some(reference) = self.ambient_reference && matches!(self.rest, Rest::Awake) {
            match kobo_light::ambient(Path::new("/sys"), &self.model) {
                Ok(Some(reading)) => {
                    let step = kobo_light::adjusted(reference, reading, BRIGHTEST);
                    if self.lights.brightness != Some(step) {
                        self.lights.brightness = Some(step);
                        self.lamps.set(self.lights);
                    }
                }
                result => {
                    println!("ambient sensor unavailable: {result:?}; keeping current brightness");
                    self.lights.auto = Some(false);
                    self.ambient_reference = None;
                }
            }
        }
        self.plugged.forget();
        self.mtp.forget();
        self.ssh.forget();
        // Save the user's level, not each adjustment made by the sensor.
        let brightness = self.ambient_reference.map(|(_, step)| step).or(self.lights.brightness);
        let manual = Lights { brightness, auto: self.lights.auto.map(|_| false), ..self.lights };
        if manual != self.lights_kept {
            self.lights_kept = manual;
            let step = |light: Option<u8>| light.map_or("-".into(), |step| step.to_string());
            if let Err(e) = fs::write(&self.lights_file, format!("{} {}\n", step(manual.brightness), step(manual.warmth))) {
                println!("the light will be forgotten: {e}");
            }
        }
        self.online = address().is_some();
        self.time.refresh(self.online);
        self.cover_battery = accessories::cover_level(Path::new("/sys"), &self.model);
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
            Rest::Dimming(at) if now < at => return Some(at - now),
            Rest::Awake | Rest::Dimming(_) => {
                if matches!(self.rest, Rest::Awake)
                    && let Some(delay) = kobo_light::shutdown_delay(&self.model, self.lamps.warmth.as_deref(), percent(self.lights.brightness.unwrap_or(0)))
                {
                    self.lamps.set(Lights { brightness: Some(1), auto: None, warmth: None });
                    self.rest = Rest::Dimming(Instant::now() + delay);
                    return Some(delay);
                }
                self.lamps.set(Lights { brightness: Some(0), auto: None, warmth: None });
                self.turning.listen(false);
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
                let long = before.elapsed().unwrap_or_default();
                // After sleep, the wait is for a press to arrive, as something else may have woken it, such as the cable.
                let least = Duration::from_secs(if slept { 10 } else { 2 });
                // Even a short sleep takes less power than waiting for a better one.
                let wait = if slept && long >= Duration::from_secs(5) {
                    self.restless.reset();
                    least
                } else {
                    self.restless.again().max(least)
                };
                println!("slept: {slept}, {} seconds, and again in {}", long.as_secs(), wait.as_secs());
                self.rest = Rest::Ready(Instant::now() + wait);
            }
            Rest::Ready(at) => return Some(at - now),
        }
        Some(Duration::from_millis(250))
    }

    pub fn touched_asleep(&mut self) {
        if self.model == "Nia" && let Rest::Ready(at) = &mut self.rest {
            *at = (*at).max(Instant::now() + Duration::from_secs(2));
        }
    }

    pub fn wake(&mut self) {
        if matches!(std::mem::replace(&mut self.rest, Rest::Awake), Rest::Awake) {
            return;
        }
        self.restless.reset();
        let _ = fs::write("/sys/power/state-extended", "0");
        // The kernel needs a moment.
        std::thread::sleep(Duration::from_millis(100));
        if let Err(e) = kobo_light::activate_ir(Path::new("/sys")) {
            println!("wake: infrared touch: {e}");
        }
        self.lamps.set(self.lights);
        self.turning.listen(true);
        self.wifi.wake();
    }

    pub fn is_flat(&self) -> bool {
        self.turning.is_flat()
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
            cover_battery: self.cover_battery,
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

    fn set_lights(&mut self, mut lights: Lights) {
        if lights.auto != Some(true) {
            self.ambient_reference = None;
        } else if self.ambient_reference.is_none() {
            match kobo_light::ambient(Path::new("/sys"), &self.model) {
                Ok(Some(level)) => self.ambient_reference = lights.brightness.map(|step| (level, step)),
                result => {
                    println!("ambient sensor unavailable: {result:?}");
                    lights.auto = Some(false);
                }
            }
        }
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
