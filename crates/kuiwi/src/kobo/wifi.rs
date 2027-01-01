//! Wi-Fi on a Kobo, with the same programs as Kobo's own software uses. The order of things is as in KOReader's scripts.
//!
//! All of it takes a while, so a thread does it and the rest reads its notes.

use std::{
    fs,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

use kuiwi_ui::{Link, Wireless};

use crate::device::{
    Joining, address, key, lock, run,
    scan::{networks, plain_name},
    settle,
};

pub(super) fn interface() -> &'static str {
    if std::env::var("INTERFACE").as_deref() == Ok("eth0") { "eth0" } else { "wlan0" }
}

/// Unkindle asks Kobo's software which module drives the chip, before it closes that.
const RADIO: &str = include_str!("wifi.sh");

enum Job {
    /// Also before sleep, and after.
    On(bool, Option<Sender<bool>>),
    Scan,
    Join(String, Option<String>),
    Forget(String),
    Look,
}

pub struct Wifi {
    notes: Arc<Mutex<Wireless>>,
    jobs: Sender<Job>,
    /// There while someone wants it off, so that it stays off.
    off_file: PathBuf,
    looked: Instant,
}

struct Clerk {
    notes: Arc<Mutex<Wireless>>,
    jobs: Receiver<Job>,
    joining: Option<Joining>,
    on: bool,
    /// When it was turned on, until there is a connection.
    waiting: Option<Instant>,
}

