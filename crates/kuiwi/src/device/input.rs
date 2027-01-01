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

use super::{frame::Viewport, screen::About};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const EV_MSC: u16 = 4;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const PRESSURE: u16 = 0x18;
const SLOT: u16 = 0x2F;
const TOUCH_MAJOR: u16 = 0x30;
const X: u16 = 0x35;
const Y: u16 = 0x36;
const TRACKING_ID: u16 = 0x39;
/// Where the motion sensor's chip puts which way is up, on Kindles.
const WAY_UP: u16 = PRESSURE;
/// Kobo's main controls report rotation even on models without page buttons.
const RAW: u16 = 3;
/// The upper and the lower page button.
const PAGE_UP: u16 = if cfg!(feature = "kobo") { 193 } else { 104 };
const PAGE_DOWN: u16 = if cfg!(feature = "kobo") { 194 } else { 109 };
const POWER: u16 = 116;
const BTN_TOOL_PEN: u16 = 0x140;
const BTN_TOUCH: u16 = 0x14a;
/// The cover on Kobos shares its code with F1 on a keyboard.
const COVER: u16 = 59;
const KEY_A: u16 = 30;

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
    Pad { dx: i8, dy: i8 },
    Select(bool),
    /// The power button, going down or up. A Kindle hears it too, and sleeps or wakes.
    Power { down: bool },
    /// The power button has been down for a while.
    PowerHeld,
    /// A cover with a magnet, on a Kobo. A Kindle sleeps and wakes by itself.
    Cover { closed: bool },
    /// Held another way: upside down or not, from upright or from sideways with the buttons at the bottom.
    Held { sideways: bool, flipped: bool },
}

#[derive(Default, Debug, PartialEq)]
enum Protocol {
    #[default]
    Slots,
    Single,
    Button { legacy_axes: bool },
    Snow,
    Phoenix,
}

impl Protocol {
    fn legacy_axes(&self) -> bool {
        matches!(self, Self::Single | Self::Button { legacy_axes: true })
    }
}

fn slotless_protocol(product: &str, major: bool, button: bool) -> Protocol {
    if major && matches!(product, "phoenix" | "dahlia" | "alyssum" | "pika" | "daylight" | "star" | "luna") {
        Protocol::Phoenix
    } else if button {
        Protocol::Snow
    } else {
        Protocol::Slots
    }
}

