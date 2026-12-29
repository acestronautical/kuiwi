//! Pretend Wi-Fi and Bluetooth, for trying the screens on a computer.

use std::time::{Duration, Instant};

use kuiwi_ui::{Bluetooth, Device, Link, Network, Radio, Wireless};

const SCAN: Duration = Duration::from_millis(1500);
const CONNECT: Duration = Duration::from_millis(1800);

pub struct Pretend {
    networks: Vec<Network>,
    /// When looking for networks ends.
    scanned: Instant,
    link: Link,
    /// The outcome of connecting, and when it comes.
    next: Option<(Instant, Link)>,
    bluetooth: Bluetooth,
    /// Not found yet.
    nearby: Vec<Device>,
    found: Option<Instant>,
    paired: Option<(Instant, String)>,
}

fn device(id: &str, name: &str) -> Device {
    Device { id: id.into(), name: name.into(), paired: false, link: Radio::Off }
}

impl Pretend {
    pub fn new() -> Self {
        let network = |name: &str, strength: u8, secured: bool, saved: bool| Network { name: name.into(), strength, secured, saved };
        Self {
            networks: vec![
                network("Home", 3, true, true),
                network("Library Guest", 2, false, false),
                network("Next Door", 2, true, false),
                network("Café Kiwi", 1, true, false),
            ],
            scanned: Instant::now(),
            link: Link::None,
            next: None,
            bluetooth: Bluetooth::default(),
            nearby: vec![device("1", "Page Turner"), device("2", "Keyboard")],
            found: None,
            paired: None,
        }
    }

    /// Lets time pass.
    pub fn now(&mut self, airplane: bool) -> Wireless {
        let now = Instant::now();
        if let Some((_, link)) = self.next.take_if(|(at, _)| *at <= now) {
            if let Link::Connected { name, .. } = &link {
                match self.networks.iter_mut().find(|network| network.name == *name) {
                    Some(network) => network.saved = true,
                    None => self.networks.push(Network { name: name.clone(), strength: 1, secured: true, saved: true }),
                }
            }
            self.link = link;
        }
        if self.found.take_if(|at| *at <= now).is_some() {
            self.bluetooth.searching = false;
            self.bluetooth.devices.append(&mut self.nearby);
        }
        if let Some((_, id)) = self.paired.take_if(|(at, _)| *at <= now)
            && let Some(device) = self.bluetooth.devices.iter_mut().find(|device| device.id == id)
        {
            (device.link, device.paired) = (Radio::On, true);
        }
        Wireless {
            airplane,
            scanning: self.scanned > now,
            networks: if airplane { Vec::new() } else { self.networks.clone() },
            link: self.link.clone(),
            bluetooth: Some(self.bluetooth.clone()),
        }
    }

    pub fn airplane(&mut self, on: bool) {
        if on {
            (self.link, self.next, self.bluetooth.on) = (Link::None, None, false);
        } else if let Some(saved) = self.networks.iter().find(|network| network.saved) {
            self.join(&saved.name.clone(), None);
        }
    }

    pub fn is_online(&self) -> bool {
        // The outcome may have come since anyone last asked.
        let link = self.next.as_ref().filter(|(at, _)| *at <= Instant::now()).map_or(&self.link, |(_, link)| link);
        matches!(link, Link::Connected { .. })
    }

    pub fn scan(&mut self) {
        self.scanned = Instant::now() + SCAN;
    }

    pub fn join(&mut self, name: &str, password: Option<&str>) {
        self.link = Link::Connecting(name.into());
        let end = if password.is_some_and(|password| password.starts_with("wrong")) {
            Link::Failed { name: name.into(), why: "The password may be wrong.".into() }
        } else {
            Link::Connected { name: name.into(), address: "192.168.1.23".into() }
        };
        self.next = Some((Instant::now() + CONNECT, end));
    }

    pub fn leave(&mut self) {
        (self.link, self.next) = (Link::None, None);
    }

    pub fn forget(&mut self, name: &str) {
        if matches!(&self.link, Link::Connected { name: now, .. } | Link::Connecting(now) if now == name) {
            self.leave();
        }
        if let Some(network) = self.networks.iter_mut().find(|network| network.name == name) {
            network.saved = false;
        }
    }

    pub fn bluetooth(&mut self, on: bool) {
        (self.bluetooth.on, self.bluetooth.searching, self.found, self.paired) = (on, false, None, None);
        for device in &mut self.bluetooth.devices {
            device.link = if on && device.paired { Radio::On } else { Radio::Off };
        }
    }

    pub fn search(&mut self) {
        self.bluetooth.searching = true;
        self.found = Some(Instant::now() + SCAN);
    }

    pub fn link_device(&mut self, id: &str, on: bool) {
        if let Some(device) = self.bluetooth.devices.iter_mut().find(|device| device.id == id) {
            device.link = if on { Radio::Changing } else { Radio::Off };
            self.paired = on.then(|| (Instant::now() + CONNECT, id.into()));
        }
    }

    pub fn forget_device(&mut self, id: &str) {
        let (gone, kept) = std::mem::take(&mut self.bluetooth.devices).into_iter().partition(|device| device.id == id);
        self.bluetooth.devices = kept;
        let gone: Vec<Device> = gone;
        self.nearby.extend(gone.into_iter().map(|gone| device(&gone.id, &gone.name)));
    }
}
