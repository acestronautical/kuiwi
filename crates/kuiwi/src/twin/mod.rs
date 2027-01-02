//! Two readers on the same network that give each other what the other one lacks: someone's own two, or a friend's.
//!
//! Both have to be at it at the same time, and only what is ticked on both goes across. A friend only ever gets books that they pick.
//!
//! What someone has done with their books goes first, as that is quick. Books may take long, and it does no harm when they stop halfway.

mod find;
mod line;
mod merge;
mod words;

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::{self, File},
    io::{BufWriter, Write},
    net::TcpStream,
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};
use kuiwi_ui::{BookInfo, OnOffer, Share, Stays, Twin, burrow::Burrow, state::{BookState, Settings}};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::{extras::Folders, history::History, receive::free, store::Store};
use line::{Line, Me, Secret};
pub use find::Role;
pub use merge::ACCOUNT;
use merge::{Before, Copy, Details, Last, Manifest, Piece, READING, SIGN_INS};

/// Left free, as a full device does not work well.
const SPARE: u64 = 50_000_000;
/// More books than this, or larger ones together, and someone is asked first.
const FEW: usize = 10;
const SMALL: u64 = 200_000_000;

/// Something short that is the same only for the same thing.
pub fn mark(what: &(impl Serialize + ?Sized)) -> String {
    let mut mark = format!("{:x}", md5::compute(serde_json::to_vec(what).unwrap_or_default()));
    mark.truncate(16);
    mark
}

/// Letters and digits that no other reader has.
pub fn new_name() -> String {
    line::name_yourself().unwrap_or_default()
}

/// A book on this reader.
#[derive(Clone)]
pub struct Own {
    pub path: PathBuf,
    /// The rest is as in `Copy`.
    pub id: String,
    pub key: String,
    pub title: String,
    pub author: String,
    pub size: u64,
    pub added: u64,
}

impl Own {
    pub fn new(id: String, book: BookInfo) -> Self {
        // A page or a note may have any name, and the same one as another.
        let key = if book.document || book.author.is_empty() { String::new() } else { crate::sync::id(&book) };
        Self { id, key, title: book.title, author: book.author, size: book.size, added: book.added, path: book.path }
    }
}

/// Another reader that belongs to the same person.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    secret: Secret,
    last: Last,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// What others know this reader by.
    id: String,
    twins: BTreeMap<String, Known>,
}

/// Everything there is on this reader.
pub struct Here {
    /// What the other one shows for it.
    pub name: String,
    pub role: Role,
    pub shares: Vec<Share>,
    pub books: Vec<Own>,
    /// The folder that names of books begin at.
    pub root: PathBuf,
    pub folders: Folders,
    pub store: Store,
    pub read: History,
    pub settings: Settings,
    pub account: Value,
}

/// What is left to do for whoever keeps those. There may be several, one after the other.
#[derive(Default)]
pub struct Outcome {
    pub settings: Map<String, Value>,
    pub kiwi: Option<Burrow>,
    pub read: Option<History>,
    /// Books that are another way now.
    pub touched: BTreeSet<String>,
    /// New ones, and when they came to the other reader.
    pub arrived: Vec<(PathBuf, u64)>,
    keep: Option<(String, Known)>,
}

#[derive(Default)]
struct State {
    shown: Twin,
    /// Someone has compared the sentences, or wants nobody in.
    agreed: Option<bool>,
    stays: Option<Stays>,
    picked: Option<Vec<usize>>,
    outcomes: VecDeque<Outcome>,
}

pub struct Twins {
    file: PathBuf,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Kept {
    fn open(file: &Path) -> Self {
        fs::read(file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
    }

    fn save(&self, file: &Path) -> Result<()> {
        crate::store::write_durable(file, &file.with_extension("new"), &serde_json::to_vec(self)?)
    }
}

impl Twins {
    pub fn open(data: &Path) -> Self {
        Self { file: data.join("twins.json"), state: Arc::default(), stop: Arc::default() }
    }

    pub fn state(&self) -> Twin {
        lock(&self.state).shown.clone()
    }

    /// Whether the other reader is there, so that this one should not fall asleep.
    pub fn is_busy(&self) -> bool {
        !matches!(lock(&self.state).shown, Twin::Off | Twin::Looking | Twin::Done { .. } | Twin::Failed(_))
    }

    pub fn start(&mut self, here: Here) {
        self.stop();
        self.stop = Arc::default();
        self.state = Arc::new(Mutex::new(State { shown: Twin::Looking, ..State::default() }));
        let desk = Desk { file: self.file.clone(), state: self.state.clone(), stop: self.stop.clone() };
        thread::spawn(move || {
            if here.role == Role::Open {
                return desk.receive_visitors(&here);
            }
            let done = desk.run(&here);
            let mut state = lock(&desk.state);
            if desk.is_stopped() {
                return;
            }
            state.shown = done.map_or_else(
                |e| {
                    eprintln!("twin: {e:#}");
                    Twin::Failed(sentence(&format!("{e:#}")))
                },
                |lines| Twin::Done { lines },
            );
        });
    }

    /// Has no effect on what has begun to be put away.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        lock(&self.state).shown = Twin::Off;
    }

    pub fn agree(&mut self, yes: bool) {
        lock(&self.state).agreed = Some(yes);
    }

    pub fn choose_kiwi(&mut self, stays: Stays) {
        lock(&self.state).stays = Some(stays);
    }

    pub fn pick(&mut self, books: Vec<usize>) {
        lock(&self.state).picked = Some(books);
    }

    /// The next thing to put away.
    pub fn outcome(&mut self) -> Option<Outcome> {
        lock(&self.state).outcomes.pop_front()
    }

    /// Notes how things are, once that is done.
    pub fn done(&mut self, outcome: Outcome) -> Result<()> {
        let Some((id, known)) = outcome.keep else { return Ok(()) };
        let mut kept = Kept::open(&self.file);
        kept.twins.insert(id, known);
        kept.save(&self.file)
    }
}

/// With a capital and a full stop.
fn sentence(text: &str) -> String {
    let first = text.chars().next().map_or(0, char::len_utf8);
    format!("{}{}.", text[..first].to_uppercase(), &text[first..])
}

/// What both say before anything goes across.
#[derive(Serialize, Deserialize)]
struct Terms {
    mine: bool,
    /// It only shows what it has, and wants nothing.
    open: bool,
    shares: Vec<Share>,
}

/// Something to send, by what the other one calls it.
#[derive(Clone, Serialize, Deserialize)]
enum Want {
    Book(String),
    Cover(String),
    Font(String),
    Dictionary(String),
}

/// What to get, what it is called on the screen, and its size.
type Wanted = (Want, String, u64);

/// How much there is to copy, and how much of that is done.
struct Work {
    name: String,
    all: u64,
    done: u64,
    began: Instant,
    shown: Option<u8>,
}

/// What has come.
#[derive(Default)]
struct Got {
    /// By id, and where they are.
    books: BTreeMap<String, PathBuf>,
    covers: BTreeMap<String, Vec<u8>>,
    others: Vec<String>,
    no_room: usize,
    /// Both ways.
    bytes: u64,
}

/// A book that both have, after both have had their say.
struct Change<'a> {
    own: &'a Copy,
    other: &'a Copy,
    state: BookState,
    details: bool,
}

