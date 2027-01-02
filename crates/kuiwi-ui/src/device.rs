//! What the screens need from the machine they run on.

use std::{path::PathBuf, rc::Rc, sync::Arc};

use anyhow::Result;
use kuiwi_book::{Family, Page, PageStyle};
use kuiwi_dict::Dictionaries;

use crate::{Reader, catalog, web};
use crate::state::{BookState, CloudDrive, Settings};

/// One book in the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BookInfo {
    pub path: PathBuf,
    /// Of the file, in bytes.
    pub size: u64,
    /// Only the file's name is known until the book has been looked into.
    pub known: bool,
    pub title: String,
    pub author: String,
    pub published: String,
    pub description: String,
    /// The series it says it is in, or nothing, and its number there in hundredths, or 0.
    pub series: String,
    pub number: u32,
    /// Two letters, when the book says it and Kuiwi knows it.
    pub language: String,
    /// Plain text rather than a published book.
    pub document: bool,
    /// A dictionary for a Kindle, which the library leaves out.
    pub dictionary: bool,
    /// Seconds since 1970, or 0 for never.
    pub added: u64,
    pub opened: u64,
    pub percent: usize,
    pub finished: bool,
    /// It took long to open the last time.
    pub slow: bool,
    /// Its cover or details were chosen by the reader, and the book's own can come back.
    pub updated: bool,
}

impl BookInfo {
    /// What kind of file it is, such as "EPUB".
    pub fn format(&self) -> String {
        self.path.extension().unwrap_or_default().to_string_lossy().to_uppercase()
    }

    /// Not started, or to be started over.
    pub fn is_new(&self) -> bool {
        self.percent == 0
    }

    pub fn year(&self) -> Option<&str> {
        self.published.get(..4).filter(|year| year.bytes().all(|b| b.is_ascii_digit()) && *year != "0101")
    }
}

/// What was found about a book. Empty where there is nothing to say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub source: String,
    pub title: String,
    pub author: String,
    pub published: String,
    pub description: String,
    /// A picture file.
    pub cover: Option<Vec<u8>>,
}

/// Steps of each light, or nothing on a Kindle without it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lights {
    pub brightness: Option<u8>,
    /// Whether the brightness follows the light in the room, on readers with a sensor.
    pub auto: Option<bool>,
    pub warmth: Option<u8>,
}

impl Lights {
    /// Someone who chooses a brightness wants it to stay.
    pub fn at(self, brightness: u8) -> Self {
        Self { brightness: Some(brightness), auto: self.auto.map(|_| false), ..self }
    }
}

/// The top step of either light.
pub const BRIGHTEST: u8 = 24;

/// The date and time where the reader is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub year: i32,
    /// From 1.
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Hour,
    TenMinutes,
    Minute,
    /// Between morning and afternoon.
    Half,
    Month,
    Day,
    Year,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl Clock {
    /// "9:41 PM", or "21:41".
    pub fn time(&self, whole_day: bool) -> String {
        if whole_day {
            return format!("{:02}:{:02}", self.hour, self.minute);
        }
        let half = if self.hour < 12 { "AM" } else { "PM" };
        format!("{}:{:02} {half}", (self.hour + 11) % 12 + 1, self.minute)
    }

    pub fn month_name(&self) -> &'static str {
        MONTHS[(self.month.clamp(1, 12) - 1) as usize]
    }

    pub fn date(&self) -> String {
        format!("{} {}, {}", self.month_name(), self.day, self.year)
    }

    /// Minutes since midnight.
    pub fn minutes(&self) -> u32 {
        self.hour * 60 + self.minute
    }

    fn days(&self) -> u32 {
        let leap = self.year % 4 == 0 && (self.year % 100 != 0 || self.year % 400 == 0);
        match self.month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    pub fn days_ago(mut self, days: u32) -> Self {
        for _ in 0..days {
            if self.day > 1 {
                self.day -= 1;
                continue;
            }
            (self.year, self.month) = if self.month > 1 { (self.year, self.month - 1) } else { (self.year - 1, 12) };
            self.day = self.days();
        }
        self
    }

    /// One step up or down. Each part goes round without changing the others.
    pub fn adjust(mut self, part: Part, up: bool) -> Self {
        let round = |now: u32, step: u32, from: u32, count: u32| from + (now - from + if up { step } else { count - step }) % count;
        match part {
            Part::Hour => self.hour = round(self.hour, 1, 0, 24),
            Part::Half => self.hour = (self.hour + 12) % 24,
            Part::TenMinutes => self.minute = round(self.minute, 10, 0, 60),
            Part::Minute => self.minute = self.minute / 10 * 10 + round(self.minute % 10, 1, 0, 10),
            Part::Month => self.month = round(self.month, 1, 1, 12),
            Part::Day => self.day = round(self.day, 1, 1, self.days()),
            Part::Year => self.year = (self.year + if up { 1 } else { -1 }).clamp(2020, 2099),
        }
        self.day = self.day.min(self.days());
        self
    }
}

