//! What Kuiwi remembers.

use std::collections::BTreeMap;

use kuiwi_book::{FINE_SIZES, FONT_SIZES, Margins, PageStyle, Spacing, fine_step, from_fine_step};
use serde::{Deserialize, Serialize};

/// How pages look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub size: usize,
    /// How far that is from what is wanted, in finer steps.
    pub nudge: i8,
    pub bold: usize,
    pub margins: Margins,
    pub spacing: Spacing,
    pub justify: bool,
    pub hyphenate: bool,
    pub family: String,
    /// The rest is for books with pages that are fixed.
    pub trim: bool,
    pub dark: usize,
}

impl Default for Look {
    fn default() -> Self {
        Self { size: 3, nudge: 0, bold: 0, margins: Margins::Narrow, spacing: Spacing::Normal, justify: true, hyphenate: true, family: "Libron".into(), trim: true, dark: 0 }
    }
}

impl Look {
    /// Which size this is, and how many there are, with more to choose from or not.
    pub fn step(&self, fine: bool) -> (usize, usize) {
        if fine { (fine_step(self.size, self.nudge), FINE_SIZES) } else { (self.size, FONT_SIZES.len()) }
    }

    pub fn set_step(&mut self, step: usize, fine: bool) {
        (self.size, self.nudge) = if fine { from_fine_step(step) } else { (step.clamp(1, FONT_SIZES.len()), 0) };
    }

    pub fn apply(&self, style: &mut PageStyle) {
        (style.size, style.nudge) = (self.size, self.nudge);
        style.bold = self.bold;
        style.margins = self.margins;
        style.spacing = self.spacing;
        style.justify = self.justify;
        style.hyphenate = self.hyphenate;
        style.family.clone_from(&self.family);
        (style.trim, style.dark) = (self.trim, self.dark);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub size: usize,
    #[serde(default)]
    pub nudge: i8,
    pub margins: Margins,
    pub spacing: Spacing,
    /// Built-in themes leave these as they are.
    #[serde(default)]
    pub bold: Option<usize>,
    pub justify: Option<bool>,
    pub family: Option<String>,
    /// Saved by the reader, so it can be renamed and deleted.
    pub own: bool,
    pub shown: bool,
}

impl Theme {
    fn built_in(name: &str, size: usize, spacing: Spacing, shown: bool) -> Self {
        Self { name: name.into(), size, nudge: 0, margins: Margins::Narrow, spacing, bold: None, justify: None, family: None, own: false, shown }
    }

    pub fn save(name: String, look: &Look) -> Self {
        Self {
            name,
            size: look.size,
            nudge: look.nudge,
            margins: look.margins,
            spacing: look.spacing,
            bold: Some(look.bold),
            justify: Some(look.justify),
            family: Some(look.family.clone()),
            own: true,
            shown: true,
        }
    }

    pub fn apply(&self, look: &mut Look) {
        (look.size, look.nudge) = (self.size, self.nudge);
        look.margins = self.margins;
        look.spacing = self.spacing;
        if let Some(bold) = self.bold {
            look.bold = bold;
        }
        if let Some(justify) = self.justify {
            look.justify = justify;
        }
        if let Some(family) = &self.family {
            look.family.clone_from(family);
        }
    }

    pub fn matches(&self, look: &Look) -> bool {
        let mut same = look.clone();
        self.apply(&mut same);
        same == *look
    }
}

/// What the bottom left corner shows while reading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Progress {
    #[default]
    Page,
    TimeInChapter,
    TimeInBook,
    Nothing,
}

