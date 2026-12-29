//! The lights, battery, clock and Wi-Fi of a Kindle, through the services Amazon's firmware keeps for them.
//!
//! Asking a service starts a program and takes about 30 ms, so a thread does that and the rest reads its notes.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, FixedOffset, Offset, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use kuiwi_ui::{Blocked, Clock, Lights, Link, Six, Status, Wireless, state::Settings};

use super::{hash, ssh};
use crate::{machine::Hardware, report, time};

/// The drive, as computers see it.
const DRIVE: &str = "/mnt/us";
const POWER: &str = "com.lab126.powerd";
const WIFI: &str = "com.lab126.wifid";
const RADIOS: &str = "com.lab126.cmd";
const SUPPLIES: &str = "/sys/class/power_supply";
/// How long joining a network may take.
const PATIENCE: Duration = Duration::from_secs(35);

fn run(program: &str, args: &[&str], input: Option<&str>) -> Option<String> {
    let stdin = if input.is_some() { Stdio::piped() } else { Stdio::null() };
    let mut child = Command::new(program).args(args).stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(input.as_bytes());
    }
    let output = child.wait_with_output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

fn get(service: &str, name: &str) -> Option<String> {
    run("lipc-get-prop", &[service, name], None)
}

fn number(service: &str, name: &str) -> Option<u8> {
    get(service, name)?.trim().parse().ok()
}

pub fn set(service: &str, name: &str, value: &str) -> bool {
    run("lipc-set-prop", &[service, name, value], None).is_some()
}

/// The folder Kuiwi is in.
fn home() -> Result<PathBuf> {
    Ok(std::env::current_exe()?.parent().context("Kuiwi has no folder")?.into())
}

type Group = std::collections::HashMap<String, String>;

fn list(name: &str, index: usize) -> Vec<Group> {
    let ask = format!("{{ index = ({index}) }}\n");
    hash::read(&run("lipc-hash-prop", &[WIFI, name], Some(&ask)).unwrap_or_default())
}

/// Every saved network, which come one at a time.
fn profiles() -> Vec<Group> {
    (0..64).map_while(|index| list("profileData", index).into_iter().next().filter(|profile| profile.contains_key("netid"))).collect()
}

/// The Kindle's address on Wi-Fi.
fn address() -> Option<String> {
    let mut first = std::ptr::null_mut();
    // SAFETY: fills in a list, which is freed below.
    if unsafe { libc::getifaddrs(&raw mut first) } != 0 {
        return None;
    }
    let (mut next, mut found) = (first, None);
    while !next.is_null() {
        // SAFETY: from the list, until it is freed. The address is checked for its kind before it is read as one.
        unsafe {
            let about = &*next;
            let name = std::ffi::CStr::from_ptr(about.ifa_name);
            if name == c"wlan0" && !about.ifa_addr.is_null() && i32::from((*about.ifa_addr).sa_family) == libc::AF_INET {
                let address = (*about.ifa_addr.cast::<libc::sockaddr_in>()).sin_addr.s_addr;
                found = Some(std::net::Ipv4Addr::from(u32::from_be(address)).to_string());
            }
            next = about.ifa_next;
        }
    }
    // SAFETY: from getifaddrs, and nothing points into it any more.
    unsafe { libc::freeifaddrs(first) };
    found
}

/// From the Kindle's own clock, as its time zone file is not one Kuiwi can read.
fn zone() -> FixedOffset {
    let offset = run("date", &["+%z"], None).and_then(|text| text.trim().parse().ok());
    offset.unwrap_or_else(|| {
        println!("the time zone is not known");
        Utc.fix()
    })
}

fn set_time(to: DateTime<Utc>) -> Result<()> {
    // SAFETY: only zeroes what is then filled in.
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    (time.tv_sec, time.tv_nsec) = (to.timestamp() as _, to.timestamp_subsec_nanos() as _);
    // SAFETY: reads from `time`.
    if unsafe { libc::clock_settime(libc::CLOCK_REALTIME, &raw const time) } != 0 {
        bail!("the Kindle did not take the new time");
    }
    // The clock that runs while the Kindle is off.
    run("hwclock", &["-w", "-u"], None);
    Ok(())
}

