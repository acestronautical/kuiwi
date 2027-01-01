//! Kobo light controls that depend on the board rather than the screen.

use std::{fs, io, path::{Path, PathBuf}, time::Duration};

pub fn activate_ir(sys: &Path) -> io::Result<()> {
    for name in ["devices/virtual/input/input1/neocmd", "devices/platform/imx-i2c.1/i2c-1/1-0050/neocmd"] {
        let path = sys.join(name);
        if path.try_exists()? {
            return fs::write(path, "a");
        }
    }
    Ok(())
}

pub fn legacy_light(model: &str) -> bool {
    matches!(model, "Glo" | "Glo HD" | "Aura" | "Aura HD" | "Aura H2O" | "Aura SE" | "Aura SE r2" | "Nia")
}

pub fn shutdown_delay(model: &str, mixer: Option<&Path>, percent: u8) -> Option<Duration> {
    let driver = mixer?.parent()?.file_name()?.to_str()?;
    match driver {
        "aw99703-bl_FL1" if percent > 2 => Some(Duration::from_millis(500)),
        "lm3630a_led" if percent > 1 && matches!(model, "Libra Colour" | "Clara Colour" | "Clara B&W") => Some(Duration::from_millis(25)),
        _ => None,
    }
}

pub fn ambient(sys: &Path, model: &str) -> io::Result<Option<u16>> {
    if !matches!(model, "Aura One" | "Aura One LE") {
        return Ok(None);
    }
    let path = sys.join("devices/virtual/input/input3/als_vis_data");
    if !path.try_exists()? {
        return Ok(None);
    }
    fs::read_to_string(path)?.trim().parse().map(Some).map_err(io::Error::other)
}

/// The sensor reports raw counts, not lux. Use the reader's chosen level as the reference.
pub fn adjusted((reference, step): (u16, u8), reading: u16, max: u8) -> u8 {
    let ratio = (1.0 + f32::from(reading)) / (1.0 + f32::from(reference));
    (f32::from(step) + ratio.log2().round()).clamp(0.0, f32::from(max)) as u8
}

/// Both conversions are the same: only the Sage counts upwards toward warm.
pub fn mixer(sage: bool, value: u8) -> u8 {
    let value = value.min(10);
    if sage { value } else { 10 - value }
}

#[derive(Debug)]
struct Channel {
    folder: PathBuf,
    max: u32,
}

impl Channel {
    fn open(folder: PathBuf) -> io::Result<Self> {
        let max = fs::read_to_string(folder.join("max_brightness"))?.trim().parse::<u32>().map_err(io::Error::other)?;
        if max == 0 || max > u16::MAX.into() {
            return Err(io::Error::other("invalid frontlight maximum"));
        }
        for name in ["brightness", "bl_power"] {
            fs::metadata(folder.join(name))?;
        }
        Ok(Self { folder, max })
    }

    fn level(&self) -> io::Result<f32> {
        if fs::read_to_string(self.folder.join("bl_power"))?.trim() == "0" {
            return Ok(0.0);
        }
        let raw = fs::read_to_string(self.folder.join("brightness"))?.trim().parse::<u32>().map_err(io::Error::other)?;
        Ok(raw.min(self.max) as f32 / self.max as f32)
    }

    fn set(&self, fraction: f32) -> io::Result<()> {
        let level = (fraction.clamp(0.0, 1.0) * self.max as f32).round() as u32;
        let brightness = fs::write(self.folder.join("brightness"), level.to_string());
        if level == 0 {
            brightness.and(fs::write(self.folder.join("bl_power"), "0"))
        } else {
            brightness.and_then(|_| fs::write(self.folder.join("bl_power"), "31"))
        }
    }
}

#[derive(Debug)]
pub struct Channels {
    white: Channel,
    warm: Channel,
    green: Option<Channel>,
}

impl Channels {
    pub fn open(root: &Path, model: &str) -> io::Result<Option<Self>> {
        let (white, warm, green) = match model {
            "Aura One" | "Aura One LE" => ("lm3630a_led1b", "lm3630a_led1a", Some("lm3630a_ledb")),
            "Aura H2O²" => ("lm3630a_ledb", "lm3630a_led", Some("lm3630a_leda")),
            "Aura H2O² r2" => ("lm3630a_ledb", "lm3630a_leda", None),
            _ => return Ok(None),
        };
        let open = |name: &str| Channel::open(root.join(name));
        Ok(Some(Self { white: open(white)?, warm: open(warm)?, green: green.map(open).transpose()? }))
    }

    pub fn read(&self) -> io::Result<(u8, u8)> {
        let white = self.white.level()?;
        let warm = self.warm.level()?;
        let total = white + warm;
        let ratio = if total > 0.0 { warm / total } else { 0.0 };
        Ok(((100.0 * total.min(1.0)).round() as u8, (100.0 * ratio).round() as u8))
    }