/// Up to 1.1 this was a switch, for every page or not.
fn flashes<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Switch(bool),
        Every(u32),
    }
    Ok(match Either::deserialize(from)? {
        Either::Switch(true) => 1,
        Either::Switch(false) => 12,
        Either::Every(pages) => pages,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsbTransfer {
    #[default]
    Automatic,
    MassStorage,
    Mtp,
    ChargeOnly,
}

impl UsbTransfer {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::MassStorage => "USB mass storage",
            Self::Mtp => "MTP",
            Self::ChargeOnly => "Charge only",
        }
    }

    pub(crate) fn allows_drive(self) -> bool {
        matches!(self, Self::Automatic | Self::MassStorage)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    pub progress: Progress,
    /// Measure how fast someone reads, and show how long is left. See `times`.
    pub reading_speed: bool,
    pub clock: bool,
    pub themes: Vec<Theme>,
    pub landscape: bool,
    /// Whether the picture stays upside down or upright, however the device is held. Nothing where it turns along.
    pub rotation_lock: Option<bool>,
    /// Offer more sizes of letters, closer together.
    pub fine_sizes: bool,
    /// White on black.
    pub dark: bool,
    /// Show what a book is about when it is first opened.
    pub about: bool,
    /// Offer choices after selecting several words, instead of highlighting them at once.
    pub annotation_menu: bool,
    /// Highlights, notes and bookmarks. Nothing where nobody has decided, which is up to whether there are any. See `marks`.
    pub marks: Option<bool>,
    /// The upper page button goes back and the lower one forward, or the other way around.
    pub upper_goes_back: bool,
    /// After how many pages the screen flashes, which clears away traces of earlier ones. 0 is only at new chapters.
    #[serde(alias = "full_refresh", deserialize_with = "flashes")]
    pub flash_every: u32,
    /// While asleep, show the cover of the book being read.
    pub cover_when_asleep: bool,
    /// Minutes without a touch.
    pub sleep_after: u32,
    /// Minutes in which nothing used Wi-Fi, or nothing for never. With 0, airplane mode is always on.
    pub airplane_after: Option<u32>,
    pub usb_transfer: UsbTransfer,
    pub searches: Vec<String>,
    pub shelf: Shelf,
    /// Hours up to 24, instead of AM and PM.
    pub whole_day_clock: bool,
    /// Ask a time server once a day. Only for those who want that.
    pub auto_time: bool,
    /// One of `ZONES`, or else what the device itself uses.
    pub zone: Option<String>,
    pub night: Night,
    /// The dictionary to ask first for books in each language, by name.
    pub dictionaries: BTreeMap<String, String>,
    pub updates: Updates,
    pub web: Web,
    pub gutenberg: Gutenberg,
    pub own_calibre: OwnCalibre,
    pub cloud: Cloud,
    pub server: BookServer,
    pub nearby: Nearby,
    pub burrow: crate::burrow::Burrow,
    /// Show the kiwi, for those who like company.
    pub kiwi: bool,
    /// What someone's two readers have in common. Only books, until they choose more.
    pub shared: Vec<crate::Share>,
}

impl Settings {
    /// Whether airplane mode stays on, whatever happens.
    pub fn is_always_offline(&self) -> bool {
        self.airplane_after == Some(0)
    }

    /// Whether people can highlight words and bookmark pages, and see where they have. Many never do, or only by accident.
    pub fn marks(&self) -> bool {
        self.marks.unwrap_or(false)
    }

    /// Whether to show how long is left. Up to 1.1 that was always on, so someone who has it in the corner of the page keeps it.
    pub fn times(&self) -> bool {
        self.reading_speed || matches!(self.progress, Progress::TimeInChapter | Progress::TimeInBook)
    }

    pub fn set_times(&mut self, on: bool) {
        self.reading_speed = on;
        if !on && self.times() {
            self.progress = Progress::Page;
        }
    }
}

/// Time zones to choose from, by a city people know, and by the name computers use.
pub const ZONES: [(&str, &str); 48] = [
    ("Honolulu", "Pacific/Honolulu"),
    ("Anchorage", "America/Anchorage"),
    ("Los Angeles", "America/Los_Angeles"),
    ("Vancouver", "America/Vancouver"),
    ("Phoenix", "America/Phoenix"),
    ("Denver", "America/Denver"),
    ("Chicago", "America/Chicago"),
    ("Mexico City", "America/Mexico_City"),
    ("New York", "America/New_York"),
    ("Toronto", "America/Toronto"),
    ("Bogotá", "America/Bogota"),
    ("Halifax", "America/Halifax"),
    ("Santiago", "America/Santiago"),
    ("St. John’s", "America/St_Johns"),
    ("São Paulo", "America/Sao_Paulo"),
    ("Buenos Aires", "America/Argentina/Buenos_Aires"),
    ("Azores", "Atlantic/Azores"),
    ("Reykjavík", "Atlantic/Reykjavik"),
    ("London", "Europe/London"),
    ("Dublin", "Europe/Dublin"),
    ("Lisbon", "Europe/Lisbon"),
    ("Berlin", "Europe/Berlin"),
    ("Madrid", "Europe/Madrid"),
    ("Paris", "Europe/Paris"),
    ("Rome", "Europe/Rome"),
    ("Stockholm", "Europe/Stockholm"),
    ("Lagos", "Africa/Lagos"),
    ("Athens", "Europe/Athens"),
    ("Cairo", "Africa/Cairo"),
    ("Helsinki", "Europe/Helsinki"),
    ("Johannesburg", "Africa/Johannesburg"),
    ("Kyiv", "Europe/Kyiv"),
    ("Istanbul", "Europe/Istanbul"),
    ("Moscow", "Europe/Moscow"),
    ("Nairobi", "Africa/Nairobi"),
    ("Dubai", "Asia/Dubai"),
    ("Karachi", "Asia/Karachi"),
    ("Delhi", "Asia/Kolkata"),
    ("Dhaka", "Asia/Dhaka"),
    ("Bangkok", "Asia/Bangkok"),
    ("Jakarta", "Asia/Jakarta"),
    ("Beijing", "Asia/Shanghai"),
    ("Singapore", "Asia/Singapore"),
    ("Perth", "Australia/Perth"),
    ("Tokyo", "Asia/Tokyo"),
    ("Adelaide", "Australia/Adelaide"),
    ("Sydney", "Australia/Sydney"),
    ("Auckland", "Pacific/Auckland"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeSort {
    #[default]
    Popular,
    Newest,
    Title,
    Random,
}

/// Which books of Project Gutenberg to show.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gutenberg {
    pub sort: FreeSort,
    /// As in "en".
    pub language: Option<String>,
    pub subject: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalibreSort {
    Recent,
    Title,
    Author,
    Series,
    Published,
}

/// Which books of someone's own Calibre to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnCalibre {
    /// Only when it was typed.
    pub address: String,
    /// For signing in, where Calibre asks for that.
    pub name: String,
    pub password: String,
    pub sort: CalibreSort,
    pub descending: bool,
    /// Leave out books that are here already.
    pub missing: bool,
    /// One of several libraries.
    pub library: Option<String>,
}

impl Default for OwnCalibre {
    fn default() -> Self {
        Self { address: String::new(), name: String::new(), password: String::new(), sort: CalibreSort::Recent, descending: true, missing: false, library: None }
    }
}

/// Someone's own place in the cloud, which has to speak WebDAV.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudDrive {
    /// Whole, with `https`.
    pub address: String,
    pub name: String,
    pub password: String,
}

impl CloudDrive {
    const NAMELESS: &str = "your cloud drive";

    pub fn is_known(&self) -> bool {
        !self.address.is_empty()
    }

    /// What people call it.
    pub fn title(&self) -> String {
        let rest = self.address.split_once("://").map_or(self.address.as_str(), |(_, rest)| rest);
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.split(':').next().unwrap_or_default().to_lowercase();
        // Nobody thinks of it as a number.
        if host.parse::<std::net::Ipv4Addr>().is_ok() {
            return Self::NAMELESS.into();
        }
        if path.contains("remote.php") || host.starts_with("nextcloud.") { "Nextcloud".into() } else { host }
    }
}

/// Someone's own server with a catalogue in OPDS.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookServer {
    pub at: CloudDrive,
    /// Leave out books that are here already.
    pub missing: bool,
}

