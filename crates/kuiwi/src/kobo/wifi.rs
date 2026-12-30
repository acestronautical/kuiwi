//! Wi-Fi on a Kobo, with the same programs as Kobo's own software uses. The order of things is as in KOReader's scripts.
//!
//! All of it takes a while, so a thread does it and the rest reads its notes.

use std::{
    fs,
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

const FACE: &str = "wlan0";

/// Unkindle asks Kobo's software which module drives the chip, before it closes that.
const ON: &str = r#"
module=${WIFI_MODULE:-8723ds}
folder=/drivers/${PLATFORM:-mx6sll-ntx}/wifi
has() { grep -q "^$1 " /proc/modules; }
has sdio_wifi_pwr || { insmod "$folder/sdio_wifi_pwr.ko"; usleep 250000; }
has "$module" || { insmod "$folder/$module.ko"; sleep 1; }
ifconfig wlan0 up
# Kobo's software forgets every network when it runs without the chip, as it does under Unkindle. So Kuiwi has its own list, which
# begins with what Kobo's has. Both hold passwords, so it is not on the drive.
kobos=/etc/wpa_supplicant/wpa_supplicant.conf
list=/usr/local/unkindle/wifi.conf
if [ -d /usr/local/unkindle ]; then
    grep -q '^network=' $list 2>/dev/null || { cp $kobos $list && chmod 600 $list; }
fi
[ -s $list ] || list=$kobos
if ! pidof wpa_supplicant; then
    wpa_supplicant -D nl80211 -s -i wlan0 -c $list -C /var/run/wpa_supplicant -B
    usleep 500000
    # Kobo's software saves all of them as turned off.
    wpa_cli -i wlan0 enable_network all
    wpa_cli -i wlan0 reassociate
fi
pidof dhcpcd || dhcpcd -b wlan0
"#;

const OFF: &str = r#"
module=${WIFI_MODULE:-8723ds}
has() { grep -q "^$1 " /proc/modules; }
pidof dhcpcd && dhcpcd -k wlan0
wpa_cli -i wlan0 terminate
ifconfig wlan0 down
if has "$module"; then usleep 250000; rmmod "$module"; fi
if has sdio_wifi_pwr; then usleep 250000; rmmod sdio_wifi_pwr; fi
"#;

enum Job {
    /// Also before sleep, and after.
    On(bool),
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
}

/// Runs a script. Its programs may stay, so they must not keep a pipe open.
fn script(text: &str) {
    run("/bin/sh", &["-c", &format!("({text}) </dev/null >/dev/null 2>&1")], None);
}

fn ask(args: &[&str]) -> String {
    run("wpa_cli", &[&["-i", FACE], args].concat(), None).unwrap_or_default()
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
            let every = if self.joining.is_some() { Duration::from_secs(1) } else { Duration::from_secs(30) };
            match self.jobs.recv_timeout(every) {
                Ok(Job::On(on)) => {
                    let began = Instant::now();
                    script(if on { ON } else { OFF });
                    self.on = on;
                    println!("Wi-Fi {} in {} ms", if on { "on" } else { "off" }, began.elapsed().as_millis());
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
                Ok(Job::Join(name, password)) => self.join(name, password),
                Ok(Job::Forget(name)) => {
                    self.joining = None;
                    forget(&name);
                    // Another one may be in reach.
                    ask(&["enable_network", "all"]);
                    self.look();
                }
                Ok(Job::Look) => self.look(),
                Err(RecvTimeoutError::Timeout) if self.joining.is_some() => self.look(),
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
        let clerk = Clerk { notes: notes.clone(), jobs: receiver, joining: None, on: false };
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
        self.ask(Job::On(on));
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
    pub fn sleep(&self) {
        self.turn(false);
    }

    pub fn wake(&self) {
        self.turn(!self.is_airplane());
    }

    /// Whether the chip has no power.
    pub fn is_off() -> bool {
        fs::read_to_string("/proc/modules").is_ok_and(|modules| !modules.contains("sdio_wifi_pwr "))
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
