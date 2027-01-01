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
    pub const DRIVE: &str = "/mnt/us";
    pub const STOCK_FONTS: Option<&str> = Some("/usr/java/lib/fonts");
    /// What nobody has to see on a computer.
    pub const INNER: &[&str] = &["/mnt/us/kuiwi", "/mnt/us/unkindle"];
    /// Where Unkindle keeps notes while it runs.
    pub const RUN: &str = "/var/tmp/unkindle";

    pub fn open(buttons: bool, data: &Path, model: &str) -> Result<(Device, Power)> {
        let power = Power::listen()?;
        Ok((Device::new(buttons, data, model), power))
    }

    /// How far each book was read in Amazon's software.
    pub fn before() -> Before {
        before::kindle("/var/local/cc.db".into(), "/mnt/us/system/fmcache/fmcache.db".into(), "/var/tmp/kuiwi-before".into(), "/mnt/us".into())
    }

    /// Whether a computer gets the drive when there is a cable.
    pub fn shares_drive() -> bool {
        !cable::has_cable_network() && !cable::uses_mtp() && !cable::is_only_power()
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
