//! What only a Kobo has. Unkindle closes Kobo's own software and starts Kuiwi.

mod checks;
mod hardware;
mod turning;
mod wifi;

use std::{
    io::{ErrorKind, PipeReader, Read, pipe},
    os::fd::{AsRawFd, RawFd},
    path::Path,
};

use anyhow::Result;
use kuiwi_ui::PowerChoice;

use crate::before::{self, Before};

pub use hardware::Kobo as Device;
pub use turning::has_sensor;

pub const DRIVE: &str = "/mnt/onboard";
pub const BOOKS: &str = DRIVE;
/// Those are scrambled here, so only Kobo's own software can read them.
pub const STOCK_FONTS: Option<&str> = None;
/// What nobody has to see on a computer. Here all of it is in a folder that others use too.
pub const INNER: &[&str] = &[];
/// Where Unkindle is, and where it keeps notes while it runs.
const UNKINDLE: &str = "/mnt/onboard/.adds/unkindle";
pub const RUN: &str = "/tmp/unkindle";

/// Hears when it is to sleep or wake. Nothing on a Kobo does that by itself, so `Device` says so.
pub struct Power {
    says: PipeReader,
    asleep: bool,
}

impl Power {
    pub fn file(&self) -> RawFd {
        self.says.as_raw_fd()
    }

    pub fn is_asleep(&self) -> bool {
        self.asleep
    }

    pub fn read(&mut self) -> Result<Option<bool>> {
        let mut bytes = [0; 16];
        let before = self.asleep;
        loop {
            match self.says.read(&mut bytes) {
                Ok(0) => break,
                Ok(n) => self.asleep ^= n % 2 == 1,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.into()),
            }
        }
        Ok((self.asleep != before).then_some(self.asleep))
    }
}

pub fn open(buttons: bool, data: &Path, model: &str) -> Result<(Device, Power)> {
    let (says, say) = pipe()?;
    // SAFETY: sets a flag on our end of the pipe.
    unsafe { libc::fcntl(says.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    Ok((Device::new(buttons, data, say, model), Power { says, asleep: false }))
}

/// How far each book was read in Kobo's software.
pub fn before() -> Before {
    before::kobo(Path::new(DRIVE).join(".kobo/KoboReader.sqlite"), "/tmp/kuiwi-before".into())
}

/// Whether a computer gets the drive when there is a cable. Unkindle does that.
pub fn shares_drive() -> bool {
    Path::new(RUN).join("pid").exists()
}

/// Not so far.
pub fn has_cable_network() -> bool {
    false
}

/// Whether someone is connected over SSH, and would be cut off by sleep.
pub fn is_in_use() -> bool {
    let terminals = std::fs::read_dir("/dev/pts").into_iter().flatten().flatten();
    // Kobo's own server only shows by those. With Kuiwi's, copying a file counts as well.
    terminals.into_iter().any(|entry| entry.file_name().to_string_lossy().parse::<u32>().is_ok()) || crate::device::ssh::is_used()
}

/// What restarts it. Unkindle finds the file and leaves everything to Kobo's software once, without Wi-Fi.
pub fn leaving(choice: PowerChoice) -> &'static str {
    if choice == PowerChoice::Stock { ": >/mnt/onboard/.adds/unkindle/stock-once; sync; reboot" } else { "sync; reboot" }
}