    pub fn set(&self, percent: u8, warmth: u8) -> io::Result<()> {
        let light = f32::from(percent.min(100)) / 100.0;
        let warm = light * f32::from(warmth.min(100)) / 100.0;
        // Attempt every channel even if one fails, especially when going to sleep.
        let white = self.white.set(light - warm);
        let red = self.warm.set(warm);
        // KOReader's three-channel calibration offsets green by 65 on an 8-bit scale.
        let green = self.green.as_ref().map_or(Ok(()), |channel| channel.set(warm - 65.0 / 255.0));
        white.and(red).and(green)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infrared_wake_only_writes_existing_controller_files() {
        let root = std::env::temp_dir().join(format!("kuiwi-ir-{}", std::process::id()));
        let dir = root.join("devices/platform/imx-i2c.1/i2c-1/1-0050");
        fs::create_dir_all(&dir).unwrap();
        let command = dir.join("neocmd");
        activate_ir(&root).unwrap();
        assert!(!command.exists());
        fs::write(&command, "d").unwrap();
        activate_ir(&root).unwrap();
        assert_eq!(fs::read_to_string(command).unwrap(), "a");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ambient_adjustment_tracks_relative_changes_without_jitter() {
        let root = std::env::temp_dir().join(format!("kuiwi-als-{}", std::process::id()));
        let dir = root.join("devices/virtual/input/input3");
        fs::create_dir_all(&dir).unwrap();
        let sensor = dir.join("als_vis_data");
        fs::write(&sensor, "127\n").unwrap();
        assert_eq!(ambient(&root, "Aura One LE").unwrap(), Some(127));
        assert_eq!(ambient(&root, "Nia").unwrap(), None);
        fs::write(&sensor, "invalid").unwrap();
        assert!(ambient(&root, "Aura One").is_err());
        fs::remove_dir_all(root).unwrap();
        assert_eq!(adjusted((127, 10), 128, 24), 10);
        assert_eq!(adjusted((127, 10), 511, 24), 12);
        assert_eq!(adjusted((127, 2), 0, 24), 0);
        assert_eq!(adjusted((0, 20), u16::MAX, 24), 24);
    }

    #[test]
    fn shutdown_depends_on_the_actual_mixer_and_start_level() {
        let aw = Some(Path::new("/sys/class/leds/aw99703-bl_FL1/color"));
        let lm = Some(Path::new("/sys/class/backlight/lm3630a_led/color"));
        assert_eq!(shutdown_delay("Sage", aw, 20), Some(Duration::from_millis(500)));
        assert_eq!(shutdown_delay("Sage", aw, 2), None);
        assert_eq!(shutdown_delay("Clara B&W", lm, 20), Some(Duration::from_millis(25)));
        assert_eq!(shutdown_delay("Libra 2", lm, 20), None);
        assert!(!legacy_light("Mini"));
    }

    #[test]
    fn warmth_direction_is_specific_to_sage() {
        for level in 0..=10 {
            assert_eq!(mixer(true, level), level);
            assert_eq!(mixer(false, level), 10 - level);
        }
    }

    #[test]
    fn separate_channels_use_their_own_limits_and_power_down_together() {
        let root = std::env::temp_dir().join(format!("kuiwi-lamps-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let add = |name: &str, max: &str| {
            let dir = root.join(name);
            fs::create_dir(&dir).unwrap();
            for (key, value) in [("brightness", "0"), ("bl_power", "0"), ("max_brightness", max)] {
                fs::write(dir.join(key), value).unwrap();
            }
        };
        add("lm3630a_ledb", "200");
        add("lm3630a_leda", "100");
        assert!(Channels::open(&root, "Aura H2O²").is_err());
        let pair = Channels::open(&root, "Aura H2O² r2").unwrap().unwrap();
        pair.set(80, 25).unwrap();
        assert_eq!(fs::read_to_string(root.join("lm3630a_ledb/brightness")).unwrap(), "120");
        assert_eq!(fs::read_to_string(root.join("lm3630a_leda/brightness")).unwrap(), "20");
        assert_eq!(pair.read().unwrap(), (80, 25));
        add("lm3630a_led1a", "127");
        add("lm3630a_led1b", "255");
        let one = Channels::open(&root, "Aura One LE").unwrap().unwrap();
        one.set(100, 100).unwrap();
        assert_eq!(fs::read_to_string(root.join("lm3630a_led1a/brightness")).unwrap(), "127");
        assert_eq!(fs::read_to_string(root.join("lm3630a_ledb/bl_power")).unwrap(), "31");
        one.set(0, 100).unwrap();
        for name in ["lm3630a_led1a", "lm3630a_led1b", "lm3630a_ledb"] {
            assert_eq!(fs::read_to_string(root.join(name).join("bl_power")).unwrap(), "0");
        }
        one.set(100, 100).unwrap();
        assert_eq!(one.read().unwrap(), (100, 100));
        assert_eq!(fs::read_to_string(root.join("lm3630a_ledb/bl_power")).unwrap(), "31");
        fs::remove_dir_all(root).unwrap();
    }
}