impl Status {
    /// Whether there is enough charge to update without asking about it.
    pub(crate) fn can_update(&self) -> bool {
        self.battery > 50
    }

    pub(crate) fn can_share_drive(&self) -> bool {
        self.unkindle && self.mass_storage && !self.mtp && !self.ssh_cable
    }
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub brand: Brand,
    pub clock: Clock,
    /// The clock in words, as the settings ask for it.
    pub time: String,
    pub battery: u8,
    pub cover_battery: Option<u8>,
    pub charging: bool,
    /// How warm the battery is, in degrees Celsius, where it says so.
    pub warmth_of_battery: Option<i16>,
    /// Whether that is too warm. Only what draws the screen is told.
    pub hot: bool,
    /// Whether a cable is in, which may lead to a computer. It is there even when the battery is full.
    pub plugged: bool,
    /// Whether others may look at the books here.
    pub shared: bool,
    /// Whether SSH is on, where there is something to turn it on with.
    pub ssh: Option<bool>,
    /// A cable makes a network for it, instead of a drive.
    pub ssh_cable: bool,
    /// The platform has a disk export backend, independent of the selected mode.
    pub mass_storage: bool,
    /// The firmware uses file transfers instead of exporting a disk.
    pub mtp: bool,
    /// Unkindle runs Kuiwi, and keeps other software from the network.
    pub unkindle: bool,
    pub airplane: bool,
    /// Whether there is a network to search online with.
    pub online: bool,
    pub lights: Lights,
    /// Whether there are page buttons.
    pub buttons: bool,
    /// Whether the picture is upside down, where there is a motion sensor to turn it.
    pub flipped: Option<bool>,
    /// Bytes free for books, and in all.
    pub storage: Option<(u64, u64)>,
    /// Whether there is a web browser.
    pub has_web: bool,
    /// Kuiwi on a web page, where some things can only be seen to exist.
    pub demo: bool,
}

/// A Wi-Fi network in reach, or a saved one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Network {
    pub name: String,
    /// Up to 3.
    pub strength: u8,
    pub secured: bool,
    pub saved: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Link {
    #[default]
    None,
    Connecting(String),
    Connected { name: String, address: String },
    /// Why is a sentence.
    Failed { name: String, why: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Radio {
    #[default]
    Off,
    Changing,
    On,
}

/// Something with Bluetooth.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub paired: bool,
    pub link: Radio,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bluetooth {
    pub on: bool,
    pub searching: bool,
    pub devices: Vec<Device>,
    /// A problem, or a code to type on the other device.
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wireless {
    pub airplane: bool,
    pub networks: Vec<Network>,
    pub scanning: bool,
    pub link: Link,
    /// Nothing on a Kindle without it.
    pub bluetooth: Option<Bluetooth>,
}

/// Calibre's wireless connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Calibre {
    #[default]
    Off,
    Looking,
    Connected {
        /// Of its computer.
        name: String,
        /// Books it has sent.
        received: usize,
        /// The title of a book on its way.
        now: Option<String>,
    },
    Failed(String),
}

/// Taking in files from a phone or a computer on the same network.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Receiving {
    #[default]
    Off,
    On {
        /// Where to send them, as a web address.
        address: String,
        /// Files that are here, the oldest first.
        received: Vec<Arrival>,
        /// The name of one that is on its way, and how much of it is here, in percent.
        now: Option<(String, u8)>,
    },
    Failed(String),
}

/// A file that someone sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    /// The title of a book, or the name of the file.
    pub name: String,
    pub author: String,
    /// Nothing for a book.
    pub kind: Option<ExtraKind>,
    /// A backup of the kiwi, and nothing else.
    pub is_kiwi: bool,
}