/// Follows the first finger on the screen, or two at once.
#[derive(Default)]
struct Touch {
    protocol: Protocol,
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
    fn take(&mut self, mut event: Event, scale: impl Fn(i32, i32) -> (f32, f32), is_beside: impl Fn((f32, f32)) -> bool, hands: &mut Vec<Hand>) {
        // Panels without tracking IDs report one contact through pressure or BTN_TOUCH.
        if matches!(self.protocol, Protocol::Single | Protocol::Button { .. }) {
            match (&self.protocol, event.kind, event.code) {
                (_, EV_ABS, ABS_X | ABS_Y) if self.protocol.legacy_axes() => {
                    event.code = if event.code == ABS_X { X } else { Y };
                }
                (Protocol::Button { legacy_axes: false }, EV_ABS, X | Y) => {}
                (Protocol::Single, EV_ABS, PRESSURE) | (Protocol::Button { .. }, EV_KEY, BTN_TOUCH) => {
                    event.kind = EV_ABS;
                    event.code = TRACKING_ID;
                    event.value = if event.value == 0 { -1 } else { 0 };
                }
                (_, EV_SYN, _) => {}
                _ => return,
            }
        }
        // Slotless panels report contact IDs, then either individual or collective lifts.
        if matches!(self.protocol, Protocol::Snow | Protocol::Phoenix) {
            match (event.kind, event.code, event.value) {
                (EV_ABS, TRACKING_ID, id) if id >= 0 => self.slot = id,
                (EV_ABS, TOUCH_MAJOR, 0) if self.protocol == Protocol::Phoenix => {
                    event.code = TRACKING_ID;
                    event.value = -1;
                }
                (EV_ABS, X | Y, _) if self.protocol == Protocol::Phoenix && self.lifted && self.ours == Some(self.slot) => return,
                (EV_KEY, BTN_TOUCH, 0) if self.protocol == Protocol::Snow => {
                    self.down.fill(false);
                    self.lifted = self.ours.is_some();
                }
                _ => {}
            }
        }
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

type Range = ((i32, i32), (i32, i32));

fn touch_range(name: &str, protocol: &Protocol, swapped: bool, size: (usize, usize), reported: Range) -> Range {
    let (w, h) = (size.0 as i32, size.1 as i32);
    // Older zForce drivers advertise doubled portrait bounds but emit rotated panel pixels.
    if *protocol == Protocol::Single && name.starts_with("zForce") && swapped && reported == ((0, 2 * w), (0, 2 * h)) {
        ((0, h - 1), (0, w - 1))
    } else {
        reported
    }
}

pub struct Hands {
    screen: Option<Device>,
    buttons: Option<Device>,
    motion: Option<Device>,
    controls: Vec<Device>,
    news: Option<News>,
    touch: Touch,
    /// The least and most of each axis.
    range: Range,
    view: Viewport,
    about: About,
}

impl Hands {
    pub fn open(view: Viewport, about: About) -> Result<Self> {
        let (mut screen, mut buttons, mut motion) = (None, None, None);
        let (mut controls, mut names) = (Vec::new(), Vec::new());
        let mut pad = false;
        for entry in read_dir("/dev/input").context("cannot look for the touchscreen")?.flatten() {
            if !entry.file_name().to_string_lossy().starts_with("event") {
                continue;
            }
            let file = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(entry.path());
            let Ok(file) = file else { continue };
            let device = Device { file };
            if about.five_way() && (device.has(EV_KEY, 194) || device.has(EV_KEY, 191) || device.has(EV_KEY, PAGE_UP)) {
                pad |= [103, 105, 106, 108, 194].iter().all(|&code| device.has(EV_KEY, code));
                controls.push(device);
                continue;
            }
            if device.has(EV_ABS, X) && device.has(EV_ABS, Y) {
                let protocol = if !device.has(EV_ABS, TRACKING_ID) && device.has(EV_KEY, BTN_TOUCH) {
                    Protocol::Button { legacy_axes: false }
                } else if !device.has(EV_ABS, SLOT) && (cfg!(feature = "kobo") || about.name.starts_with(b"Basic 3\0")) {
                    let product = std::env::var("PRODUCT").unwrap_or_default();
                    slotless_protocol(&product, device.has(EV_ABS, TOUCH_MAJOR), device.has(EV_KEY, BTN_TOUCH))
                } else {
                    Protocol::Slots
                };
                screen = Some((device, protocol));
            } else if screen.is_none() && device.has(EV_ABS, ABS_X) && device.has(EV_ABS, ABS_Y) && !device.has(EV_KEY, BTN_TOOL_PEN)
                && (device.has(EV_KEY, BTN_TOUCH) || cfg!(feature = "kobo") && device.has(EV_ABS, PRESSURE))
            {
                let protocol = if device.has(EV_ABS, PRESSURE) { Protocol::Single } else { Protocol::Button { legacy_axes: true } };
                screen = Some((device, protocol));
            } else if device.has(EV_KEY, PAGE_UP) && device.has(EV_KEY, PAGE_DOWN) {
                buttons = Some(device);
            } else if !cfg!(feature = "kobo") && kindle_motion(&about.name, &device.name(), |kind, code| device.has(kind, code)) {
                println!("orientation sensor: {}", device.name());
                motion = Some(device);
            } else if cfg!(feature = "kobo") && device.has(EV_KEY, KEY_A) {
                continue;
            } else if device.has(EV_KEY, POWER) {
                // Never grabbed: a Kindle and Unkindle need it as well.
                controls.push(device);
                let behind = canonicalize(Path::new("/sys/class/input").join(entry.file_name()).join("device/device"));
                names.extend(behind.ok().and_then(|path| Some(path.to_str()?.strip_prefix("/sys")?.to_string())));
            } else if cfg!(feature = "kobo") && (device.has(EV_KEY, COVER) || device.has(EV_MSC, RAW)) && !device.has(EV_KEY, BTN_TOOL_PEN) {
                controls.push(device);
            }
        }
        let (screen, protocol, range) = if let Some((screen, protocol)) = screen {
            screen.grab();
            let (x, y) = if protocol.legacy_axes() { (ABS_X, ABS_Y) } else { (X, Y) };
            let ((_, left, right), (_, top, bottom)) = (screen.axis(x), screen.axis(y));
            let name = screen.name();
            let range = touch_range(&name, &protocol, about.swapped, view.panel, ((left, right), (top, bottom)));
            println!("touch: {name}, {left} to {right} and {top} to {bottom}, {protocol:?}, using {range:?}");
            (Some(screen), protocol, range)
        } else if pad {
            (None, Protocol::default(), Range::default())
        } else {
            anyhow::bail!("cannot find the touchscreen or a supported five-way controller");
        };
        // Leave a shared page/power device visible to Unkindle's recovery listener.
        let shared = buttons.as_ref().is_some_and(|device| device.has(EV_KEY, POWER));
        if let Some(buttons) = &buttons && !shared {
            buttons.grab();
        }
        println!("page buttons: {}, motion: {}, other controls: {}, shared: {shared}", buttons.is_some(), motion.is_some(), controls.len());
        println!("power buttons: {names:?}");
        let news = News::listen(names);
        if news.is_none() {
            println!("cannot hear when the power button is held");
        }
        let touch = Touch { protocol, ..Touch::default() };
        Ok(Self { screen, buttons, motion, controls, news, touch, range, view, about })
    }

    pub fn has_buttons(&self) -> bool {
        self.buttons.is_some() || self.about.five_way()
    }

    /// Whether it says when someone turns it over.
    pub fn feels_turns(&self) -> bool {
        #[cfg(feature = "kobo")]
        return crate::kobo::has_sensor();
        #[cfg(not(feature = "kobo"))]
        self.motion.is_some()
    }

    pub fn files(&self) -> Vec<RawFd> {
        let devices = [self.screen.as_ref(), self.buttons.as_ref(), self.motion.as_ref()].into_iter().flatten();
        let news = self.news.iter().map(|news| news.file.as_raw_fd());
        devices.chain(&self.controls).map(|device| device.file.as_raw_fd()).chain(news).collect()
    }

    /// Whether it is upside down now.
    pub fn flipped(&self) -> bool {
        let now = self.motion.as_ref().and_then(|motion| held(&self.about.name, motion.axis(WAY_UP).0));
        // Those that only tell when that changes may already have, before Kuiwi.
        now.map_or(self.about.turned == 2, |now| now == Hand::Held { sideways: false, flipped: true })
    }

    pub fn read(&mut self) -> Result<Vec<Hand>> {
        let mut hands = Vec::new();
        let (((left, right), (top, bottom)), (w, h)) = (self.range, self.view.size);
        let About { swapped, mirrored, .. } = self.about;
        let part = |now: i32, from: i32, to: i32| (now - from) as f32 / (to - from).max(1) as f32;
        let place = |x: i32, y: i32| {
            let (x, y) = (part(x, left, right), part(y, top, bottom));
            let (x, y) = if swapped { (y, x) } else { (x, y) };
            let (x, y) = (if mirrored[0] { 1.0 - x } else { x }, if mirrored[1] { 1.0 - y } else { y });
            self.view.touch(x, y)
        };
        if let Some(screen) = &mut self.screen {
            for event in screen.read()? {
                self.touch.take(event, place, |(x, y)| x < 0.0 || y < 0.0 || x > w as f32 || y > h as f32, &mut hands);
            }
        }
        if let Some(buttons) = &mut self.buttons {
            // 1 is down, 0 is up, and 2 is still down.
            hands.extend(buttons.read()?.into_iter().filter_map(|event| match (event.kind, event.code, event.value) {
                (EV_KEY, PAGE_UP, 1) => Some(Hand::Button { upper: true }),
                (EV_KEY, PAGE_DOWN, 1) => Some(Hand::Button { upper: false }),
                (EV_KEY, POWER, 0 | 1) => Some(Hand::Power { down: event.value == 1 }),
                _ if cfg!(feature = "kobo") => kobo_control(event),
                _ => None,
            }));
        }
        for device in &mut self.controls {
            let name = device.name();
            let apart = self.news.is_some() && is_told_apart(&name);
            hands.extend(device.read()?.into_iter().filter_map(|event| {
                if (event.kind, event.code) != (EV_KEY, POWER) {
                    if self.about.five_way() && event.kind == EV_KEY {
                        return five_way(event.code, event.value);
                    }
                    return if cfg!(feature = "kobo") { kobo_control(event) } else { None };
                }
                if event.value == 2 {
                    return None;
                }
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
            hands.extend(turned.filter_map(|event| held(&self.about.name, event.value)));
        }
        Ok(hands)
    }
}

fn five_way(code: u16, value: i32) -> Option<Hand> {
    match (code, value) {
        (104 | 191, 1) => Some(Hand::Button { upper: true }),
        (109 | 193, 1) => Some(Hand::Button { upper: false }),
        (194 | 28, 0 | 1) => Some(Hand::Select(value == 1)),
        (103, 1 | 2) => Some(Hand::Pad { dx: 0, dy: -1 }),
        (108, 1 | 2) => Some(Hand::Pad { dx: 0, dy: 1 }),
        (105, 1 | 2) => Some(Hand::Pad { dx: -1, dy: 0 }),
        (106, 1 | 2) => Some(Hand::Pad { dx: 1, dy: 0 }),
        _ => None,
    }
}

fn kobo_control(event: Event) -> Option<Hand> {
    match (event.kind, event.code, event.value) {
        (EV_KEY, COVER, 0 | 1) => Some(Hand::Cover { closed: event.value == 1 }),
        (EV_MSC, RAW, way @ 0x17..=0x1a) => Some(Hand::Held { sideways: way > 0x18, flipped: way == 0x17 || way == 0x19 }),
        _ => None,
    }
}

/// Kindle accelerometers reuse ABS_PRESSURE. Don't mistake a pen or finger for rotation.
fn kindle_motion(model: &[u8], name: &str, has: impl Fn(u16, u16) -> bool) -> bool {
    (name == "bma_interrupt" || model.starts_with(b"Oasis\0") || model.starts_with(b"Scribe"))
        && has(EV_ABS, WAY_UP)
        && !has(EV_KEY, BTN_TOOL_PEN)
        && !has(EV_KEY, BTN_TOUCH)
        && !has(EV_KEY, POWER)
        && !has(EV_ABS, ABS_X)
        && !has(EV_ABS, X)
}

fn held(model: &[u8], code: i32) -> Option<Hand> {
    // The original Oasis reports three portrait positions in each direction.
    if model.starts_with(b"Oasis\0") {
        return match code {
            15..=20 => Some(Hand::Held { sideways: false, flipped: code % 2 == 0 }),
            21 | 22 => Some(Hand::Held { sideways: true, flipped: code == 21 }),
            _ => None,
        };
    }
    (15..=18).contains(&code).then(|| Hand::Held { sideways: code > 16, flipped: code % 2 == 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_way_repeats_moves_but_not_clicks_or_page_turns() {
        assert_eq!(five_way(105, 2), Some(Hand::Pad { dx: -1, dy: 0 }));
        assert_eq!(five_way(194, 1), Some(Hand::Select(true)));
        assert_eq!(five_way(194, 2), None);
        assert_eq!(five_way(194, 0), Some(Hand::Select(false)));
        assert_eq!(five_way(104, 1), five_way(191, 1));
        assert_eq!(five_way(109, 1), five_way(193, 1));
        assert_eq!(five_way(191, 2), None);
    }

    #[test]
    fn first_oasis_has_two_extra_portrait_pairs_before_landscape() {
        for code in [15, 17, 19] {
            assert_eq!(held(b"Oasis\0", code), Some(Hand::Held { sideways: false, flipped: false }));
            assert_eq!(held(b"Oasis\0", code + 1), Some(Hand::Held { sideways: false, flipped: true }));
        }
        assert_eq!(held(b"Oasis\0", 21), Some(Hand::Held { sideways: true, flipped: true }));
        assert_eq!(held(b"Oasis\0", 22), Some(Hand::Held { sideways: true, flipped: false }));
        assert_eq!(held(b"Oasis 3\0", 17), Some(Hand::Held { sideways: true, flipped: false }));
        assert_eq!(held(b"Scribe\0", 19), None);
    }

    #[test]
    fn kindle_rotation_does_not_claim_pen_touch_or_power_devices() {
        let pressure = (EV_ABS, PRESSURE);
        let sensor = |model: &[u8], name, extra| kindle_motion(model, name, |k, c| (k, c) == pressure || (k, c) == extra);
        assert!(sensor(b"Oasis\0", "sensor", pressure));
        assert!(sensor(b"Oasis 3\0", "bma_interrupt", pressure));
        assert!(sensor(b"Scribe 2\0", "kx132", pressure));
        assert!(!sensor(b"Voyage\0", "unknown", pressure));
        for extra in [(EV_KEY, BTN_TOOL_PEN), (EV_KEY, BTN_TOUCH), (EV_KEY, POWER), (EV_ABS, ABS_X), (EV_ABS, X)] {
            assert!(!sensor(b"Scribe\0", "sensor", extra));
        }
    }

    #[test]
    fn kobo_rotation_and_cover_events_do_not_require_page_keys() {
        let raw = |value| kobo_control(Event { kind: EV_MSC, code: RAW, value, ..Event::default() });
        assert_eq!(raw(0x17), Some(Hand::Held { sideways: false, flipped: true }));
        assert_eq!(raw(0x18), Some(Hand::Held { sideways: false, flipped: false }));
        assert_eq!(raw(0x19), Some(Hand::Held { sideways: true, flipped: true }));
        assert_eq!(raw(0x1a), Some(Hand::Held { sideways: true, flipped: false }));
        assert_eq!(raw(0x1b), None);
        let cover = |value| kobo_control(Event { kind: EV_KEY, code: COVER, value, ..Event::default() });
        assert_eq!(cover(1), Some(Hand::Cover { closed: true }));
        assert_eq!(cover(0), Some(Hand::Cover { closed: false }));
        assert_eq!(cover(2), None);
    }

    fn replay(protocol: Protocol, frames: &[&[(u16, i32)]]) -> Vec<Hand> {
        let mut touch = Touch { protocol, ..Touch::default() };
        let mut hands = Vec::new();
        for frame in frames {
            let scale = |x, y| (x as f32, y as f32);
            for &(code, value) in *frame {
                let kind = if code == BTN_TOUCH { EV_KEY } else { EV_ABS };
                touch.take(Event { kind, code, value, ..Event::default() }, scale, |_| false, &mut hands);
            }
            touch.take(Event::default(), scale, |_| false, &mut hands);
        }
        hands
    }

    #[test]
    fn rotated_zforce_uses_panel_pixels_only_for_doubled_portrait_bounds() {
        let reported = ((0, 1200), (0, 1600));
        let range = |name, size| touch_range(name, &Protocol::Single, true, size, reported);
        assert_eq!(range("zForce-ir-touch", (600, 800)), ((0, 799), (0, 599)));
        assert_eq!(range("zForce-ir-touch", (758, 1024)), reported);
        assert_eq!(range("other", (600, 800)), reported);
    }

    #[test]
    fn mini_pressure_tracks_a_swipe_and_another_tap_at_the_same_place() {
        let frames: &[&[_]] = &[
            &[(ABS_X, 30), (ABS_Y, 40), (PRESSURE, 1)],
            &[(ABS_X, 50), (PRESSURE, 2)],
            &[(PRESSURE, 0)],
            &[(PRESSURE, 1)],
            &[(PRESSURE, 0)],
        ];
        assert_eq!(replay(Protocol::Single, frames), [Hand::Down(30., 40.), Hand::Moved(50., 40.), Hand::Up, Hand::Down(50., 40.), Hand::Up]);
    }

    #[test]
    fn touch_button_tracks_panels_without_contact_ids() {
        for (legacy_axes, x, y) in [(true, ABS_X, ABS_Y), (false, X, Y)] {
            let frames: &[&[_]] = &[
                &[(BTN_TOUCH, 1), (x, 30), (y, 40)],
                &[(x, 50)],
                &[(BTN_TOUCH, 0)],
                &[(BTN_TOUCH, 1)],
                &[(BTN_TOUCH, 0)],
            ];
            assert_eq!(replay(Protocol::Button { legacy_axes }, frames), [Hand::Down(30., 40.), Hand::Moved(50., 40.), Hand::Up, Hand::Down(50., 40.), Hand::Up]);
        }
    }

    #[test]
    fn multitouch_ignores_the_legacy_coordinates_and_pressure() {
        let hands = replay(Protocol::Slots, &[&[(TRACKING_ID, 7), (X, 20), (Y, 30), (ABS_X, 90), (PRESSURE, 0)], &[(TRACKING_ID, -1)]]);
        assert_eq!(hands, [Hand::Down(20., 30.), Hand::Up]);
    }

    #[test]
    fn phoenix_lifts_each_contact_by_size_without_a_button_event() {
        let frames: &[&[_]] = &[
            &[(TRACKING_ID, 0), (TOUCH_MAJOR, 1), (X, 35), (Y, 60)],
            &[(TRACKING_ID, 0), (TOUCH_MAJOR, 0), (X, 35), (Y, 60)],
        ];
        assert_eq!(replay(slotless_protocol("luna", true, false), frames), [Hand::Down(35., 60.), Hand::Up]);
    }

    #[test]
    fn forma_releases_without_a_negative_tracking_id() {
        let frames: &[&[_]] = &[
            &[(BTN_TOUCH, 1), (TRACKING_ID, 1), (X, 20), (Y, 30)],
            &[(X, 40)],
            &[(BTN_TOUCH, 0)],
            &[(TRACKING_ID, 1), (X, 10), (Y, 15), (TRACKING_ID, 2), (X, 25), (Y, 35)],
            &[(BTN_TOUCH, 0)],
        ];
        assert_eq!(replay(Protocol::Snow, frames), [Hand::Down(20., 30.), Hand::Moved(40., 30.), Hand::Up, Hand::Two((10., 15.), (25., 35.)), Hand::Apart]);
    }
}
