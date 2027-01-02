//! Lets someone who is connected over SSH use Kuiwi as if they held it: `kuiwi --drive press:Extras shot`.
//!
//! Kuiwi listens in a file that only root can open. Each step is a connection of its own, and is answered once the screen has come to
//! rest, so that the next one finds what it expects.

use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::{AsRawFd, RawFd},
        unix::{
            fs::PermissionsExt,
            net::{UnixListener, UnixStream},
        },
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};

const PLACE: &str = "/var/run/kuiwi-drive";
/// Some screens change all the time, such as one that shows how a download goes.
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Driver(Option<UnixListener>);

/// A step that waits for its answer.
pub struct Asked {
    pub step: String,
    from: UnixStream,
    since: Instant,
}

impl Driver {
    pub fn listen() -> Self {
        let listen = || -> std::io::Result<UnixListener> {
            let _ = fs::remove_file(PLACE);
            let listener = UnixListener::bind(PLACE)?;
            fs::set_permissions(PLACE, fs::Permissions::from_mode(0o600))?;
            listener.set_nonblocking(true)?;
            Ok(listener)
        };
        Self(listen().inspect_err(|e| println!("drive: {e}")).ok())
    }

    pub fn file(&self) -> Option<RawFd> {
        self.0.as_ref().map(AsRawFd::as_raw_fd)
    }

    pub fn next(&self) -> Option<Asked> {
        let (mut from, _) = self.0.as_ref()?.accept().ok()?;
        let mut step = String::new();
        from.set_nonblocking(false).ok()?;
        from.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
        from.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
        (&mut from).take(4096).read_to_string(&mut step).ok()?;
        Some(Asked { step: step.trim().into(), from, since: Instant::now() })
    }
}

impl Asked {
    pub fn is_late(&self) -> bool {
        self.since.elapsed() > PATIENCE
    }

    /// Nothing for a step that is done.
    pub fn answer(mut self, with: Result<Vec<u8>>) {
        let (word, rest) = match with {
            Ok(rest) => (&b"ok\n"[..], rest),
            Err(e) => (&b"no\n"[..], format!("{e:#}").into_bytes()),
        };
        // Whoever asked may be gone by now.
        let _ = self.from.write_all(word).and_then(|()| self.from.write_all(&rest));
    }
}

/// The other end of it: does these steps one after the other, and writes what they say.
pub fn ask(steps: impl Iterator<Item = String>) -> Result<()> {
    for step in steps {
        if let Some(time) = step.strip_prefix("wait:") {
            std::thread::sleep(Duration::from_millis(time.parse().context("wait for how many milliseconds?")?));
            continue;
        }
        let mut line = UnixStream::connect(PLACE).context("Kuiwi is not running, or too old for this")?;
        line.write_all(step.as_bytes())?;
        line.shutdown(std::net::Shutdown::Write)?;
        let mut answer = Vec::new();
        line.read_to_end(&mut answer)?;
        match answer.strip_prefix(b"ok\n") {
            Some(rest) => std::io::stdout().write_all(rest)?,
            None => bail!("{step}: {}", String::from_utf8_lossy(answer.strip_prefix(b"no\n").unwrap_or(b"Kuiwi has closed"))),
        }
    }
    Ok(())
}
