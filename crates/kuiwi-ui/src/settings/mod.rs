//! The settings screens.

mod rows;
mod seek;
mod transfers;
mod twin;
mod visit;
mod wireless;

use std::{borrow::Cow, sync::Arc, time::Instant};

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::state::{Settings, UsbTransfer, ZONES};
use crate::widgets::{self, List, Scroll};
use crate::device::{Extra, ExtraKind, Offered, Part};
use crate::help::{self, TOPICS};
use crate::keyboard::{Key, Keyboard};
use crate::{burrow::{self, Room, Tally}, Calibre, Clock, Input, KeptKiwi, Past, PowerChoice, Receiving, Refresh, Share, Status, Stays, Syncing, Update, Way, Wireless, icons};

const SLEEP: [u32; 6] = [2, 5, 10, 20, 30, 60];
const AIRPLANE: [Option<u32>; 7] = [Some(0), Some(5), Some(10), Some(20), Some(30), Some(60), None];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    Wireless,
    AirplaneAfter,
    Wifi,
    /// One network, and typing a name or a password for one.
    Network,
    NetworkName,
    Password,
    Bluetooth,
    OneDevice,
    Device,
    Time,
    Zone,
    Storage,
    Sleep,
    Screen,
    Night,
    Appearance,
    Reading,
    Flashes,
    Buttons,
    /// Fonts and dictionaries, or only one of them.
    Extras,
    Extra(ExtraKind),
    /// More of them to download.
    Offered(ExtraKind),
    /// One of the lists they are in.
    OfferedIn(ExtraKind, usize),
    /// Where books come from.
    Books,
    /// What keeps several readers the same.
    Syncs,
    /// Looking for a setting, and what was found.
    Find,
    Found,
    Calibre,
    FromCalibre,
    Cloud,
    /// A server with a catalogue of its own.
    Server,
    /// What was read.
    Past,
    /// The kiwi's.
    Burrow,
    /// All there is to choose about the kiwi.
    Kiwi,
    /// Taking the kiwi along to another device.
    Backup,
    /// Keeping places the same on all devices, and typing for that.
    Sync,
    SyncName,
    SyncPassword,
    SyncServer,
    /// Sending files from a phone.
    Receive,
    /// What to have in common with another reader, how that goes, and looking for a book there.
    Shares,
    /// Looking at the books of someone else, or letting them look at those here.
    Browse,
    Twin,
    TwinSearch,
    Help,
    Topic(usize),
    /// For those who work on Kuiwi.
    Developer,
    UsbTransfer,
    /// Trying out how the screen redraws.
    Lab,
    About,
    News,
}

impl Page {
    fn name(self) -> &'static str {
        match self {
            Page::Main => "Settings",
            Page::Wireless => "Wi-Fi and Bluetooth",
            Page::AirplaneAfter => "Automatic airplane mode",
            Page::Wifi => "Wi-Fi",
            Page::Network | Page::Password => "Network",
            Page::NetworkName => "Other network",
            Page::Bluetooth => "Bluetooth",
            Page::OneDevice => "Device",
            Page::Device => "Device",
            Page::Time => "Date and time",
            Page::Zone => "Time zone",
            Page::Storage => "Storage",
            Page::Night => "Warmth schedule",
            Page::Sleep => "Sleep timer",
            Page::Screen => "Screen and light",
            Page::Appearance => "Appearance",
            Page::Reading => "Reading",
            Page::Flashes => "Page refresh",
            Page::Buttons => "Page-turn buttons",
            Page::Extras => "Fonts and dictionaries",
            Page::Extra(ExtraKind::Font) => "Fonts",
            Page::Extra(ExtraKind::Dictionary) => "Dictionaries",
            Page::Offered(ExtraKind::Font) | Page::OfferedIn(ExtraKind::Font, _) => "Download fonts",
            Page::Offered(ExtraKind::Dictionary) | Page::OfferedIn(ExtraKind::Dictionary, _) => "Download dictionaries",
            Page::Books => "Add books",
            Page::Syncs => "Sync",
            Page::Find => "Find a setting",
            Page::Found => "Settings with these words",
            Page::Calibre => "Calibre",
            Page::FromCalibre => "Connect as device",
            Page::Cloud => "Cloud drive",
            Page::Server => "Book server",
            Page::Past => "Reading list",
            Page::Kiwi | Page::Burrow => "Kiwi",
            Page::Backup => "Back up Kiwi",
            Page::Sync | Page::SyncName | Page::SyncPassword => "Sync your place",
            Page::SyncServer => "Server",
            Page::Receive => "Send from phone",
            Page::Shares | Page::Twin => "Sync two readers",
            Page::Browse => "Browse another Kuiwi",
            Page::TwinSearch => "Find a book",
            Page::Help => "Help",
            Page::Topic(topic) => TOPICS[topic].0,
            Page::Developer => "Developer",
            Page::UsbTransfer => "USB Transfer",
            Page::Lab => "Display lab",
            Page::About => "About Kuiwi",
            Page::News => "What’s new",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Open(Page),
    Back,
    Close,
    Quick,
    Web,
    Gutenberg,
    Library,
    LibraryAddress,
    Cloud,
    CloudAddress,
    LeaveCloud,
    Server,
    ServerAddress,
    LeaveServer,
    LookForUpdate,
    GetUpdate,
    CheckUpdates,
    Power(PowerChoice),
    Calibre(bool),
    Receive,
    Scroll(Scroll),
    Dark(bool),
    Sleep(u32),
    AirplaneAfter(Option<u32>),
    UpperBack(bool),
    CoverWhenAsleep,
    Flashes(u32),
    ReadingSpeed,
    FineSizes,
    Kiwi,
    Marks,
    WholeDay,
    RotationLock(Option<bool>),
    AutoTime,
    /// One of `ZONES`, or the device's own.
    Zone(Option<usize>),
    Clock(Part, bool),
    Night,
    NightFrom(bool),
    NightTo(bool),
    AutoBrightness,
    Airplane,
    Scan,
    /// One of the networks, or one that is not listed.
    Network(usize),
    Other,
    Join,
    Bluetooth(bool),
    Search,
    Device(usize),
    DeviceLink(bool),
    Key(Key),
    /// Downloads one of those on offer.
    Fetch(usize),
    /// Asks before deleting an extra.
    Ask(usize),
    /// Asks before taking a book off the list of what was read.
    AskPast(usize),
    ExportPast,
    KeepKiwi,
    AskKiwi,
    /// In the display lab: how to redraw, and the next picture.
    LabWay(Refresh),
    UsbTransfer(UsbTransfer),
    LabNext,
    /// Goes to the other room.
    OtherRoom,
    /// Shows or hides what the burrow has to say.
    Words,
    Savings,
    /// Signing in to sync, with a new name or one there is.
    SyncSignIn(bool),
    SendKiwi,
    ReceiveKiwi,
    SyncSignOut,
    TypeServer,
    Share(Share),
    /// Looks for another reader, of the same person or not.
    StartTwin,
    Visit,
    AgreeTwin,
    LetBrowse,
    Stays(Stays),
    /// One of the books there, or all that are found.
    Tick(usize),
    TickAll(bool),
    TwinSearch,
    TakeTicked,
    /// Asks before forgetting the network or device on show.
    AskForget,
    Yes,
    Keep,
    Nothing,
}

/// What is about to be deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    Extra(usize),
    Past(usize),
    /// Saving over a kiwi that has read more.
    KeepKiwi,
    BringKiwi,
    Network(String),
    Device(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    Nothing,
    Redraw,
    Close,
    Quick,
    Web,
    /// Books of Project Gutenberg.
    Gutenberg,
    /// Books in someone's own Calibre.
    Library,
    /// Where that is.
    LibraryAddress,
    /// Books on someone's drive in the cloud.
    Cloud,
    /// Where that is, and who signs in.
    CloudAddress,
    Server,
    /// To type where that is.
    ServerAddress,
    LookForUpdate,
    GetUpdate,
    /// Something that the power menu has too, or used to.
    Power(PowerChoice),
    /// Connects, or ends the connection.
    Calibre(bool),
    /// Starts taking in files.
    Receive,
    SetClock(Clock),
    /// One of the extras.
    Delete(usize),
    /// One of the books that were read.
    ForgetPast(usize),
    ExportPast,
    KeepKiwi,
    BringKiwi,
    SyncSignIn { name: String, password: String, is_new: bool },
    SendKiwi,
    ReceiveKiwi,
    SyncSignOut,
    SyncServer(String),
    /// Looks for another reader. Without anything to have in common, it is someone else's.
    StartTwin(Vec<Share>),
    /// Looks for another reader, for its books.
    Visit,
    AgreeTwin,
    LetBrowse,
    ChooseKiwi(Stays),
    PickTwin(Vec<usize>),
    /// One of those on offer.
    Fetch(usize),
    AutoBrightness,
    Airplane,
    Scan,
    Join { name: String, password: Option<String> },
    ForgetNetwork(String),
    Bluetooth(bool),
    Search,
    DeviceLink { id: String, on: bool },
    ForgetDevice(String),
}

enum Value {
    /// Opens something, which now has this value.
    More(String),
    Switch(bool),
    Choice(bool),
    /// Something to turn down or up.
    Steps(String, Action, Action),
    /// Only to be read.
    Fact(String),
    /// Something to download, and its size.
    Get(String),
    /// Something that can be deleted.
    Bin(Action),
    /// Something that is not in the demo.
    Missing,
}

struct Row {
    icon: Option<icons::Icon>,
    name: String,
    /// The name as an outline, when it has a look of its own.
    look: Arc<str>,
    detail: Cow<'static, str>,
    value: Value,
    action: Action,
}

impl Row {
    fn more(name: &str, detail: &'static str, value: &str, action: Action) -> Self {
        Self { icon: None, name: name.into(), look: "".into(), detail: detail.into(), value: Value::More(value.into()), action }
    }

