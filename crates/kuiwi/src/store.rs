//! Saves settings, and what Kuiwi knows about each book, as small files.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use kuiwi_book::Page;
use kuiwi_ui::state::{BookState, Settings};
use serde::{Serialize, de::DeserializeOwned};

use crate::shelf::Chosen;

/// Pages that are kept for opening books at once, one for each book. Each takes a few hundred KB.
const PAGES: usize = 60;
/// Counts of pages kept for each book, in different styles, and for all of them together, in bytes.
const COUNTS: usize = 3;
const ALL_COUNTS: u64 = 64_000_000;

#[derive(Clone)]
pub struct Store {
    folder: PathBuf,
}

fn sync_parent(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        let folder = path.parent().context("missing save directory")?;
        let dir = fs::File::open(folder)?;
        if let Err(e) = dir.sync_all() {
            // Some older filesystems do not implement directory fsync.
            if !matches!(e.kind(), std::io::ErrorKind::InvalidInput | std::io::ErrorKind::Unsupported) {
                return Err(e).with_context(|| format!("cannot sync {}", folder.display()));
            }
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| eprintln!("directory sync unavailable on {}: {e}", folder.display()));
        }
    }
    Ok(())
}

fn preserve(path: &Path) -> Result<()> {
    let mut other = path.with_extension("unreadable");
    let mut n = 0;
    while other.try_exists()? {
        n += 1;
        other = path.with_extension(format!("unreadable-{n}"));
    }
    fs::rename(path, other)?;
    sync_parent(path)
}

fn record<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    match serde_json::from_slice(&bytes) {
        Ok(value) => Ok(Some(value)),
        Err(e) => {
            eprintln!("cannot decode {}: {e}", path.display());
            preserve(path)?;
            Ok(None)
        }
    }
}

/// A valid committed record always wins, even if a later write was interrupted.
fn recover<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    if let Some(value) = record(path)? {
        return Ok(Some(value));
    }
    let new = path.with_extension("new");
    let Some(value) = record(&new)? else { return Ok(None) };
    match fs::rename(&new, path) {
        Ok(()) => {
            if let Err(e) = sync_parent(path) {
                eprintln!("cannot sync restored {}: {e:#}", path.display());
            }
        }
        Err(e) => eprintln!("cannot restore {} on disk: {e}", path.display()),
    }
    Ok(Some(value))
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    recover(path).unwrap_or_else(|e| {
        eprintln!("cannot read {}: {e:#}", path.display());
        None
    })
}

fn replace(path: &Path, new: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create(new).with_context(|| format!("cannot write {}", new.display()))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(new, path)?;
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    replace(path, &path.with_extension("new"), bytes)
}

pub(crate) fn write_durable(path: &Path, new: &Path, bytes: &[u8]) -> Result<()> {
    replace(path, new, bytes)?;
    sync_parent(path)
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    write_durable(path, &path.with_extension("new"), &serde_json::to_vec_pretty(value)?)
}

/// Names a book by its contents, so moving or renaming the file keeps its highlights.
pub fn fingerprint(book: &Path) -> Result<String> {
    let mut file = fs::File::open(book).with_context(|| format!("cannot open {}", book.display()))?;
    let mut start = vec![0; 64 * 1024];
    let mut read = 0;
    while read < start.len() {
        match file.read(&mut start[read..])? {
            0 => break,
            n => read += n,
        }
    }
    let length = file.metadata()?.len();
    let hash = hashed(start[..read].iter().chain(&length.to_le_bytes()));
    Ok(format!("{hash:016x}"))
}

