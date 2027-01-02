//! Finds books on the disk, and remembers what is in them.

use std::{
    collections::HashMap,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use kuiwi_book::{Page, cover, details, fit_cover, is_book, is_dictionary, is_document};
use kuiwi_ui::related::{Number, read_number};
use kuiwi_ui::{BookInfo, Offer};
use kuiwi_ui::state::BookState;
use serde::{Deserialize, Serialize};

use crate::store::{Store, fingerprint};

/// What was found in a file, for as long as the file stays the same.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Entry {
    size: u64,
    modified: u64,
    /// When Kuiwi first saw it, as files keep their old date when they are copied. 0 if that was before Kuiwi noted it.
    #[serde(default)]
    arrived: u64,
    id: String,
    title: String,
    author: String,
    published: String,
    description: String,
    language: String,
    /// Its name, and the number as the book gives it. Nothing if an older version looked, which did not know about series.
    #[serde(default)]
    series: Option<(String, String)>,
    /// Nothing, for the same reason.
    #[serde(default)]
    dictionary: Option<bool>,
    /// The maker's software was asked how far it was read.
    #[serde(default)]
    asked: bool,
}

impl Entry {
    fn added(&self) -> u64 {
        if self.arrived == 0 { self.modified } else { self.arrived }
    }
}

/// A book in the list that Calibre leaves on the drive.
#[derive(Deserialize)]
struct Listed {
    /// Where it is, from the folder the list is in.
    lpath: String,
    series: Option<String>,
    series_index: Option<f32>,
}

/// Details chosen by the reader, used instead of the book's own. Empty where the book's own stay.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    title: String,
    author: String,
    published: String,
    description: String,
}

/// How far a book has been read.
#[derive(Clone, Copy, Default)]
struct Progress {
    opened: u64,
    percent: usize,
    finished: bool,
    slow: bool,
}

impl From<&BookState> for Progress {
    fn from(state: &BookState) -> Self {
        Self { opened: state.opened, percent: state.percent, finished: state.finished, slow: state.slow }
    }
}

/// The folder on the drive to drop anything into. See `sort.rs`.
pub const DROP: &str = "Add to Kuiwi";

/// While many new books are looked into.
const SAVE_EVERY: Duration = Duration::from_secs(10);

pub struct Shelf {
    /// Folders to look in, or single books.
    roots: Vec<PathBuf>,
    /// Folders in those without books.
    pub leave_out: Vec<PathBuf>,
    pub store: Store,
    index: HashMap<PathBuf, Entry>,
    progress: HashMap<String, Progress>,
    chosen: HashMap<String, Chosen>,
    /// Every book there was last time.
    seen: Vec<PathBuf>,
    /// When those came that are not in the index yet.
    arrived: HashMap<PathBuf, u64>,
    /// When the index was last saved because of a new book.
    saved: Option<Instant>,
    /// Knows how far books were read in the maker's software.
    before: Option<Box<dyn Fn(&Path) -> Option<BookState>>>,
    /// The series that Calibre knows, for books that do not say.
    listed: HashMap<PathBuf, (String, Number)>,
    /// Those lists as they were when they were read.
    lists: Vec<(PathBuf, (u64, u64))>,
    /// Stops the covers that are being made.
    making: Option<Arc<AtomicBool>>,
    /// The same for the one of the book that is open.
    making_sleep: Option<Arc<AtomicBool>>,
}

impl Drop for Shelf {
    fn drop(&mut self) {
        self.stop_covers();
    }
}

/// Does something that nobody waits for, in the time that is left over.
fn beside(work: impl FnOnce() + Send + 'static) {
    let calmly = move || {
        #[cfg(target_os = "linux")]
        // SAFETY: only asks for less time for this thread, which Linux takes for a process of its own here.
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, 0, 19);
        }
        work();
    };
    if let Err(e) = std::thread::Builder::new().name("covers".into()).spawn(calmly) {
        eprintln!("covers: {e}");
    }
}