    fn page(icon: icons::Icon, page: Page) -> Self {
        Self { icon: Some(icon), ..Self::more(page.name(), "", "", Action::Open(page)) }
    }

    fn switch(name: &str, detail: &'static str, on: bool, action: Action) -> Self {
        Self { icon: None, name: name.into(), look: "".into(), detail: detail.into(), value: Value::Switch(on), action }
    }

    fn choice(name: &str, on: bool, action: Action) -> Self {
        Self { icon: None, name: name.into(), look: "".into(), detail: "".into(), value: Value::Choice(on), action }
    }
}

/// Half an hour later or earlier.
fn shift(minutes: u32, later: bool) -> u32 {
    const DAY: u32 = 24 * 60;
    (minutes + if later { 30 } else { DAY - 30 }) % DAY
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// Pages between flashes to choose from. 0 is only at new chapters.
const FLASHES: [u32; 5] = [1, 6, 12, 24, 0];

fn flashes(every: u32) -> String {
    match every {
        0 => "At new chapters".into(),
        1 => "Every page".into(),
        n => format!("Every {n} pages"),
    }
}

fn airplane_after(after: Option<u32>) -> String {
    match after {
        None => "Never".into(),
        Some(0) => "Always".into(),
        Some(after) => minutes(after),
    }
}

fn minutes(minutes: u32) -> String {
    if minutes == 60 { "1 hour".into() } else { format!("{minutes} mins") }
}

/// Everything that a picture of the burrow depends on.
type Scene = (burrow::Burrow, Tally, i64, u32, Room, u32, bool);

/// How many pictures there are to try the screen with.
const PATTERNS: usize = 5;

#[derive(Default)]
pub struct Lab {
    way: Refresh,
    pattern: usize,
    /// How to redraw next.
    pub due: Option<Refresh>,
    /// How long the last one took, in milliseconds.
    pub took: Option<u128>,
}

pub struct SettingsScreen {
    /// The page on show is last.
    pages: Vec<Page>,
    list: List,
    touch: Vec<(Rect, Action)>,
    clock: Clock,
    pub extras: Vec<Extra>,
    pub offered: Vec<Offered>,
    asking: Option<Ask>,
    pub wireless: Wireless,
    /// Nothing where Kuiwi cannot update itself.
    pub update: Option<Update>,
    pub calibre: Calibre,
    pub receiving: Receiving,
    pub past: Vec<Past>,
    pub kept: Option<KeptKiwi>,
    pub lab: Lab,
    pub tally: Tally,
    /// Whether someone only looks at the burrow.
    pub peeking: bool,
    /// The one on show, or nothing until it has been drawn.
    room: Option<Room>,
    /// What the burrow is like, for which hour and so on.
    scene: Option<(Scene, kuiwi_book::Page)>,
    jacket: Option<((usize, i64), burrow::Jacket)>,
    words: Option<visit::Caption>,
    scene_taps: (u32, Instant),
    pub syncing: Syncing,
    pub visit: twin::Visit,
    /// Who signs in, and whether that name is new.
    signing_in: (String, bool),
    /// The network or device on show.
    network: String,
    device: String,
    typed: String,
    keyboard: Keyboard,
    /// The setting someone looks for.
    sought: String,
}

impl SettingsScreen {
    pub fn new() -> Self {
        Self {
            pages: vec![Page::Main],
            list: List::default(),
            touch: Vec::new(),
            clock: Clock::default(),
            extras: Vec::new(),
            offered: Vec::new(),
            asking: None,
            wireless: Wireless::default(),
            update: None,
            calibre: Calibre::Off,
            receiving: Receiving::Off,
            past: Vec::new(),
            kept: None,
            lab: Lab::default(),
            tally: Tally::default(),
            peeking: false,
            room: None,
            scene: None,
            jacket: None,
            words: None,
            scene_taps: (0, Instant::now()),
            syncing: Syncing::default(),
            visit: twin::Visit::default(),
            signing_in: (String::new(), false),
            network: String::new(),
            device: String::new(),
            typed: String::new(),
            keyboard: Keyboard::default(),
            sought: String::new(),
        }
    }

    pub fn help() -> Self {
        Self { pages: vec![Page::Help], ..Self::new() }
    }

    /// Opens where updates are. Going back leaves settings.
    pub fn about() -> Self {
        Self { pages: vec![Page::About], ..Self::new() }
    }

    /// Opens at the times the screen turns warm. Going back leaves settings.
    pub fn night() -> Self {
        Self { pages: vec![Page::Night], ..Self::new() }
    }

    /// Opens where it says when airplane mode turns on. Going back leaves settings.
    pub fn airplane() -> Self {
        Self { pages: vec![Page::AirplaneAfter], ..Self::new() }
    }

    /// Opens at the kiwi's burrow. Going back leaves settings.
    pub fn burrow() -> Self {
        Self { pages: vec![Page::Burrow], ..Self::new() }
    }

    /// The same, without anything new.
    pub fn peek() -> Self {
        Self { peeking: true, ..Self::burrow() }
    }

    fn page(&self) -> Page {
        self.pages.last().copied().unwrap_or(Page::Main)
    }

    fn open(&mut self, page: Page) {
        self.pages.push(page);
        self.list.top = 0;
    }

    /// Whether what is on show depends on Wi-Fi or Bluetooth.
    pub fn is_wireless(&self) -> bool {
        matches!(self.page(), Page::Wireless | Page::AirplaneAfter | Page::Wifi | Page::Network | Page::Bluetooth | Page::OneDevice)
    }

    /// Whether this page is about something that needs Wi-Fi.
    pub fn is_online(&self) -> bool {
        self.is_wireless() || self.is_offering() || self.is_receiving() || self.is_syncing() || self.is_calibre() || self.is_twin()
    }

    pub fn is_offering(&self) -> bool {
        matches!(self.page(), Page::Offered(_) | Page::OfferedIn(..))
    }

    /// The lists of what can be downloaded, in order.
    fn groups(&self, kind: ExtraKind) -> Vec<&str> {
        let mut groups: Vec<&str> = Vec::new();
        for offered in self.offered.iter().filter(|offered| offered.kind == kind && !offered.group.is_empty()) {
            if !groups.contains(&offered.group.as_str()) {
                groups.push(&offered.group);
            }
        }
        groups
    }

    pub fn is_past(&self) -> bool {
        self.page() == Page::Past
    }

    pub fn is_help(&self) -> bool {
        self.page() == Page::Help
    }

    pub fn is_backup(&self) -> bool {
        self.page() == Page::Backup
    }

    /// The room of the burrow on show.
    pub fn room(&self) -> Option<Room> {
        self.room
    }

    pub fn is_burrow(&self) -> bool {
        self.page() == Page::Burrow
    }

    pub fn is_syncing(&self) -> bool {
        matches!(self.page(), Page::Sync | Page::SyncName | Page::SyncPassword | Page::Kiwi)
    }

    pub fn is_receiving(&self) -> bool {
        self.page() == Page::Receive
    }

    pub fn is_calibre(&self) -> bool {
        self.page() == Page::FromCalibre
    }

    /// Whether what is on show depends on an update.
    pub fn is_about(&self) -> bool {
        self.page() == Page::About
    }

    pub fn input(&mut self, c: &Canvas, settings: &mut Settings, input: Input) -> Wish {
        let s = c.scale();
        let (action, y) = match input {
            Input::Tap { x, y } => match widgets::hit(&self.touch, x / s, y / s) {
                Some(action) => (action, y / s),
                None => return Wish::Nothing,
            },
            Input::Move { from, to } => match widgets::hit(&self.touch, from.0 / s, from.1 / s) {
                Some(action @ Action::Scroll(Scroll::To(..))) => (action, to.1 / s),
                _ => return Wish::Nothing,
            },
            Input::Swipe { way: Way::Down, from, .. } if from.1 / s < 200.0 => return Wish::Quick,
            Input::Swipe { from, to, way } => match widgets::hit(&self.touch, from.0 / s, from.1 / s) {
                Some(action @ Action::Scroll(Scroll::To(..))) => (action, to.1 / s),
                _ => (Action::Scroll(Scroll::Page(matches!(way, Way::Up | Way::Left))), 0.0),
            },
            Input::Forward | Input::Back => (Action::Scroll(Scroll::Page(input == Input::Forward)), 0.0),
            Input::Scroll(on) => (Action::Scroll(Scroll::Page(on)), 0.0),
            Input::Key(key) if self.is_typing() => (Action::Key(key), 0.0),
            _ => return Wish::Nothing,
        };
        if action != Action::Words {
            self.scene_taps.0 = 0;
        }
        match action {
            Action::Nothing => return Wish::Nothing,
            Action::Open(Page::Find) => self.start_typing(Page::Find),
            Action::Open(page) => {
                self.open(page);
                if page == Page::Wifi {
                    return Wish::Scan;
                }
                if page == Page::Receive {
                    return Wish::Receive;
                }
            }
            Action::Back => {
                self.pages.pop();
                self.list.top = 0;
                if self.pages.is_empty() {
                    return Wish::Close;
                }
            }
            Action::Close => return Wish::Close,
            Action::Quick => return Wish::Quick,
            Action::Web => return Wish::Web,
            Action::Gutenberg => return Wish::Gutenberg,
            Action::Library => return Wish::Library,
            Action::LibraryAddress => return Wish::LibraryAddress,
            Action::Cloud => return Wish::Cloud,
            Action::CloudAddress => return Wish::CloudAddress,
            Action::LeaveCloud => settings.cloud = Default::default(),
            Action::Server => return Wish::Server,
            Action::ServerAddress => return Wish::ServerAddress,
            Action::LeaveServer => settings.server = Default::default(),
            Action::LookForUpdate => return Wish::LookForUpdate,
            Action::GetUpdate => return Wish::GetUpdate,
            Action::Power(choice) => return Wish::Power(choice),
            Action::Calibre(on) => return Wish::Calibre(on),
            Action::Receive => return Wish::Receive,
            Action::Scroll(scroll) => return if self.list.scroll(scroll, y) { Wish::Redraw } else { Wish::Nothing },
            Action::Dark(dark) => settings.dark = dark,
            Action::Sleep(minutes) => settings.sleep_after = minutes,
            Action::AirplaneAfter(minutes) => settings.airplane_after = minutes,
            Action::UpperBack(back) => settings.upper_goes_back = back,
            Action::CoverWhenAsleep => settings.cover_when_asleep = !settings.cover_when_asleep,
            Action::FineSizes => settings.fine_sizes = !settings.fine_sizes,
            Action::ReadingSpeed => settings.set_times(!settings.times()),
            Action::Kiwi => settings.kiwi = !settings.kiwi,
            Action::Marks => settings.marks = Some(!settings.marks()),
            Action::Flashes(pages) => settings.flash_every = pages,
            Action::CheckUpdates => settings.updates.check = !settings.updates.check,
            Action::RotationLock(way) => settings.rotation_lock = way,
            Action::WholeDay => settings.whole_day_clock = !settings.whole_day_clock,
            Action::AutoTime => settings.auto_time = !settings.auto_time,
            Action::Zone(index) => settings.zone = index.map(|index| ZONES[index].1.into()),
            Action::Clock(part, up) => return Wish::SetClock(self.clock.adjust(part, up)),
            Action::Night => settings.night.on = !settings.night.on,
            Action::NightFrom(later) => settings.night.from = shift(settings.night.from, later),
            Action::AutoBrightness => return Wish::AutoBrightness,
            Action::Airplane => return Wish::Airplane,
            Action::Scan => return Wish::Scan,
            Action::Bluetooth(on) => return Wish::Bluetooth(on),
            Action::Search => return Wish::Search,
            Action::Network(_) | Action::Other | Action::Join | Action::Device(_) | Action::DeviceLink(_) | Action::AskForget | Action::Key(_) => {
                return self.wireless_act(action);
            }
            Action::Fetch(index) => return Wish::Fetch(index),
            Action::Ask(index) => self.asking = Some(Ask::Extra(index)),
            Action::AskPast(n) => self.asking = Some(Ask::Past(n)),
            Action::ExportPast => return Wish::ExportPast,
            Action::KeepKiwi if self.kept.as_ref().is_some_and(|kept| kept.books > self.tally.finished) => self.asking = Some(Ask::KeepKiwi),
            Action::KeepKiwi => return Wish::KeepKiwi,
            Action::AskKiwi => self.asking = Some(Ask::BringKiwi),
            Action::LabWay(way) => self.lab.way = way,
            Action::UsbTransfer(mode) => settings.usb_transfer = mode,
            Action::LabNext => {
                self.lab.pattern = (self.lab.pattern + 1) % PATTERNS;
                self.lab.due = Some(self.lab.way);
            }
            Action::Words => {
                if self.words == Some(visit::Caption::Stats) {
                    self.words = None;
                } else if widgets::triple_tap(&mut self.scene_taps) {
                    self.words = Some(visit::Caption::Stats);
                } else {
                    self.toggle_caption(visit::Caption::Activity);
                }
            }
            Action::OtherRoom => {
                self.room = Some(if self.room == Some(Room::First) { Room::Library } else { Room::First });
                self.words = None;
            }
            Action::Savings => self.toggle_caption(visit::Caption::Savings),
            Action::SyncSignIn(is_new) => {
                self.signing_in = (String::new(), is_new);
                self.start_typing(Page::SyncName);
            }
            Action::SyncSignOut => return Wish::SyncSignOut,
            Action::SendKiwi => return Wish::SendKiwi,
            Action::ReceiveKiwi => return Wish::ReceiveKiwi,
            Action::TypeServer => {
                self.start_typing(Page::SyncServer);
                if let Syncing::Off { server, .. } = &self.syncing {
                    self.typed.clone_from(server);
                }
            }
            Action::Share(_) | Action::StartTwin | Action::Visit | Action::AgreeTwin | Action::LetBrowse | Action::Stays(_) | Action::Tick(_) | Action::TickAll(_) | Action::TwinSearch | Action::TakeTicked => {
                return self.twin_act(settings, action);
            }
            Action::Keep => self.asking = None,
            Action::Yes => {
                let Some(asking) = self.asking.take() else { return Wish::Nothing };
                if !matches!(asking, Ask::Extra(_) | Ask::Past(_) | Ask::KeepKiwi | Ask::BringKiwi) {
                    self.pages.pop();
                }
                return match asking {
                    Ask::Extra(index) => Wish::Delete(index),
                    Ask::Past(n) => Wish::ForgetPast(n),
                    Ask::KeepKiwi => Wish::KeepKiwi,
                    Ask::BringKiwi => Wish::BringKiwi,
                    Ask::Network(name) => Wish::ForgetNetwork(name),
                    Ask::Device(id) => Wish::ForgetDevice(id),
                };
            }
            Action::NightTo(later) => settings.night.to = shift(settings.night.to, later),
        }
        Wish::Redraw
    }

    pub fn draw(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        self.touch.clear();
        self.clock = status.clock;
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        let page = self.page();
        if page == Page::Burrow {
            self.draw_burrow(c, settings, status);
        } else {
            if self.words == Some(visit::Caption::Stats) {
                self.words = None;
            }
        }
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        let mut left = 65.0;
        if self.pages.len() > 1 {
            // The tree is behind it.
            if page == Page::Burrow {
                c.panel(Rect::new(18.0, 118.0, 80.0, 80.0), 40.0, 3.0, BLACK, WHITE);
            }
            icons::back(c, 58.0, 158.0);
            self.touch.push((Rect::new(0.0, 97.0, 500.0, 115.0), Action::Back));
            left = 137.0;
        }
        let title = match page {
            Page::Twin => "Sync two readers".into(),
            Page::OfferedIn(kind, n) => self.groups(kind).get(n).map_or(page.name(), |group| *group).to_string(),
            _ => self.wireless_title(page).unwrap_or_else(|| page.name().into()),
        };
        let title = c.fit(&title, bold(36.0), w - left - if page == Page::Main { 250.0 } else { 150.0 });
        if page == Page::Main {
            icons::search(c, w - 157.0, 158.0, 44.0);
            self.touch.push((Rect::new(w - 220.0, 97.0, 90.0, 115.0), Action::Open(Page::Find)));
        }
        // The burrow speaks for itself.
        if page != Page::Burrow {
            c.text(left, 169.0, &title, bold(36.0), Align::Left);
        }
        icons::cross(c, w - 57.0, 158.0);
        self.touch.push((Rect::new(w - 130.0, 97.0, 130.0, 115.0), Action::Close));
        if page == Page::Burrow {
            // The header and tree are part of the same picture. Preserve both through the shell's inversion.
            if c.dark {
                c.invert(Rect::new(0.0, 0.0, w, h));
            }
            return;
        }
        c.fill(Rect::new(0.0, 212.0, w, 4.0), LIGHT);

        if page == Page::News {
            return self.draw_news(c);
        }

        let rows = self.rows(settings, status);
        let nothing = rows.is_empty();
        let tall = if rows.iter().any(|row| !row.detail.is_empty()) { 153.0 } else { 117.0 };
        // Room for a few words at the bottom.
        let below = match page {
            Page::Extra(_) | Page::OfferedIn(ExtraKind::Dictionary, _) => 200.0,
            Page::Wifi | Page::Bluetooth => 240.0,
            Page::Sync => 300.0,
            Page::Shares | Page::Browse => 230.0,
            Page::Twin => 200.0,
            _ => 0.0,
        };
        let fits = ((h - 260.0 - below) / tall) as usize;
        self.list.begin(fits, rows.len());
        let bar = self.list.bar(c, w - 58.0, 256.0, h - 300.0 - below);
        let right = if bar.is_empty() { w - 36.0 } else { w - 140.0 };
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
        let mut y = 216.0;
        for (n, row) in rows.iter().skip(self.list.top).take(fits).enumerate() {
            if n > 0 {
                c.fill(Rect::new(36.0, y - 1.0, right - 36.0, 2.0), LIGHT);
            }
            let middle = y + tall / 2.0;
            let mut left = 65.0;
            let ink = if matches!(row.value, Value::Missing) { GRAY } else { BLACK };
            if let Some(icon) = row.icon {
                icon(c, 86.0, middle, ink);
                left = 137.0;
            }
            match &row.value {
                Value::More(value) => {
                    icons::chevron(c, right - 50.0, middle, 20.0);
                    c.text(right - 100.0, middle + 10.0, value, plain(29.0), Align::Right);
                }
                Value::Get(size) => {
                    icons::download(c, right - 50.0, middle, ink);
                    c.text(right - 100.0, middle + 11.0, size, plain(31.0), Align::Right);
                }
                Value::Steps(..) | Value::Fact(_) | Value::Bin(_) | Value::Missing => {}
                Value::Switch(on) => icons::switch(c, Rect::new(right - 113.0, middle - 26.0, 97.0, 52.0), *on),
                Value::Choice(on) => {
                    icons::radio(c, 86.0, middle, *on);
                    left = 137.0;
                }
            }
            let name = Type { gray: ink, ..if matches!(row.value, Value::Choice(_)) { plain(34.0) } else { bold(33.0) } };
            if row.detail.is_empty() {
                let taken = match &row.value {
                    Value::Fact(value) if value.is_empty() => 40.0,
                    Value::Get(about) => 140.0 + c.text_width(about, plain(31.0)),
                    Value::Fact(_) => 320.0,
                    Value::More(value) => 140.0 + c.text_width(value, plain(29.0)),
                    _ => 140.0,
                };
                if row.look.is_empty() {
                    let text = c.fit(&row.name, name, right - left - taken);
                    c.text(left, middle + 12.0, &text, name, Align::Left);
                } else {
                    c.written(&row.look, left, middle + 14.0, 44.0, ink);
                }
            } else {
                let text = c.fit(&row.name, name, right - left - 140.0);
                c.text(left, middle - 9.0, &text, name, Align::Left);
                let kind = Type { gray: ink, ..plain(29.0) };
                let text = c.fit(&row.detail, kind, right - left - 140.0);
                c.text(left, middle + 30.0, &text, kind, Align::Left);
            }
            match &row.value {
                Value::Fact(value) => {
                    c.text(right - 29.0, middle + 11.0, value, plain(31.0), Align::Right);
                    if row.action != Action::Nothing {
                        self.touch.push((Rect::new(0.0, y, right, tall), row.action));
                    }
                }
                Value::Steps(value, down, up) => {
                    icons::minus(c, right - 400.0, middle);
                    icons::plus(c, right - 45.0, middle);
                    c.text(right - 222.0, middle + 12.0, value, plain(34.0), Align::Center);
                    self.touch.push((Rect::new(right - 460.0, y, 230.0, tall), *down));
                    self.touch.push((Rect::new(right - 230.0, y, 230.0, tall), *up));
                }
                Value::Bin(action) => {
                    icons::bin(c, right - 60.0, middle);
                    self.touch.push((Rect::new(right - 130.0, y, 140.0, tall), *action));
                }
                Value::Missing => {}
                _ => self.touch.push((Rect::new(0.0, y, right, tall), row.action)),
            }
            y += tall;
        }
        match page {
            Page::Buttons => Self::draw_buttons(c, y + 90.0, settings.upper_goes_back),
            Page::FromCalibre => self.draw_calibre(c),
            Page::Receive => self.draw_receive(c),
            Page::Shares => self.draw_shares(c, settings),
            Page::Browse => {
                let text = "Others see the titles of your books, and can copy them. They see nothing else, and you are asked first. It ends after half an hour, or when this reader sleeps.";
                icons::info(c, 86.0, h - 183.0, BLACK);
                c.paragraph(137.0, h - 195.0, w - 200.0, 40.0, 4, text, plain(29.0), None);
            }
            Page::Twin => self.draw_twin(c),
            Page::Lab => self.draw_lab(c, y + 30.0),
            Page::Backup => {
                let text = "For a new e-reader: save a backup here, and copy Kiwi.json to the new one, over a cable or with Send from phone. Then open this page there.";
                icons::info(c, 86.0, h - 143.0, BLACK);
                c.paragraph(137.0, h - 155.0, w - 200.0, 40.0, 4, text, plain(29.0), None);
            }
            Page::Found if nothing => {
                let text = format!("Nothing here is called “{}”. Try another word, or look under Help.", self.sought);
                c.paragraph(65.0, 320.0, w - 130.0, 50.0, 4, &text, plain(33.0), None);
            }
            Page::Past if self.past.is_empty() => {
                let text = "Books come here once you have read a little of them, with when you began and finished them. The list stays on this device.";
                c.paragraph(65.0, 320.0, w - 130.0, 50.0, 4, text, plain(33.0), None);
            }
            Page::About => self.draw_about(c),
            Page::Topic(topic) => {
                help::draw(c, topic, 216.0);
            }
            Page::OfferedIn(ExtraKind::Dictionary, _) => {
                let text = "Free dictionaries, made by volunteers. Those with more words find more, and take more room.";
                icons::info(c, 86.0, h - 103.0, BLACK);
                c.paragraph(137.0, h - 115.0, w - 200.0, 40.0, 3, text, plain(29.0), None);
            }
            Page::Extra(kind) => {
                let text = match kind {
                    ExtraKind::Font => "To choose one, open a book and tap Aa. Your own .ttf and .otf files go in the fonts folder.",
                    ExtraKind::Dictionary => {
                        "Your own StarDict dictionaries go in the dictionaries folder."
                    }
                };
                icons::info(c, 86.0, h - 103.0, BLACK);
                c.paragraph(137.0, h - 115.0, w - 200.0, 40.0, 3, text, plain(29.0), None);
            }
            Page::Wifi | Page::Bluetooth => self.draw_below(c, page),
            page if self.is_typing() => self.draw_typing(c, page),
            Page::Sync => self.draw_sync(c),
            Page::Time if !settings.auto_time => self.draw_clock(c, y + 80.0, settings.whole_day_clock),
            _ => {}
        }
        let (title, text, yes) = match &self.asking {
            None => return,
            Some(Ask::Extra(index)) => {
                let Some(extra) = self.extras.get(*index) else { return };
                let text = match extra.kind {
                    ExtraKind::Font if extra.stock => "Books that use it change to Libron. The font stays on your Kindle, and you can add it back under Download more.",
                    ExtraKind::Font if extra.added => "This deletes its files. Books that use it change to Libron, unless the device has the same font.",
                    ExtraKind::Font => "Books that use it change to Libron. You can download it again.",
                    ExtraKind::Dictionary if extra.added => "This deletes its files.",
                    ExtraKind::Dictionary => "This deletes its files. You can download it again, under English.",
                };
                let (what, yes) = if extra.stock { ("Hide", "HIDE") } else { ("Delete", "DELETE") };
                (format!("{what} {}?", extra.name), text, yes)
            }
            Some(Ask::Past(n)) => {
                let Some(past) = self.past.get(*n) else { return };
                (format!("Take off {}?", past.title), "The book itself stays, and so does your place in it.", "TAKE OFF")
            }
            Some(Ask::KeepKiwi) => ("Save over the older backup?".into(), "The kiwi in it has more books than this one.", "SAVE"),
            Some(Ask::BringKiwi) => ("Bring the kiwi here?".into(), "It takes the place of the one that lives here now. Books you have read on this device stay on the list.", "BRING"),
            Some(Ask::Network(name)) => (format!("Forget {name}?"), "You need its password to connect again.", "FORGET"),
            Some(Ask::Device(_)) => {
                let name = self.device().map_or("this device", |device| &device.name);
                (format!("Forget {name}?"), "You need to pair with it to connect again.", "FORGET")
            }
        };
        let (r, places) = widgets::dialog(c, &title, text, &["CANCEL", yes]);
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Keep));
        self.touch.push((r, Action::Nothing));
        self.touch.extend(places.into_iter().zip([Action::Keep, Action::Yes]));
    }