struct Desk {
    file: PathBuf,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
}

/// A name from another reader, if it stays within a folder.
fn within(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let fine = |part: Component| matches!(part, Component::Normal(name) if name.to_str().is_some_and(|name| !name.starts_with('.') && !name.chars().any(|c| c.is_control() || "\\:*?\"<>|".contains(c))));
    (!name.is_empty() && path.components().count() <= 6 && path.components().all(fine)).then(|| path.into())
}

/// Beside another file of the same name.
fn unused(path: PathBuf) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let end = path.extension().map(|end| format!(".{}", end.to_string_lossy())).unwrap_or_default();
    let others = (2..).map(|n| path.with_file_name(format!("{stem} ({n}){end}")));
    std::iter::once(path.clone()).chain(others).find(|path| !path.exists()).unwrap_or(path)
}

fn pieces(folder: &Path) -> Vec<Piece> {
    fn look(root: &Path, folder: &Path, all: &mut Vec<Piece>) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if about.is_dir() {
                look(root, &path, all);
            } else if let Some(name) = path.strip_prefix(root).ok().and_then(Path::to_str) {
                all.push(Piece { name: name.into(), size: about.len() });
            }
        }
    }
    let mut all = Vec::new();
    look(folder, folder, &mut all);
    all
}

/// Something that happened, and more about it or nothing.
type Said = (String, String);

/// The first of them by name.
fn names<'a>(all: impl IntoIterator<Item = &'a str>) -> String {
    const MOST: usize = 8;
    let mut all: Vec<&str> = all.into_iter().collect();
    all.sort_by_key(|name| name.to_lowercase());
    all.dedup();
    let more = all.len().saturating_sub(MOST);
    all.truncate(MOST);
    if more > 0 { format!("{}, and {more} more", all.join(", ")) } else { all.join(", ") }
}

/// What someone calls these settings.
fn called(setting: &str) -> &'static str {
    match setting {
        "look" => "text and margins",
        "themes" => "themes",
        "progress" | "reading_speed" | "clock" | "whole_day_clock" => "what a page shows at the edges",
        "fine_sizes" => "font sizes",
        "annotation_menu" | "marks" => "highlighting",
        "dictionaries" => "which dictionary comes first",
        "web" => "web browser",
        "own_calibre" => "Calibre",
        "cloud" => "cloud drive",
        "server" => "book server",
        ACCOUNT => "sync account",
        _ => "other reading settings",
    }
}