impl Arrival {
    /// Whose it is, and where it can be found now.
    pub fn about(&self) -> String {
        match self.kind {
            _ if self.is_kiwi => "Open Settings, Kiwi, Back up Kiwi to let him in".into(),
            None if self.author.is_empty() => "In your library".into(),
            None => format!("{} · In your library", self.author),
            Some(ExtraKind::Font) => "Added to your fonts".into(),
            Some(ExtraKind::Dictionary) => "Added to your dictionaries".into(),
        }
    }
}

/// How getting a newer Kuiwi is going.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Update {
    /// It has not looked.
    #[default]
    Unknown,
    Looking,
    /// There is nothing newer.
    Latest,
    Newer { version: String, size: u64, notes: Vec<String> },
    /// In percent.
    Getting(u8),
    /// It is here, and this much of it is in place.
    Unpacking(u8),
    /// All is ready, and only starting again is left.
    Restart,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExtraKind {
    Font,
    Dictionary,
}

/// A font or a dictionary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extra {
    pub kind: ExtraKind,
    pub name: String,
    /// Added by the reader. The others came with Kuiwi.
    pub added: bool,
    /// Whether it cannot be deleted.
    pub kept: bool,
    /// It belongs to the maker's software, so it can only be hidden.
    pub stock: bool,
}

/// A font or a dictionary that can be downloaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub kind: ExtraKind,
    pub name: String,
    /// The list it is in, such as a language. Without one it is suggested to everyone.
    pub group: String,
    /// What it is called in that list.
    pub title: String,
    /// A little more about it, such as how many words it has.
    pub about: String,
    /// For a font, its name as an outline in that font. See `Canvas::written`.
    pub look: Arc<str>,
    /// In bytes. Nothing for what is on the device, and only hidden.
    pub size: u64,
    pub state: Fetch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fetch {
    #[default]
    Ready,
    /// For another one to end.
    Waiting,
    /// In percent.
    Getting(u8),
    Here,
    Failed,
}

/// Who made the device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brand {
    #[default]
    Kindle,
    Kobo,
}

impl Brand {
    pub fn name(self) -> &'static str {
        match self {
            Brand::Kindle => "Kindle",
            Brand::Kobo => "Kobo",
        }
    }

    pub fn maker(self) -> &'static str {
        match self {
            Brand::Kindle => "Amazon",
            Brand::Kobo => "Kobo",
        }
    }

    /// What leads to the maker's own interface. A Kindle does not restart for it, as Amazon's software would be online for a while.
    pub fn to_stock(self) -> &'static str {
        match self {
            Brand::Kindle => "Switch to Amazon’s software",
            Brand::Kobo => "Restart into Kobo’s software",
        }
    }

    /// What a computer calls the drive.
    pub fn drive(self) -> &'static str {
        match self {
            Brand::Kindle => "Kindle",
            Brand::Kobo => "KOBOeReader",
        }
    }
}

/// What Unkindle keeps from the network, and what it does not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blocked {
    /// Where none of the maker's software has to run: those of its programs that do anyway. There is no firewall then.
    pub running: Option<Vec<String>>,
    /// Other software cannot send anything.
    pub offline: bool,
    /// Packets that were stopped since the device started, and how many of them were only looking up addresses.
    pub stopped: u64,
    pub lookups: u64,
    /// What Kuiwi has sent, in bytes.
    pub sent: u64,
    /// Others cannot connect to the device, other than to what Kuiwi opens for a while.
    pub closed: bool,
    pub six: Six,
    /// Programs of Amazon's that were stopped.
    pub programs: Vec<String>,
}

/// How a book on its way to a drive in the cloud is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upload {
    /// Others come first.
    Waiting,
    Percent(u8),
    Done,
    /// One of the same name was there already.
    There,
    Failed(String),
}

/// Where another device left off in a book.
#[derive(Clone, Debug, PartialEq)]
pub struct Elsewhere {
    pub device: String,
    /// Of the pages, from 0 to 1.
    pub share: f32,
    /// How much of the text came before that page, from those that say so.
    pub begin: Option<f32>,
    /// Exactly where, if that is known for the same file.
    pub place: Option<String>,
    /// In seconds since 1970.
    pub when: u64,
}

/// Keeping places in books the same on all devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Syncing {
    Transferring,
    Off { server: String, failed: Option<String> },
    /// Signing in.
    Busy,
    On { name: String, failed: Option<String> },
}

impl Default for Syncing {
    fn default() -> Self {
        Self::Off { server: String::new(), failed: None }
    }
}

/// What two readers of one person can have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Share {
    Books,
    Progress,
    Fonts,
    Dictionaries,
    Reading,
    SignIns,
    Kiwi,
}

