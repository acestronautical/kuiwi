//! The touchscreen, page buttons and motion sensor, straight from the kernel.

use std::{
    fs::{File, OpenOptions, canonicalize, read_dir},
    io::{ErrorKind, Read},
    os::{
        fd::{AsRawFd, FromRawFd, RawFd},
        unix::fs::OpenOptionsExt,
    },
    path::Path,
};

use anyhow::{Context, Result};

use super::screen::About;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const EV_MSC: u16 = 4;
const SLOT: u16 = 0x2F;
const X: u16 = 0x35;
const Y: u16 = 0x36;
const TRACKING_ID: u16 = 0x39;
/// Where the motion sensor's chip puts which way is up, on Kindles.
const WAY_UP: u16 = 0x18;
/// The same on Kobos, where it comes with the page buttons.
const RAW: u16 = 3;
/// The upper and the lower page button.
const PAGE_UP: u16 = if cfg!(feature = "kobo") { 193 } else { 104 };
const PAGE_DOWN: u16 = if cfg!(feature = "kobo") { 194 } else { 109 };
const POWER: u16 = 116;
/// The cover, on Kobos.
const COVER: u16 = 59;

/// `struct input_event` on a 32-bit device.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Event {
    time: [libc::c_long; 2],
    kind: u16,
    code: u16,
    value: i32,
}

const fn request(way: u32, number: u32, size: usize) -> u32 {
    way << 30 | (size as u32) << 16 | (b'E' as u32) << 8 | number
}

struct Device {
    file: File,
}

impl Device {
    fn bits<const N: usize>(&self, kind: u16) -> [u8; N] {
        let mut bits = [0; N];
        // SAFETY: the kernel writes at most N bytes.
        unsafe { libc::ioctl(self.file.as_raw_fd(), request(2, 0x20 + u32::from(kind), N) as _, bits.as_mut_ptr()) };
        bits
    }

    fn has(&self, kind: u16, code: u16) -> bool {
        self.bits::<96>(kind)[code as usize / 8] >> (code % 8) & 1 == 1
    }

    fn name(&self) -> String {
        let mut name = [0u8; 80];
        // SAFETY: the kernel writes at most 80 bytes.
        unsafe { libc::ioctl(self.file.as_raw_fd(), request(2, 0x06, name.len()) as _, name.as_mut_ptr()) };
        String::from_utf8_lossy(name.split(|b| *b == 0).next().unwrap_or(&[])).into_owned()
    }

    /// An axis now, and its least and most.
    fn axis(&self, code: u16) -> (i32, i32, i32) {
        let mut about = [0i32; 6];
        // SAFETY: struct input_absinfo is six numbers.
        unsafe { libc::ioctl(self.file.as_raw_fd(), request(2, 0x40 + u32::from(code), 24) as _, about.as_mut_ptr()) };
        (about[0], about[1], about[2])
    }

    /// Keeps what it says from anyone else.
    fn grab(&self) {
        // SAFETY: takes a number. It lets go by itself when the file is closed.
        if unsafe { libc::ioctl(self.file.as_raw_fd(), request(1, 0x90, 4) as _, 1) } < 0 {
            println!("{} is shared with another program", self.name());
        }
    }

    fn read(&mut self) -> Result<Vec<Event>> {
        const SIZE: usize = size_of::<Event>();
        let mut events = Vec::new();
        let mut bytes = [0u8; SIZE * 64];
        loop {
            match self.file.read(&mut bytes) {
                Ok(0) => return Ok(events),
                Ok(n) => events.extend(bytes[..n].chunks_exact(SIZE).map(|event| {
                    // SAFETY: any bytes are a valid event, and this many were read.
                    unsafe { event.as_ptr().cast::<Event>().read_unaligned() }
                })),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(events),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e).context("cannot read the touchscreen or buttons"),
            }
        }
    }
}

/// What the kernel says about devices. On an Oasis 3 only this tells when the power button really comes up: as an input device it
/// says so a quarter of a second after going down, even while it is held.
struct News {
    file: File,
    /// The power buttons, as the kernel names them.
    buttons: Vec<String>,
}