    /// Something to redraw, and how long that took.
    fn draw_lab(&mut self, c: &mut Canvas, y: f32) {
        let (left, wide) = (65.0, c.width() - 130.0);
        let text = self.lab.took.map_or_else(|| "Tap the picture for the next one.".into(), |took| format!("The last one took {took} ms. Tap for the next."));
        c.text(left, y + 34.0, &text, plain(31.0), Align::Left);
        let at = Rect::new(left, y + 64.0, wide, (c.height() - y - 124.0).max(200.0));
        c.panel(at, 0.0, 3.0, BLACK, if self.lab.pattern == 1 { BLACK } else { WHITE });
        let inside = Rect::new(at.x + 12.0, at.y + 12.0, at.w - 24.0, at.h - 24.0);
        match self.lab.pattern {
            0 => {
                let text = "It is a truth universally acknowledged, that a single man in possession of a good fortune, must be in want of a wife.";
                let mut below = inside.y + 50.0;
                for size in [24.0, 32.0, 44.0] {
                    c.paragraph(inside.x + 20.0, below, inside.w - 40.0, size * 1.4, 4, text, plain(size), None);
                    below += size * 1.4 * 4.0 + 20.0;
                }
            }
            // As many grays as the screen has.
            3 => {
                for n in 0..16 {
                    let step = inside.w / 16.0;
                    c.fill(Rect::new(inside.x + n as f32 * step, inside.y, step + 1.0, inside.h), n * 17);
                }
            }
            4 => {
                let size = 16.0;
                let (across, down) = ((inside.w / size) as usize, (inside.h / size) as usize);
                for n in (0..across * down).filter(|n| (n % across + n / across) % 2 == 0) {
                    c.fill(Rect::new(inside.x + (n % across) as f32 * size, inside.y + (n / across) as f32 * size, size, size), BLACK);
                }
            }
            _ => {}
        }
        self.touch.push((at, Action::LabNext));
    }

