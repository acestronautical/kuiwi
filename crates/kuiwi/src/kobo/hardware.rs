//! The lights and the battery of a Kobo, straight from the kernel.

use std::{
    fs,
    io::{PipeWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};

use anyhow::Result;
use kuiwi_ui::{BRIGHTEST, Clock, Lights, Link, Status, Wireless, state::Settings};

use crate::{
    device::{Time, address, supply},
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

pub struct Kobo {
    lamps: Lamps,
    lights: Lights,
    buttons: bool,
    battery: Option<PathBuf>,
    cable: Option<PathBuf>,
    level: (u8, bool),
    online: bool,
    time: Time,
    /// Tells `Power` to sleep, or to wake.
    say: PipeWriter,
    started: Instant,
}

impl Kobo {
    pub fn new(buttons: bool, _data: &Path, say: PipeWriter) -> Self {
        let lamps = Lamps::find();
        let lights = lamps.now();
        println!("lights: {lights:?}, {:?}, {:?}", lamps.white, lamps.warmth);
        let (battery, cable) = (supply(&["Battery"], "capacity"), supply(&["Mains", "USB", "USB_DCP", "USB_CDP"], "online"));
        println!("battery: {battery:?}, cable: {cable:?}");
        Self { lamps, lights, buttons, battery, cable, level: (100, false), online: false, time: Time::default(), say, started: Instant::now() }
    }

    /// Reads what changes by itself.
    pub fn refresh(&mut self) {
        self.online = address().is_some();
        self.time.refresh(self.online);
        if let Some(battery) = &self.battery {
            let status = fs::read_to_string(battery.join("status")).unwrap_or_default();
            self.level = (number(&battery.join("capacity")).unwrap_or(100).min(100), status.trim() == "Charging");
        }
    }

    pub fn has_cable(&self) -> bool {
        self.cable.as_ref().and_then(|cable| number(&cable.join("online"))) == Some(1)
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

    pub fn stay_awake(&self) {}

    pub fn follow_light(&mut self) {}
}

impl Hardware for Kobo {
    fn status(&self) -> Status {
        Status {
            clock: self.time.now(),
            battery: self.level.0,
            charging: self.level.1,
            plugged: false,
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

    fn set_airplane(&mut self, _on: bool) {}

    fn set_clock(&mut self, clock: Clock) -> Result<()> {
        self.time.set(clock)
    }

    fn follow(&mut self, settings: &Settings) {
        self.time.follow(settings);
    }

    fn wireless(&mut self) -> Wireless {
        let link = address().map_or(Link::None, |address| Link::Connected { name: "Wi-Fi".into(), address });
        Wireless { link, ..Wireless::default() }
    }

    fn scan(&mut self) {}

    fn join(&mut self, _name: &str, _password: Option<&str>) {}

    fn forget_network(&mut self, _name: &str) {}
}