impl BookServer {
    /// What people call it.
    pub fn title(&self) -> String {
        let title = self.at.title();
        if title == CloudDrive::NAMELESS { "your book server".into() } else { title }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloudSort {
    Recent,
    Title,
    Author,
    Size,
}

/// Which books of another reader to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Nearby {
    pub sort: CloudSort,
    pub descending: bool,
    /// Leave out books that are here already.
    pub missing: bool,
}

impl Default for Nearby {
    fn default() -> Self {
        Self { sort: CloudSort::Recent, descending: true, missing: false }
    }
}

/// Which books of that drive to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cloud {
    pub drive: CloudDrive,
    pub sort: CloudSort,
    pub descending: bool,
    /// Leave out books that are here already.
    pub missing: bool,
}

impl Default for Cloud {
    fn default() -> Self {
        Self { drive: CloudDrive::default(), sort: CloudSort::Recent, descending: true, missing: false }
    }
}

/// Looking for a newer Kuiwi now and then. Times are in seconds since 1970.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Only for those who want that.
    pub check: bool,
    pub looked: u64,
    /// Nothing is said before then.
    pub quiet_until: u64,
    /// A version nobody wants to hear about.
    pub skip: String,
}

/// Something to open in the web browser.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub name: String,
    pub url: String,
}

/// How the web browser is set up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Web {
    pub pictures: bool,
    /// One of the sizes in `web::SIZES`.
    pub size: usize,
    pub bookmarks: Vec<Site>,
}