impl News {
    fn listen(buttons: Vec<String>) -> Option<Self> {
        let kind = libc::SOCK_DGRAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC;
        // SAFETY: plain numbers.
        let fd = unsafe { libc::socket(libc::AF_NETLINK, kind, libc::NETLINK_KOBJECT_UEVENT) };
        if fd < 0 {
            return None;
        }
        // SAFETY: the socket was just made, and nothing else has it.
        let file = unsafe { File::from_raw_fd(fd) };
        // SAFETY: all zeros is a valid address.
        let mut address: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
        address.nl_family = libc::AF_NETLINK as _;
        address.nl_groups = 1;
        // SAFETY: the address and its size belong together.
        let bound = unsafe { libc::bind(fd, (&raw const address).cast(), size_of_val(&address) as _) };
        (bound == 0).then_some(Self { file, buttons })
    }

    fn read(&mut self) -> Vec<Hand> {
        let (mut hands, mut bytes) = (Vec::new(), [0u8; 4096]);
        loop {
            match self.file.read(&mut bytes) {
                Ok(n) if n > 0 => {
                    let text = String::from_utf8_lossy(&bytes[..n]);
                    let Some((what, device)) = text.split('\0').next().and_then(|first| first.split_once('@')) else { continue };
                    if self.buttons.iter().any(|button| button == device) {
                        println!("the kernel says {what} of the power button");
                        hands.extend(told(what));
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                // Nothing more, or too much at once, of which the rest is still to come.
                _ => return hands,
            }
        }
    }
}

/// "change" comes after four seconds on an Oasis 3, and "offline" on older Kindles.
fn told(what: &str) -> Option<Hand> {
    match what {
        "online" => Some(Hand::Power { down: false }),
        "change" | "offline" => Some(Hand::PowerHeld),
        _ => None,
    }
}

/// Whether only the news tells when this power button comes up. This is the chip in the Oasis 2 and 3.
fn is_told_apart(name: &str) -> bool {
    name.starts_with("max77796")
}

/// What a hand did. Places are on the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hand {
    Down(f32, f32),
    Moved(f32, f32),
    Up,
    /// Where two fingers are that are both on the screen, and that there are fewer again.
    Two((f32, f32), (f32, f32)),
    Apart,
    /// The upper page button, when it is held upright, or the lower one.
    Button { upper: bool },
    /// The power button, going down or up. A Kindle hears it too, and sleeps or wakes.
    Power { down: bool },
    /// The power button has been down for a while.
    PowerHeld,
    /// A cover with a magnet, on a Kobo. A Kindle sleeps and wakes by itself.
    Cover { closed: bool },
    /// Held another way: upside down or not, from upright or from sideways with the buttons at the bottom.
    Held { sideways: bool, flipped: bool },
}

/// Follows the first finger on the screen, or two at once.
#[derive(Default)]
struct Touch {
    slot: i32,
    /// The slot of the finger being followed.
    ours: Option<i32>,
    x: i32,
    y: i32,
    /// Where the other slots last were, as a finger can come back to the same place without saying so.
    places: [(i32, i32); 16],
    /// Which slots have a finger.
    down: [bool; 16],
    /// There were two, so what is left of them means nothing. Whether anyone has been told that they are apart.
    several: Option<bool>,
    landed: bool,
    lifted: bool,
    moved: bool,
}

impl Touch {
    fn take(&mut self, event: Event, scale: impl Fn(i32, i32) -> (f32, f32), is_beside: impl Fn((f32, f32)) -> bool, hands: &mut Vec<Hand>) {
        let slot = self.slot.clamp(0, 15) as usize;
        if (event.kind, event.code) == (EV_ABS, TRACKING_ID) {
            self.down[slot] = event.value >= 0;
        }
        match (event.kind, event.code) {
            (EV_ABS, SLOT) => self.slot = event.value,
            (EV_ABS, TRACKING_ID) if event.value >= 0 && self.ours.is_none() => {
                (self.ours, self.landed) = (Some(self.slot), true);
            }
            (EV_ABS, TRACKING_ID) if event.value < 0 && self.ours == Some(self.slot) => self.lifted = true,
            (EV_ABS, X) => {
                self.places[slot].0 = event.value;
                self.moved |= self.ours == Some(self.slot);
            }
            (EV_ABS, Y) => {
                self.places[slot].1 = event.value;
                self.moved |= self.ours == Some(self.slot);
            }
            (EV_SYN, 0) => {
                let mut fingers = (0..16).filter(|slot| self.down[*slot]).map(|slot| scale(self.places[slot].0, self.places[slot].1)).filter(|at| !is_beside(*at));
                let (one, two) = (fingers.next(), fingers.next());
                if let (Some(a), Some(b)) = (one, two)
                    && self.several != Some(true)
                {
                    self.several = Some(false);
                    hands.push(Hand::Two(a, b));
                } else if let Some(told) = self.several {
                    if !told {
                        hands.push(Hand::Apart);
                    }
                    self.several = self.down.contains(&true).then_some(true);
                }
                if self.several.is_some() || one.is_none() && self.ours.is_none() {
                    self.ours = None;
                    (self.landed, self.moved, self.lifted) = (false, false, false);
                    return;
                }
                if let Some(ours) = self.ours {
                    (self.x, self.y) = self.places[ours.clamp(0, 15) as usize];
                }
                let (x, y) = scale(self.x, self.y);
                // A thumb on a button in the frame, which some touchscreens notice too.
                if self.landed && is_beside((x, y)) {
                    self.ours = None;
                    (self.landed, self.moved, self.lifted) = (false, false, false);
                    return;
                }
                if self.landed {
                    hands.push(Hand::Down(x, y));
                } else if self.moved {
                    hands.push(Hand::Moved(x, y));
                }
                if self.lifted {
                    hands.push(Hand::Up);
                    self.ours = None;
                }
                (self.landed, self.moved, self.lifted) = (false, false, false);
            }
            _ => {}
        }
    }
}

pub struct Hands {
    screen: Device,
    buttons: Option<Device>,
    motion: Option<Device>,
    power: Vec<Device>,
    news: Option<News>,
    touch: Touch,
    /// The least and most of each axis.
    range: ((i32, i32), (i32, i32)),
    size: (usize, usize),
    about: About,
}

impl Hands {
    pub fn open(size: (usize, usize), about: About) -> Result<Self> {
        let (mut screen, mut buttons, mut motion) = (None, None, None);
        let (mut power, mut names) = (Vec::new(), Vec::new());
        for entry in read_dir("/dev/input").context("cannot look for the touchscreen")?.flatten() {
            if !entry.file_name().to_string_lossy().starts_with("event") {
                continue;
            }
            let file = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(entry.path());
            let Ok(file) = file else { continue };
            let device = Device { file };
            if device.has(EV_ABS, X) && device.has(EV_ABS, Y) {
                screen = Some(device);
            } else if device.has(EV_KEY, PAGE_UP) && device.has(EV_KEY, PAGE_DOWN) {
                buttons = Some(device);
            } else if device.has(EV_ABS, WAY_UP) && device.name() == "bma_interrupt" {
                motion = Some(device);
            } else if device.has(EV_KEY, POWER) {
                // Never grabbed: a Kindle and Unkindle need it as well.
                power.push(device);
                let behind = canonicalize(Path::new("/sys/class/input").join(entry.file_name()).join("device/device"));
                names.extend(behind.ok().and_then(|path| Some(path.to_str()?.strip_prefix("/sys")?.to_string())));
            }
        }
        let screen = screen.context("cannot find the touchscreen")?;
        screen.grab();
        if let Some(buttons) = &buttons {
            buttons.grab();
        }
        let ((_, left, right), (_, top, bottom)) = (screen.axis(X), screen.axis(Y));
        println!("touch: {}, {left} to {right} and {top} to {bottom}", screen.name());
        println!("page buttons: {}, motion: {}, power buttons: {}", buttons.is_some(), motion.is_some(), power.len());
        println!("power buttons: {names:?}");
        let news = News::listen(names);
        if news.is_none() {
            println!("cannot hear when the power button is held");
        }
        Ok(Self { screen, buttons, motion, power, news, touch: Touch::default(), range: ((left, right), (top, bottom)), size, about })
    }