/// FNV-1a
fn hashed<'a>(bytes: impl Iterator<Item = &'a u8>) -> u64 {
    bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

impl Store {
    pub fn open(folder: &Path) -> Result<Self> {
        for name in ["books", "counts", "covers", "details", "pages"] {
            let folder = folder.join(name);
            fs::create_dir_all(&folder).with_context(|| format!("cannot create {}", folder.display()))?;
        }
        Ok(Self { folder: folder.into() })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn book_file(&self, id: &str) -> PathBuf {
        self.folder.join("books").join(id).with_extension("json")
    }

    pub fn settings(&self) -> Settings {
        let path = self.folder.join("settings.json");
        let mut settings = read(&path).unwrap_or_else(|| {
            // Missing settings are not evidence of a pre-Kiwi library.
            let mut fresh = Settings::default();
            fresh.burrow.born = kuiwi_ui::burrow::BORN;
            fresh
        });
        settings.web.renew();
        if settings.marks.is_none() {
            // Up to 1.5 everyone had them.
            settings.marks = Some(self.has_marks());
            if path.exists()
                && let Err(e) = self.save_settings(&settings)
            {
                eprintln!("{e:#}");
            }
        }
        settings
    }

    /// Whether anything was ever highlighted or bookmarked.
    fn has_marks(&self) -> bool {
        let books = fs::read_dir(self.folder.join("books")).into_iter().flatten().flatten();
        books.map(|book| book.path()).filter(|path| {
            path.extension().is_some_and(|end| end == "json" || end == "new") && !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("._"))
        }).any(|path| {
            let path = path.with_extension("json");
            read::<BookState>(&path).is_some_and(|state| !state.bookmarks.is_empty() || !state.highlights.is_empty())
        })
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        write_json(&self.folder.join("settings.json"), settings)
    }

    pub fn book(&self, id: &str) -> BookState {
        read(&self.book_file(id)).unwrap_or_default()
    }

    /// Whether anything was ever kept about a book.
    pub fn has_book(&self, id: &str) -> bool {
        let path = self.book_file(id);
        path.exists() || (path.with_extension("new").exists() && read::<BookState>(&path).is_some())
    }

    pub fn save_book(&self, id: &str, state: &BookState) -> Result<()> {
        write_json(&self.book_file(id), state)
    }

    pub fn index<T: DeserializeOwned + Default>(&self) -> T {
        read(&self.folder.join("library.json")).unwrap_or_default()
    }

    pub fn save_index(&self, index: &impl Serialize) -> Result<()> {
        write_json(&self.folder.join("library.json"), index)
    }

    pub fn history<T: DeserializeOwned + Default>(&self) -> T {
        read(&self.folder.join("read.json")).unwrap_or_default()
    }

    pub fn save_history(&self, history: &impl Serialize) -> Result<()> {
        write_json(&self.folder.join("read.json"), history)
    }

    /// Replaces the notes saved before for the same book.
    pub fn export(&self, title: &str, text: &str) -> Result<PathBuf> {
        let folder = self.folder.join("notes");
        fs::create_dir_all(&folder)?;
        // Letters that some computers do not allow in names.
        let name: String = title.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).take(80).collect();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = name.trim_matches('.');
        let path = folder.join(format!("{}.md", if name.is_empty() { "Notes" } else { name }));
        write(&path, text.as_bytes())?;
        Ok(path)
    }

    fn chosen_file(&self, id: &str) -> PathBuf {
        self.folder.join("details").join(id).with_extension("json")
    }

    /// The details someone chose for a book.
    pub fn chosen(&self, id: &str) -> Chosen {
        read(&self.chosen_file(id)).unwrap_or_default()
    }

    pub fn save_chosen(&self, id: &str, chosen: &Chosen) -> Result<()> {
        let path = self.chosen_file(id);
        if *chosen != Chosen::default() {
            return write_json(&path, chosen);
        }
        for file in [path.with_extension("new"), path.clone()] {
            if let Err(e) = fs::remove_file(file)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(e.into());
            }
        }
        sync_parent(&path)
    }

    fn picked_file(&self, id: &str) -> PathBuf {
        self.folder.join("covers").join(format!("{id}-picked"))
    }

    pub fn has_picked_cover(&self, id: &str) -> bool {
        self.picked_file(id).is_file()
    }

    /// The picture someone chose as a book's cover.
    pub fn picked_cover(&self, id: &str) -> Option<Vec<u8>> {
        fs::read(self.picked_file(id)).ok()
    }

    /// Without a file, the book gets its own cover back.
    pub fn pick_cover(&self, id: &str, file: Option<&[u8]>) -> Result<()> {
        // The covers made from the one before.
        for entry in fs::read_dir(self.folder.join("covers"))?.flatten() {
            if entry.file_name().to_string_lossy().starts_with(&format!("{id}-")) {
                fs::remove_file(entry.path())?;
            }
        }
        file.map_or(Ok(()), |file| write(&self.picked_file(id), file))
    }

    /// A cover made earlier. The inner value is empty for a book that has none.
    pub fn cover(&self, name: &str) -> Option<Option<Page>> {
        let mut bytes = fs::read(self.folder.join("covers").join(name)).ok()?;
        if bytes.is_empty() {
            return Some(None);
        }
        if bytes.starts_with(&[0xff, 0xd8]) {
            return Page::unpacked(&bytes).map(Some);
        }
        // As older versions kept them, with nothing packed.
        let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        let (width, height) = (number(0)?, number(4)?);
        let gray = bytes.split_off(8);
        // Anything else is damaged, and is made again.
        let valid = !gray.is_empty() && (width as usize).checked_mul(height as usize) == Some(gray.len());
        let cover = valid.then_some(Page { width, height, gray, cover: true })?;
        if let Err(e) = self.save_cover(name, Some(&cover)) {
            eprintln!("cover: {e:#}");
        }
        Some(Some(cover))
    }

    pub fn save_cover(&self, name: &str, cover: Option<&Page>) -> Result<()> {
        let bytes = cover.map(|cover| cover.packed().context("a cover cannot be kept")).transpose()?.unwrap_or_default();
        write(&self.folder.join("covers").join(name), &bytes)
    }

    /// The file of a cover for a book that was made for another size, if it is not much smaller than `width`.
    pub fn similar_cover(&self, id: &str, width: u32) -> Option<Vec<u8>> {
        let start = format!("{id}-");
        let size = |name: &str| name.strip_prefix(&start)?.split_once('x')?.0.parse::<u32>().ok().filter(|own| own * 5 >= width * 4);
        let all = fs::read_dir(self.folder.join("covers")).ok()?.flatten().filter_map(|file| Some((size(file.file_name().to_str()?)?, file.path())));
        // Smaller ones are quicker.
        let (_, path) = all.min()?;
        fs::read(path).ok().filter(|file| file.starts_with(&[0xff, 0xd8]))
    }

    pub fn has_cover(&self, name: &str) -> bool {
        self.folder.join("covers").join(name).is_file()
    }

    /// The same as `save_cover`, beside someone who may be saving that one too.
    pub fn save_cover_ahead(&self, name: &str, cover: Option<&Page>) -> Result<()> {
        let bytes = cover.map(|cover| cover.packed().context("a cover cannot be kept")).transpose()?.unwrap_or_default();
        let path = self.folder.join("covers").join(name);
        replace(&path, &path.with_extension("ahead"), &bytes)
    }

    /// The screen as `keep_page` got it, if `looks` is still the same.
    pub fn page(&self, id: &str, looks: &str) -> Option<Page> {
        let bytes = fs::read(self.folder.join("pages").join(id)).ok()?;
        let (hash, rest) = bytes.split_at_checked(8)?;
        let (width, rest) = rest.split_at_checked(4)?;
        let (height, packed) = rest.split_at_checked(4)?;
        if hash != hashed(looks.as_bytes().iter()).to_le_bytes() {
            return None;
        }
        let [width, height] = [width, height].map(|number| u32::from_le_bytes(number.try_into().unwrap_or_default()));
        let size = (width as usize).checked_mul(height as usize).filter(|size| *size < 100_000_000)?;
        let gray = lz4_flex::block::decompress(packed, size).ok()?;
        (gray.len() == size).then_some(Page { width, height, gray, cover: false })
    }

    pub fn keep_page(&self, id: &str, looks: &str, page: &Page) -> Result<()> {
        let folder = self.folder.join("pages");
        let mut bytes = hashed(looks.as_bytes().iter()).to_le_bytes().to_vec();
        bytes.extend(page.width.to_le_bytes());
        bytes.extend(page.height.to_le_bytes());
        bytes.extend(lz4_flex::block::compress(&page.gray));
        write(&folder.join(id), &bytes)?;
        let mut kept: Vec<_> = fs::read_dir(&folder)?.flatten().filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file.path()))).collect();
        if kept.len() > PAGES {
            kept.sort();
            for (_, path) in &kept[..kept.len() - PAGES] {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    fn count_file(&self, book: &Path, looks: &str) -> PathBuf {
        let hash = |text: &[u8]| hashed(text.iter());
        self.folder.join("counts").join(format!("{:016x}-{:016x}", hash(book.as_os_str().as_encoded_bytes()), hash(looks.as_bytes())))
    }

    /// Where the pages of a book begin and end, as `keep_count` got it.
    pub fn count(&self, book: &Path, looks: &str) -> Option<Vec<u8>> {
        let path = self.count_file(book, looks);
        let bytes = fs::read(&path).ok()?;
        // Those that are used stay the longest.
        let _ = fs::File::options().append(true).open(&path).and_then(|file| file.set_modified(std::time::SystemTime::now()));
        Some(bytes)
    }

    /// Goes by the path, as a web serial is still the same book when there is more of it.
    pub fn keep_count(&self, book: &Path, looks: &str, count: &[u8]) -> Result<()> {
        let path = self.count_file(book, looks);
        write(&path, count)?;
        let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let ours = name(&path)[..17].to_string();
        let mut kept: Vec<_> = fs::read_dir(self.folder.join("counts"))?
            .flatten()
            .filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file.metadata().ok()?.len(), file.path())))
            .filter(|(.., other)| *other != path)
            .collect();
        kept.sort_by(|a, b| b.cmp(a));
        let (mut same, mut all) = (1, count.len() as u64);
        for (_, size, other) in kept {
            same += usize::from(name(&other).starts_with(&ours));
            all += size;
            if all > ALL_COUNTS || same > COUNTS && name(&other).starts_with(&ours) {
                fs::remove_file(other)?;
            }
        }
        Ok(())
    }

    pub fn forget_counts(&self, book: &Path) {
        let path = self.count_file(book, "");
        let ours = path.file_name().unwrap_or_default().to_string_lossy()[..17].to_string();
        for file in fs::read_dir(self.folder.join("counts")).into_iter().flatten().flatten() {
            if file.file_name().to_string_lossy().starts_with(&ours) {
                let _ = fs::remove_file(file.path());
            }
        }
    }

    pub fn forget_page(&self, id: &str) {
        let _ = fs::remove_file(self.folder.join("pages").join(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_saves_recover_only_when_the_main_record_is_unusable() {
        let folder = std::env::temp_dir().join(format!("kuiwi-recover-{}", std::process::id()));
        let store = Store::open(&folder).unwrap();
        fs::write(folder.join("settings.json"), b"").unwrap();
        fs::write(folder.join("settings.unreadable"), b"earlier damage").unwrap();
        fs::write(folder.join("settings.new"), br#"{"burrow":{"born":1,"coins":13,"coin_pages":24}}"#).unwrap();
        fs::write(folder.join("read.new"), b"[1,2]").unwrap();
        fs::write(store.book_file("first").with_extension("new"), br#"{"percent":43,"bookmarks":[{"place":"1","text":"a","at":1}]}"#).unwrap();
        assert!(store.has_book("first"), "stock progress must not replace pending Kuiwi progress");
        let settings = store.settings();
        assert_eq!((settings.burrow.balance(), settings.burrow.coin_pages, settings.marks), (13, 24, Some(true)));
        assert_eq!(fs::read(folder.join("settings.unreadable")).unwrap(), b"earlier damage");
        assert_eq!(store.history::<Vec<u32>>(), [1, 2]);
        assert_eq!(store.book("first").percent, 43);
        assert!(store.book_file("first").is_file());
        assert!(!folder.join("read.new").exists());
        fs::write(folder.join("read.new"), b"[3]").unwrap();
        assert_eq!(store.history::<Vec<u32>>(), [1, 2], "a committed file wins");
        fs::write(folder.join("read.json"), b"\xff").unwrap();
        fs::write(folder.join("read.new"), br#"["wrong type"]"#).unwrap();
        assert!(store.history::<Vec<u32>>().is_empty());
        assert!(!folder.join("read.json").exists());
        assert_eq!(fs::read(folder.join("read.unreadable")).unwrap(), b"\xff");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn usb_transfers_default_to_automatic_and_remember_charge_only() {
        use kuiwi_ui::state::UsbTransfer;
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.usb_transfer, UsbTransfer::Automatic);
        settings.usb_transfer = UsbTransfer::ChargeOnly;
        let saved = serde_json::to_vec(&settings).unwrap();
        assert_eq!(serde_json::from_slice::<Settings>(&saved).unwrap().usb_transfer, UsbTransfer::ChargeOnly);
    }

    #[test]
    fn an_order_from_another_version_leaves_other_settings_alone() {
        let settings: kuiwi_ui::state::Settings = serde_json::from_str(r#"{"shelf":{"grid":false,"sort":"Colour"}}"#).unwrap();
        assert_eq!((settings.shelf.view, settings.shelf.sort), (kuiwi_ui::state::View::List, kuiwi_ui::state::Sort::Recent));
        let again = serde_json::to_string(&kuiwi_ui::state::View::Compact).unwrap();
        assert_eq!(serde_json::from_str::<kuiwi_ui::state::View>(&again).unwrap(), kuiwi_ui::state::View::Compact);
        let title: kuiwi_ui::state::Sort = serde_json::from_str(r#""Title""#).unwrap();
        assert_eq!(title, kuiwi_ui::state::Sort::Title);
    }

    #[test]
    fn how_often_it_flashes_survives_from_when_it_was_a_switch() {
        let read = |text: &str| serde_json::from_str::<Settings>(text).unwrap().flash_every;
        assert_eq!([read(r#"{"full_refresh":true}"#), read(r#"{"full_refresh":false}"#), read("{}")], [1, 12, 12]);
        let chosen = Settings { flash_every: 0, ..Settings::default() };
        assert_eq!(read(&serde_json::to_string(&chosen).unwrap()), 0);
    }

    #[test]
    fn what_is_saved_comes_back_even_after_renaming_the_book() {
        let folder = std::env::temp_dir().join(format!("kuiwi-store-{}", std::process::id()));
        let store = Store::open(&folder).unwrap();
        let (a, b) = (folder.join("a.md"), folder.join("b.md"));
        fs::write(&a, "a book").unwrap();
        let settings = Settings { clock: true, ..Settings::default() };
        let state = BookState { percent: 42, ..BookState::default() };
        store.save_settings(&settings).unwrap();
        store.save_book(&fingerprint(&a).unwrap(), &state).unwrap();
        fs::rename(&a, &b).unwrap();
        let id = fingerprint(&b).unwrap();
        let decided = |on| Settings { marks: Some(on), ..settings.clone() };
        assert_eq!((store.settings(), store.book(&id)), (decided(false), state.clone()));
        // From before that was a setting.
        store.save_settings(&settings).unwrap();
        let marked: BookState = serde_json::from_str(r#"{"bookmarks":[{"place":"1","text":"a","at":1}]}"#).unwrap();
        store.save_book(&id, &marked).unwrap();
        assert_eq!(store.settings(), decided(true));

        fs::write(store.book_file(&id), "{ broken").unwrap();
        assert_eq!(store.book(&id), BookState::default());
        assert!(store.book_file(&id).with_extension("unreadable").exists());

        let notes = store.export("../What: a \"title\"?", "# Notes").unwrap();
        assert_eq!(notes, folder.join("notes/What a title .md").with_file_name(notes.file_name().unwrap()));
        assert_eq!(fs::read_to_string(&notes).unwrap(), "# Notes");

        let cover = Page { width: 60, height: 80, gray: (0..4800).map(|n| (n % 60 * 4) as u8).collect(), cover: true };
        store.save_cover("with", Some(&cover)).unwrap();
        store.save_cover("without", None).unwrap();
        let kept = store.cover("with").unwrap().unwrap();
        assert_eq!((kept.width, kept.height, kept.cover), (60, 80, true));
        assert!(kept.gray.iter().zip(&cover.gray).all(|(kept, gray)| kept.abs_diff(*gray) < 12));
        assert!(fs::metadata(folder.join("covers/with")).unwrap().len() < 2400);
        // As older versions left them.
        fs::write(folder.join("covers/old"), [2, 0, 0, 0, 1, 0, 0, 0, 7, 9]).unwrap();
        assert_eq!(store.cover("old").unwrap().unwrap().gray, [7, 9]);
        assert!(store.cover("without").unwrap().is_none());
        assert!(store.cover("unknown").is_none());
        let page = Page { width: 40, height: 50, gray: (0..2000).map(|n| (n / 90) as u8).collect(), cover: false };
        store.keep_page("b1", "large", &page).unwrap();
        assert_eq!(store.page("b1", "large").unwrap().gray, page.gray);
        assert!(store.page("b1", "small").is_none() && store.page("b2", "large").is_none());
        let file = folder.join("pages/b1");
        let half = fs::read(&file).unwrap();
        fs::write(&file, &half[..half.len() / 2]).unwrap();
        assert!(store.page("b1", "large").is_none());
        let (serial, other) = (Path::new("a/serial.epub"), Path::new("a/other.epub"));
        for looks in ["1", "2", "3", "4"] {
            store.keep_count(other, looks, b"other").unwrap();
            store.keep_count(serial, looks, looks.as_bytes()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(["1", "2", "3", "4"].map(|looks| store.count(serial, looks).is_some()), [false, true, true, true]);
        assert_eq!(store.count(serial, "4").unwrap(), b"4");
        store.forget_counts(serial);
        assert!(store.count(serial, "4").is_none() && store.count(other, "4").is_some());
        store.save_cover("b1-10x10", None).unwrap();
        store.pick_cover("b1", Some(b"picture")).unwrap();
        assert!(store.cover("b1-10x10").is_none() && store.has_picked_cover("b1"));
        assert_eq!(store.picked_cover("b1").unwrap(), b"picture");
        store.pick_cover("b1", None).unwrap();
        assert!(!store.has_picked_cover("b1") && store.cover("with").is_some());
        fs::remove_dir_all(&folder).unwrap();
    }
}