impl Default for Web {
    fn default() -> Self {
        let site = |name: &str, url: &str| Site { name: name.into(), url: url.into() };
        Self {
            pictures: true,
            size: 2,
            bookmarks: vec![
                site("Wikipedia", "https://en.wikipedia.org/"),
                site("Standard Ebooks", "https://standardebooks.org/"),
                site("Kuiwi", "https://github.com/acestronautical/kuiwi"),
                site("Unkindle", "https://github.com/acestronautical/unkindle"),
            ],
        }
    }
}

impl Web {
    /// Those there were to begin with up to 1.4 give way to the ones of today, unless someone has changed them.
    pub fn renew(&mut self) {
        // The third was only there in 1.0.
        let old = ["https://bookdrop.cc/", "https://www.gutenberg.org/", "https://standardebooks.org/ebooks", "https://en.wikipedia.org/"];
        let now: Vec<&str> = self.bookmarks.iter().map(|site| site.url.as_str()).collect();
        if now == old || now == [old[0], old[1], old[3]] {
            self.bookmarks = Self::default().bookmarks;
        }
    }
}

/// When the screen turns warm by itself. Times are in minutes since midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Night {
    pub on: bool,
    pub from: u32,
    pub to: u32,
    pub warmth: u8,
}

impl Default for Night {
    fn default() -> Self {
        Self { on: false, from: 21 * 60, to: 7 * 60, warmth: 12 }
    }
}

impl Night {
    pub fn holds(&self, minutes: u32) -> bool {
        if self.from <= self.to { (self.from..self.to).contains(&minutes) } else { minutes >= self.from || minutes < self.to }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    Title,
    Author,
    /// By series, each in the order to read it.
    Series,
    Published,
    /// By how much room it takes on the drive.
    Size,
    /// Also for an order this version does not know, so that it does not cost the other settings.
    #[default]
    #[serde(other)]
    Recent,
}

/// How books are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "KeptView")]
pub enum View {
    /// Covers.
    Grid,
    /// A cover and a few lines for each.
    List,
    /// Only words, for as many as possible.
    Compact,
}

/// Up to 1.2, it was a grid or not.
#[derive(Deserialize)]
#[serde(untagged)]
enum KeptView {
    IsGrid(bool),
    Name(String),
}

impl From<KeptView> for View {
    fn from(kept: KeptView) -> Self {
        match kept {
            KeptView::IsGrid(false) => Self::List,
            KeptView::Name(name) if name == "List" => Self::List,
            KeptView::Name(name) if name == "Compact" => Self::Compact,
            _ => Self::Grid,
        }
    }
}

/// How far a book is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Unread,
    Started,
    Read,
}

/// How the library is arranged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    #[serde(alias = "grid")]
    pub view: View,
    pub sort: Sort,
    pub descending: bool,
    /// Only books that are read this far, or any if there are none.
    pub stages: Vec<Stage>,
    /// Only these types of file, such as "EPUB", or any if there are none.
    pub types: Vec<String>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self { view: View::Grid, sort: Sort::Recent, descending: true, stages: Vec::new(), types: Vec::new() }
    }
}

const SEARCHES: usize = 6;