    /// The time and the date, each part with an arrow above and below.
    fn draw_clock(&mut self, c: &mut Canvas, y: f32, whole_day: bool) {
        let clock = self.clock;
        let hour = if whole_day { format!("{:02}", clock.hour) } else { ((clock.hour + 11) % 12 + 1).to_string() };
        let mut time = vec![
            (Part::Hour, hour, 190.0),
            (Part::TenMinutes, (clock.minute / 10).to_string(), 110.0),
            (Part::Minute, (clock.minute % 10).to_string(), 110.0),
        ];
        if !whole_day {
            time.push((Part::Half, if clock.hour < 12 { "AM" } else { "PM" }.into(), 200.0));
        }
        let date = vec![
            (Part::Month, clock.month_name().to_string(), 230.0),
            (Part::Day, clock.day.to_string(), 170.0),
            (Part::Year, clock.year.to_string(), 270.0),
        ];
        // Closer together where the screen is small.
        let apart = (c.height() - y - 260.0).clamp(275.0, 400.0);
        for (n, (name, parts)) in [("Time", time), ("Date", date)].into_iter().enumerate() {
            let y = y + n as f32 * apart;
            c.text(65.0, y, name, bold(33.0), Align::Left);
            let mut x = (c.width() - parts.iter().map(|(_, _, wide)| wide).sum::<f32>()) / 2.0;
            for (part, text, wide) in parts {
                let middle = x + wide / 2.0;
                c.lines(&[(middle - 28.0, y + 74.0), (middle, y + 48.0), (middle + 28.0, y + 74.0)], 6.0, BLACK);
                c.text(middle, y + 172.0, &text, bold(74.0), Align::Center);
                c.lines(&[(middle - 28.0, y + 224.0), (middle, y + 250.0), (middle + 28.0, y + 224.0)], 6.0, BLACK);
                if part == Part::Hour {
                    c.text(x + wide - 4.0, y + 166.0, ":", bold(74.0), Align::Center);
                }
                self.touch.push((Rect::new(x, y - 10.0, wide, 130.0), Action::Clock(part, true)));
                self.touch.push((Rect::new(x, y + 180.0, wide, 130.0), Action::Clock(part, false)));
                x += wide;
            }
        }
    }