impl Share {
    pub const ALL: [Self; 7] = [Self::Books, Self::Progress, Self::Fonts, Self::Dictionaries, Self::Reading, Self::SignIns, Self::Kiwi];

    pub fn name(self) -> &'static str {
        match self {
            Self::Books => "Books",
            Self::Progress => "Places and highlights",
            Self::Fonts => "Fonts",
            Self::Dictionaries => "Dictionaries",
            Self::Reading => "Reading settings",
            Self::SignIns => "Sign-ins",
            Self::Kiwi => "Kiwi",
        }
    }

    /// The rest is nobody else's business.
    pub fn is_for_everyone(self) -> bool {
        self == Self::Books
    }
}

/// A book on another reader.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnOffer {
    pub title: String,
    pub author: String,
    /// In bytes.
    pub size: u64,
    /// Whether it comes along unless someone says otherwise.
    pub ticked: bool,
}

/// Whose kiwi stays when two meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stays {
    Own,
    Other,
    Both,
}

/// Another reader with Kuiwi, and what the two are up to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Twin {
    #[default]
    Off,
    Looking,
    /// Both show a sentence, and someone says whether it is the same.
    Compare { name: String, sentence: String, agreed: bool },
    /// For someone at the other one.
    Waiting { name: String },
    /// Each has a kiwi of its own, in short.
    Kiwis { name: String, own: String, other: String },
    /// Books that only the other one has, and how many bytes there is room for.
    Pick { name: String, books: Vec<OnOffer>, room: u64 },
    /// `left` is in minutes, once that is known.
    Working { name: String, what: String, percent: u8, left: Option<u32> },
    /// What came of it: each in a few words, and more about it or nothing.
    Done { lines: Vec<(String, String)> },
    Failed(String),
}

/// A backup of the kiwi that is on the drive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptKiwi {
    /// In words.
    pub day: String,
    /// How many books were finished by then.
    pub books: usize,
}

/// The ways an e-ink screen can redraw, from the fastest to the cleanest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Refresh {
    Quick,
    #[default]
    Quiet,
    Page,
    Flash,
}

/// A book that someone has read or is reading, which may be gone by now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    pub title: String,
    pub author: String,
    /// In words.
    pub when: String,
}

/// The newer kind of address, which is a way around rules that are only for the older kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Six {
    #[default]
    Off,
    Blocked,
    Open,
}

pub trait Host {
    fn status(&self) -> Status;
    fn set_lights(&mut self, lights: Lights);
    fn set_airplane(&mut self, on: bool);
    /// Whether something that nobody may be looking at needs Wi-Fi, such as a download.
    fn needs_wifi(&self) -> bool {
        false
    }

    /// How Wi-Fi and Bluetooth are doing. Asked often while their settings are open, so it must be quick.
    fn wireless(&mut self) -> Wireless;
    fn scan(&mut self);
    /// Without a password, the network is open or saved.
    fn join(&mut self, name: &str, password: Option<&str>);
    fn forget_network(&mut self, name: &str);
    fn set_bluetooth(&mut self, on: bool);
    fn search_devices(&mut self);
    /// Connects a device, pairing with it first if need be, or disconnects it.
    fn link_device(&mut self, id: &str, on: bool);
    fn forget_device(&mut self, id: &str);

    fn set_clock(&mut self, clock: Clock) -> Result<()>;

    fn calibre(&self) -> Calibre;
    fn connect_calibre(&mut self, on: bool);

    fn receiving(&self) -> Receiving;
    fn receive(&mut self, on: bool);

    /// How it goes with another reader.
    fn twin(&self) -> Twin {
        Twin::Off
    }
    /// Looks for another reader of the same person, to have these in common, or without any for someone else's.
    fn start_twin(&mut self, _settings: &Settings, _shares: Option<&[Share]>) {}
    fn stop_twin(&mut self) {}
    /// Lets others look at the books here for a while, or no longer.
    fn let_browse(&mut self, _settings: &Settings, _on: bool) {}
    /// How it goes with them, while that is on.
    fn guest(&self) -> Option<Twin> {
        None
    }
    /// Lets one in, or not.
    fn answer_guest(&mut self, _yes: bool) {}
    /// Both show the same sentence.
    fn agree_twin(&mut self) {}
    fn choose_kiwi(&mut self, _stays: Stays) {}
    /// Takes these of the books on offer.
    fn pick_twin(&mut self, _books: Vec<usize>) {}
    /// What the settings are from now on, when the other reader has changed something here.
    fn follow_twin(&mut self, _settings: &Settings) -> Option<Result<Settings>> {
        None
    }