impl Settings {
    /// Puts a search first among the recent ones.
    pub fn remember_search(&mut self, search: &str) {
        let search = search.trim();
        self.searches.retain(|old| !old.eq_ignore_ascii_case(search));
        self.searches.insert(0, search.to_string());
        self.searches.truncate(SEARCHES);
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            look: Look::default(),
            progress: Progress::default(),
            reading_speed: false,
            clock: false,
            themes: vec![
                Theme::built_in("Compact", 2, Spacing::Tight, true),
                Theme::built_in("Standard", 4, Spacing::Normal, true),
                Theme::built_in("Large", 7, Spacing::Normal, true),
                Theme::built_in("Low Vision", 11, Spacing::Normal, false),
            ],
            landscape: false,
            rotation_lock: None,
            fine_sizes: false,
            dark: false,
            about: false,
            annotation_menu: true,
            marks: None,
            upper_goes_back: true,
            flash_every: 12,
            cover_when_asleep: true,
            sleep_after: 10,
            airplane_after: Some(30),
            usb_transfer: UsbTransfer::Automatic,
            searches: Vec::new(),
            shelf: Shelf::default(),
            whole_day_clock: false,
            auto_time: false,
            zone: None,
            night: Night::default(),
            dictionaries: BTreeMap::new(),
            web: Web::default(),
            updates: Updates::default(),
            gutenberg: Gutenberg::default(),
            own_calibre: OwnCalibre::default(),
            cloud: Cloud::default(),
            server: BookServer::default(),
            nearby: Nearby::default(),
            burrow: crate::burrow::Burrow::default(),
            kiwi: true,
            shared: vec![crate::Share::Books],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub place: String,
    /// The first words of the page.
    pub text: String,
    /// When it was made, in seconds since 1970, or 0.
    #[serde(default)]
    pub at: u64,
}

/// A page where someone stopped reading, or went somewhere else from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub place: String,
    pub at: u64,
    /// Someone went somewhere else in the book from here.
    #[serde(default)]
    pub jumped: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Highlight {
    pub start: String,
    pub end: String,
    pub text: String,
    #[serde(default)]
    pub note: String,
    /// When it was made, in seconds since 1970, or 0.
    #[serde(default)]
    pub at: u64,
}

/// Everything about one book.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookState {
    /// Where reading stopped.
    pub place: Option<String>,
    pub percent: usize,
    /// When it was last opened, in seconds since 1970, or 0.
    pub opened: u64,
    /// Read to the end, or marked as read.
    pub finished: bool,
    /// Someone was asked whether they have finished it.
    pub asked: bool,
    pub bookmarks: Vec<Bookmark>,
    pub highlights: Vec<Highlight>,
    /// The oldest first.
    pub stops: Vec<Stop>,
    pub seconds_per_page: f32,
    pub turns_seen: u32,
    /// It took long to open the last time.
    pub slow: bool,
    /// Someone chose a font for this book, although it brings its own.
    pub font_chosen: bool,
    /// The book's own fonts that it takes the place of.
    pub replaced_fonts: Vec<String>,
    /// Its pages have two columns, which are shown one at a time.
    pub columns: bool,
    /// It is read from right to left, or not. Nothing where nobody said so, and the book itself may know.
    pub backwards: Option<bool>,
    /// Where the maker's software left off. It is a place once the book has been opened.
    pub left: Option<Left>,
    /// Which parts of it someone has paged through, a bit for each. Nothing before anyone kept count.
    pub parts: Option<u64>,
    /// The same exactly, as shares of the book from and to, in order. For the kiwi, which counts pages.
    pub paged: Vec<(f32, f32)>,
}

impl BookState {
    pub fn read_again(&mut self) {
        (self.finished, self.asked) = (false, false);
        self.place = None;
        self.left = None;
        self.percent = 0;
        // Progress is per reading, but paged keeps lifetime coverage for Kiwi.
        self.parts = Some(0);
    }

    /// The parts up to here, with a share of the book.
    fn up_to(share: f32) -> u64 {
        let parts = (share.clamp(0.0, 1.0) * u64::BITS as f32) as u32;
        u64::MAX.checked_shr(u64::BITS - parts).unwrap_or(0)
    }

    /// Before anyone kept count, whoever got this far has read it.
    fn parts(&self) -> u64 {
        self.parts.unwrap_or_else(|| Self::up_to(self.percent as f32 / 100.0))
    }

    /// Counts from here on, so that going somewhere else in the book is not taken for reading up to there.
    pub fn keep_count(&mut self) {
        self.parts = Some(self.parts());
    }

    /// Someone has read what is between two shares of the book. Returns how many parts of it are new.
    pub fn read_between(&mut self, from: f32, to: f32) -> u32 {
        let whole = |share: f32| (share * u64::BITS as f32).ceil() / u64::BITS as f32;
        let before = Self::up_to(from);
        let known = self.parts();
        let parts = known | Self::up_to(whole(to)) & !before;
        self.parts = Some(parts);
        (parts & !known).count_ones()
    }

    /// Someone turns a page that lies between two shares of the book. Returns whether most of it is new to them, also when the pages
    /// were larger or smaller before.
    pub fn turn_page(&mut self, from: f32, to: f32) -> bool {
        // The ends of two pages may not quite meet.
        let gap = (to - from) / 4.0;
        let known: f32 = self.paged.iter().map(|(begin, end)| (end.min(to) - begin.max(from)).max(0.0)).sum();
        let (mut all, mut whole) = (Vec::with_capacity(self.paged.len() + 1), (from, to));
        for (begin, end) in self.paged.drain(..) {
            if end + gap < whole.0 || begin > whole.1 + gap {
                all.push((begin, end));
            } else {
                whole = (whole.0.min(begin), whole.1.max(end));
            }
        }
        all.push(whole);
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.paged = all;
        known < (to - from) / 2.0
    }