fn make_ahead(store: &Store, path: &Path, id: &str, (width, height): (u32, u32), stop: &AtomicBool) -> Result<()> {
    let name = cover_name(id, width, height);
    if stop.load(Ordering::Relaxed) || store.has_cover(&name) {
        return Ok(());
    }
    let picked = store.picked_cover(id).and_then(|file| fit_cover(&file, width, height));
    let made = picked.or_else(|| cover(path, width, height));
    // Someone may have chosen another one meanwhile.
    if stop.load(Ordering::Relaxed) || store.has_cover(&name) { Ok(()) } else { store.save_cover_ahead(&name, made.as_ref()) }
}

/// What the cover of a book is kept as.
pub fn cover_name(id: &str, width: u32, height: u32) -> String {
    format!("{id}-{width}x{height}-full")
}

pub fn now() -> u64 {
    seconds(SystemTime::now())
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

fn stamp(path: &Path) -> Option<(u64, u64)> {
    let about = fs::metadata(path).ok()?;
    Some((about.len(), about.modified().map_or(0, seconds)))
}

fn find(folder: &Path, leave_out: &[PathBuf], books: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        // Hidden files, and what Kindles keep about each book and every highlight.
        if name.starts_with('.') || name.ends_with(".sdr") || name == "My Clippings.txt" || name == DROP {
            continue;
        }
        match entry.file_type() {
            // Browsers keep the parts of a saved page in a folder beside it.
            Ok(kind) if kind.is_dir() && name.ends_with("_files") => {}
            Ok(kind) if kind.is_dir() && leave_out.contains(&path) => {}
            Ok(kind) if kind.is_dir() => find(&path, leave_out, books),
            Ok(kind) if kind.is_file() && is_book(&path) => books.push(path),
            _ => {}
        }
    }
}

impl Shelf {
    pub fn new(roots: Vec<PathBuf>, store: Store) -> Self {
        Self { roots, leave_out: Vec::new(), index: store.index(), store, progress: HashMap::new(), chosen: HashMap::new(), seen: Vec::new(), arrived: HashMap::new(), saved: None, before: None, listed: HashMap::new(), lists: Vec::new(), making: None, making_sleep: None }
    }

    fn info(&mut self, path: &Path, added: u64, entry: Option<&Entry>) -> BookInfo {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().replace('_', " ");
        let mut info = BookInfo { path: path.into(), title: name, added, document: is_document(path), ..BookInfo::default() };
        if let Some(entry) = entry {
            let progress = *self.progress.entry(entry.id.clone()).or_insert_with(|| Progress::from(&self.store.book(&entry.id)));
            info.known = entry.series.is_some() && entry.dictionary.is_some();
            info.dictionary = entry.dictionary == Some(true);
            info.size = entry.size;
            if !entry.title.is_empty() {
                info.title.clone_from(&entry.title);
            }
            info.author.clone_from(&entry.author);
            info.published.clone_from(&entry.published);
            info.description.clone_from(&entry.description);
            info.language.clone_from(&entry.language);
            match (&entry.series, self.listed.get(path)) {
                (Some((name, number)), _) if !name.is_empty() => (info.series, info.number) = (name.clone(), read_number(number)),
                (_, Some((name, number))) => (info.series, info.number) = (name.clone(), *number),
                _ => {}
            }
            (info.opened, info.percent, info.finished, info.slow) = (progress.opened, progress.percent, progress.finished, progress.slow);
            let chosen = self.chosen.entry(entry.id.clone()).or_insert_with(|| self.store.chosen(&entry.id));
            info.updated = *chosen != Chosen::default() || self.store.has_picked_cover(&entry.id);
            let own = [&mut info.title, &mut info.author, &mut info.published, &mut info.description];
            for (own, chosen) in own.into_iter().zip([&chosen.title, &chosen.author, &chosen.published, &chosen.description]) {
                if !chosen.is_empty() {
                    own.clone_from(chosen);
                }
            }
        }
        info
    }

