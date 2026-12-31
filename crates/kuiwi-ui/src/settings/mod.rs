//! The settings screens.

mod wireless;

use std::{borrow::Cow, sync::Arc};

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::state::{Settings, ZONES};
use crate::widgets::{self, List, Scroll};
use crate::device::{Extra, ExtraKind, Fetch, Offered, Part};
use crate::help::{self, TOPICS};
use crate::keyboard::{Key, Keyboard};
use crate::{burrow::{self, Room, Tally}, Arrival, Calibre, Clock, Input, KeptKiwi, Past, PowerChoice, Receiving, Refresh, Status, Syncing, Update, Way, Wireless, developer, icons};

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
    /// Things besides reading.
    More,
    Calibre,
    FromCalibre,
    Cloud,
    /// What was read.
    Past,
    /// The kiwi's.
    Burrow,
    /// Taking the kiwi along to another device.
    Backup,
    /// Keeping places the same on all devices, and typing for that.
    Sync,
    SyncName,
    SyncPassword,
    SyncServer,
    /// Sending files from a phone.
    Receive,
    Help,
    Topic(usize),
    /// For those who work on Kuiwi.
    Developer,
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
            Page::Device => "Device options",
            Page::Time => "Date and time",
            Page::Zone => "Time zone",
            Page::Storage => "Storage",
            Page::Night => "Warmth schedule",
            Page::Sleep => "Sleep timer",
            Page::Screen => "Screen and brightness",
            Page::Appearance => "Appearance",
            Page::Reading => "Reading options",
            Page::Flashes => "Page refresh",
            Page::Buttons => "Page-turn buttons",
            Page::Extras => "Fonts and dictionaries",
            Page::Extra(ExtraKind::Font) => "Fonts",
            Page::Extra(ExtraKind::Dictionary) => "Dictionaries",
            Page::Offered(ExtraKind::Font) | Page::OfferedIn(ExtraKind::Font, _) => "Download fonts",
            Page::Offered(ExtraKind::Dictionary) | Page::OfferedIn(ExtraKind::Dictionary, _) => "Download dictionaries",
            Page::More => "Extras",
            Page::Calibre => "Calibre",
            Page::FromCalibre => "Connect as device",
            Page::Cloud => "Cloud drive",
            Page::Past => "Reading list",
            Page::Burrow => "Kiwi",
            Page::Backup => "Back up the kiwi",
            Page::Sync | Page::SyncName | Page::SyncPassword => "Sync your place",
            Page::SyncServer => "Server",
            Page::Receive => "Send from phone",
            Page::Help => "Help",
            Page::Topic(topic) => TOPICS[topic].0,
            Page::Developer => "Developer",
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
    Kiwi,
    Marks,
    WholeDay,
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
    LabNext,
    /// For the kiwi, which chooses what.
    Gift,
    /// Goes to the other room.
    OtherRoom,
    /// Shows or hides what the burrow has to say.
    Words,
    /// The mailbox and the picture of the egg. Tapping one and then the other often enough starts a trial.
    Mailbox,
    Egg,
    /// In a trial: a filled trail, or a whole book.
    TryVisit,
    TryBook,
    /// Signing in to sync, with a new name or one there is.
    SyncSignIn(bool),
    SyncSignOut,
    TypeServer,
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
    SyncSignOut,
    SyncServer(String),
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

/// How many taps it takes at least on each of two things to try out the burrow.
const KNOCKS: u32 = 5;

/// Everything that a picture of the burrow depends on.
type Scene = (burrow::Burrow, Tally, i64, u32, Room, u32);