fn marvell_power(on: bool) -> std::io::Result<()> {
    let controller = fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open("/dev/ntx_io")?;
    // SAFETY: CM_WIFI_CTRL takes a scalar, not a pointer. The descriptor stays open through the call.
    if unsafe { libc::ioctl(controller.as_raw_fd(), 208, i32::from(on)) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn radio(on: bool, careful: bool) -> anyhow::Result<()> {
    let marvell = std::env::var("WIFI_MODULE").as_deref() == Ok("moal");
    if marvell && on {
        marvell_power(true)?;
    }
    let action = if on { "on" } else { "off" };
    // Long-lived daemons must not keep a pipe to the worker open.
    let script = format!("({RADIO}\n) </dev/null >/dev/null 2>&1");
    anyhow::ensure!(run("/bin/sh", &["-c", &script, "wifi", interface(), action, if careful { "careful" } else { "" }], None).is_some(), "radio script failed");
    if marvell && !on {
        marvell_power(false)?;
    }
    Ok(())
}

fn ask(args: &[&str]) -> String {
    run("wpa_cli", &[&["-i", interface()], args].concat(), None).unwrap_or_default()
}

/// The numbers and names of saved networks.
fn saved() -> Vec<(String, String)> {
    let list = ask(&["list_networks"]);
    let rows = list.lines().skip(1).filter_map(|line| {
        let mut parts = line.split('\t');
        Some((parts.next()?.to_string(), plain_name(parts.next()?)))
    });
    rows.collect()
}

fn forget(name: &str) {
    for (number, _) in saved().iter().filter(|(_, saved)| saved == name) {
        ask(&["remove_network", number]);
    }
    ask(&["save_config"]);
}

impl Clerk {
    fn work(mut self) {
        loop {
            // Otherwise there is nothing to do until someone asks.
            let every = Duration::from_secs(if self.joining.is_some() || self.waiting.is_some() { 1 } else { 60 * 60 });
            match self.jobs.recv_timeout(every) {
                Ok(Job::On(on, done)) => {
                    let began = Instant::now();
                    let mut result = radio(on, false);
                    if on && let Err(e) = &result {
                        println!("Wi-Fi did not start on {}, trying again slowly: {e:#}", interface());
                        let _ = radio(false, false);
                        result = radio(true, true);
                    }
                    self.on = on && result.is_ok();
                    self.waiting = self.on.then_some(began);
                    self.joining = None;
                    let action = if on { "on" } else { "off" };
                    if let Some(done) = done {
                        let _ = done.send(result.is_ok());
                    }
                    if let Err(e) = result {
                        eprintln!("Wi-Fi {action} failed on {}: {e:#}", interface());
                        if on && let Err(e) = radio(false, false) {
                            eprintln!("Wi-Fi cleanup failed: {e:#}");
                        }
                        let mut notes = lock(&self.notes);
                        notes.networks.clear();
                        notes.link = Link::Failed { name: "Wi-Fi".into(), why: format!("The radio could not be turned {action}.") };
                        continue;
                    }
                    println!("Wi-Fi {action} on {} in {} ms", interface(), began.elapsed().as_millis());
                    lock(&self.notes).link = Link::None;
                    self.look();
                }
                Ok(Job::Scan) => {
                    if self.on {
                        ask(&["scan"]);
                        std::thread::sleep(Duration::from_secs(4));
                    }
                    lock(&self.notes).scanning = false;
                    self.look();
                }
                Ok(Job::Join(name, password)) if self.on => self.join(name, password),
                Ok(Job::Join(name, _)) => {
                    lock(&self.notes).link = Link::Failed { name, why: "Wi-Fi is not available.".into() };
                }
                Ok(Job::Forget(name)) => {
                    self.joining = None;
                    forget(&name);
                    // Another one may be in reach.
                    ask(&["enable_network", "all"]);
                    self.look();
                }
                Ok(Job::Look) => self.look(),
                Err(RecvTimeoutError::Timeout) if self.joining.is_some() || self.waiting.is_some() => self.look(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn join(&mut self, name: String, password: Option<String>) {
        lock(&self.notes).link = Link::Connecting(name.clone());
        let known = saved().into_iter().find(|(_, saved)| *saved == name).map(|(number, _)| number);
        let new = password.is_some() || known.is_none();
        let number = match known {
            Some(number) if !new => number,
            _ => {
                if new {
                    forget(&name);
                }
                let number = ask(&["add_network"]).lines().last().unwrap_or_default().trim().to_string();
                // In numbers, so that any name will do.
                let letters: String = name.bytes().map(|byte| format!("{byte:02x}")).collect();
                ask(&["set_network", &number, "ssid", &letters]);
                match &password {
                    Some(password) => ask(&["set_network", &number, "psk", &key(&name, password)]),
                    None => ask(&["set_network", &number, "key_mgmt", "NONE"]),
                };
                number
            }
        };
        ask(&["select_network", &number]);
        self.joining = Some(Joining::new(name, new));
    }

    /// Finds out how everything is.
    fn look(&mut self) {
        let status = if self.on { ask(&["status"]) } else { String::new() };
        let part = |name: &str| status.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
        let name = part("ssid").filter(|_| part("wpa_state") == Some("COMPLETED")).map(plain_name);
        let link = name.zip(address()).map(|(name, address)| Link::Connected { name, address });
        if let Some(since) = self.waiting.take_if(|since| link.is_some() || since.elapsed() > Duration::from_secs(30)) {
            println!("Wi-Fi: {} after {} ms", if link.is_some() { "connected" } else { "no connection" }, since.elapsed().as_millis());
        }
        let was_joining = self.joining.is_some();
        let before = lock(&self.notes).link.clone();
        let (link, wrong) = settle(&mut self.joining, link, &before, !self.on);
        if let Some(name) = wrong {
            forget(&name);
        }
        if was_joining && self.joining.is_none() {
            // Choosing one turned the others off.
            ask(&["save_config"]);
            ask(&["enable_network", "all"]);
        }
        let networks = if self.on { networks(&ask(&["scan_results"]), &saved()) } else { Vec::new() };
        let mut notes = lock(&self.notes);
        (notes.link, notes.networks) = (link, networks);
    }
}

impl Wifi {
    pub fn new(data: &std::path::Path) -> Self {
        let off_file = data.join("airplane");
        let airplane = off_file.exists();
        let notes = Arc::new(Mutex::new(Wireless { airplane, ..Wireless::default() }));
        let (jobs, receiver) = channel();
        let clerk = Clerk { notes: notes.clone(), jobs: receiver, joining: None, on: false, waiting: None };
        std::thread::spawn(move || clerk.work());
        let wifi = Self { notes, jobs, off_file, looked: Instant::now() };
        wifi.turn(!airplane);
        wifi
    }

    fn ask(&self, job: Job) {
        // The thread only ends with Kuiwi.
        let _ = self.jobs.send(job);
    }

    fn turn(&self, on: bool) {
        self.ask(Job::On(on, None));
    }

    pub fn is_airplane(&self) -> bool {
        lock(&self.notes).airplane
    }

    pub fn set_airplane(&self, on: bool) {
        let kept = if on { fs::write(&self.off_file, "") } else { fs::remove_file(&self.off_file) };
        if let Err(e) = kept
            && e.kind() != std::io::ErrorKind::NotFound
        {
            println!("airplane mode will be forgotten: {e}");
        }
        lock(&self.notes).airplane = on;
        self.turn(!on);
    }

    /// The chip can keep a Kobo from sleeping, or from waking up well.
    pub fn sleep(&self) -> Receiver<bool> {
        let (done, result) = channel();
        self.ask(Job::On(false, Some(done)));
        result
    }

    pub fn wake(&self) {
        self.turn(!self.is_airplane());
    }

    pub fn now(&mut self) -> Wireless {
        if self.looked.elapsed() > Duration::from_secs(3) {
            self.looked = Instant::now();
            self.ask(Job::Look);
        }
        lock(&self.notes).clone()
    }

    pub fn scan(&self) {
        lock(&self.notes).scanning = true;
        self.ask(Job::Scan);
    }

    pub fn join(&self, name: &str, password: Option<&str>) {
        lock(&self.notes).link = Link::Connecting(name.into());
        self.ask(Job::Join(name.into(), password.map(str::to_string)));
    }

    pub fn forget(&self, name: &str) {
        self.ask(Job::Forget(name.into()));
    }
}