    /// Nothing where Kuiwi cannot update itself.
    fn update(&self) -> Option<Update>;
    fn look_for_update(&mut self);
    fn get_update(&mut self);

    /// Whether the program that loads web pages is here.
    fn has_web(&self) -> bool;
    /// Asks it for something, starting it if need be.
    fn ask_web(&mut self, ask: &web::Ask) -> Result<()>;
    /// The next thing it has said since.
    fn web_news(&mut self) -> Option<web::News>;
    /// Ends it at once, whatever it is doing.
    fn stop_web(&mut self);

    /// Asks for lists of books, covers and books. Nothing happens where there is no network.
    fn ask_catalog(&mut self, _ask: catalog::Ask) {}
    fn catalog_news(&mut self) -> Option<catalog::News> {
        None
    }
    fn stop_catalog(&mut self) {}

    /// Sends a copy of a book to someone's drive.
    fn upload(&mut self, _book: &BookInfo, _drive: &CloudDrive) {}
    /// What came of that, if it was asked for.
    fn uploaded(&self, _book: &BookInfo, _drive: &CloudDrive) -> Option<Upload> {
        None
    }

    /// Fonts to read in, and dictionaries, as they were when `books` was last called.
    fn families(&self) -> Vec<Family>;
    fn dictionaries(&self) -> Rc<Dictionaries>;
    fn extras(&self) -> Vec<Extra>;
    fn delete_extra(&mut self, extra: &Extra) -> Result<()>;

    // Only where the status says there is Unkindle.
    /// Writes what may help with a problem to a file on the drive. Returns its name.
    fn save_report(&mut self) -> Result<String> {
        Ok(String::new())
    }
    fn blocked(&self) -> Blocked {
        Blocked::default()
    }

    // Only where the status says there is SSH.
    fn start_ssh(&mut self) -> Result<()> {
        Ok(())
    }
    fn stop_ssh(&mut self) {}
    fn start_ssh_cable(&mut self) -> Result<()> {
        Ok(())
    }
    /// Where to reach it, and the password.
    fn ssh_login(&self) -> Option<(String, String)> {
        None
    }

    fn offered(&self) -> Vec<Offered> {
        Vec::new()
    }
    fn fetch(&mut self, _kind: ExtraKind, _name: &str) {}
    /// What came of the folder to drop anything into, in words. Only once.
    fn sorted(&mut self) -> Option<String> {
        None
    }
    /// Whether something has been downloaded since this was last asked.
    fn has_fetched(&mut self) -> bool {
        false
    }

    /// The screen as it was with a book's page on it at `place`, if that is where the book will open and nothing about how
    /// pages look has changed. It is shown while the book itself is opened.
    fn kept_page(&mut self, _book: &BookInfo, _settings: &Settings) -> Option<Page> {
        None
    }
    fn keep_page(&mut self, _book: &BookInfo, _settings: &Settings, _place: Option<&str>, _page: &Page) -> Result<()> {
        Ok(())
    }

    /// Whether there may be new books, fonts or dictionaries. Asked every few seconds in the library.
    fn has_news(&mut self) -> bool;

    /// Every book there is now. Quick, so books that are new are not looked into yet.
    fn books(&mut self) -> Vec<BookInfo>;
    /// Looks into a book for its title and author.
    fn look_into(&mut self, book: &BookInfo) -> BookInfo;
    /// The size is in pixels.
    fn cover(&mut self, book: &BookInfo, width: u32, height: u32) -> Option<Page>;
    /// Gets the covers of these books ready for when they are asked for, in this order and without anyone having to wait.
    fn prepare_covers(&mut self, _books: &[&BookInfo], _width: u32, _height: u32) {}
    /// Starts looking for covers inside the book, or for covers and details online. Ends any search before it.
    fn find_details(&mut self, book: &BookInfo, online: bool);
    /// What was found, once the search is over.
    fn found_details(&mut self) -> Option<Result<Vec<Offer>>>;
    /// Gives a book whatever is not empty, or its own cover and details back. The file stays as it is.
    fn change_details(&mut self, book: &BookInfo, new: Option<&Offer>) -> Result<()>;