    /// Adds the pages that someone has read on another device.
    pub fn join_paged(&mut self, other: &[(f32, f32)]) {
        let mut all = [&self.paged, other].concat();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.paged.clear();
        for (from, to) in all {
            match self.paged.last_mut() {
                Some(last) if from <= last.1 => last.1 = last.1.max(to),
                _ => self.paged.push((from, to)),
            }
        }
    }

    /// Whether someone has paged through at least half of it, wherever they are now.
    pub fn is_mostly_read(&self) -> bool {
        self.parts().count_ones() >= u64::BITS / 2
    }
}

/// Where someone stopped reading in other software.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Left {
    /// Of the text, from 0 to 1.
    pub share: f32,
    /// Exactly where, for those that say so.
    #[serde(default)]
    pub link: Option<String>,
    /// The same, as Kindles count: in bytes of the text in the file.
    #[serde(default)]
    pub position: Option<u32>,
}

impl Default for BookState {
    fn default() -> Self {
        Self {
            place: None,
            percent: 0,
            opened: 0,
            finished: false,
            asked: false,
            bookmarks: Vec::new(),
            highlights: Vec::new(),
            stops: Vec::new(),
            seconds_per_page: 60.0,
            turns_seen: 0,
            slow: false,
            font_chosen: false,
            replaced_fonts: Vec::new(),
            columns: false,
            backwards: None,
            left: None,
            parts: None,
            paged: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BookState, Look, Night, Settings, Theme};

    #[test]
    fn half_a_book_has_to_be_paged_through() {
        let mut state = BookState::default();
        for page in 0..300 {
            // The start, and the end after a jump.
            if !(100..230).contains(&page) {
                state.read_between(page as f32 / 300.0, (page + 1) as f32 / 300.0);
            }
        }
        assert!(state.is_mostly_read());
        let mut jumped = BookState::default();
        jumped.read_between(0.0, 0.02);
        for pages in [100, 10_000] {
            let mut every_other = BookState::default();
            let mut turn = |page: usize| every_other.turn_page(page as f32 / pages as f32, (page + 1) as f32 / pages as f32);
            assert!((0..pages).step_by(2).all(&mut turn) && !(0..pages).step_by(2).any(&mut turn), "each once");
            assert!((1..pages).step_by(2).all(&mut turn), "what was skipped is still new, of {pages}");
            assert_eq!(every_other.paged.len(), 1);
        }
        jumped.read_between(0.99, 1.0);
        assert!(!jumped.is_mostly_read());
        assert!(BookState { percent: 60, ..BookState::default() }.is_mostly_read(), "from before anyone kept count");
        let mut short = BookState::default();
        for page in 0..3 {
            short.read_between(page as f32 / 5.0, (page + 1) as f32 / 5.0);
        }
        assert!(short.is_mostly_read());
    }

    #[test]
    fn a_night_can_pass_midnight() {
        let night = Night::default();
        let at = |hour: u32| night.holds(hour * 60);
        assert_eq!([at(20), at(21), at(0), at(6), at(7)], [false, true, true, true, false]);
        let nap = Night { from: 13 * 60, to: 14 * 60, ..night };
        assert!(nap.holds(13 * 60 + 30) && !nap.holds(0));
    }

    #[test]
    fn turning_reading_speed_off_takes_it_off_the_page() {
        let mut settings = Settings::default();
        assert!(!settings.times());
        settings.progress = super::Progress::TimeInBook;
        assert!(settings.times());
        settings.set_times(false);
        assert!(!settings.times() && settings.progress == super::Progress::Page);
    }

    #[test]
    fn a_saved_theme_brings_everything_back() {
        let look = Look { size: 6, nudge: 1, bold: 2, justify: false, family: "Charis".into(), ..Look::default() };
        let theme = Theme::save("Mine".into(), &look);
        let mut other = Look::default();
        assert!(!theme.matches(&other));
        theme.apply(&mut other);
        assert_eq!(other, look);
    }

    #[test]
    fn a_built_in_theme_keeps_the_font() {
        let mut look = Look { family: "Charis".into(), ..Look::default() };
        Settings::default().themes[2].apply(&mut look);
        assert_eq!((look.size, look.family.as_str()), (7, "Charis"));
    }
}
