//! What only a Kindle has. Unkindle starts Kuiwi there.

#[cfg(target_os = "linux")]
mod cable;
#[cfg(target_os = "linux")]
mod checks;
#[cfg(target_os = "linux")]
mod hardware;
mod hash;
#[cfg(target_os = "linux")]
mod power;

#[cfg(target_os = "linux")]
pub use here::*;

#[cfg(target_os = "linux")]
mod here {
    use std::path::Path;

    use anyhow::Result;
    use kuiwi_ui::PowerChoice;

    use super::{cable, hardware, power::Power};
    use crate::before::{self, Before};
    use crate::device::ssh;

    pub use hardware::Kindle as Device;
    pub use cable::has_cable_network;
    pub use ssh::is_used as is_in_use;

    pub const BOOKS: &str = "/mnt/us/documents";
    /// Where Unkindle keeps notes while it runs.
    pub const RUN: &str = "/var/tmp/unkindle";

    pub fn open(buttons: bool, data: &Path) -> Result<(Device, Power)> {
        let power = Power::listen()?;
        Ok((Device::new(buttons, data), power))
    }

    /// How far each book was read in Amazon's software.
    pub fn before() -> Before {
        let library = Path::new("/var/local/cc.db");
        before::kindle(library, Path::new("/mnt/us/system/fmcache/fmcache.db"), Path::new("/var/tmp/kuiwi-before")).unwrap_or_else(|e| {
            println!("what was read before is not known: {e:#}");
            Before::new()
        })
    }

    /// Whether a computer gets the drive when there is a cable.
    pub fn shares_drive() -> bool {
        !cable::has_cable_network()
    }

    /// What restarts it, or leaves it to Amazon's interface.
    pub fn leaving(choice: PowerChoice) -> &'static str {
        if choice == PowerChoice::Stock {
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
        }
    }
}