    pub fn has_buttons(&self) -> bool {
        self.buttons.is_some()
    }

    pub fn files(&self) -> Vec<RawFd> {
        let devices = [Some(&self.screen), self.buttons.as_ref(), self.motion.as_ref()].into_iter().flatten();
        let news = self.news.iter().map(|news| news.file.as_raw_fd());
        devices.chain(&self.power).map(|device| device.file.as_raw_fd()).chain(news).collect()
    }

    /// Whether it is upside down now.
    pub fn flipped(&self) -> bool {
        let now = self.motion.as_ref().and_then(|motion| held(motion.axis(WAY_UP).0));
        // Those that only tell when that changes may already have, before Kuiwi.
        now.map_or(self.about.turned == 2, |now| now == Hand::Held { sideways: false, flipped: true })
    }

    pub fn read(&mut self) -> Result<Vec<Hand>> {
        let mut hands = Vec::new();
        let (((left, right), (top, bottom)), (w, h)) = (self.range, self.size);
        let About { swapped, mirrored, .. } = self.about;
        let part = |now: i32, from: i32, to: i32| (now - from) as f32 / (to - from).max(1) as f32;
        let place = |x: i32, y: i32| {
            let (x, y) = (part(x, left, right), part(y, top, bottom));
            let (x, y) = if swapped { (y, x) } else { (x, y) };
            let (x, y) = (if mirrored[0] { 1.0 - x } else { x }, if mirrored[1] { 1.0 - y } else { y });
            (x * (w - 1) as f32, y * (h - 1) as f32)
        };
        for event in self.screen.read()? {
            self.touch.take(event, place, |(x, y)| x < 0.0 || y < 0.0 || x > w as f32 || y > h as f32, &mut hands);
        }
        if let Some(buttons) = &mut self.buttons {
            // 1 is down, 0 is up, and 2 is still down.
            hands.extend(buttons.read()?.into_iter().filter_map(|event| match (event.kind, event.code, event.value) {
                (EV_KEY, PAGE_UP, 1) => Some(Hand::Button { upper: true }),
                (EV_KEY, PAGE_DOWN, 1) => Some(Hand::Button { upper: false }),
                (EV_KEY, COVER, 0 | 1) if cfg!(feature = "kobo") => Some(Hand::Cover { closed: event.value == 1 }),
                (EV_MSC, RAW, way) => held_raw(way),
                _ => None,
            }));
        }
        for device in &mut self.power {
            let pressed = device.read()?.into_iter().filter(|event| (event.kind, event.code) == (EV_KEY, POWER) && event.value != 2);
            let name = device.name();
            let apart = self.news.is_some() && is_told_apart(&name);
            hands.extend(pressed.filter_map(|event| {
                let down = event.value == 1;
                println!("{name}: {}", if down { "pressed" } else { "let go" });
                (down || !apart).then_some(Hand::Power { down })
            }));
        }
        // After the buttons, as nothing comes up before it went down.
        if let Some(news) = &mut self.news {
            hands.extend(news.read());
        }
        if let Some(motion) = &mut self.motion {
            let turned = motion.read()?.into_iter().filter(|event| (event.kind, event.code) == (EV_ABS, WAY_UP));
            hands.extend(turned.filter_map(|event| held(event.value)));
        }
        Ok(hands)
    }
}

/// The chip in a Kobo: upside down, upright, then each side. Others are lying flat.
fn held_raw(code: i32) -> Option<Hand> {
    (0x17..=0x1a).contains(&code).then(|| Hand::Held { sideways: code > 0x18, flipped: code == 0x17 || code == 0x19 })
}

/// The chip counts from 15: upright, upside down, then each side. Others are face down.
fn held(code: i32) -> Option<Hand> {
    (15..=18).contains(&code).then(|| Hand::Held { sideways: code > 16, flipped: code % 2 == 0 })
}