enum Job {
    Lights(Lights),
    Airplane(bool),
    Scan,
    Join(String, Option<String>),
    Forget(String),
    /// Someone is looking at the list of networks, or at the lights.
    Look,
    Sleep,
    StayAwake,
}

struct Notes {
    lights: Lights,
    wireless: Wireless,
}

/// The thread that talks to the services.
struct Clerk {
    notes: Arc<Mutex<Notes>>,
    jobs: Receiver<Job>,
    /// Joining this network, since then. It is new if a password came with it.
    joining: Option<(String, Instant, bool)>,
    /// The names of saved networks, until they change.
    saved: Option<Vec<String>>,
}

fn lock<T>(notes: &Mutex<T>) -> MutexGuard<'_, T> {
    notes.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Clerk {
    fn work(mut self) {
        let mut pushed_back = None;
        loop {
            let every = if self.joining.is_some() { Duration::from_secs(1) } else { Duration::from_secs(30) };
            let job = match pushed_back.take() {
                Some(job) => Ok(job),
                None => self.jobs.recv_timeout(every),
            };
            match job {
                Ok(Job::Lights(mut lights)) => {
                    // Only the last of many steps along a slider counts.
                    for job in self.jobs.try_iter() {
                        match job {
                            Job::Lights(newer) => lights = newer,
                            other => {
                                pushed_back = Some(other);
                                break;
                            }
                        }
                    }
                    Self::light(lights);
                }
                Ok(Job::Airplane(on)) => {
                    // Wi-Fi comes back on by itself unless both agree, in this order.
                    let order = if on { [(WIFI, "enable", "0"), (RADIOS, "wirelessEnable", "0")] } else { [(RADIOS, "wirelessEnable", "1"), (WIFI, "enable", "1")] };
                    for (service, name, value) in order {
                        set(service, name, value);
                    }
                    self.look();
                }
                Ok(Job::Scan) => {
                    set(WIFI, "scan", "");
                    for _ in 0..20 {
                        std::thread::sleep(Duration::from_millis(500));
                        if get(WIFI, "scanState").is_none_or(|state| state == "idle") {
                            break;
                        }
                    }
                    lock(&self.notes).wireless.scanning = false;
                    self.look();
                }
                Ok(Job::Join(name, password)) => self.join(name, password),
                Ok(Job::Forget(name)) => {
                    self.joining = None;
                    self.forget(&name);
                    if list("currentEssid", 0).first().and_then(|now| now.get("essid")) == Some(&name) {
                        set(WIFI, "cmDisconnect", "");
                    }
                    self.look();
                }
                Ok(Job::Look) => self.look(),
                Ok(Job::Sleep) => {
                    set(POWER, "powerButton", "1");
                }
                Ok(Job::StayAwake) => {
                    set(POWER, "touchScreenSaverTimeout", "1");
                }
                Err(RecvTimeoutError::Timeout) if self.joining.is_some() => self.look(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn light(lights: Lights) {
        if let Some(auto) = lights.auto {
            set(POWER, "flAuto", if auto { "1" } else { "0" });
        }
        if let (Some(brightness), false) = (lights.brightness, lights.auto == Some(true)) {
            set(POWER, "flIntensity", &brightness.to_string());
        }
        if let Some(warmth) = lights.warmth {
            set(POWER, "currentAmberLevel", &warmth.to_string());
        }
    }

    fn join(&mut self, name: String, password: Option<String>) {
        lock(&self.notes).wireless.link = Link::Connecting(name.clone());
        let known = profiles().iter().any(|profile| profile.get("essid") == Some(&name));
        let new = password.is_some() || !known;
        if new {
            if known {
                self.forget(&name);
            }
            let secret = match &password {
                Some(password) => {
                    let mut key = [0; 32];
                    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(password.as_bytes(), name.as_bytes(), 4096, &mut key);
                    let key: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
                    format!("secured = \"yes\", smethod = \"wpa2\", psk = \"{key}\"")
                }
                None => "secured = \"no\", smethod = \"open\"".into(),
            };
            let profile = format!("{{ essid = {}, {secret} }}\n", hash::quoted(&name));
            // Through its input, so the key is in no list of running programs.
            if run("lipc-hash-prop", &[WIFI, "createProfile"], Some(&profile)).is_none() {
                println!("Wi-Fi: the network could not be saved");
            }
        }
        self.saved = None;
        set(WIFI, "cmConnect", &name);
        self.joining = Some((name, Instant::now(), new));
    }

    fn forget(&mut self, name: &str) {
        self.saved = None;
        for profile in profiles().iter().filter(|profile| profile.get("essid").is_some_and(|essid| essid == name)) {
            if let Some(id) = profile.get("netid") {
                set(WIFI, "deleteProfile", id);
            }
        }
    }

    /// Finds out how everything is.
    fn look(&mut self) {
        let airplane = number(RADIOS, "wirelessEnable") == Some(0);
        let now = list("currentEssid", 0).into_iter().next().unwrap_or_default();
        let on = now.get("connected").is_some_and(|connected| connected == "yes");
        let name = now.get("essid").filter(|name| on && !name.is_empty());
        let address = address();
        let link = match (name, address) {
            (Some(name), Some(address)) => Some(Link::Connected { name: name.clone(), address }),
            _ => None,
        };
        let mut networks = if airplane { Vec::new() } else { hash::networks(&list("scanList", 0)) };
        // The scan says which are saved as well, but only as it was back then.
        let saved = self.saved.get_or_insert_with(|| profiles().into_iter().filter_map(|mut profile| profile.remove("essid")).collect());
        for network in &mut networks {
            network.saved = saved.contains(&network.name);
        }
        networks.sort_by_key(|network| !network.saved);
        let mut failed = None;
        if let Some((wanted, since, new)) = &self.joining {
            if matches!(&link, Some(Link::Connected { name, .. }) if name == wanted) {
                self.joining = None;
            } else if since.elapsed() > PATIENCE || airplane {
                let why = if *new { "The password may be wrong, or the signal too weak." } else { "It may be out of reach." };
                failed = Some(Link::Failed { name: wanted.clone(), why: why.into() });
                if *new {
                    // A wrong password would be tried again for ever.
                    self.forget(&wanted.clone());
                }
                self.joining = None;
            }
        }
        let auto = number(POWER, "flAuto").map(|auto| auto == 1);
        let brightness = number(POWER, "flIntensity");
        let mut notes = lock(&self.notes);
        notes.wireless.airplane = airplane;
        notes.wireless.networks = networks;
        notes.wireless.link = match (&self.joining, failed, link) {
            (Some((name, ..)), ..) => Link::Connecting(name.clone()),
            (None, Some(failed), _) => failed,
            (None, None, Some(link)) => link,
            // A failure stays until something else happens.
            (None, None, None) => match &notes.wireless.link {
                Link::Failed { name, why } => Link::Failed { name: name.clone(), why: why.clone() },
                _ => Link::None,
            },
        };
        if auto == Some(true) {
            notes.lights.brightness = brightness;
        }
    }
}

pub struct Kindle {
    notes: Arc<Mutex<Notes>>,
    jobs: Sender<Job>,
    buttons: bool,
    battery: Option<PathBuf>,
    cable: Option<PathBuf>,
    /// Remembers auto brightness, which Unkindle turns off when it starts.
    auto_file: PathBuf,
    /// When someone last looked at Wi-Fi or the lights.
    looked: Instant,
    /// Read from files, but still not for every time it is asked.
    online: bool,
    level: (u8, bool),
    /// How far the time here is from UTC, and when that was asked. It changes twice a year in many places.
    zone: FixedOffset,
    zone_asked: Instant,
    /// The zone someone chose instead.
    chosen: Option<Tz>,
    auto_time: bool,
    /// When a time server last answered, or was last asked in vain.
    timed: Arc<Mutex<Option<(DateTime<Utc>, bool)>>>,
    /// The SSH server is here.
    has_ssh: bool,
    has_unkindle: bool,
}

fn supply(kinds: &[&str], needs: &str) -> Option<PathBuf> {
    let supplies = fs::read_dir(SUPPLIES).ok()?.flatten().map(|entry| entry.path());
    let mut fitting: Vec<PathBuf> = supplies
        .filter(|supply| fs::read_to_string(supply.join("type")).is_ok_and(|kind| kinds.contains(&kind.trim())) && supply.join(needs).exists())
        .collect();
    fitting.sort();
    fitting.into_iter().next()
}

impl Kindle {
    pub fn new(buttons: bool, data: &std::path::Path) -> Self {
        let has_sensor = get(POWER, "alsLux").is_some_and(|lux| lux.trim().parse::<i64>().is_ok());
        let auto_file = data.join("auto-brightness");
        let lights = Lights {
            brightness: number(POWER, "flIntensity"),
            auto: has_sensor.then(|| auto_file.exists()),
            warmth: number(POWER, "currentAmberLevel"),
        };
        println!("lights: {lights:?}");
        let notes = Arc::new(Mutex::new(Notes { lights, wireless: Wireless::default() }));
        let (jobs, receiver) = channel();
        let clerk = Clerk { notes: notes.clone(), jobs: receiver, joining: None, saved: None };
        std::thread::spawn(move || clerk.work());
        let kindle = Self {
            notes,
            jobs,
            buttons,
            battery: supply(&["Battery"], "capacity"),
            cable: supply(&["Mains", "USB", "USB_DCP", "USB_CDP"], "online"),
            auto_file,
            looked: Instant::now(),
            online: false,
            level: (100, false),
            zone: zone(),
            zone_asked: Instant::now(),
            has_unkindle: Path::new("/mnt/us/unkindle/unkindle.sh").exists(),
            chosen: None,
            auto_time: false,
            timed: Arc::default(),
            has_ssh: home().is_ok_and(|home| ssh::program(&home).is_file()),
        };
        if lights.auto == Some(true) {
            kindle.ask(Job::Lights(lights));
        }
        kindle.ask(Job::Look);
        kindle
    }

    fn ask(&self, job: Job) {
        // The thread only ends with Kuiwi.
        let _ = self.jobs.send(job);
    }

    /// Reads what changes by itself.
    pub fn refresh(&mut self) {
        self.online = address().is_some();
        if self.zone_asked.elapsed() > Duration::from_secs(15 * 60) {
            (self.zone, self.zone_asked) = (zone(), Instant::now());
        }
        self.keep_time();
        if let Some(battery) = &self.battery {
            let read = |name: &str| fs::read_to_string(battery.join(name)).unwrap_or_default();
            // A full one may say 103.
            self.level = (read("capacity").trim().parse::<u8>().unwrap_or(100).min(100), read("status").trim() == "Charging");
        }
    }

    /// Puts the clock right about once a day, while there is a network.
    fn keep_time(&self) {
        if !self.auto_time || !self.online {
            return;
        }
        let now = Utc::now();
        let mut timed = lock(&self.timed);
        // By the clock itself, as others stand still while the Kindle sleeps.
        let due = timed.is_none_or(|(when, good)| {
            let since = now - when;
            since < TimeDelta::zero() || since > if good { TimeDelta::days(1) } else { TimeDelta::minutes(15) }
        });
        if !due {
            return;
        }
        *timed = Some((now, false));
        let timed = self.timed.clone();
        std::thread::spawn(move || match time::ask() {
            Ok(behind) => {
                if behind.num_milliseconds().abs() > 500 {
                    println!("the clock was off by {} seconds", behind.num_seconds());
                    if let Err(e) = set_time(Utc::now() + behind) {
                        eprintln!("time: {e:#}");
                    }
                }
                *lock(&timed) = Some((Utc::now(), true));
            }
            Err(e) => eprintln!("time: {e:#}"),
        });
    }

    pub fn has_cable(&self) -> bool {
        let read = |name: &str| self.cable.as_ref().and_then(|cable| fs::read_to_string(cable.join(name)).ok());
        // The Oasis 3 says it is not online once its battery is full.
        [read("pluggedin"), read("online")].into_iter().flatten().any(|value| value.trim() == "1")
    }

    pub fn sleep(&self) {
        self.ask(Job::Sleep);
    }

    /// The Kindle cannot see anyone reading, and would go to sleep after ten minutes.
    pub fn stay_awake(&self) {
        self.ask(Job::StayAwake);
    }

    /// The light may have followed the room.
    pub fn follow_light(&mut self) {
        if lock(&self.notes).lights.auto == Some(true) {
            self.ask(Job::Look);
        }
    }
}

impl Hardware for Kindle {
    fn status(&self) -> Status {
        let notes = lock(&self.notes);
        Status {
            clock: self.chosen.map_or_else(|| crate::clock(Utc::now().with_timezone(&self.zone)), |zone| crate::clock(Utc::now().with_timezone(&zone))),
            battery: self.level.0,
            charging: self.level.1,
            plugged: self.has_cable(),
            ssh: self.has_ssh.then(ssh::is_on),
            ssh_cable: ssh::has_cable_network(),
            unkindle: self.has_unkindle,
            airplane: notes.wireless.airplane,
            online: self.online,
            lights: notes.lights,
            buttons: self.buttons,
            ..Status::default()
        }
    }

    fn set_lights(&mut self, lights: Lights) {
        lock(&self.notes).lights = lights;
        let kept = if lights.auto == Some(true) { fs::write(&self.auto_file, "") } else { fs::remove_file(&self.auto_file) };
        if let Err(e) = kept
            && e.kind() != std::io::ErrorKind::NotFound
        {
            println!("auto brightness will be forgotten: {e}");
        }
        self.ask(Job::Lights(lights));
    }

    fn set_airplane(&mut self, on: bool) {
        lock(&self.notes).wireless.airplane = on;
        self.ask(Job::Airplane(on));
    }

    fn set_clock(&mut self, clock: Clock) -> Result<()> {
        fn at(zone: &impl TimeZone, clock: Clock) -> Option<DateTime<Utc>> {
            Some(zone.with_ymd_and_hms(clock.year, clock.month, clock.day, clock.hour, clock.minute, 0).earliest()?.with_timezone(&Utc))
        }
        set_time(self.chosen.map_or_else(|| at(&self.zone, clock), |zone| at(&zone, clock)).context("there is no such time")?)
    }

    fn follow(&mut self, settings: &Settings) {
        self.chosen = settings.zone.as_deref().and_then(|zone| zone.parse().ok());
        self.auto_time = settings.auto_time;
    }

    fn wireless(&mut self) -> Wireless {
        if self.looked.elapsed() > Duration::from_secs(3) {
            self.looked = Instant::now();
            self.ask(Job::Look);
        }
        lock(&self.notes).wireless.clone()
    }

    fn scan(&mut self) {
        lock(&self.notes).wireless.scanning = true;
        self.ask(Job::Scan);
    }

    fn join(&mut self, name: &str, password: Option<&str>) {
        lock(&self.notes).wireless.link = Link::Connecting(name.into());
        self.ask(Job::Join(name.into(), password.map(str::to_string)));
    }

    fn forget_network(&mut self, name: &str) {
        self.ask(Job::Forget(name.into()));
    }

    fn shares_files(&self) -> bool {
        // Unkindle closes Kuiwi before a computer gets the drive, but SSH leaves it open.
        ssh::has_cable_network() || ssh::is_on()
    }

    fn save_report(&mut self) -> Result<String> {
        const NAME: &str = "kuiwi-report.txt";
        let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
        let shell = |script: &str| run("/bin/sh", &["-c", script], None).unwrap_or_default();
        let log = |path: PathBuf, most: usize| report::tail(&String::from_utf8_lossy(&fs::read(path).unwrap_or_default()), most);
        let home = home()?;
        // As in Unkindle's check: the characters that name the model, and not the serial number they are in.
        let model = "case \"$(cut -c1 /proc/usid)\" in B | 9) cut -c3-4 /proc/usid ;; *) cut -c4-6 /proc/usid ;; esac";
        let books = "find /mnt/us/documents -type f | sed -n 's/.*\\.\\([a-zA-Z0-9]\\{2,5\\}\\)$/\\1/p' | sort | uniq -c | sort -rn | head -n 12";
        let text = format!(
            "Look through this before you share it. Titles, web addresses and typed text are taken out, but it says which Kindle this is\nand when it was used, and something may have been missed.\n\nKuiwi {} on a Kindle\n{}\nmodel: {}\nfirmware: {}\nkernel: {}\nup for: {} seconds\nmemory: {}\ndrive: {}\npage buttons: {}\nfailed starts: {}\nblocked: {:?}\nSSH: {}, over the cable: {}\n\nFiles in documents, by kind:\n{}\n\n== Kuiwi\n{}\n== Unkindle\n{}\n== Starting\n{}",
            env!("CARGO_PKG_VERSION"),
            Utc::now().format("%Y-%m-%d %H:%M UTC"),
            shell(model),
            read("/etc/prettyversion.txt").trim(),
            read("/proc/sys/kernel/osrelease").trim(),
            read("/proc/uptime").split('.').next().unwrap_or_default(),
            shell("grep -E 'MemTotal|MemFree|^Cached' /proc/meminfo | tr -s ' ' | tr '\n' ' '"),
            shell("df -k /mnt/us | tail -n 1 | tr -s ' '"),
            self.buttons,
            read("/mnt/us/unkindle/failed-starts").trim(),
            self.blocked(),
            ssh::is_on(),
            ssh::has_cable_network(),
            shell(books),
            log(home.join("kuiwi.log"), 300),
            log("/var/tmp/unkindle/unkindle.log".into(), 100),
            log("/mnt/us/unkindle/autostart.log".into(), 40),
        );
        fs::write(Path::new(DRIVE).join(NAME), text)?;
        Ok(NAME.into())
    }

    fn blocked(&self) -> Blocked {
        let list = |program: &str, chain: &str| run(program, &["-L", chain, "-n", "-v", "-x"], None).unwrap_or_default();
        let shut = |program: &str| {
            let text = list(program, "OUTPUT");
            text.contains("(policy DROP") && text.contains("UNKINDLE_OUT")
        };
        let counts = report::counts(&list("iptables", "UNKINDLE_OUT")).filter(|_| shut("iptables"));
        let (stopped, lookups, sent) = counts.unwrap_or_default();
        // Unkindle turns it off where nothing can filter it.
        let has_six = fs::read_to_string("/proc/net/if_inet6").is_ok_and(|text| text.lines().any(|line| !line.trim_end().ends_with(" lo")));
        let six = match has_six {
            false => Six::Off,
            true if shut("ip6tables") => Six::Blocked,
            true => Six::Open,
        };
        Blocked {
            offline: counts.is_some(),
            stopped,
            lookups,
            sent,
            closed: list("iptables", "INPUT").contains("(policy DROP"),
            six,
            programs: report::programs(&fs::read_to_string("/var/tmp/unkindle/unkindle.log").unwrap_or_default()),
        }
    }

    fn start_ssh(&mut self) -> Result<()> {
        ssh::start(&home()?)
    }

    fn stop_ssh(&mut self) {
        ssh::stop();
    }

    fn start_ssh_cable(&mut self) -> Result<()> {
        ssh::start_cable();
        Ok(())
    }

    fn ssh_login(&self) -> Option<(String, String)> {
        ssh::login()
    }
}