fn count(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// How a font or a dictionary is kept in `Last::had`.
fn had(share: Share, name: &str) -> String {
    format!("{share:?}/{name}")
}

fn details(store: &Store, id: &str) -> Details {
    Details { chosen: store.chosen(id), cover: store.picked_cover(id).map(|cover| format!("{:x}", md5::compute(cover))).unwrap_or_default() }
}

fn say_what_is_here(here: &Here, last: &Last, new: bool, shares: &[Share]) -> Manifest {
    let on = |share: Share| shares.contains(&share);
    let reads = on(Share::Progress);
    let mut seen = BTreeSet::new();
    let books = here.books.iter().filter(|book| (on(Share::Books) || reads) && seen.insert(&book.id)).filter_map(|book| {
        let name = book.path.strip_prefix(&here.root).ok().and_then(Path::to_str).or_else(|| book.path.file_name()?.to_str())?;
        let mut copy = Copy { id: book.id.clone(), key: book.key.clone(), name: name.into(), size: book.size, title: book.title.clone(), author: book.author.clone(), ..Copy::default() };
        if reads {
            (copy.added, copy.state, copy.details) = (book.added, here.store.book(&book.id), details(&here.store, &book.id));
            copy.since(last.books.get(&book.id));
        }
        Some(copy)
    });
    let books = books.collect();
    let names: Vec<&str> = READING.into_iter().filter(|_| on(Share::Reading)).chain(SIGN_INS.into_iter().filter(|_| on(Share::SignIns))).collect();
    let mut settings = merge::pick(&here.settings, &names);
    if on(Share::SignIns) {
        settings.insert(ACCOUNT.into(), here.account.clone());
    }
    let read = if reads { here.read.clone() } else { History::default() };
    let marks = read.marks();
    Manifest {
        books,
        fonts: here.folders.fonts.as_deref().filter(|_| on(Share::Fonts)).map(pieces).unwrap_or_default(),
        dictionaries: on(Share::Dictionaries).then_some(&here.folders.dictionaries).map(|folder| pieces(folder)).unwrap_or_default(),
        unread: last.read.iter().filter(|mark| reads && !marks.contains(mark)).cloned().collect(),
        read,
        touched: merge::touched(&settings, &last.settings),
        settings,
        new,
        kiwi: (on(Share::Kiwi) && reads).then(|| here.settings.burrow.clone()).filter(Burrow::can_move_in),
    }
}

impl Last {
    /// How things are now with everything but files, for the next time.
    fn note(&mut self, here: &Here, ours: &Manifest, settings: &Map<String, Value>, read: Option<&History>) {
        if let Some(read) = read {
            self.read = read.marks();
            for book in &ours.books {
                self.note_book(here, &book.id);
            }
        }
        for (name, value) in &ours.settings {
            self.settings.insert(name.clone(), settings.get(name).unwrap_or(value).clone());
        }
    }

    fn note_book(&mut self, here: &Here, id: &str) {
        self.books.insert(id.into(), Before::of(&here.store.book(id), &details(&here.store, id)));
    }

    fn note_files(&mut self, ours: &Manifest, theirs: &Manifest, got: &Got, shares: &[Share]) {
        if shares.contains(&Share::Books) {
            // What is gone from both may come back.
            self.had.retain(|id| id.contains('/') || theirs.books.iter().any(|book| book.id == *id));
            self.had.extend(ours.books.iter().map(|book| book.id.clone()).chain(got.books.keys().cloned()));
        }
        for (share, own, other) in [(Share::Fonts, &ours.fonts, &theirs.fonts), (Share::Dictionaries, &ours.dictionaries, &theirs.dictionaries)] {
            if shares.contains(&share) {
                self.had.retain(|name| !name.starts_with(&had(share, "")) || other.iter().any(|piece| had(share, &piece.name) == *name));
                self.had.extend(own.iter().map(|piece| &piece.name).chain(&got.others).map(|name| had(share, name)).filter(|name| own.iter().chain(other).any(|piece| had(share, &piece.name) == *name)));
            }
        }
    }
}

impl Desk {
    fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn go_on(&self) -> Result<()> {
        ensure!(!self.is_stopped(), "stopped");
        Ok(())
    }

    fn show(&self, shown: Twin) {
        let mut state = lock(&self.state);
        if !self.is_stopped() {
            state.shown = shown;
        }
    }

    /// Returns what there is to say about it.
    fn run(&self, here: &Here) -> Result<Vec<Said>> {
        let mut kept = Kept::open(&self.file);
        if kept.id.is_empty() {
            kept.id = line::name_yourself()?;
            kept.save(&self.file)?;
        }
        let found = find::other(&kept.id, here.role, &|| self.is_stopped())?;
        self.talk(found.stream.try_clone()?, found.called.as_deref(), &kept, here)
    }

    /// One after the other, until nobody has come for a while.
    fn receive_visitors(&self, here: &Here) {
        while !self.is_stopped() {
            lock(&self.state).agreed = None;
            self.show(Twin::Looking);
            match self.run(here) {
                Ok(said) => println!("twin: a visit: {said:?}"),
                Err(e) if matches!(lock(&self.state).shown, Twin::Looking) => {
                    println!("twin: no longer open: {e:#}");
                    break;
                }
                // The next one may have more luck.
                Err(e) => println!("twin: a visit ended: {e:#}"),
            }
        }
        lock(&self.state).shown = Twin::Off;
    }

    /// Waits for someone here, or gives up when the other reader does.
    fn wait_for<T>(&self, line: &Line, mut what: impl FnMut(&mut State) -> Option<T>) -> Result<T> {
        loop {
            self.go_on()?;
            if let Some(answer) = what(&mut lock(&self.state)) {
                return Ok(answer);
            }
            ensure!(!line.is_gone(), "the other reader has stopped");
            thread::sleep(Duration::from_millis(100));
        }
    }

    /// Both say something, one after the other, as two that only talk never hear anything. Waits for someone over there, too.
    fn swap<T: Serialize + DeserializeOwned>(&self, line: &mut Line, calls: bool, ours: &T) -> Result<T> {
        if calls {
            line.say(ours)?;
        }
        while !line.has_news()? {
            self.go_on()?;
        }
        let theirs = line.hear()?;
        if !calls {
            line.say(ours)?;
        }
        Ok(theirs)
    }

    fn give(&self, outcome: Outcome) {
        lock(&self.state).outcomes.push_back(outcome);
    }

    fn talk(&self, stream: TcpStream, other: Option<&str>, kept: &Kept, here: &Here) -> Result<Vec<Said>> {
        let calls = other.is_some();
        // A friend is a stranger every time.
        let is_pair = here.role == Role::Pair;
        let secret = |id: &str| kept.twins.get(id).filter(|_| is_pair).map(|known| known.secret);
        let mut line = Line::open(stream, calls, &Me { id: &kept.id, name: &here.name }, other, secret)?;
        let (name, line_id, secret) = (line.name.clone(), line.id.clone(), line.secret);
        if let Some(sentence) = line.sentence.clone() {
            self.show(Twin::Compare { name: name.clone(), sentence, agreed: false });
            ensure!(self.wait_for(&line, |state| state.agreed)?, "nobody was let in");
            self.show(Twin::Waiting { name: name.clone() });
        }
        let terms: Terms = self.swap(&mut line, calls, &Terms { mine: is_pair, open: here.role == Role::Open, shares: here.shares.clone() })?;
        let mine = is_pair && terms.mine;
        let shares: Vec<Share> = here.shares.iter().copied().filter(|share| terms.shares.contains(share) && (mine || share.is_for_everyone())).collect();
        let on = |share: Share| shares.contains(&share);
        ensure!(!shares.is_empty(), "nothing is turned on in both readers");
        self.show(Twin::Working { name: name.clone(), what: "Comparing…".into(), percent: 0, left: None });

        let known = kept.twins.get(&line.id).filter(|_| mine);
        let mut last = known.map(|known| known.last.clone()).unwrap_or_default();
        let mut ours = say_what_is_here(here, &last, known.is_none(), &shares);
        if terms.open {
            // Nobody over there is looking.
            ours.books.clear();
        }
        let theirs: Manifest = self.swap(&mut line, calls, &ours)?;
        // One of them has its way where nothing else decides. Both know which.
        let first = kept.id < line.id;

        let (kiwi, kiwis_stay) = self.settle_kiwis(&mut line, calls, &kept.id, &ours, &theirs)?;
        let new = ours.new || theirs.new;
        let changes: Vec<Change> = ours.books.iter().filter(|_| on(Share::Progress)).filter_map(|own| {
            let other = theirs.books.iter().find(|other| other.id == own.id)?;
            let (state, details) = merge::join_book(own, other, first, new);
            Some(Change { own, other, state, details })
        }).collect();
        let covers: Vec<Want> = changes.iter().filter(|change| change.details && !change.other.details.cover.is_empty()).map(|change| Want::Cover(change.own.id.clone())).collect();
        let mut got = Got::default();
        let covers: Vec<Wanted> = covers.into_iter().map(|want| (want, String::new(), 0)).collect();
        self.trade(&mut line, calls, here, &ours, &theirs, &covers, &mut got)?;
        // So that neither goes on where the other one has given up.
        self.swap(&mut line, calls, &true)?;

        // Nothing stops this any more, as half of it would be worse than either.
        let (touched, updated) = put_away(here, &ours, &theirs, &changes, &got, first, on(Share::Progress))?;
        let read = on(Share::Progress).then(|| ours.read.in_step(&theirs.read, &[&ours.unread[..], &theirs.unread].concat()));
        let settings = merge::join_settings(&ours, &theirs, first);
        last.note(here, &ours, &settings, read.as_ref());
        let keep = |last: &Last| mine.then(|| (line_id.clone(), Known { secret, last: last.clone() }));
        let mut lines: Vec<Said> = Vec::new();
        let books = |n: usize| count(n, "book", "books");
        if updated > 0 {
            let titles = ours.books.iter().filter(|book| touched.contains(&book.id)).map(|book| book.title.as_str());
            lines.push((format!("Places, highlights or covers changed here in {}", books(updated)), names(titles)));
        } else if on(Share::Progress) {
            lines.push(("Places and highlights here were up to date".into(), String::new()));
        }
        if !settings.is_empty() {
            lines.push(("Taken over from the other reader".into(), names(settings.keys().map(|name| called(name)))));
        }
        if kiwis_stay {
            lines.push(("Each reader keeps its own Kiwi".into(), String::new()));
        } else if kiwi.as_ref().is_some_and(|kiwi| *kiwi != here.settings.burrow && kiwi.earned > 0) {
            lines.push(("Both have the same Kiwi now".into(), String::new()));
        }
        self.give(Outcome { settings, kiwi, read, touched, keep: keep(&last), ..Outcome::default() });

        // What has come so far stays, whatever happens from here on.
        let (mut got, began) = (Got::default(), Instant::now());
        let went = self.trade_files(&mut line, calls, here, &ours, &theirs, &mut last, &shares, mine, &mut got).and_then(|went| {
            // The last of it may still be on its way, and is lost if this side hangs up before.
            self.swap(&mut line, calls, &true)?;
            line.finish();
            Ok(went)
        });
        last.note_files(&ours, &theirs, &got, &shares);
        let added = |id: &String| theirs.books.iter().find(|book| book.id == *id).map_or(0, |book| book.added);
        let arrived = got.books.iter().map(|(id, path)| (path.clone(), added(id))).collect();
        if on(Share::Progress) {
            got.books.keys().for_each(|id| last.note_book(here, id));
        }
        self.give(Outcome { arrived, touched: got.books.keys().cloned().collect(), keep: keep(&last), ..Outcome::default() });
        let (went, stopped) = match went {
            Ok(went) => (went, None),
            Err(_) if self.is_stopped() => (Vec::new(), None),
            Err(e) => (Vec::new(), Some(format!("{e:#}"))),
        };
        let titles = |list: &[Copy], has: &dyn Fn(&str) -> bool| {
            let titles: Vec<&str> = list.iter().filter(|book| has(&book.id)).map(|book| book.title.as_str()).collect();
            (titles.len(), names(titles))
        };
        let mut copied: Vec<Said> = Vec::new();
        if on(Share::Books) {
            let (came, which) = titles(&theirs.books, &|id| got.books.contains_key(id));
            let (left, others) = titles(&ours.books, &|id| went.iter().any(|want| matches!(want, Want::Book(book) if book == id)));
            if came > 0 {
                copied.push((format!("{} copied here", books(came)), which));
            }
            if left > 0 {
                copied.push((format!("{} copied to the other reader", books(left)), others));
            }
            if came + left == 0 {
                copied.push(("There were no new books".into(), String::new()));
            }
        }
        // A dictionary is several files in a folder, and a font one for each style.
        let plain = |name: &str| Path::new(name).file_stem().unwrap_or_default().to_string_lossy().split(['-', '_', '.']).filter(|part| !part.is_empty()).max_by_key(|part| part.len()).unwrap_or_default().to_string();
        let group = |name: &String| name.split_once('/').map_or_else(|| plain(name), |(folder, _)| folder.to_string());
        let sent: Vec<String> = went.iter().filter_map(|want| match want { Want::Font(name) | Want::Dictionary(name) => Some(group(name)), _ => None }).collect();
        for (all, to) in [(got.others.iter().map(group).collect::<Vec<_>>(), "here"), (sent, "to the other reader")] {
            if !all.is_empty() {
                copied.push((format!("Fonts and dictionaries copied {to}"), names(all.iter().map(String::as_str))));
            }
        }
        if got.bytes > 1_000_000 {
            let (size, seconds) = (got.bytes / 1_000_000, began.elapsed().as_secs().max(1));
            let time = if seconds < 90 { count(seconds as usize, "second", "seconds") } else { format!("{} minutes", seconds.div_ceil(60)) };
            copied.push((format!("{size} MB in {time}"), String::new()));
        }
        lines.splice(0..0, copied);
        if got.no_room > 0 {
            lines.push((format!("{} did not fit here", count(got.no_room, "file", "files")), "Make room, and sync again.".into()));
        }
        if let Some(why) = stopped {
            lines.insert(0, ("It ended early. Sync again for the rest".into(), sentence(&why)));
        }
        let off: Vec<&str> = here.shares.iter().filter(|share| mine && !shares.contains(share)).map(|share| share.name()).collect();
        if !off.is_empty() {
            lines.push(("Off on the other reader, so not synced".into(), off.join(", ")));
        }
        Ok(lines)
    }

    /// Everything that is a file of its own. Returns what went there.
    #[allow(clippy::too_many_arguments)]
    fn trade_files(&self, line: &mut Line, calls: bool, here: &Here, ours: &Manifest, theirs: &Manifest, last: &mut Last, shares: &[Share], mine: bool, got: &mut Got) -> Result<Vec<Want>> {
        let mut books = if shares.contains(&Share::Books) { merge::missing(&ours.books, &theirs.books, &last.had) } else { Vec::new() };
        books.sort_by_cached_key(|book| (book.author.to_lowercase(), book.title.to_lowercase()));
        let ticked = |book: &Copy| mine && !last.left_out.contains(&book.id);
        let wanted = || books.iter().filter(|book| ticked(book));
        let (size, room) = (wanted().map(|book| book.size).sum::<u64>(), free(&here.root).saturating_sub(SPARE));
        let asks = if mine { wanted().count() > FEW || size > SMALL || size > room } else { !books.is_empty() };
        if asks {
            let fits = size <= room;
            let offers = books.iter().map(|book| OnOffer { title: book.title.clone(), author: book.author.clone(), size: book.size, ticked: fits && ticked(book) }).collect();
            self.show(Twin::Pick { name: line.name.clone(), books: offers, room });
            let picked = self.wait_for(line, |state| state.picked.take())?;
            if mine {
                last.left_out = books.iter().enumerate().filter(|(n, _)| !picked.contains(n)).map(|(_, book)| book.id.clone()).collect();
            }
            books = picked.into_iter().filter_map(|n| books.get(n).copied()).collect();
        } else {
            books.retain(|book| ticked(book));
        }
        let mut wants: Vec<Wanted> = Vec::new();
        let make: [fn(String) -> Want; 2] = [Want::Font, Want::Dictionary];
        for (share, own, other, want) in [(Share::Fonts, &ours.fonts, &theirs.fonts, make[0]), (Share::Dictionaries, &ours.dictionaries, &theirs.dictionaries, make[1])] {
            let missing = other.iter().filter(|piece| shares.contains(&share) && !own.iter().any(|own| own.name == piece.name) && !last.had.contains(&had(share, &piece.name)));
            wants.extend(missing.map(|piece| (want(piece.name.clone()), piece.name.clone(), piece.size)));
        }
        for book in books {
            if shares.contains(&Share::Progress) && !book.details.cover.is_empty() {
                wants.push((Want::Cover(book.id.clone()), book.title.clone(), 0));
            }
            wants.push((Want::Book(book.id.clone()), book.title.clone(), book.size));
        }
        self.show(Twin::Waiting { name: line.name.clone() });
        self.trade(line, calls, here, ours, theirs, &wants, got)
    }

    /// Each says what it wants, and then gets that. Returns what went there.
    #[allow(clippy::too_many_arguments)]
    fn trade(&self, line: &mut Line, calls: bool, here: &Here, ours: &Manifest, theirs: &Manifest, wants: &[Wanted], got: &mut Got) -> Result<Vec<Want>> {
        let asked: Vec<Want> = self.swap(line, calls, &wants.iter().map(|(want, ..)| want.clone()).collect())?;
        let size = |want: &Want| {
            let piece = |list: &[Piece], name: &str| list.iter().find(|piece| piece.name == name).map_or(0, |piece| piece.size);
            match want {
                Want::Book(id) => ours.books.iter().find(|book| book.id == *id).map_or(0, |book| book.size),
                Want::Font(name) => piece(&ours.fonts, name),
                Want::Dictionary(name) => piece(&ours.dictionaries, name),
                Want::Cover(_) => 0,
            }
        };
        let all = wants.iter().map(|(.., size)| *size).chain(asked.iter().map(size)).sum();
        let mut work = Work { name: line.name.clone(), all, done: 0, began: Instant::now(), shown: None };
        for sends in [calls, !calls] {
            if sends {
                self.send(line, here, ours, &asked, &mut work)?;
            } else {
                self.receive(line, here, theirs, wants, &mut work, got)?;
            }
        }
        if work.all > 0 {
            println!("twin: {} KB in {} ms", work.done / 1000, work.began.elapsed().as_millis());
        }
        got.bytes += work.done;
        Ok(asked)
    }

    /// Which kiwi there is from now on, and whether both stay because people said so, or did not agree.
    fn settle_kiwis(&self, line: &mut Line, calls: bool, id: &str, ours: &Manifest, theirs: &Manifest) -> Result<(Option<Burrow>, bool)> {
        let Some((own, other)) = ours.kiwi.as_ref().zip(theirs.kiwi.as_ref()) else { return Ok((None, false)) };
        if !own.has_diverged(other) {
            return Ok((Some(Burrow::join((id, own), (&line.id, other), None)), false));
        }
        self.show(Twin::Kiwis { name: line.name.clone(), own: own.in_short(), other: other.in_short() });
        let stays = self.wait_for(line, |state| state.stays.take())?;
        self.show(Twin::Waiting { name: line.name.clone() });
        Ok(match (stays, self.swap(line, calls, &stays)?) {
            (Stays::Own, Stays::Other) => (Some(Burrow::join((id, own), (&line.id, other), Some(id))), false),
            (Stays::Other, Stays::Own) => (Some(Burrow::join((id, own), (&line.id, other), Some(&line.id))), false),
            _ => (None, true),
        })
    }

    fn step(&self, work: &mut Work, what: &str, more: u64) -> Result<()> {
        self.go_on()?;
        work.done += more;
        // In steps, as each change is drawn, and the screen is slow.
        let percent = (work.done * 20 / work.all.max(1)).min(20) as u8 * 5;
        if work.shown != Some(percent) {
            work.shown = Some(percent);
            // Nobody can tell before it has gone on for a while.
            let taken = work.began.elapsed().as_secs();
            let left = (taken >= 10 && percent > 0).then(|| (taken * work.all.saturating_sub(work.done) / work.done.max(1)).div_ceil(60) as u32);
            self.show(Twin::Working { name: work.name.clone(), what: what.into(), percent, left });
        }
        Ok(())
    }

    fn send(&self, line: &mut Line, here: &Here, ours: &Manifest, asked: &[Want], work: &mut Work) -> Result<()> {
        for want in asked {
            self.go_on()?;
            // Only what this reader has offered, whatever the other one asks for.
            let offered = |list: &[Piece], name: &str| list.iter().any(|piece| piece.name == name);
            let (path, title) = match want {
                Want::Book(id) => match here.books.iter().find(|book| book.id == *id && ours.books.iter().any(|copy| copy.id == *id)) {
                    Some(book) => (Some(book.path.clone()), book.title.as_str()),
                    None => (None, ""),
                },
                Want::Font(name) => (here.folders.fonts.as_ref().filter(|_| offered(&ours.fonts, name)).map(|folder| folder.join(name)), name.as_str()),
                Want::Dictionary(name) => (offered(&ours.dictionaries, name).then(|| here.folders.dictionaries.join(name)), name.as_str()),
                Want::Cover(id) => {
                    let cover = here.store.picked_cover(id).filter(|_| ours.books.iter().any(|copy| copy.id == *id && !copy.details.cover.is_empty()));
                    line.say(&cover.as_ref().map(|cover| cover.len() as u64))?;
                    if let Some(cover) = cover {
                        line.send(&cover[..], cover.len() as u64, |_| Ok(()))?;
                    }
                    continue;
                }
            };
            let file = path.and_then(|path| File::open(path).ok()).and_then(|file| Some((file.metadata().ok()?.len(), file)));
            line.say(&file.as_ref().map(|(length, _)| *length))?;
            if let Some((length, file)) = file {
                let what = format!("Sending {title}");
                self.step(work, &what, 0)?;
                line.send(file, length, |more| self.step(work, &what, more))?;
            }
        }
        Ok(())
    }

    fn receive(&self, line: &mut Line, here: &Here, theirs: &Manifest, wants: &[Wanted], work: &mut Work, got: &mut Got) -> Result<()> {
        for (want, title, _) in wants {
            self.go_on()?;
            let Some(length) = line.hear::<Option<u64>>()? else { continue };
            let to = match want {
                Want::Book(id) => {
                    let name = theirs.books.iter().find(|book| book.id == *id).and_then(|book| within(&book.name));
                    name.filter(|name| kuiwi_book::is_book(name)).map(|name| unused(here.root.join(name)))
                }
                Want::Font(name) => here.folders.fonts.as_ref().zip(within(name)).map(|(folder, name)| folder.join(name)),
                Want::Dictionary(name) => within(name).map(|name| here.folders.dictionaries.join(name)),
                Want::Cover(id) => {
                    ensure!(length <= 32 * 1024 * 1024, "a cover is too large");
                    let mut cover = Vec::new();
                    line.receive(&mut cover, length, |_| Ok(()))?;
                    got.covers.insert(id.clone(), cover);
                    continue;
                }
            };
            let what = format!("Getting {title}");
            self.step(work, &what, 0)?;
            let has_room = |folder: &Path| fs::create_dir_all(folder).is_ok() && length + SPARE < free(folder);
            let Some((to, folder)) = to.as_ref().and_then(|to| Some((to, to.parent()?))).filter(|(_, folder)| has_room(folder)) else {
                // It is on its way already.
                line.receive(std::io::sink(), length, |more| self.step(work, &what, more))?;
                got.no_room += 1;
                continue;
            };
            // Hidden, and not a name of a book, so that half of one never shows up in the library.
            let part = folder.join(format!(".{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
            let mut copy = || -> Result<()> {
                let mut file = BufWriter::new(File::create(&part)?);
                line.receive(&mut file, length, |more| self.step(work, &what, more))?;
                file.flush()?;
                file.get_ref().sync_all()?;
                Ok(fs::rename(&part, to)?)
            };
            if let Err(e) = copy() {
                let _ = fs::remove_file(&part);
                return Err(e);
            }
            match want {
                Want::Book(id) => {
                    got.books.insert(id.clone(), to.clone());
                    if let Some(other) = theirs.books.iter().find(|book| book.id == *id) {
                        welcome(here, other, got)?;
                    }
                }
                Want::Font(name) | Want::Dictionary(name) => got.others.push(name.clone()),
                Want::Cover(_) => {}
            }
        }
        Ok(())
    }

}

/// Someone goes on with a new book where they were on the other reader. A friend does not say where that is.
fn welcome(here: &Here, other: &Copy, got: &Got) -> Result<()> {
    if other.state != BookState::default() {
        // It was here before, and someone knows more about it.
        if !here.store.has_book(&other.id) {
            here.store.save_book(&other.id, &other.state)?;
        }
    }
    if other.details != Details::default() {
        if let Some(cover) = got.covers.get(&other.id) {
            here.store.pick_cover(&other.id, Some(cover))?;
        }
        here.store.save_chosen(&other.id, &other.details.chosen)?;
    }
    Ok(())
}

/// Writes down where someone is in each book, and what they have marked. Returns which are another way now, and how many.
fn put_away(here: &Here, ours: &Manifest, theirs: &Manifest, changes: &[Change], got: &Got, first: bool, reads: bool) -> Result<(BTreeSet<String>, usize)> {
    let mut touched = BTreeSet::new();
    for Change { own, other, state, details } in changes {
        let id = &own.id;
        if own.state != *state {
            here.store.save_book(id, state)?;
            touched.insert(id.clone());
        }
        let cover = got.covers.get(id).map(Vec::as_slice);
        if *details && (cover.is_some() || other.details.cover.is_empty()) {
            here.store.pick_cover(id, cover)?;
            here.store.save_chosen(id, &other.details.chosen)?;
            touched.insert(id.clone());
        }
    }
    if reads {
        let alone = |list: &[Copy], book: &Copy| !list.iter().any(|other| other.id == book.id);
        for own in ours.books.iter().filter(|own| alone(&theirs.books, own)) {
            let others = theirs.books.iter().filter(|other| alone(&ours.books, other));
            if let Some(state) = others.filter_map(|other| merge::follow_format(own, other, first)).max_by_key(|state| state.opened) {
                here.store.save_book(&own.id, &state)?;
                touched.insert(own.id.clone());
            }
        }
    }
    let count = touched.len();
    Ok((touched, count))
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use kuiwi_ui::{burrow::BORN, state::Highlight};

    use super::*;

    struct Reader {
        home: PathBuf,
        here: Here,
        kept: Kept,
    }

    impl Reader {
        fn new(name: &str) -> Self {
            let home = std::env::temp_dir().join(format!("kuiwi-twin-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            for folder in ["books", "fonts", "dictionaries"] {
                fs::create_dir_all(home.join(folder)).unwrap();
            }
            let folders = Folders { fonts: Some(home.join("fonts")), dictionaries: home.join("dictionaries"), books: home.join("books") };
            let mut settings = Settings { marks: Some(false), ..Settings::default() };
            (settings.burrow.born, settings.burrow.coins) = (BORN, Some(0));
            let here = Here {
                name: name.into(), role: Role::Pair, shares: Share::ALL.into(), books: Vec::new(), root: home.join("books"), folders,
                store: Store::open(&home.join("data")).unwrap(), read: History::default(), settings, account: Value::Null,
            };
            Self { home, here, kept: Kept { id: name.into(), ..Kept::default() } }
        }

        fn add(&mut self, name: &str, key: &str) -> String {
            let path = self.here.root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("The story of {name}")).unwrap();
            self.look();
            let book = self.here.books.iter_mut().find(|book| book.path == path).unwrap();
            book.key = key.into();
            book.id.clone()
        }

        /// As the library does.
        fn look(&mut self) {
            let old = std::mem::take(&mut self.here.books);
            self.here.books = pieces(&self.here.root).into_iter().map(|piece| {
                let path = self.here.root.join(&piece.name);
                let key = old.iter().find(|book| book.path == path).map(|book| book.key.clone()).unwrap_or_default();
                Own { id: crate::store::fingerprint(&path).unwrap(), key, title: piece.name, author: String::new(), size: piece.size, added: 5, path }
            }).collect();
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = pieces(&self.here.root).into_iter().map(|piece| piece.name).collect();
            names.sort();
            names
        }

        /// Keeps what came of it, as the machine does.
        fn take(&mut self, outcome: Outcome) {
            let mut settings = serde_json::to_value(&self.here.settings).unwrap();
            for (name, value) in outcome.settings {
                if name == ACCOUNT { self.here.account = value } else { settings[name] = value }
            }
            self.here.settings = serde_json::from_value(settings).unwrap();
            self.here.settings.burrow = outcome.kiwi.unwrap_or(self.here.settings.burrow.clone());
            self.here.read = outcome.read.unwrap_or(self.here.read.clone());
            self.kept.twins.extend(outcome.keep);
            self.look();
        }
    }

    /// Has both talk, where whoever is asked something gives these answers.
    fn sync(a: &mut Reader, b: &mut Reader, kiwis: [Stays; 2]) -> [Vec<Said>; 2] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let desk = |stays| {
            let state = State { agreed: Some(true), stays: Some(stays), picked: Some(vec![0]), ..State::default() };
            Desk { file: PathBuf::new(), state: Arc::new(Mutex::new(state)), stop: Arc::default() }
        };
        let (near, far) = (desk(kiwis[0]), desk(kiwis[1]));
        let lines = thread::scope(|scope| {
            let (there, here, far) = (&*b, &*a, &far);
            let called = scope.spawn(move || far.talk(listener.accept().unwrap().0, None, &there.kept, &there.here).unwrap());
            let caller = near.talk(TcpStream::connect(at).unwrap(), Some(&there.kept.id), &here.kept, &here.here).unwrap();
            [caller, called.join().unwrap()]
        });
        std::mem::take(&mut lock(&near.state).outcomes).into_iter().for_each(|outcome| a.take(outcome));
        std::mem::take(&mut lock(&far.state).outcomes).into_iter().for_each(|outcome| b.take(outcome));
        lines
    }

    #[test]
    fn two_readers_of_one_person_end_up_the_same() {
        let (mut a, mut b) = (Reader::new("a"), Reader::new("b"));
        let egg = a.add("Novels/Egg.epub", "");
        a.add("Same.epub", "same");
        b.add("Same.mobi", "same");
        let nest = b.add("Nest.epub", "");
        let highlight = Highlight { start: "1".into(), end: "2".into(), text: "kiwi".into(), note: String::new(), at: 3 };
        a.here.store.save_book(&egg, &BookState { percent: 40, opened: 9, highlights: vec![highlight], ..BookState::default() }).unwrap();
        a.here.store.pick_cover(&egg, Some(b"a picture")).unwrap();
        a.here.settings.cloud.drive.password = "secret".into();
        fs::write(a.home.join("fonts/Own.ttf"), "letters").unwrap();
        let lines = sync(&mut a, &mut b, [Stays::Both; 2]);
        let said = |lines: &[Said]| lines.iter().map(|(what, more)| format!("{what}: {more}")).collect::<Vec<_>>();
        assert_eq!(said(&lines[1])[..3], ["1 book copied here: Novels/Egg.epub", "1 book copied to the other reader: Nest.epub", "Fonts and dictionaries copied here: Own"]);
        assert!(said(&lines[1]).contains(&"Taken over from the other reader: cloud drive".into()));
        assert_eq!((a.names(), b.names()), (vec!["Nest.epub".into(), "Novels/Egg.epub".into(), "Same.epub".into()], vec!["Nest.epub".into(), "Novels/Egg.epub".into(), "Same.mobi".into()]));
        let state = b.here.store.book(&egg);
        assert_eq!((state.percent, state.highlights.len(), b.here.store.picked_cover(&egg).unwrap()), (40, 1, b"a picture".to_vec()));
        assert_eq!((b.here.settings.cloud.drive.password.as_str(), fs::read_to_string(b.home.join("fonts/Own.ttf")).unwrap().as_str()), ("secret", "letters"));

        // Nothing is left to do, and what is deleted on one stays away there and stays on the other.
        for lines in sync(&mut a, &mut b, [Stays::Both; 2]) {
            assert_eq!(said(&lines), ["There were no new books: ", "Places and highlights here were up to date: "]);
        }
        fs::remove_file(a.here.root.join("Nest.epub")).unwrap();
        a.look();
        b.here.store.save_book(&egg, &BookState { percent: 60, opened: 12, highlights: Vec::new(), ..state }).unwrap();
        sync(&mut a, &mut b, [Stays::Both; 2]);
        assert!(!a.names().contains(&"Nest.epub".into()) && b.names().contains(&"Nest.epub".into()));
        assert_eq!((a.here.store.book(&egg).percent, a.here.store.book(&egg).highlights.len()), (60, 0));
        assert!(b.here.books.iter().any(|book| book.id == nest));
        fs::remove_dir_all(a.home).unwrap();
        fs::remove_dir_all(b.home).unwrap();
    }

    #[test]
    fn a_friend_gets_only_the_books_they_pick() {
        let (mut a, mut b) = (Reader::new("friend-a"), Reader::new("friend-b"));
        // One of them took the other for their own, and it makes no difference.
        b.here.role = Role::Visit;
        let first = a.add("A.epub", "");
        a.add("B.epub", "");
        a.here.store.save_book(&first, &BookState { percent: 40, opened: 9, ..BookState::default() }).unwrap();
        a.here.settings.cloud.drive.password = "secret".into();
        a.here.settings.burrow.owned.push("rug".into());
        sync(&mut a, &mut b, [Stays::Own, Stays::Other]);
        assert_eq!(b.names(), ["A.epub"]);
        assert!(!b.here.store.has_book(&first) && b.here.settings.cloud.drive.password.is_empty() && b.here.settings.burrow.owned.is_empty());
        assert!(a.kept.twins.is_empty() && b.kept.twins.is_empty());
        fs::remove_dir_all(a.home).unwrap();
        fs::remove_dir_all(b.home).unwrap();
    }

    #[test]
    fn someone_who_reads_on_shows_books_and_sees_none() {
        let (mut a, mut b) = (Reader::new("open-a"), Reader::new("open-b"));
        a.add("A.epub", "");
        b.add("B.epub", "");
        (a.here.role, b.here.role) = (Role::Open, Role::Visit);
        (a.here.shares, b.here.shares) = (vec![Share::Books], vec![Share::Books]);
        let lines = sync(&mut a, &mut b, [Stays::Both; 2]);
        assert_eq!((a.names(), b.names()), (vec!["A.epub".into()], vec!["A.epub".into(), "B.epub".into()]));
        assert_eq!(lines[1][0], ("1 book copied here".into(), "A.epub".into()));
        fs::remove_dir_all(a.home).unwrap();
        fs::remove_dir_all(b.home).unwrap();
    }

    #[test]
    fn a_kiwi_only_moves_out_when_both_readers_say_so() {
        let (mut a, mut b) = (Reader::new("kiwi-a"), Reader::new("kiwi-b"));
        for (reader, thing) in [(&mut a, "rug"), (&mut b, "lamp")] {
            reader.here.settings.burrow.owned.push(thing.into());
            reader.here.settings.burrow.earned = 9;
        }
        let owned = |reader: &Reader| reader.here.settings.burrow.owned.clone();
        sync(&mut a, &mut b, [Stays::Own, Stays::Own]);
        assert_eq!((owned(&a), owned(&b)), (vec!["rug".into()], vec!["lamp".into()]));
        sync(&mut a, &mut b, [Stays::Other, Stays::Own]);
        assert_eq!((owned(&a), owned(&b)), (vec!["lamp".into()], vec!["lamp".into()]));
        assert_eq!(a.here.settings.burrow, b.here.settings.burrow);
        fs::remove_dir_all(a.home).unwrap();
        fs::remove_dir_all(b.home).unwrap();
    }

    #[test]
    fn names_from_another_reader_stay_in_their_folder() {
        assert!(within("Novels/Egg.epub").is_some());
        for name in ["", "../x.epub", "/etc/x.epub", "a/../../x.epub", ".hidden/x.epub", "a\\b.epub"] {
            assert!(within(name).is_none(), "{name}");
        }
    }
}
