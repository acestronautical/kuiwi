//! The lights, battery, clock and Wi-Fi of a Kindle, through the services Amazon's firmware keeps for them.
//!
//! Asking a service starts a program and takes about 30 ms, so a thread does that and the rest reads its notes.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use kuiwi_ui::{Blocked, Clock, Lights, Link, Status, Wireless, state::Settings};

use super::{cable, checks, hash};
use crate::{
    device::{Lately, Heat, Joining, Time, accessories, address, key, lock, run, settle, ssh, supply},
    machine::Hardware,
};

const POWER: &str = "com.lab126.powerd";
const BUTTONS: &str = "com.lab126.deviced";
const WIFI: &str = "com.lab126.wifid";
const RADIOS: &str = "com.lab126.cmd";

pub fn get(service: &str, name: &str) -> Option<String> {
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
    manual_off: Option<&'static Path>,
    notes: Arc<Mutex<Notes>>,
    jobs: Receiver<Job>,
    joining: Option<Joining>,
    /// The names of saved networks, until they change.
    saved: Option<Vec<String>>,
}

impl Clerk {
    fn work(mut self) {
        let mut pushed_back = None;
        loop {
            // Otherwise there is nothing to do until someone asks.
            let every = Duration::from_secs(if self.joining.is_some() { 1 } else { 60 * 60 });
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
                    self.light(lights);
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

    fn light(&self, lights: Lights) {
        if let Some(auto) = lights.auto {
            set(POWER, "flAuto", if auto { "1" } else { "0" });
        }
        if let (Some(brightness), false) = (lights.brightness, lights.auto == Some(true)) {
            set(POWER, "flIntensity", &brightness.to_string());
            // On older Paperwhites and Voyage, powerd's lowest setting still lights the LEDs.
            if let Err(e) = accessories::apply_manual_off(self.manual_off, brightness) {
                println!("light: cannot turn off {:?}: {e}", self.manual_off);
            }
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
                Some(password) => format!("secured = \"yes\", smethod = \"wpa2\", psk = \"{}\"", key(&name, password)),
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
        self.joining = Some(Joining::new(name, new));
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
        let before = lock(&self.notes).wireless.link.clone();
        let (link, forget) = settle(&mut self.joining, link, &before, airplane);
        if let Some(name) = forget {
            self.forget(&name);
        }
        let auto = number(POWER, "flAuto").map(|auto| auto == 1);
        let brightness = number(POWER, "flIntensity");
        let mut notes = lock(&self.notes);
        notes.wireless.airplane = airplane;
        notes.wireless.networks = networks;
        notes.wireless.link = link;
        if auto == Some(true) {
            notes.lights.brightness = brightness;
        }
    }
}

/// What the battery says in its files. A Paperwhite 4 has no `status`, but a number in `charging`.
fn is_charging(status: &str, charging: &str) -> bool {
    if status.trim().is_empty() { charging.trim() == "1" } else { status.trim() == "Charging" }
}

pub struct Kindle {
    model: String,
    cover_battery: Option<u8>,
    notes: Arc<Mutex<Notes>>,
    jobs: Sender<Job>,
    buttons: bool,
    battery: Option<PathBuf>,
    heat: Heat,
    cable: Option<PathBuf>,
    plugged: Lately<bool>,
    mtp: Lately<bool>,
    ssh: Lately<bool>,
    /// Remembers auto brightness, which Unkindle turns off when it starts.
    auto_file: PathBuf,
    /// When someone last looked at Wi-Fi or the lights.
    looked: Instant,
    /// Read from files, but still not for every time it is asked.
    online: bool,
    level: (u8, bool),
    time: Time,
    /// The SSH server is here.
    has_ssh: bool,
    has_unkindle: bool,
}

impl Kindle {
    pub fn new(buttons: bool, data: &std::path::Path, model: &str) -> Self {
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
        let clerk = Clerk { manual_off: accessories::manual_off(model), notes: notes.clone(), jobs: receiver, joining: None, saved: None };
        std::thread::spawn(move || clerk.work());
        let kindle = Self {
            model: model.into(),
            cover_battery: accessories::cover_level(Path::new("/sys"), model),
            notes,
            jobs,
            buttons,
            battery: supply(&["Battery"], "capacity"),
            heat: Heat::default(),
            cable: supply(&["Mains", "USB", "USB_DCP", "USB_CDP"], "online"),
            plugged: Lately::new(),
            mtp: Lately::new(),
            ssh: Lately::new(),
            auto_file,
            looked: Instant::now(),
            online: false,
            level: (100, false),
            time: Time::default(),
            has_unkindle: Path::new("/mnt/us/unkindle/unkindle.sh").exists(),
            has_ssh: home().is_ok_and(|home| ssh::program(&home).is_file()),
        };
        // The buttons in a Voyage's frame only work when they are told to, which its interface does.
        if get(BUTTONS, "fsrkeypadEnable").is_some() {
            for name in ["fsrkeypadEnable", "fsrkeypadPrevEnable", "fsrkeypadNextEnable"] {
                set(BUTTONS, name, "1");
            }
        }
        if lights.auto == Some(true) || (lights.brightness == Some(0) && accessories::manual_off(model).is_some()) {
            kindle.ask(Job::Lights(lights));
        }
        kindle.ask(Job::Look);
        kindle
    }

    pub fn is_flat(&self) -> bool {
        false
    }

    fn ask(&self, job: Job) {
        // The thread only ends with Kuiwi.
        let _ = self.jobs.send(job);
    }

    /// Reads what changes by itself.
    pub fn refresh(&mut self) {
        self.cover_battery = accessories::cover_level(Path::new("/sys"), &self.model);
        self.plugged.forget();
        self.mtp.forget();
        self.ssh.forget();
        self.online = address().is_some();
        self.time.refresh(self.online);
        if let Some(battery) = &self.battery {
            let read = |name: &str| fs::read_to_string(battery.join(name)).unwrap_or_default();
            // A full one may say 103.
            self.level = (read("capacity").trim().parse::<u8>().unwrap_or(100).min(100), is_charging(&read("status"), &read("charging")));
            self.heat.read(battery);
        }
    }

    pub fn has_cable(&self) -> bool {
        let read = |name: &str| self.cable.as_ref().and_then(|cable| fs::read_to_string(cable.join(name)).ok());
        // On a Voyage, the others stay at 1 after the cable is gone.
        let first = fs::read_to_string("/sys/devices/system/wario_charger/wario_charger0/connected").ok();
        // The Oasis 3 says it is not online once its battery is full.
        let others = || [read("pluggedin"), read("online")].into_iter().flatten().any(|value| value.trim() == "1");
        first.map_or_else(others, |value| value.trim() == "1")
    }

    /// The power button was pressed, which the Kindle hears by itself.
    pub fn pressed(&self) {}

    pub fn sleep(&self) {
        self.ask(Job::Sleep);
    }

    /// The Kindle cannot see anyone reading, and would go to sleep after ten minutes.
    pub fn stay_awake(&self) {
        self.ask(Job::StayAwake);
    }

    /// What is left to do while asleep, and how long until there is more. The Kindle does all of that.
    pub fn rest(&mut self) -> Option<Duration> {
        None
    }

    pub fn wake(&mut self) {
        if self.has_unkindle && !self.has_cable() {
            cable::answer_after_sleep();
        }
        let lights = lock(&self.notes).lights;
        if lights.brightness == Some(0) && lights.auto != Some(true) && accessories::manual_off(&self.model).is_some() {
            self.ask(Job::Lights(lights));
        }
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
        let mtp = self.mtp.get(cable::uses_mtp);
        Status {
            clock: self.time.now(),
            battery: self.level.0,
            cover_battery: self.cover_battery,
            charging: self.level.1,
            warmth_of_battery: self.heat.degrees,
            plugged: self.plugged.get(|| self.has_cable()),
            ssh: self.has_ssh.then(|| self.ssh.get(ssh::is_on)),
            ssh_cable: cable::has_cable_network(),
            mass_storage: self.has_unkindle && !mtp,
            mtp,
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

    fn needs_wifi(&self) -> bool {
        ssh::needs_wifi()
    }

    fn set_airplane(&mut self, on: bool) {
        lock(&self.notes).wireless.airplane = on;
        self.ask(Job::Airplane(on));
    }

    fn set_clock(&mut self, clock: Clock) -> Result<()> {
        self.time.set(clock)
    }

    fn follow(&mut self, settings: &Settings) {
        self.time.follow(settings);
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
        cable::has_cable_network() || ssh::is_on()
    }

    fn save_report(&mut self) -> Result<String> {
        checks::save_report(&home()?, self.buttons)
    }

    fn blocked(&self) -> Blocked {
        checks::blocked()
    }

    fn start_ssh(&mut self) -> Result<()> {
        self.ssh.forget();
        ssh::start(&home()?)
    }

    fn stop_ssh(&mut self) {
        self.ssh.forget();
        ssh::stop();
    }

    fn start_ssh_cable(&mut self) -> Result<()> {
        anyhow::ensure!(!cable::uses_mtp(), "USB networking is unavailable while MTP is configured.");
        cable::start_cable();
        Ok(())
    }

    fn ssh_login(&self) -> Option<(String, String)> {
        ssh::login()
    }
}