    /// A Kindle, with what each button does.
    fn draw_buttons(c: &mut Canvas, y: f32, upper_goes_back: bool) {
        let x = c.width() / 2.0 - 200.0;
        c.panel(Rect::new(x, y, 280.0, 330.0), 16.0, 40.0, 70, WHITE);
        c.fill(Rect::new(x + 235.0, y + 30.0, 45.0, 270.0), 70);
        for line in 0..9 {
            c.fill(Rect::new(x + 56.0, y + 62.0 + line as f32 * 24.0, 150.0, 5.0), LIGHT);
        }
        let names = if upper_goes_back { ["Back", "Forward"] } else { ["Forward", "Back"] };
        for (name, from) in names.into_iter().zip([105.0, 175.0]) {
            c.panel(Rect::new(x + 254.0, y + from, 9.0, 50.0), 4.0, 4.0, WHITE, WHITE);
            c.text(x + 312.0, y + from + 36.0, name, bold(29.0), Align::Left);
        }
    }

    fn draw_about(&mut self, c: &mut Canvas) {
        let w = c.width();
        let size = (300.0 * c.scale()) as u32;
        if let Some(icon) = kuiwi_book::fit_cover(crate::ICON, size, size) {
            c.place(&icon, w - 365.0, 236.0);
        }
        c.text(65.0, 370.0, "Kuiwi", bold(60.0), Align::Left);
        c.text(65.0, 430.0, &format!("Version {}", env!("CARGO_PKG_VERSION")), plain(31.0), Align::Left);
        let line = |text: &str| text.to_string();
        let (button, said) = match &self.update {
            None => (None, String::new()),
            Some(Update::Unknown) => (Some(("Check for Updates", Action::LookForUpdate)), String::new()),
            Some(Update::Looking) => (None, line("Looking for updates…")),
            Some(Update::Latest) => (Some(("Check Again", Action::LookForUpdate)), line("This is the newest version.")),
            Some(Update::Newer { version, size, .. }) => {
                (Some(("Update Kuiwi", Action::GetUpdate)), format!("Version {version} is here ({} MB).", size.div_ceil(1_000_000)))
            }
            Some(Update::Unpacking(percent)) => (None, format!("Unpacking… {percent}%")),
            Some(Update::Getting(percent)) => (None, format!("Downloading… {percent}%")),
            Some(Update::Restart) => (None, line("Starting again…")),
            Some(Update::Failed(_)) => (Some(("Try Again", Action::LookForUpdate)), line("The update did not work.")),
        };
        let mut left = 65.0;
        if let Some((name, action)) = button {
            let place = widgets::pill(c, left, 462.0, 44.0, name, None, true, true);
            self.touch.push((place, action));
            left = place.x + place.w + 30.0;
        }
        c.text(left, 516.0, &said, plain(31.0), Align::Left);
        let mut y = 640.0;
        let news: Option<(&str, Vec<String>)> = match &self.update {
            Some(Update::Newer { notes, .. }) if !notes.is_empty() => Some(("What’s new", notes.iter().map(|note| format!("•  {note}")).collect())),
            Some(Update::Failed(why)) => Some(("What happened", vec![why.clone()])),
            _ => None,
        };
        if let Some((title, lines)) = news {
            c.text(65.0, y, title, bold(36.0), Align::Left);
            y += 66.0;
            for text in lines {
                if y > c.height() - 200.0 {
                    break;
                }
                let (lines, _) = c.paragraph(65.0, y, w - 130.0, 48.0, 4, &text, plain(33.0), None);
                y += lines as f32 * 48.0 + 14.0;
            }
            c.fill(Rect::new(65.0, 565.0, w - 130.0, 2.0), GRAY);
            return;
        }
        for text in [
            "Kuiwi is free software, under the GNU AGPL 3.0 or later. You may use, change and share it. The source is at github.com/acestronautical/kuiwi.",
            "Books are laid out by cre-rust. The fonts are under the SIL Open Font License.",
            "The dictionary is made from Open English WordNet (CC BY 4.0), which comes from Princeton WordNet, and from Wiktionary in English and Simple English (CC BY-SA 4.0).",
            "Kuiwi is not affiliated with Amazon or Rakuten Kobo, whose trademarks Kindle and Kobo are.",
        ] {
            let (lines, _) = c.paragraph(65.0, y, w - 130.0, 48.0, 5, text, plain(33.0), None);
            y += lines as f32 * 48.0 + 32.0;
        }
        let place = widgets::pill(c, 65.0, y - 10.0, 44.0, "What’s New", None, false, true);
        self.touch.push((place, Action::Open(Page::News)));
        c.fill(Rect::new(65.0, 565.0, w - 130.0, 2.0), GRAY);
    }