/// What the kiwi has got and wants. What it unpacks comes first, as that is what the picture shows.
fn wishes(burrow: &burrow::Burrow, points: usize, is_peek: bool) -> String {
    let wish = burrow.next().map(|(next, price)| (next.name.to_lowercase(), price));
    if let Some(arrived) = burrow.arrived() {
        let arrived = format!("Just arrived: {}", arrived.name.to_lowercase());
        return match (burrow.coming(), wish) {
            (Some(coming), _) => format!("{arrived}. On its way: {}", coming.name.to_lowercase()),
            (None, Some((wish, price))) if price <= points && !is_peek => format!("{arrived}. Tap the jar to buy {wish} next."),
            _ => arrived,
        };
    }
    match wish {
        _ if burrow.ordered.is_some() => "A parcel is on its way".into(),
        Some((wish, price)) if price <= points && is_peek => format!("Enough for {wish}"),
        Some((wish, price)) if price <= points => format!("Enough for {wish}. Tap the jar to buy it."),
        Some((wish, price)) => format!("Saving up for {wish}: {points} of {price} points"),
        None => String::new(),
    }
}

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
    /// A burrow to try things out in, which is gone once this page is left. For those who work on it.
    trial: Option<(burrow::Burrow, Tally)>,
    /// How often the mailbox and then the egg were tapped.
    knocks: (u32, u32),
    /// Whether someone only looks at the burrow.
    pub peeking: bool,
    /// The one on show, or nothing until it has been drawn.
    room: Option<Room>,
    /// What the burrow is like, for which hour and so on.
    scene: Option<(Scene, kuiwi_book::Page)>,
    /// Whether it says in words what there is to see.
    words: bool,
    pub syncing: Syncing,
    /// Who signs in, and whether that name is new.
    signing_in: (String, bool),
    /// The network or device on show.
    network: String,
    device: String,
    typed: String,
    keyboard: Keyboard,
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
            trial: None,
            knocks: (0, 0),
            peeking: false,
            room: None,
            scene: None,
            words: false,
            syncing: Syncing::default(),
            signing_in: (String::new(), false),
            network: String::new(),
            device: String::new(),
            typed: String::new(),
            keyboard: Keyboard::default(),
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
        self.is_wireless() || self.is_offering() || self.is_receiving() || self.is_syncing() || self.is_calibre()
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
        matches!(self.page(), Page::Sync | Page::SyncName | Page::SyncPassword)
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
        match action {
            Action::Nothing => return Wish::Nothing,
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
            Action::ReadingSpeed => settings.set_times(!settings.times()),
            Action::Kiwi => settings.kiwi = !settings.kiwi,
            Action::Marks => settings.marks = Some(!settings.marks()),
            Action::Flashes(pages) => settings.flash_every = pages,
            Action::CheckUpdates => settings.updates.check = !settings.updates.check,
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
            Action::LabNext => {
                self.lab.pattern = (self.lab.pattern + 1) % PATTERNS;
                self.lab.due = Some(self.lab.way);
            }
            Action::Gift => {
                let given = match &mut self.trial {
                    Some((burrow, tally)) => burrow.give(tally),
                    None => settings.burrow.give(&self.tally),
                };
                if !given {
                    return Wish::Nothing;
                }
            }
            Action::Mailbox => {
                self.knocks.0 += 1;
                if self.knocks.0 > 1 {
                    return Wish::Nothing;
                }
                self.words = !self.words;
            }
            Action::Egg if self.knocks.0 >= KNOCKS && self.trial.is_none() => {
                self.knocks.1 += 1;
                if self.knocks.1 < KNOCKS {
                    return Wish::Nothing;
                }
                self.trial = Some((settings.burrow.clone(), self.tally.clone()));
                self.words = true;
            }
            Action::Egg => self.words = !self.words,
            Action::TryVisit | Action::TryBook => {
                if let Some((burrow, tally)) = &mut self.trial {
                    let is_book = action == Action::TryBook;
                    // It comes by twice in a book, and then carries it home.
                    for _ in 0..if is_book { 2 } else { 1 } {
                        burrow.come_by();
                        burrow.visit(tally);
                    }
                    if is_book {
                        (tally.finished, tally.this_year, tally.lately) = (tally.finished + 1, tally.this_year + 1, tally.lately + 1);
                        burrow.visit(tally);
                    }
                }
                self.room = None;
            }
            Action::OtherRoom => self.room = Some(if self.room == Some(Room::First) { Room::Library } else { Room::First }),
            Action::Words => self.words = !self.words,
            Action::SyncSignIn(is_new) => {
                self.signing_in = (String::new(), is_new);
                self.start_typing(Page::SyncName);
            }
            Action::SyncSignOut => return Wish::SyncSignOut,
            Action::TypeServer => {
                self.start_typing(Page::SyncServer);
                if let Syncing::Off { server, .. } = &self.syncing {
                    self.typed.clone_from(server);
                }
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

    fn rows(&self, settings: &Settings, status: &Status) -> Vec<Row> {
        match self.page() {
            Page::Main => {
                let mut rows = vec![
                    Row { name: self.wireless_title(Page::Wireless).unwrap_or_else(|| Page::Wireless.name().into()), ..Row::page(icons::wireless, Page::Wireless) },
                    Row::page(icons::device, Page::Device),
                    Row::page(icons::sun, Page::Screen),
                    Row::page(icons::open_book, Page::Reading),
                    Row::page(icons::grid, Page::More),
                    Row::page(icons::question, Page::Help),
                    Row::page(icons::info, Page::About),
                ];
                if !developer(status).is_empty() {
                    // Before what is last.
                    rows.insert(rows.len() - 1, Row::page(icons::terminal, Page::Developer));
                }
                rows
            }
            Page::More => {
                let row = |icon: icons::Icon, name, detail, action| Row { icon: Some(icon), ..Row::more(name, detail, "", action) };
                let missing = |row: Row| Row { value: Value::Missing, detail: "Not in this demo".into(), ..row };
                let cloud = row(icons::cloud, "Cloud drive", "", Action::Open(Page::Cloud));
                let sync = row(icons::sync, "Sync your place", "", Action::Open(Page::Sync));
                let books = row(icons::library, "Project Gutenberg", "", Action::Gutenberg);
                let backup = row(icons::download, "Back up the kiwi", "", Action::Open(Page::Backup));
                let mut rows = vec![
                    if status.demo { missing(books) } else { books },
                    row(icons::shelf, "Calibre", "", Action::Open(Page::Calibre)),
                    if status.demo { missing(cloud) } else { cloud },
                    row(icons::send, "Send from phone", "", Action::Open(Page::Receive)),
                    row(icons::open_book, "Reading list", "", Action::Open(Page::Past)),
                    row(icons::egg, "Kiwi", "", Action::Open(Page::Burrow)),
                    if status.demo { missing(backup) } else { backup },
                    if status.demo { missing(sync) } else { sync },
                ];
                rows.retain(|row| settings.kiwi || ![Action::Open(Page::Burrow), Action::Open(Page::Backup)].contains(&row.action));
                let web = row(icons::globe, "Web browser", "", Action::Web);
                if status.has_web {
                    rows.push(web);
                } else if status.demo {
                    rows.push(missing(web));
                }
                rows
            }
            Page::Calibre => {
                let device = Row::more("Connect as device", "", "", Action::Open(Page::FromCalibre));
                let library = Row::more("Browse your library", "", "", Action::Library);
                if status.demo {
                    return vec![device, Row { value: Value::Missing, detail: "Not in this demo".into(), ..library }];
                }
                let typed = &settings.own_calibre.address;
                let address = Row::more("Address of your library", "", if typed.is_empty() { "Automatic" } else { typed }, Action::LibraryAddress);
                vec![device, library, address]
            }
            Page::Cloud => {
                let drive = &settings.cloud.drive;
                if !drive.is_known() {
                    return vec![Row::more("Connect your cloud drive", "Nextcloud, a NAS and others that have WebDAV", "", Action::CloudAddress)];
                }
                vec![
                    Row::more(&format!("Browse {}", drive.title()), "", "", Action::Cloud),
                    Row::more("Address", "", &drive.address, Action::CloudAddress),
                    Row::more("Disconnect", "Your books stay where they are", "", Action::LeaveCloud),
                ]
            }
            Page::Sync => match &self.syncing {
                Syncing::Busy => vec![Row { value: Value::Fact("Signing in…".into()), ..Row::more("Account", "", "", Action::Nothing) }],
                Syncing::On { name, .. } => vec![
                    Row { value: Value::Fact(name.clone()), ..Row::more("Signed in as", "", "", Action::Nothing) },
                    Row::more("Sign out", "Your places stay on this device", "", Action::SyncSignOut),
                ],
                Syncing::Off { server, .. } => vec![
                    Row::more("Create an account", "A name and a password are enough", "", Action::SyncSignIn(true)),
                    Row::more("Sign in", "Accounts from KOReader work too", "", Action::SyncSignIn(false)),
                    Row::more("Server", "", server.split("://").last().unwrap_or_default(), Action::TypeServer),
                ],
            },
            Page::SyncName | Page::SyncPassword | Page::SyncServer => Vec::new(),
            Page::Past if self.past.is_empty() => Vec::new(),
            Page::Burrow => Vec::new(),
            Page::Backup => {
                let mut rows = vec![Row::more("Save a backup", "The kiwi, its things and your reading list", "", Action::KeepKiwi)];
                if let Some(kept) = &self.kept {
                    let books = if kept.books == 1 { "1 book".into() } else { format!("{} books", kept.books) };
                    rows.push(Row { detail: format!("Saved {}, after {books}", kept.day).into(), ..Row::more("Bring it here", "", "", Action::AskKiwi) });
                }
                rows
            }
            Page::Lab => [
                (Refresh::Quick, "Quick", "Black and white only, for things that move"),
                (Refresh::Quiet, "Quiet", "Every gray, for menus"),
                (Refresh::Page, "Page", "Takes traces away, for turning pages"),
                (Refresh::Flash, "Flash", "Leaves nothing behind"),
            ]
            .map(|(way, name, detail)| Row { detail: detail.into(), ..Row::choice(name, self.lab.way == way, Action::LabWay(way)) })
            .into(),
            Page::Past => {
                let past = |(n, past): (usize, &Past)| Row {
                    icon: None,
                    name: past.title.clone(),
                    look: "".into(),
                    detail: if past.author.is_empty() { past.when.clone() } else { format!("{}  |  {}", past.when, past.author) }.into(),
                    value: Value::Bin(Action::AskPast(n)),
                    action: Action::Nothing,
                };
                let export = Row::more("Take it with you", "As a file for StoryGraph, BookWyrm, Hardcover and others", "", Action::ExportPast);
                std::iter::once(export).chain(self.past.iter().enumerate().map(past)).collect()
            }
            Page::FromCalibre | Page::Receive => Vec::new(),
            Page::Device => vec![
                Row::more("Date and time", "", &status.time, Action::Open(Page::Time)),
                Row::more("Storage", "", "", Action::Open(Page::Storage)),
                Row::more(
                "Sleep timer",
                "",
                &minutes(settings.sleep_after),
                Action::Open(Page::Sleep),
            ),
                Row::switch("Look for updates", "Once a day, while Wi-Fi is on", settings.updates.check, Action::CheckUpdates),
                Row::more("Restart", "", "", Action::Power(PowerChoice::Restart)),
            ],
            Page::Time => {
                let zone = ZONES.iter().find(|(_, zone)| Some(*zone) == settings.zone.as_deref()).map_or("Default", |(city, _)| city);
                vec![
                    Row::switch("Set automatically", "", settings.auto_time, Action::AutoTime),
                    Row::more("Time zone", "", zone, Action::Open(Page::Zone)),
                    Row::switch("24-hour clock", "", settings.whole_day_clock, Action::WholeDay),
                ]
            }
            Page::Zone => {
                let row = |(index, (city, zone)): (usize, &(&str, &str))| Row::choice(city, settings.zone.as_deref() == Some(zone), Action::Zone(Some(index)));
                std::iter::once(Row::choice("Default", settings.zone.is_none(), Action::Zone(None))).chain(ZONES.iter().enumerate().map(row)).collect()
            }
            Page::Developer => {
                let row = |(name, on, choice): (&str, Option<bool>, PowerChoice)| {
                    let now = on.map_or("", |on| if on { "On" } else { "Off" });
                    Row::more(name, "", now, Action::Power(choice))
                };
                let lab = Row::more(Page::Lab.name(), "", "", Action::Open(Page::Lab));
                developer(status).into_iter().map(row).chain([lab]).collect()
            }
            Page::Storage => {
                let fact = |name: &str, value: String| Row { icon: None, name: name.into(), look: "".into(), detail: "".into(), value: Value::Fact(value), action: Action::Nothing };
                match status.storage {
                    Some((free, all)) => vec![fact("Free", gigabytes(free)), fact("Used", gigabytes(all.saturating_sub(free))), fact("Total", gigabytes(all))],
                    None => vec![fact("Free", "Unknown".into())],
                }
            }
            Page::Night => {
                let time = |minutes: u32| Clock { hour: minutes / 60, minute: minutes % 60, ..Clock::default() }.time(settings.whole_day_clock);
                let steps = |name: &str, at: u32, action: fn(bool) -> Action| Row {
                    icon: None,
                    name: name.into(),
                    look: "".into(),
                    detail: "".into(),
                    value: Value::Steps(time(at), action(false), action(true)),
                    action: action(true),
                };
                let mut rows = vec![Row::switch("Warm the screen at night", "", settings.night.on, Action::Night)];
                if settings.night.on {
                    rows.push(steps("From", settings.night.from, Action::NightFrom));
                    rows.push(steps("Until", settings.night.to, Action::NightTo));
                }
                rows
            }
            Page::AirplaneAfter => AIRPLANE.iter().map(|n| Row::choice(&airplane_after(*n), *n == settings.airplane_after, Action::AirplaneAfter(*n))).collect(),
            Page::Sleep => SLEEP.iter().map(|n| Row::choice(&minutes(*n), *n == settings.sleep_after, Action::Sleep(*n))).collect(),
            Page::Screen => {
                let mut rows = vec![
                    Row::switch(
                        "Show book cover while asleep",
                        "",
                        settings.cover_when_asleep,
                        Action::CoverWhenAsleep,
                    ),
                    Row::more(
                        "Appearance",
                        "",
                        if settings.dark { "Dark mode" } else { "Light mode" },
                        Action::Open(Page::Appearance),
                    ),
                ];
                if status.lights.brightness.is_some() {
                    let warm = status.lights.warmth.is_some();
                    rows.push(Row::more(
                        if warm { "Brightness and warmth" } else { "Brightness" },
                        "",
                        "",
                        Action::Quick,
                    ));
                    if let Some(auto) = status.lights.auto {
                        rows.push(Row::switch("Auto brightness", "", auto, Action::AutoBrightness));
                    }
                    if warm {
                        let now = if settings.night.on { "On" } else { "Off" };
                        rows.push(Row::more("Warmth schedule", "", now, Action::Open(Page::Night)));
                    }
                }
                rows
            }
            Page::Appearance => vec![
                Row::choice("Light mode", !settings.dark, Action::Dark(false)),
                Row::choice("Dark mode", settings.dark, Action::Dark(true)),
            ],
            Page::Reading => {
                let mut rows =
                    vec![Row::more("Page refresh", "", &flashes(settings.flash_every), Action::Open(Page::Flashes))];
                if status.buttons {
                    let now = if settings.upper_goes_back { "Top goes back" } else { "Top goes forward" };
                    rows.push(Row::more("Page-turn buttons", "", now, Action::Open(Page::Buttons)));
                }
                rows.push(Row::switch("Show time left in chapter", "", settings.times(), Action::ReadingSpeed));
                rows.push(Row::switch("Highlights and bookmarks", "", settings.marks(), Action::Marks));
                rows.push(Row::more("Fonts and dictionaries", "", "", Action::Open(Page::Extras)));
                rows.push(Row::switch("Show the kiwi", "", settings.kiwi, Action::Kiwi));
                rows
            }
            Page::Flashes => FLASHES.iter().map(|n| Row::choice(&flashes(*n), *n == settings.flash_every, Action::Flashes(*n))).collect(),
            Page::Extras => {
                let count = |kind: ExtraKind| self.extras.iter().filter(|extra| extra.kind == kind).count().to_string();
                let row = |kind: ExtraKind| Row::more(Page::Extra(kind).name(), "", &count(kind), Action::Open(Page::Extra(kind)));
                vec![row(ExtraKind::Font), row(ExtraKind::Dictionary)]
            }
            Page::Extra(kind) => {
                // Those someone added come first.
                let mut some: Vec<(usize, &Extra)> = self.extras.iter().enumerate().filter(|(_, extra)| extra.kind == kind).collect();
                some.sort_by_key(|(_, extra)| !extra.added);
                let row = |(index, extra): (usize, &Extra)| {
                    let value = if extra.kept { Value::Fact("Always here".into()) } else { Value::Bin(Action::Ask(index)) };
                    Row { icon: None, name: extra.name.clone(), look: "".into(), detail: "".into(), value, action: Action::Keep }
                };
                let mut rows: Vec<Row> = some.into_iter().map(row).collect();
                let more = Row::more("Download more", "", "", Action::Open(Page::Offered(kind)));
                if self.offered.iter().any(|offered| offered.kind == kind) {
                    rows.insert(0, more);
                } else if status.demo {
                    rows.insert(0, Row { value: Value::Missing, ..more });
                }
                rows
            }
            page @ (Page::Offered(kind) | Page::OfferedIn(kind, _)) => {
                let groups = self.groups(kind);
                let group = if let Page::OfferedIn(_, n) = page { groups.get(n).copied().unwrap_or_default() } else { "" };
                let row = |(index, offered): (usize, &Offered)| {
                    let (value, action) = match offered.state {
                        Fetch::Ready if offered.size == 0 => (Value::Get(offered.about.clone()), Action::Fetch(index)),
                        Fetch::Ready => {
                            let size = format!("{:.1} MB", offered.size as f64 / 1e6);
                            let about = if offered.about.is_empty() { size } else { format!("{}, {size}", offered.about) };
                            (Value::Get(about), Action::Fetch(index))
                        }
                        Fetch::Waiting => (Value::Fact("Waiting".into()), Action::Nothing),
                        Fetch::Getting(percent) => (Value::Fact(format!("{percent}%")), Action::Nothing),
                        Fetch::Here => (Value::Fact("Added".into()), Action::Nothing),
                        Fetch::Failed => (Value::Get("Try again".into()), Action::Fetch(index)),
                    };
                    Row { icon: None, name: offered.title.clone(), look: offered.look.clone(), detail: "".into(), value, action }
                };
                let here = self.offered.iter().enumerate().filter(|(_, offered)| offered.kind == kind && offered.group == group);
                let mut rows: Vec<Row> = here.map(row).collect();
                if page == Page::Offered(kind) {
                    let count = |group: &str| self.offered.iter().filter(|offered| offered.kind == kind && offered.group == group).count().to_string();
                    let lists: Vec<Row> = groups.iter().enumerate().map(|(n, group)| Row::more(group, "", &count(group), Action::Open(Page::OfferedIn(kind, n)))).collect();
                    // Before the fonts that are suggested, as nobody would look for them at the end.
                    rows.splice(0..0, lists);
                }
                rows
            }
            Page::Help => TOPICS.iter().enumerate().map(|(n, (name, _))| Row::more(name, "", "", Action::Open(Page::Topic(n)))).collect(),
            Page::Topic(_) => Vec::new(),
            Page::Buttons => vec![
                Row::choice("Top goes back", settings.upper_goes_back, Action::UpperBack(true)),
                Row::choice("Top goes forward", !settings.upper_goes_back, Action::UpperBack(false)),
            ],
            Page::About | Page::News => Vec::new(),
            page => self.wireless_rows(page, settings),
        }
    }

    fn draw_burrow(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        let southern = settings.zone.as_deref().is_some_and(burrow::is_southern);
        if let Some((burrow, tally)) = &mut self.trial {
            burrow.plant(tally, &status.clock, southern);
            burrow.remember(tally, &status.clock, southern);
        }
        let (burrow, tally) = self.trial.clone().unwrap_or_else(|| (settings.burrow.clone(), self.tally.clone()));
        let burrow = &burrow;
        // What is tried out can be bought too.
        let is_peek = self.peeking && self.trial.is_none();
        // Whoever looks in finds it, and can then look around.
        let room = match self.room {
            Some(room) if Room::is_dug(&tally) => room,
            _ => *self.room.insert(burrow::whereabouts(burrow, &tally, &status.clock)),
        };
        let now = (burrow.clone(), tally.clone(), burrow::day(&status.clock), status.clock.hour, room, c.size().0);
        if self.scene.as_ref().is_none_or(|(then, _)| *then != now) {
            let picture = burrow::picture(burrow, &tally, &status.clock, room, southern, c.size().0 as usize);
            self.scene = Some((now, picture));
        }
        let Some((_, picture)) = &self.scene else { return };
        // What reaches up behind the title is on top of the rest.
        let roof = burrow::ROOF as f32 * w / 1264.0;
        let high = picture.height as f32 / c.scale() - roof;
        // The sky goes up behind the title. Below the burrow all is earth.
        let top = 130.0;
        let shown = |gray: u8| if c.dark { 255 - gray } else { gray };
        let (sky, earth, light) = (shown(picture.gray[picture.width as usize / 2]), shown(BLACK), shown(WHITE));
        c.fill(Rect::new(0.0, 0.0, w, top), sky);
        c.fill(Rect::new(0.0, top + high - 2.0, w, h), earth);
        c.picture(picture, 0.0, top - roof);
        if c.dark {
            c.fill(Rect::new(0.0, 0.0, w, 212.0), WHITE);
        }
        // Behind everything else that can be tapped.
        self.touch.push((Rect::new(0.0, 212.0, w, h - 212.0), Action::Words));
        let on_earth = |t: Type<'static>| Type { gray: light, ..t };
        let mut y = top + high - 36.0;
        if Room::is_dug(&tally) {
            let is_first = room == Room::First;
            let (x, tip) = if is_first { (w - 60.0, 10.0) } else { (60.0, -10.0) };
            c.lines(&[(x - tip, y - 30.0), (x + tip, y - 12.0), (x - tip, y + 6.0)], 4.0, light);
            self.touch.push((Rect::new(if is_first { w - 200.0 } else { 0.0 }, 212.0, 200.0, h - 212.0), Action::OtherRoom));
        }
        let points = burrow.points(&tally);
        let wish = burrow.next().map(|(next, price)| (next.name.to_lowercase(), price));
        let is_full = wish.as_ref().is_some_and(|(_, price)| *price <= points);
        if room == Room::First && is_full && !is_peek {
            let part = |x: f32| x * w / 1264.0;
            self.touch.push((Rect::new(part(420.0), top + high - part(543.0), part(210.0), part(190.0)), Action::Gift));
        }
        if room == Room::First {
            let part = |x: f32| x * w / 1264.0;
            self.touch.push((Rect::new(part(880.0), top + part(200.0), part(220.0), part(200.0)), Action::Mailbox));
            self.touch.push((Rect::new(part(740.0), top + part(770.0), part(180.0), part(190.0)), Action::Egg));
        }
        if self.trial.is_some() {
            for (n, icon) in [icons::clock, icons::calendar].into_iter().enumerate() {
                let x = w / 2.0 + if n == 0 { -70.0 } else { 70.0 };
                c.panel(Rect::new(x - 48.0, 110.0, 96.0, 96.0), 48.0, 3.0, BLACK, WHITE);
                icon(c, x, 158.0, BLACK);
                self.touch.push((Rect::new(x - 68.0, 97.0, 136.0, 115.0), [Action::TryVisit, Action::TryBook][n]));
            }
        }
        // The first time it has to be said.
        let is_first_time = is_full && burrow.spent == 0 && !is_peek;
        if !self.words && tally.finished > 0 && !is_first_time {
            return;
        }
        let books = |n: usize| if n == 1 { "1 book".to_string() } else { format!("{n} books") };
        let finished = match (tally.finished, tally.this_year) {
            (0, _) => "Each book you finish gets added to the burrow.".into(),
            (all, year) if all == year || year == 0 => format!("{} finished", books(all)),
            (all, year) => format!("{} finished, {year} this year", books(all)),
        };
        let line = wishes(burrow, points, is_peek);
        c.text(w / 2.0, y, &finished, on_earth(bold(38.0)), Align::Center);
        y += 58.0;
        c.text(w / 2.0, y, &line, on_earth(plain(33.0)), Align::Center);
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
            (self.trial, self.knocks) = (None, (0, 0));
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
            Page::OfferedIn(kind, n) => self.groups(kind).get(n).map_or(page.name(), |group| *group).to_string(),
            _ => self.wireless_title(page).unwrap_or_else(|| page.name().into()),
        };
        let title = c.fit(&title, bold(36.0), w - left - 150.0);
        // The burrow speaks for itself.
        if page != Page::Burrow {
            c.text(left, 169.0, &title, bold(36.0), Align::Left);
        }
        icons::cross(c, w - 57.0, 158.0);
        self.touch.push((Rect::new(w - 130.0, 97.0, 130.0, 115.0), Action::Close));
        if page == Page::Burrow {
            return;
        }
        c.fill(Rect::new(0.0, 212.0, w, 4.0), LIGHT);

        if page == Page::News {
            return self.draw_news(c);
        }

        let rows = self.rows(settings, status);
        let tall = if rows.iter().any(|row| !row.detail.is_empty()) { 153.0 } else { 117.0 };
        // Room for a few words at the bottom.
        let below = match page {
            Page::Extra(_) | Page::OfferedIn(ExtraKind::Dictionary, _) => 200.0,
            Page::Wifi | Page::Bluetooth => 240.0,
            Page::Sync => 300.0,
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
            Page::Lab => self.draw_lab(c, y + 30.0),
            Page::Backup => {
                let text = "For a new e-reader: save a backup here, and copy Kiwi.json to the new one, over a cable or with Send from phone. Then open this page there.";
                icons::info(c, 86.0, h - 143.0, BLACK);
                c.paragraph(137.0, h - 155.0, w - 200.0, 40.0, 4, text, plain(29.0), None);
            }
            Page::Past if self.past.is_empty() => {
                let text = "Books come here once you have read a little of them, with when you began and finished them. The list stays on this device.";
                c.paragraph(65.0, 320.0, w - 130.0, 50.0, 4, text, plain(33.0), None);
            }
            Page::About => self.draw_about(c),
            Page::Topic(topic) => help::draw(c, topic, 216.0),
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
        for (n, (name, parts)) in [("Time", time), ("Date", date)].into_iter().enumerate() {
            let y = y + n as f32 * 400.0;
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

    /// How it is going, and what it does.
    fn draw_sync(&self, c: &mut Canvas) {
        let failed = match &self.syncing {
            Syncing::Off { failed, .. } | Syncing::On { failed, .. } => failed.clone(),
            Syncing::Busy => None,
        };
        let is_on = matches!(self.syncing, Syncing::On { .. });
        let text = failed.unwrap_or_else(|| {
            if is_on {
                "When you open a book, Kuiwi asks whether to go on where another device left off. Places are sent when you stop reading, or once Wi-Fi is on again.".into()
            } else {
                "Go on reading where you left off on another device with Kuiwi, in any format, or with KOReader, if it has the same file. The server is run by the makers of KOReader. It gets no titles, only how far you are.".into()
            }
        });
        let (w, h) = (c.width(), c.height());
        icons::info(c, 86.0, h - 193.0, BLACK);
        c.paragraph(137.0, h - 205.0, w - 200.0, 40.0, 5, &text, plain(29.0), None);
    }

    fn draw_receive(&mut self, c: &mut Canvas) {
        let w = c.width();
        let Receiving::On { address, received, now } = &self.receiving else {
            let (title, text) = match &self.receiving {
                Receiving::Failed(why) => ("That did not work", why.as_str()),
                _ => ("Not receiving", "Files can only be sent while this page is open."),
            };
            c.text(65.0, 320.0, title, bold(44.0), Align::Left);
            let (lines, _) = c.paragraph(65.0, 392.0, w - 130.0, 50.0, 4, text, plain(33.0), None);
            let place = widgets::pill(c, 65.0, 392.0 + lines as f32 * 50.0, 44.0, "Start", None, true, true);
            self.touch.push((place, Action::Receive));
            return;
        };
        if now.is_some() || !received.is_empty() {
            self.draw_arrivals(c, address, received, now.as_ref());
            return;
        }
        c.text(w / 2.0, 310.0, "Scan this with your phone’s camera", bold(40.0), Align::Center);
        let side = 480.0;
        widgets::qr_code(c, address, Rect::new((w - side) / 2.0, 350.0, side, side));
        let shown = address.trim_start_matches("http://");
        c.text(w / 2.0, 890.0, "or open this address in a web browser:", plain(31.0), Align::Center);
        c.text(w / 2.0, 950.0, shown, bold(44.0), Align::Center);
        c.text(w / 2.0, 1010.0, "Use the same Wi-Fi, and keep this page open.", plain(29.0), Align::Center);
        let warning = "If your phone says the page is not secure, continue anyway. Files come straight here.";
        c.paragraph(105.0, 1066.0, w - 210.0, 42.0, 2, warning, plain(29.0), None);
    }

    /// The page once something has come: that first, and the code smaller below it.
    fn draw_arrivals(&self, c: &mut Canvas, address: &str, received: &[Arrival], now: Option<&(String, u8)>) {
        const ROW: f32 = 122.0;
        let (w, h) = (c.width(), c.height());
        let books = received.iter().all(|file| file.kind.is_none());
        let title = match (now, received.len()) {
            (Some(_), _) => "Receiving…".to_string(),
            (None, 1) => format!("1 {} received", if books { "book" } else { "file" }),
            (None, count) => format!("{count} {} received", if books { "books" } else { "files" }),
        };
        c.text(65.0, 320.0, &title, bold(44.0), Align::Left);
        let mut y = 370.0;
        if let Some((name, percent)) = now {
            let name = c.fit(name, bold(34.0), w - 280.0);
            c.text(65.0, y + 50.0, &name, bold(34.0), Align::Left);
            c.text(w - 65.0, y + 50.0, &format!("{percent}%"), plain(31.0), Align::Right);
            c.panel(Rect::new(65.0, y + 76.0, w - 130.0, 18.0), 9.0, 3.0, BLACK, WHITE);
            let full = (w - 130.0) * f32::from(*percent) / 100.0;
            if full >= 18.0 {
                c.panel(Rect::new(65.0, y + 76.0, full, 18.0), 9.0, 3.0, BLACK, BLACK);
            }
            y += ROW + 10.0;
        }
        let foot = h - 380.0;
        let room = ((foot - 20.0 - y) / ROW).max(1.0) as usize;
        // The last line says how many more there are.
        let shown = if received.len() > room { room - 1 } else { received.len() };
        for file in received.iter().rev().take(shown) {
            c.fill(Rect::new(65.0, y, w - 130.0, 2.0), LIGHT);
            let name = c.fit(&file.name, bold(34.0), w - 130.0);
            c.text(65.0, y + 54.0, &name, bold(34.0), Align::Left);
            let about = c.fit(&file.about(), plain(29.0), w - 130.0);
            c.text(65.0, y + 96.0, &about, plain(29.0), Align::Left);
            y += ROW;
        }
        if shown < received.len() {
            c.fill(Rect::new(65.0, y, w - 130.0, 2.0), LIGHT);
            c.text(65.0, y + 54.0, &format!("And {} more", received.len() - shown), plain(31.0), Align::Left);
        }
        c.fill(Rect::new(65.0, foot, w - 130.0, 2.0), BLACK);
        widgets::qr_code(c, address, Rect::new(65.0, foot + 50.0, 270.0, 270.0));
        c.text(385.0, foot + 100.0, "Send more", bold(38.0), Align::Left);
        c.text(385.0, foot + 158.0, "Scan the code, or open this address:", plain(31.0), Align::Left);
        c.text(385.0, foot + 214.0, address.trim_start_matches("http://"), bold(36.0), Align::Left);
        c.text(385.0, foot + 290.0, "Keep this page open.", plain(29.0), Align::Left);
    }

    fn draw_calibre(&mut self, c: &mut Canvas) {
        let w = c.width();
        let connected = matches!(self.calibre, Calibre::Connected { .. });
        let (title, text, button) = match &self.calibre {
            Calibre::Off => ("Get books over Wi-Fi", String::new(), ("Connect", true)),
            Calibre::Looking => ("Looking for Calibre…", String::new(), ("Stop", false)),
            Calibre::Connected { name, received, now } => {
                let text = match (now, received) {
                    (Some(title), _) => format!("Receiving {title}…"),
                    (None, 0) => format!("To Calibre on {name}. Send books to the device from there."),
                    (None, 1) => format!("To Calibre on {name}. 1 book received."),
                    (None, count) => format!("To Calibre on {name}. {count} books received."),
                };
                ("Connected", text, ("Disconnect", false))
            }
            Calibre::Failed(why) => ("Not connected", why.clone(), ("Try Again", true)),
        };
        c.text(65.0, 320.0, title, bold(44.0), Align::Left);
        let mut y = 392.0;
        if !text.is_empty() {
            let (lines, _) = c.paragraph(65.0, y, w - 130.0, 50.0, 6, &text, plain(33.0), None);
            y += lines as f32 * 50.0 + 10.0;
        }
        let place = widgets::pill(c, 65.0, y - 20.0, 44.0, button.0, None, true, true);
        self.touch.push((place, Action::Calibre(button.1)));
        y += 160.0;
        let steps: &[&str] = if connected {
            &["You can leave this page. The connection ends when Kuiwi sleeps."]
        } else {
            &[
                "1.  Put the computer on the same Wi-Fi as Kuiwi.",
                "2.  In Calibre, choose Connect/share, then Start wireless device connection. Leave the password empty.",
                "3.  Tap Connect here. Calibre then shows Kuiwi as a device.",
            ]
        };
        for step in steps {
            let (lines, _) = c.paragraph(65.0, y, w - 130.0, 48.0, 4, step, plain(33.0), None);
            y += lines as f32 * 48.0 + 26.0;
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
    fn the_words_are_about_the_parcel_it_opens() {
        let tally = |finished| crate::burrow::Tally { finished, ..Default::default() };
        let mut burrow = crate::burrow::Burrow::default();
        burrow.visit(&tally(9));
        assert_eq!(super::wishes(&burrow, burrow.points(&tally(9)), false), "Enough for a knitting set. Tap the jar to buy it.");
        assert!(burrow.give(&tally(9)));
        burrow.come_by();
        burrow.visit(&tally(9));
        assert_eq!(super::wishes(&burrow, burrow.points(&tally(9)), false), "Just arrived: a knitting set. Tap the jar to buy a fern next.");
        assert!(burrow.give(&tally(9)));
        assert_eq!(super::wishes(&burrow, burrow.points(&tally(9)), false), "Just arrived: a knitting set. On its way: a fern");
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
        assert_eq!(tap(400.0, 617.0), (Wish::Redraw, Page::Reading));
        assert_eq!(tap(400.0, 440.0), (Wish::Redraw, Page::Buttons));
        assert_eq!(tap(400.0, 400.0), (Wish::Redraw, Page::Buttons));
        assert_eq!(tap(58.0, 158.0), (Wish::Redraw, Page::Reading));
        assert_eq!(tap(58.0, 158.0), (Wish::Redraw, Page::Main));
        assert_eq!(tap(1207.0, 158.0).0, Wish::Close);
        assert!(!settings.upper_goes_back);
    }
}