    /// Has books that Kuiwi knows nothing about yet start as they were in the maker's software.
    #[allow(dead_code)]
    pub fn take_over(&mut self, before: Box<dyn Fn(&Path) -> Option<BookState>>) {
        self.before = Some(before);
    }

    /// How far a book was read before Kuiwi, unless something is known about it here already.
    fn ask_before(&mut self, path: &Path, id: &str) {
        if id.is_empty() || self.store.has_book(id) {
            return;
        }
        if let Some(state) = self.before.as_ref().and_then(|before| before(path))
            && let Err(e) = self.save(path, &state)
        {
            eprintln!("{e:#}");
        }
    }

    /// Where new books go.
    pub fn folder(&self) -> &Path {
        let first = self.roots.first().map_or(Path::new("."), PathBuf::as_path);
        if first.is_dir() { first } else { first.parent().unwrap_or(Path::new(".")) }
    }

    /// Bytes free where the books are, and in all.
    pub fn storage(&self) -> Option<(u64, u64)> {
        #[cfg(target_os = "wasi")]
        return None;
        #[cfg(not(target_os = "wasi"))]
        {
            let about = rustix::fs::statvfs(self.roots.first()?).ok()?;
            Some((about.f_bavail * about.f_frsize, about.f_blocks * about.f_frsize))
        }
    }