    /// What has changed in each version, the newest first.
    fn draw_news(&mut self, c: &mut Canvas) {
        const ROW: f32 = 50.0;
        let (w, h) = (c.width(), c.height());
        let mut rows: Vec<(f32, String, Type)> = Vec::new();
        for line in include_str!("../../../../CHANGELOG.md").lines() {
            if let Some(version) = line.strip_prefix("## ") {
                if !rows.is_empty() {
                    rows.push((0.0, String::new(), plain(33.0)));
                }
                rows.push((0.0, version.into(), bold(36.0)));
            } else if let Some(change) = line.strip_prefix("- ") {
                let change = change.replace(['*', '`'], "");
                let lines = c.break_lines(w - 270.0, &change, plain(33.0));
                rows.extend(lines.into_iter().enumerate().map(|(n, text)| (34.0, if n == 0 { format!("•{text}") } else { text }, plain(33.0))));
            }
        }
        let fits = ((h - 300.0) / ROW) as usize;
        self.list.begin(fits, rows.len());
        let bar = self.list.bar(c, w - 58.0, 256.0, h - 300.0);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
        for (n, (left, text, look)) in rows.iter().skip(self.list.top).take(fits).enumerate() {
            let y = 280.0 + n as f32 * ROW;
            let text = match text.strip_prefix('•') {
                Some(text) => {
                    c.text(65.0, y, "•", *look, Align::Left);
                    text
                }
                None => text,
            };
            c.text(65.0 + left, y, text, *look, Align::Left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, SettingsScreen, Wish};
    use crate::canvas::Canvas;
    use crate::state::Settings;
    use crate::{Input, Status};

    #[test]
    fn developer_usb_choices_respect_the_reader() {
        use crate::state::UsbTransfer;
        let mut canvas = Canvas::new(600, 800, 200);
        let mut screen = SettingsScreen::new();
        let mut settings = Settings::default();
        let mut status = Status { unkindle: true, mass_storage: true, ..Status::default() };
        screen.open(Page::Developer);
        screen.draw(&mut canvas, &settings, &status);
        let (area, _) = screen.touch.iter().find(|(_, a)| *a == super::Action::Open(Page::UsbTransfer)).unwrap();
        let tap = Input::Tap { x: 200.0, y: (area.y + area.h / 2.0) * canvas.scale() };
        screen.input(&canvas, &mut settings, tap);
        assert_eq!(screen.page(), Page::UsbTransfer);
        let mut choose = |row: usize, status: &Status| {
            screen.draw(&mut canvas, &settings, status);
            let y = (216.0 + (row as f32 + 0.5) * 153.0) * canvas.scale();
            screen.input(&canvas, &mut settings, Input::Tap { x: 200.0, y });
            settings.usb_transfer
        };
        assert_eq!(choose(1, &status), UsbTransfer::MassStorage);
        assert_eq!(choose(3, &status), UsbTransfer::ChargeOnly);
        assert_eq!(choose(2, &status), UsbTransfer::ChargeOnly);
        status.mass_storage = false;
        assert_eq!(choose(1, &status), UsbTransfer::ChargeOnly);
        status.mass_storage = true;
        status.mtp = true;
        assert_eq!(choose(1, &status), UsbTransfer::ChargeOnly);
        assert_eq!(choose(0, &status), UsbTransfer::Automatic);
    }

    #[test]
    fn rotation_lock_keeps_the_way_it_is_held_and_needs_a_sensor() {
        let mut canvas = Canvas::new(600, 800, 200);
        let (mut screen, mut settings) = (SettingsScreen::new(), Settings::default());
        screen.open(Page::Screen);
        let mut tap = |flipped: Option<bool>| {
            screen.draw(&mut canvas, &settings, &Status { flipped, ..Status::default() });
            let (area, _) = *screen.touch.iter().find(|(_, a)| matches!(a, super::Action::RotationLock(_)))?;
            screen.input(&canvas, &mut settings, Input::Tap { x: 200.0, y: (area.y + area.h / 2.0) * canvas.scale() });
            Some(settings.rotation_lock)
        };
        assert_eq!(tap(None), None);
        assert_eq!(tap(Some(true)), Some(Some(true)));
        assert_eq!(tap(Some(true)), Some(None));
    }

    #[test]
    fn going_back_leads_out_the_way_you_came() {
        let mut c = Canvas::new(1264, 1680, 300);
        let (mut screen, mut settings) = (SettingsScreen::new(), Settings::default());
        let status = Status { buttons: true, ..Status::default() };
        let mut tap = |x: f32, y: f32| {
            screen.draw(&mut c, &settings, &status);
            let wish = screen.input(&c, &mut settings, Input::Tap { x, y });
            (wish, screen.page())
        };
        assert_eq!(tap(400.0, 391.0), (Wish::Redraw, Page::Reading));
        assert_eq!(tap(400.0, 440.0), (Wish::Redraw, Page::Buttons));
        assert_eq!(tap(400.0, 400.0), (Wish::Redraw, Page::Buttons));
        assert_eq!(tap(58.0, 158.0), (Wish::Redraw, Page::Reading));
        assert_eq!(tap(58.0, 158.0), (Wish::Redraw, Page::Main));
        assert_eq!(tap(1207.0, 158.0).0, Wish::Close);
        assert!(!settings.upper_goes_back);
    }
}
