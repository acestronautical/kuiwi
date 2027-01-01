//! Has the Forma's motion sensor say when the reader is turned. Its driver starts with that off, and only Kobo's own software turns
//! it on, unless someone locked the rotation there.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Kobos with a motion sensor, by codename, as in KOReader. The kernel's input device says that it may send turns on others too.
const SENSORS: [&str; 7] = ["frost", "storm", "europa", "cadmus", "io", "condor", "monza"];

pub fn has_sensor() -> bool {
    std::env::var("PRODUCT").is_ok_and(|product| SENSORS.iter().any(|name| product.starts_with(name)))
}

pub struct Turning(Option<PathBuf>);

impl Turning {
    pub fn find(sys: &Path) -> Self {
        let inputs = fs::read_dir(sys.join("class/input")).into_iter().flatten().flatten();
        Self(inputs.map(|entry| entry.path()).find(|path| path.join("pl_cfg").exists()))
    }

    /// Turning it on also has it say how it is held now. While asleep, a turn would wake the processor.
    pub fn listen(&self, on: bool) {
        let Some(sensor) = &self.0 else { return };
        if let Err(e) = fs::write(sensor.join("pl_cfg"), if on { "0xc0" } else { "0x00" }) {
            println!("motion sensor: {e}");
        }
    }

    /// Whether it lies too flat to tell which way is up. It names one all the same.
    pub fn is_flat(&self) -> bool {
        let status = self.0.as_ref().and_then(|sensor| fs::read_to_string(sensor.join("pl_status")).ok());
        status.and_then(|status| u8::from_str_radix(status.trim().trim_start_matches("0x"), 16).ok()).is_some_and(|status| status & 0x40 != 0)
    }
}