    fn look(&self) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        for root in &self.roots {
            if root.is_dir() { find(root, &self.leave_out, &mut paths) } else if root.is_file() { paths.push(root.clone()) }
        }
        paths.sort();
        paths
    }

    /// Whether any books have come or gone.
    pub fn has_news(&self) -> bool {
        self.look() != self.seen
    }

    /// Reads the lists that Calibre leaves beside the books or in the folder above, if they have changed.
    fn read_lists(&mut self) {
        let folders = self.roots.iter().filter(|root| root.is_dir()).flat_map(|root| [Some(root.as_path()), root.parent()]).flatten();
        let mut lists: Vec<_> = folders.map(|folder| folder.join("metadata.calibre")).filter_map(|list| stamp(&list).map(|stamp| (list, stamp))).collect();
        lists.dedup();
        if lists == self.lists {
            return;
        }
        self.listed.clear();
        for (list, _) in &lists {
            let books = File::open(list).map_err(anyhow::Error::from).and_then(|file| Ok(serde_json::from_reader::<_, Vec<Listed>>(BufReader::new(file))?));
            let books = books.unwrap_or_else(|e| {
                eprintln!("{}: {e:#}", list.display());
                Vec::new()
            });
            let folder = list.parent().unwrap_or(Path::new(""));
            self.listed.extend(books.into_iter().filter_map(|book| {
                let name = book.series.filter(|name| !name.trim().is_empty())?;
                Some((folder.join(book.lpath), (name, read_number(&book.series_index.unwrap_or(0.0).to_string()))))
            }));
        }
        self.lists = lists;
    }

    pub fn books(&mut self) -> Vec<BookInfo> {
        self.read_lists();
        let paths = self.look();
        // Those that were there before Kuiwi go by the dates of their files.
        let first = self.seen.is_empty() && self.index.is_empty();
        self.seen.clone_from(&paths);
        let now = now();
        if self.before.is_some() {
            // Those that a version without this looked into.
            let some: Vec<_> = self.index.iter().filter(|(path, entry)| !entry.asked && path.exists()).map(|(path, entry)| (path.clone(), entry.id.clone())).collect();
            for (path, id) in &some {
                self.ask_before(path, id);
                self.index.entry(path.clone()).and_modify(|entry| entry.asked = true);
            }
            if !some.is_empty()
                && let Err(e) = self.store.save_index(&self.index)
            {
                eprintln!("{e:#}");
            }
        }
        let mut books = Vec::new();
        for path in paths {
            let Some((size, modified)) = stamp(&path) else { continue };
            let entry = self.index.get(&path).filter(|entry| (entry.size, entry.modified) == (size, modified)).cloned();
            let added = match &entry {
                Some(entry) => entry.added(),
                None => *self.arrived.entry(path.clone()).or_insert_with(|| match self.index.get(&path) {
                    // Only its date is another, as when the time zone changes.
                    Some(entry) if entry.size == size => entry.added(),
                    _ if first => modified,
                    _ => now,
                }),
            };
            books.push(self.info(&path, added, entry.as_ref()));
        }
        books
    }

    pub fn look_into(&mut self, path: &Path) -> BookInfo {
        let (size, modified) = stamp(path).unwrap_or_default();
        // One that cannot be read stays in the library under its file's name, and says why when it is opened.
        let found = details(path).unwrap_or_else(|e| {
            eprintln!("{}: {e:#}", path.display());
            kuiwi_book::Details::default()
        });
        let id = fingerprint(path).unwrap_or_default();
        let known = self.index.get(path).filter(|entry| (entry.size, entry.modified) == (size, modified)).map(Entry::added);
        // One that was only moved to another folder is not new.
        let moved = || self.index.iter().find(|(old, entry)| entry.id == id && !id.is_empty() && !old.exists()).map(|(_, entry)| entry.added());
        let arrived = known.or_else(moved).or_else(|| self.arrived.get(path).copied()).unwrap_or(modified);
        self.arrived.remove(path);
        let entry = Entry {
            size,
            modified,
            arrived,
            asked: self.before.is_some(),
            id,
            title: found.title.unwrap_or_default(),
            author: found.author.unwrap_or_default(),
            published: found.published.unwrap_or_default(),
            description: found.description.unwrap_or_default(),
            language: found.language.as_deref().and_then(kuiwi_dict::language::code).unwrap_or_default().into(),
            dictionary: Some(is_dictionary(path)),
            series: Some((found.series.unwrap_or_default(), found.number.unwrap_or_default())),
        };
        self.index.insert(path.into(), entry.clone());
        self.ask_before(path, &entry.id);
        // All of it is saved each time, which takes longer than looking once there are many. The last one always is.
        if self.saved.is_none_or(|saved| saved.elapsed() > SAVE_EVERY) || self.seen.iter().all(|path| self.index.contains_key(path)) {
            self.saved = Some(Instant::now());
            if let Err(e) = self.store.save_index(&self.index) {
                eprintln!("{e:#}");
            }
        }
        self.info(path, arrived, Some(&entry))
    }

    fn id(&mut self, path: &Path) -> Result<String> {
        match self.index.get(path).map(|entry| entry.id.clone()).filter(|id| !id.is_empty()) {
            Some(id) => Ok(id),
            None => fingerprint(path),
        }
    }

    /// Makes the covers that are not there yet, one after the other. Each takes an e-reader a second or so.
    pub fn prepare_covers<'a>(&mut self, paths: impl Iterator<Item = &'a Path>, width: u32, height: u32) {
        let wanted: Vec<(PathBuf, String)> = paths.filter_map(|path| Some((path.into(), self.index.get(path)?.id.clone()))).filter(|(_, id)| !id.is_empty()).collect();
        let (store, stop) = (self.store.clone(), Arc::<AtomicBool>::default());
        if let Some(before) = self.making.replace(stop.clone()) {
            before.store(true, Ordering::Relaxed);
        }
        beside(move || {
            for (path, id) in wanted {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if let Err(e) = make_ahead(&store, &path, &id, (width, height), &stop) {
                    eprintln!("covers: {e:#}");
                    return;
                }
            }
        });
    }

    /// Makes the cover that the screen shows while it sleeps, so that nobody waits for it then.
    pub fn prepare_sleep(&mut self, path: &Path, width: u32, height: u32) {
        let Ok(id) = self.id(path) else { return };
        let (store, path, stop) = (self.store.clone(), path.to_path_buf(), Arc::<AtomicBool>::default());
        if store.has_cover(&cover_name(&id, width, height)) {
            return;
        }
        if let Some(before) = self.making_sleep.replace(stop.clone()) {
            before.store(true, Ordering::Relaxed);
        }
        beside(move || {
            // The first pages of a book have enough to do.
            std::thread::sleep(std::time::Duration::from_secs(5));
            if let Err(e) = make_ahead(&store, &path, &id, (width, height), &stop) {
                eprintln!("covers: {e:#}");
            }
        });
    }

    pub fn cover(&mut self, path: &Path, width: u32, height: u32) -> Option<Page> {
        let id = self.id(path).ok()?;
        let name = cover_name(&id, width, height);
        if let Some(cover) = self.store.cover(&name) {
            return cover;
        }
        let picked = self.store.picked_cover(&id).and_then(|file| fit_cover(&file, width, height));
        let made = picked.or_else(|| cover(path, width, height));
        if let Err(e) = self.store.save_cover(&name, made.as_ref()) {
            eprintln!("{e:#}");
        }
        made
    }

    fn stop_covers(&mut self) {
        for making in self.making.take().into_iter().chain(self.making_sleep.take()) {
            making.store(true, Ordering::Relaxed);
        }
    }

    pub fn change_details(&mut self, path: &Path, new: Option<&Offer>) -> Result<()> {
        // So that none of an older choice comes after this.
        self.stop_covers();
        let id = self.id(path)?;
        let mut chosen = Chosen::default();
        if let Some(new) = new {
            // Whatever was chosen before stays, unless there is something newer.
            chosen = self.store.chosen(&id);
            let fields = [&mut chosen.title, &mut chosen.author, &mut chosen.published, &mut chosen.description];
            for (field, new) in fields.into_iter().zip([&new.title, &new.author, &new.published, &new.description]) {
                if !new.is_empty() {
                    field.clone_from(new);
                }
            }
        }
        if new.is_none_or(|new| new.cover.is_some()) {
            self.store.pick_cover(&id, new.and_then(|new| new.cover.as_deref()))?;
        }
        self.store.save_chosen(&id, &chosen)?;
        self.chosen.insert(id, chosen);
        Ok(())
    }

    /// The books there were the last time anyone looked.
    pub fn known(&mut self) -> Vec<BookInfo> {
        let seen: Vec<(PathBuf, Entry)> = self.seen.iter().filter_map(|path| Some((path.clone(), self.index.get(path)?.clone()))).collect();
        seen.iter().map(|(path, entry)| self.info(path, 0, Some(entry))).collect()
    }

    /// Every book with what is known about it, each with its name in the store.
    #[allow(dead_code)]
    pub fn copies(&mut self) -> Vec<(String, BookInfo)> {
        let mut all = Vec::new();
        for path in self.look() {
            let mut book = match self.index.get(&path).cloned() {
                Some(entry) => self.info(&path, entry.added(), Some(&entry)),
                None => self.look_into(&path),
            };
            book.size = stamp(&path).map_or(book.size, |(size, _)| size);
            if let Ok(id) = self.id(&path) {
                all.push((id, book));
            }
        }
        all
    }

    /// Takes in what another reader has changed in the store, and when its books had come to it.
    #[allow(dead_code)]
    pub fn follow(&mut self, touched: &std::collections::BTreeSet<String>, arrived: Vec<(PathBuf, u64)>) {
        self.stop_covers();
        for id in touched {
            self.progress.remove(id);
            self.chosen.remove(id);
        }
        self.arrived.extend(arrived.into_iter().filter(|(_, when)| *when > 0));
    }

    pub fn state(&mut self, path: &Path) -> Result<BookState> {
        let id = self.id(path)?;
        Ok(self.store.book(&id))
    }

    pub fn save(&mut self, path: &Path, state: &BookState) -> Result<()> {
        let id = self.id(path)?;
        self.store.save_book(&id, state)?;
        self.progress.insert(id, Progress::from(state));
        Ok(())
    }

    pub fn page(&mut self, path: &Path, looks: &str) -> Option<Page> {
        let id = self.id(path).ok()?;
        self.store.page(&id, looks)
    }

    pub fn keep_page(&mut self, path: &Path, looks: &str, page: &Page) -> Result<()> {
        let id = self.id(path)?;
        self.store.keep_page(&id, looks, page)
    }

    pub fn delete(&mut self, path: &Path) -> Result<()> {
        if let Ok(id) = self.id(path) {
            self.store.forget_page(&id);
        }
        self.store.forget_counts(path);
        fs::remove_file(path)?;
        self.index.remove(path);
        self.store.save_index(&self.index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn books_come_and_go_and_keep_their_progress() {
        let folder = std::env::temp_dir().join(format!("kuiwi-shelf-{}", std::process::id()));
        let books = folder.join("documents");
        fs::create_dir_all(books.join("Someone")).unwrap();
        fs::create_dir_all(books.join("One.sdr")).unwrap();
        fs::write(books.join("Someone/My_book.md"), "# My book").unwrap();
        fs::write(books.join("One.sdr/notes.txt"), "not a book").unwrap();
        fs::write(books.join("song.mp3"), "not a book").unwrap();
        fs::write(books.join("My Clippings.txt"), "not a book").unwrap();
        let mut shelf = Shelf::new(vec![books.clone()], Store::open(&folder.join("data")).unwrap());

        let found = shelf.books();
        assert_eq!(found.iter().map(|book| (book.title.as_str(), book.known)).collect::<Vec<_>>(), [("My book", false)]);
        let path = found[0].path.clone();
        shelf.look_into(&path);
        shelf.save(&path, &BookState { percent: 30, opened: 9, ..BookState::default() }).unwrap();

        // As after starting again.
        let mut shelf = Shelf::new(vec![books], Store::open(&folder.join("data")).unwrap());
        let found = shelf.books();
        assert_eq!((found[0].known, found[0].percent, found[0].opened), (true, 30, 9));
        let new = |title: &str, author: &str, cover: Option<&[u8]>| Offer { title: title.into(), author: author.into(), cover: cover.map(<[u8]>::to_vec), ..Offer::default() };
        shelf.change_details(&path, Some(&new("Better", "", Some(b"picture")))).unwrap();
        shelf.change_details(&path, Some(&new("", "Someone", None))).unwrap();
        let mut shelf = Shelf::new(shelf.roots.clone(), Store::open(&folder.join("data")).unwrap());
        let found = shelf.books();
        assert_eq!((found[0].title.as_str(), found[0].author.as_str(), found[0].updated), ("Better", "Someone", true));
        shelf.change_details(&path, None).unwrap();
        let found = shelf.books();
        assert_eq!((found[0].title.as_str(), found[0].author.as_str(), found[0].updated), ("My book", "", false));
        shelf.delete(&path).unwrap();
        assert!(shelf.has_news());
        assert!(shelf.books().is_empty() && !shelf.has_news());
        fs::write(&path, "# My book").unwrap();
        shelf.look_into(&path);
        assert_eq!(shelf.books()[0].percent, 30, "adding it again brings its progress back");

        let list = r#"[{"lpath": "documents/Someone/My_book.md", "series": "Mine", "series_index": 2.5, "pages": 3}, {"lpath": "other.epub", "series": null}]"#;
        fs::write(folder.join("metadata.calibre"), list).unwrap();
        let found = shelf.books();
        assert_eq!((found[0].series.as_str(), found[0].number), ("Mine", 250));
        // From before Kuiwi looked for series.
        shelf.index.get_mut(&path).unwrap().series = None;
        let found = shelf.books();
        assert_eq!((found[0].known, found[0].percent), (false, 30));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_book_is_as_new_as_its_arrival() {
        let folder = std::env::temp_dir().join(format!("kuiwi-arrival-{}", std::process::id()));
        let books = folder.join("documents");
        fs::create_dir_all(books.join("Later")).unwrap();
        let old = UNIX_EPOCH + Duration::from_secs(1000);
        let write = |name: &str| {
            fs::write(books.join(name), name).unwrap();
            File::options().write(true).open(books.join(name)).unwrap().set_modified(old).unwrap();
        };
        let added = |shelf: &mut Shelf, name: &str| shelf.books().into_iter().find(|book| book.path == books.join(name)).unwrap().added;
        write("one.md");
        let mut shelf = Shelf::new(vec![books.clone()], Store::open(&folder.join("data")).unwrap());
        assert_eq!(added(&mut shelf, "one.md"), 1000, "it was there before Kuiwi");
        shelf.look_into(&books.join("one.md"));

        write("two.md");
        let came = added(&mut shelf, "two.md");
        assert!(came > 1000, "the date of its file is older than its arrival");
        shelf.look_into(&books.join("two.md"));
        let mut shelf = Shelf::new(vec![books.clone()], Store::open(&folder.join("data")).unwrap());
        assert_eq!((added(&mut shelf, "one.md"), added(&mut shelf, "two.md")), (1000, came));

        fs::rename(books.join("one.md"), books.join("Later/one.md")).unwrap();
        shelf.books();
        shelf.look_into(&books.join("Later/one.md"));
        assert_eq!(added(&mut shelf, "Later/one.md"), 1000, "it has only moved");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn books_start_as_they_were_in_other_software() {
        let folder = std::env::temp_dir().join(format!("kuiwi-over-{}", std::process::id()));
        let look = || -> Box<dyn Fn(&Path) -> Option<BookState>> {
            Box::new(|path| (!path.ends_with("other.md")).then(|| BookState { percent: 40, opened: 7, ..BookState::default() }))
        };
        let books = folder.join("documents");
        fs::create_dir_all(&books).unwrap();
        ["old.md", "used.md", "other.md"].iter().for_each(|name| fs::write(books.join(name), name).unwrap());
        let open = || Shelf::new(vec![books.clone()], Store::open(&folder.join("data")).unwrap());
        let percent = |shelf: &mut Shelf, name: &str| shelf.books().into_iter().find(|book| book.path == books.join(name)).unwrap().percent;
        // As a version without this left them.
        let mut shelf = open();
        ["old.md", "used.md", "other.md"].iter().for_each(|name| drop(shelf.look_into(&books.join(name))));
        shelf.save(&books.join("used.md"), &BookState { percent: 3, ..BookState::default() }).unwrap();

        let mut shelf = open();
        shelf.take_over(look());
        assert_eq!(["old.md", "used.md", "other.md"].map(|name| percent(&mut shelf, name)), [40, 3, 0], "what was read in Kuiwi counts");
        fs::write(books.join("new.md"), "new.md").unwrap();
        assert_eq!(shelf.look_into(&books.join("new.md")).percent, 40);
        // Unread again, it stays so.
        shelf.save(&books.join("old.md"), &BookState::default()).unwrap();
        let mut shelf = open();
        shelf.take_over(look());
        assert_eq!((percent(&mut shelf, "old.md"), percent(&mut shelf, "new.md")), (0, 40));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn covers_are_made_before_anyone_asks() {
        let folder = std::env::temp_dir().join(format!("kuiwi-ahead-{}", std::process::id()));
        let books = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/books");
        let mut shelf = Shelf::new(vec![books], Store::open(&folder).unwrap());
        let found = shelf.books();
        let known: Vec<_> = found.iter().map(|book| shelf.look_into(&book.path)).collect();
        shelf.prepare_covers(known.iter().map(|book| book.path.as_path()), 60, 90);
        let names: Vec<_> = known.iter().map(|book| cover_name(&shelf.id(&book.path).unwrap(), 60, 90)).collect();
        for _ in 0..600 {
            if names.iter().all(|name| shelf.store.has_cover(name)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        for (book, name) in known.iter().zip(&names) {
            let kept = shelf.store.cover(name).flatten().unwrap();
            assert_eq!((kept.width, kept.height), (60, 90), "{}", book.title);
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
