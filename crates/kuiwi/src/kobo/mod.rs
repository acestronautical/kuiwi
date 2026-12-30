//! What only a Kobo has. Kobo's own software has to be closed first.

mod hardware;
mod wifi;

use std::{
    io::{ErrorKind, PipeReader, Read, pipe},
    os::fd::{AsRawFd, RawFd},
    path::Path,
};

use anyhow::Result;
use kuiwi_ui::PowerChoice;

pub use hardware::Kobo as Device;

pub const BOOKS: &str = "/mnt/onboard";

/// Hears when it is to sleep or wake. Nothing on a Kobo does that by itself, so `Device` says so.
pub struct Power {
    says: PipeReader,
    asleep: bool,
}

impl Power {
    pub fn file(&self) -> RawFd {
        self.says.as_raw_fd()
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

pub fn open(buttons: bool, data: &Path) -> Result<(Device, Power)> {
    let (says, say) = pipe()?;
    // SAFETY: sets a flag on our end of the pipe.
    unsafe { libc::fcntl(says.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    Ok((Device::new(buttons, data, say), Power { says, asleep: false }))
}

/// Whether a computer gets the drive when there is a cable.
pub fn shares_drive() -> bool {
    false
}

/// Whether someone is connected over SSH, and would be cut off by sleep.
pub fn is_in_use() -> bool {
    let terminals = std::fs::read_dir("/dev/pts").into_iter().flatten().flatten();
    terminals.into_iter().any(|entry| entry.file_name().to_string_lossy().parse::<u32>().is_ok())
}

/// What restarts it, or leaves it to Kobo's software, which only starts well with the device.
pub fn leaving(_choice: PowerChoice) -> &'static str {
    "sync; reboot"
}
