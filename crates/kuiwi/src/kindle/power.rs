//! Sleep, which the Kindle does by itself.

use std::{
    io::{ErrorKind, Read},
    os::fd::{AsRawFd, RawFd},
    process::{Child, Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result};

use super::hardware;

/// Hears when the Kindle goes to sleep and wakes.
pub struct Power {
    child: Child,
    text: String,
}

impl Power {
    pub fn listen() -> Result<Self> {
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

    pub fn file(&self) -> RawFd {
        self.child.stdout.as_ref().map_or(-1, AsRawFd::as_raw_fd)
    }

    /// Whether it sleeps now, as nobody says so again to those who come later.
    pub fn is_asleep(&self) -> bool {
        hardware::get("com.lab126.powerd", "state").is_some_and(|state| matches!(state.trim(), "screenSaver" | "readyToSuspend" | "suspended"))
    }

    /// Whether it has gone to sleep since, or woken. The last one counts.
    pub fn read(&mut self) -> Result<Option<bool>> {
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