    fn open(&mut self, book: &BookInfo, settings: &Settings, again: bool) -> Result<Reader>;
    /// Keeps where the pages of a book begin and end in this style, as counting them can take minutes.
    fn keep_count(&mut self, _book: &BookInfo, _style: &PageStyle, _count: &[u8]) -> Result<()> {
        Ok(())
    }
    /// What `keep_count` got for this style.
    fn count(&mut self, _book: &BookInfo, _style: &PageStyle) -> Option<Vec<u8>> {
        None
    }
    fn delete(&mut self, book: &BookInfo) -> Result<()>;
    fn set_finished(&mut self, book: &BookInfo, finished: bool) -> Result<()>;

    fn syncing(&self) -> Syncing {
        Syncing::default()
    }
    /// With a name and a password that someone has already, or new ones.
    fn sync_sign_in(&mut self, _name: &str, _password: &str, _is_new: bool) {}
    fn sync_sign_out(&mut self) {}
    fn transfer_kiwi(&mut self, _send: Option<crate::burrow::Burrow>) -> Result<()> {
        anyhow::bail!("Kiwi transfer is unavailable")
    }
    /// A verified send, or a downloaded copy awaiting confirmation.
    fn transferred_kiwi(&mut self) -> Option<Result<Option<KeptKiwi>>> {
        None
    }
    fn accept_kiwi(&mut self) -> Result<crate::burrow::Burrow> {
        anyhow::bail!("There is no Kiwi copy to accept")
    }
    fn discard_kiwi(&mut self) {}
    fn set_sync_server(&mut self, _address: &str) {}
    /// Someone stops reading a book there. The device is this one.
    fn left_off(&mut self, _book: &BookInfo, _here: Elsewhere) {}
    /// Sends what could not be sent then. Asked often.
    fn follow_sync(&mut self) {}
    /// Looks where a book was left on other devices, and later what came of it.
    fn ask_elsewhere(&mut self, _book: &BookInfo) {}
    fn elsewhere(&mut self) -> Option<(PathBuf, Elsewhere)> {
        None
    }

    /// What was read, what is being read first and then the latest.
    fn history(&mut self) -> Vec<Past> {
        Vec::new()
    }
    /// How much was read since the kiwi moved in.
    fn tally(&mut self) -> crate::burrow::Tally {
        crate::burrow::Tally::default()
    }
    /// One of the kiwi's earned books, if the file is still here.
    fn kiwi_book<'a>(&self, _books: &'a [BookInfo], _index: usize) -> Option<&'a BookInfo> {
        None
    }
    /// Takes one of those off the list.
    fn forget_past(&mut self, _n: usize) {}
    /// Saves the list as a file for other services. Returns its name on the drive.
    fn export_history(&mut self) -> Result<String> {
        Ok(String::new())
    }

    /// The backup of the kiwi on the drive, if there is one.
    fn kept_kiwi(&mut self) -> Option<KeptKiwi> {
        None
    }
    /// Saves the kiwi and what was read as a file. Returns its name on the drive.
    fn keep_kiwi(&mut self) -> Result<String> {
        Ok(String::new())
    }
    /// Adds what was read by then to the list, and returns the kiwi's burrow from that file.
    fn bring_kiwi(&mut self) -> Result<crate::burrow::Burrow> {
        Ok(crate::burrow::Burrow::default())
    }

    /// Saves someone's notes as a file they can take with them. Returns where it is, in words.
    fn export(&mut self, title: &str, text: &str) -> Result<String>;

    fn save_settings(&mut self, settings: &Settings) -> Result<()>;
    fn save_book(&mut self, book: &BookInfo, state: &BookState) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::{Clock, Part};

    #[test]
    fn the_clock_reads_and_turns_like_a_clock() {
        let midnight = Clock { year: 2028, month: 1, day: 31, hour: 0, minute: 5 };
        assert_eq!((midnight.time(false).as_str(), midnight.time(true).as_str()), ("12:05 AM", "00:05"));
        assert_eq!(midnight.adjust(Part::Half, true).time(false), "12:05 PM");
        assert_eq!(midnight.adjust(Part::Hour, false).time(false), "11:05 PM");
        assert_eq!(midnight.adjust(Part::Minute, false).minute, 4);
        assert_eq!(midnight.adjust(Part::TenMinutes, false).minute, 55);
        assert_eq!(midnight.adjust(Part::Month, true).date(), "Feb 29, 2028", "2028 is a leap year");
        assert_eq!(midnight.adjust(Part::Month, false).date(), "Dec 31, 2028");
        assert_eq!(midnight.adjust(Part::Day, true).day, 1);
    }
}
