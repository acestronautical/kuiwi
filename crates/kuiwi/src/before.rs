//! What the maker's software knew about books: which were read, and how far. It is only looked at, and never changed.

use std::{
    cell::OnceCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use kuiwi_ui::state::{BookState, Left};
use rusqlite::{Connection, OpenFlags};

/// Finds out how far a book was read.
pub type Before = Box<dyn Fn(&Path) -> Option<BookState>>;

/// Opens a database without writing anything next to it, not even for a moment.
fn open(path: &Path, spare: &Path) -> Result<Connection> {
    let log = |path: &Path| PathBuf::from(format!("{}-wal", path.display()));
    let waiting = fs::metadata(log(path)).is_ok_and(|about| about.len() > 0);
    if !waiting {
        let name = path.to_string_lossy().replace('%', "%25").replace('?', "%3f").replace('#', "%23");
        return Ok(Connection::open_with_flags(format!("file:{name}?immutable=1"), OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI)?);
    }
    // The latest changes are in a file of their own, and taking them in would write to the original.
    fs::copy(path, spare)?;
    fs::copy(log(path), log(spare))?;
    let copy = Connection::open(spare);
    // It stays open without its name.
    Ok(copy?)
}

fn forget(spare: &Path) {
    for end in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{end}", spare.display()));
    }
}

/// `percent` is from 0 to 100, and `opened` is in seconds since 1970.
fn state(percent: f64, finished: bool, opened: u64, left: Option<Left>) -> Option<BookState> {
    let started = finished || percent > 0.0;
    let percent = if finished { 100 } else { (percent.round() as usize).clamp(1, 100) };
    started.then(|| BookState { percent, finished, opened, left, ..BookState::default() })
}

/// What the library of a Kindle says about a book.
struct Entry {
    /// Nothing where it does not know.
    percent: Option<f64>,
    opened: u64,
    is_started: bool,
    is_read: bool,
    /// Someone chose Mark as Unread.
    is_unread: bool,
}

/// From the library of a Kindle, `cc.db`, from where newer ones note what someone marks as read, `fmcache.db`, and from the folders that
/// Kindles keep beside books. `drive` is where the Kindle's own drive is, which it calls `/mnt/us`.
#[cfg_attr(feature = "kobo", allow(dead_code))]
pub fn kindle(library: PathBuf, marks: PathBuf, spare: PathBuf, drive: PathBuf) -> Before {
    let entries = OnceCell::new();
    Box::new(move |book| {
        let entries = entries.get_or_init(|| {
            let found = entries_of(&library, &marks, &spare);
            forget(&spare);
            found.unwrap_or_else(|e| {
                println!("the library of the original software cannot be read: {e:#}");
                HashMap::new()
            })
        });
        let entry = book.strip_prefix(&drive).ok().and_then(|book| entries.get(&Path::new("/mnt/us").join(book)));
        combined(entry, last_page(book))
    })
}

/// Where a book was open last.
#[derive(Clone, Copy, Debug)]
struct Page {
    /// In the text of its file.
    position: u32,
    /// Of that text, from 0 to 1.
    share: f64,
    /// In seconds since 1970.
    when: u64,
}

/// The files beside a book are written each time it is closed. The library can be behind, or have been made anew.
fn combined(entry: Option<&Entry>, page: Option<Page>) -> Option<BookState> {
    /// Less than this is only a look at the first pages.
    const LOOK: f64 = 0.02;
    /// More than this is what comes after the end.
    const END: f64 = 0.97;
    let Some(entry) = entry else {
        let Page { position, share, when } = page?;
        return state(share * 100.0, share >= END, when, Some(Left { share: share as f32, link: None, position: Some(position) }));
    };
    if entry.is_unread {
        return None;
    }
    let known = entry.percent.filter(|percent| *percent > 0.0);
    let percent = known.or_else(|| page.map(|page| page.share * 100.0).filter(|percent| entry.percent.is_none() || *percent >= LOOK * 100.0));
    let is_read = entry.is_read || percent.is_some_and(|percent| percent >= if known.is_some() { 99.0 } else { END * 100.0 });
    let left = page.map(|page| Left { share: page.share as f32, link: None, position: Some(page.position) });
    let left = left.or(known.map(|percent| Left { share: (percent / 100.0).min(1.0) as f32, link: None, position: None }));
    // Opened, and closed again on the first page.
    let percent = percent.unwrap_or(if entry.is_started { 0.5 } else { 0.0 });
    let opened = entry.opened.max(page.map_or(0, |page| page.when));
    state(percent, is_read, opened, left)
}

fn entries_of(library: &Path, marks: &Path, spare: &Path) -> Result<HashMap<PathBuf, Entry>> {
    let marks = marked(marks, spare).unwrap_or_default();
    forget(spare);
    let library = open(library, spare)?;
    // Older ones do not have this.
    let has_state = library.prepare("SELECT p_readState FROM Entries LIMIT 0").is_ok();
    let state_of = if has_state { "p_readState" } else { "NULL" };
    let mut books = library.prepare(&format!("SELECT p_location, p_percentFinished, p_lastAccess, {state_of}, p_cdeKey FROM Entries WHERE p_location IS NOT NULL"))?;
    let books = books.query_map([], |book| {
        let number = |n: usize| book.get::<_, Option<f64>>(n).ok().flatten();
        let mark = book.get::<_, Option<String>>(4).ok().flatten().and_then(|key| marks.get(&key).copied());
        let stage = number(3).unwrap_or(0.0);
        let entry = Entry {
            percent: number(1).filter(|percent| *percent >= 0.0),
            opened: number(2).unwrap_or(0.0).max(0.0) as u64,
            is_started: stage > 0.0,
            // There are others, whose meaning is not known.
            is_read: mark == Some(true) || stage == 2.0,
            is_unread: mark == Some(false),
        };
        Ok((PathBuf::from(book.get::<_, String>(0)?), entry))
    })?;
    Ok(books.flatten().collect())
}

/// From the folder that a Kindle keeps beside a book.
fn last_page(book: &Path) -> Option<Page> {
    let files = fs::read_dir(book.with_extension("sdr")).ok()?.flatten().map(|file| file.path());
    let notes = files.filter(|file| file.extension().is_some_and(|end| ["mbs", "mbp1", "azw3f", "azw3r", "yjf", "yjr"].iter().any(|known| end == *known)));
    let (position, when) = notes.filter_map(|file| last_position(&fs::read(file).ok()?)).max_by_key(|(_, when)| *when)?;
    let length = kuiwi_book::text_length(book).filter(|length| *length > 0)?;
    Some(Page { position, share: (f64::from(position) / f64::from(length)).min(1.0), when })
}

/// Finds `lpr`, the last page read, in one of those files: where in the text it was, and when in seconds since 1970.
fn last_position(file: &[u8]) -> Option<(u32, u64)> {
    const NAME: &[u8] = b"\xfe\0\0\x03lpr";
    let at = file.windows(NAME.len()).position(|part| part == NAME)? + NAME.len();
    let mut rest = &file[at..];
    // Newer ones begin with a version.
    if let [7, _, after @ ..] = rest {
        rest = after;
    }
    let [3, 0, high, low, text @ ..] = rest else { return None };
    let (text, after) = text.split_at_checked(usize::from(u16::from_be_bytes([*high, *low])))?;
    // As in "8674:8674:5:REFU", or only the number.
    let position = std::str::from_utf8(text).ok()?.split(':').next()?.parse().ok()?;
    let when = if let [2, time @ ..] = after { time.first_chunk().map_or(0, |time| i64::from_be_bytes(*time)) } else { 0 };
    Some((position, u64::try_from(when).unwrap_or(0) / 1000))
}

/// Whether books were marked as read or not, by the number Amazon gives them.
fn marked(path: &Path, spare: &Path) -> Result<HashMap<String, bool>> {
    let marks = open(path, spare)?;
    let mut records = marks.prepare("SELECT record FROM records WHERE schema_name = 'mar_content_readstate_update_success' ORDER BY created_timestamp")?;
    let records = records.query_map([], |record| record.get::<_, String>(0))?;
    let read = |record: String| {
        let record: serde_json::Value = serde_json::from_str(&record).ok()?;
        Some((record["updated_asin"].as_str()?.to_string(), record["read_state"].as_str()? == "READ"))
    };
    Ok(records.flatten().filter_map(read).collect())
}

/// From the library of a Kobo, `KoboReader.sqlite`.
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
pub fn kobo(library: PathBuf, spare: PathBuf) -> Before {
    let books = OnceCell::new();
    Box::new(move |book| {
        let books = books.get_or_init(|| {
            let found = kobo_books(&library, &spare);
            forget(&spare);
            found.unwrap_or_else(|e| {
                println!("the library of the original software cannot be read: {e:#}");
                HashMap::new()
            })
        });
        books.get(book).cloned()
    })
}

fn kobo_books(library: &Path, spare: &Path) -> Result<HashMap<PathBuf, BookState>> {
    let library = open(library, spare)?;
    let mut books =
        library.prepare("SELECT ContentID, ReadStatus, ___PercentRead, DateLastRead, ChapterIDBookmarked FROM content WHERE ContentType = 6 AND ContentID LIKE 'file://%'")?;
    let books = books.query_map([], |book| {
        let number = |n: usize| book.get::<_, Option<f64>>(n).ok().flatten().unwrap_or(0.0);
        let text = |n: usize| book.get::<_, Option<String>>(n).ok().flatten();
        let opened = text(3).and_then(|date| chrono::NaiveDateTime::parse_from_str(date.get(..19)?, "%Y-%m-%dT%H:%M:%S").ok());
        let opened = opened.map_or(0, |date| date.and_utc().timestamp().max(0) as u64);
        // As in "OEBPS/chapter-7.xhtml#kobo.35.5". Other kinds of books have the name of the book before that.
        let link = text(4).map(|link| link.rsplit_once("!!").map_or(link.clone(), |(_, link)| link.into())).filter(|link| link.find('#').is_some_and(|at| at > 0));
        let status = number(1);
        // Somewhere at the start, for one that is not even at 1 percent.
        let percent = number(2).max(if status == 1.0 { 0.5 } else { 0.0 });
        // One that was read to the end does not say where that was.
        let left = (number(2) > 0.0 || link.is_some()).then_some(Left { share: (percent / 100.0) as f32, link, position: None });
        let known = if status > 0.0 { state(percent, status == 2.0, opened, left) } else { None };
        Ok((PathBuf::from(book.get::<_, String>(0)?.trim_start_matches("file://")), known))
    })?;
    Ok(books.flatten().filter_map(|(path, known)| Some((path, known?))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("kuiwi-before-{name}-{}", std::process::id()))
    }

    #[test]
    fn a_kindle_says_what_was_read() {
        let (library, marks, spare) = (place("cc?.db"), place("fm.db"), place("spare"));
        let db = Connection::open(&library).unwrap();
        db.execute_batch(
            "CREATE TABLE Entries (p_uuid PRIMARY KEY NOT NULL, p_location, p_percentFinished, p_lastAccess, p_readState, p_cdeKey);
             INSERT INTO Entries VALUES (1, '/mnt/us/documents/Half.azw3', 47.6, 1700000000, 1, 'A'), (2, '/mnt/us/documents/New.azw3', 0, 1700000001, NULL, 'B'),
                (3, '/mnt/us/documents/Read.mobi', 12.0, 1700000002, 2, 'C'), (4, '/mnt/us/documents/Marked.mobi', -1, 1700000003, 1, 'D'),
                (5, '/mnt/us/documents/End.azw3', 99.5, 1700000004, 1, 'E'), (6, '/mnt/us/documents/Unmarked.azw3', 80, 1700000005, 2, 'F'),
                (7, NULL, 50, 5, 1, 'G'), (8, '/mnt/us/documents/Opened.azw3', NULL, 1700000006, 1, NULL);",
        )
        .unwrap();
        let db = Connection::open(&marks).unwrap();
        db.execute_batch(
            "CREATE TABLE records (schema_name, record, created_timestamp);
             INSERT INTO records VALUES ('mar_content_readstate_update_success', '{\"updated_asin\": \"D\", \"read_state\": \"READ\"}', 1),
                ('mar_content_readstate_update_success', '{\"updated_asin\": \"F\", \"read_state\": \"READ\"}', 2),
                ('mar_content_readstate_update_success', '{\"updated_asin\": \"F\", \"read_state\": \"UNREAD\"}', 3), ('other', 'x', 4);",
        )
        .unwrap();
        drop(db);
        let before = std::fs::read(&library).unwrap();
        let ask = |library: &Path, marks: &Path| kindle(library.into(), marks.into(), spare.clone(), "/drive".into());
        let found = ask(&library, &marks);
        let book = |name: &str| found(Path::new(&format!("/drive/documents/{name}"))).map(|book| (book.percent, book.finished, book.opened));
        assert_eq!((book("Half.azw3"), book("New.azw3"), book("Read.mobi")), (Some((48, false, 1_700_000_000)), None, Some((100, true, 1_700_000_002))));
        assert_eq!((book("Marked.mobi"), book("End.azw3"), book("Unmarked.azw3")), (Some((100, true, 1_700_000_003)), Some((100, true, 1_700_000_004)), None));
        assert_eq!((book("Opened.azw3"), book("Other.azw3")), (Some((1, false, 1_700_000_006)), None));
        assert_eq!(found(Path::new("/drive/documents/Half.azw3")).unwrap().left, Some(Left { share: 0.476, link: None, position: None }));
        assert_eq!(std::fs::read(&library).unwrap(), before, "it is as it was");
        // One without that note, and none at all.
        assert_eq!(ask(&library, Path::new("/nowhere"))(Path::new("/drive/documents/Unmarked.azw3")).unwrap().percent, 100);
        assert!(ask(Path::new("/nowhere"), &marks)(Path::new("/drive/documents/Half.azw3")).is_none());
        [library, marks].iter().for_each(|file| std::fs::remove_file(file).unwrap());
    }

    #[test]
    fn the_files_beside_a_book_know_its_last_page() {
        let new = b"\xfe\0\0\x03fpr\x03\0\0\x049000\x02\xff\xff\xff\xff\xff\xff\xff\xff\xff\xfe\0\0\x03lpr\x07\x02\x03\0\0\x0c8674:8674:5:\x02\0\0\x01\x8b\xcf\xe5\x68\0\xff";
        assert_eq!(last_position(new), Some((8674, 1_700_000_000)));
        assert_eq!(last_position(b"\xfe\0\0\x03lpr\x03\0\0\x0521570\xff"), Some((21570, 0)));
        assert_eq!((last_position(b"\xfe\0\0\x03lpr\x03\0\xff\xff1"), last_position(b"lpr")), (None, None));
    }

    #[test]
    fn the_last_page_makes_up_for_what_the_library_lacks() {
        let entry = |percent: Option<f64>, stage: u8| Entry { percent, opened: 5, is_started: stage > 0, is_read: stage > 1, is_unread: false };
        let page = |(share, when): (f64, u64)| Page { position: 7, share, when };
        let says = |entry: Option<Entry>, at: Option<(f64, u64)>| combined(entry.as_ref(), at.map(page)).map(|book| (book.percent, book.finished, book.left.map(|left| left.share)));
        assert_eq!(says(None, Some((0.4, 9))), Some((40, false, Some(0.4))));
        assert_eq!(says(None, Some((0.98, 9))), Some((100, true, Some(0.98))));
        assert_eq!(says(None, None), None);
        // A library that was made anew has 0 for every book.
        assert_eq!(says(Some(entry(Some(0.0), 0)), Some((0.4, 9))), Some((40, false, Some(0.4))));
        assert_eq!(says(Some(entry(Some(0.0), 0)), Some((0.003, 9))), None, "only looked at");
        assert_eq!(says(Some(entry(None, 1)), Some((0.003, 9))), Some((1, false, Some(0.003))));
        assert_eq!(says(Some(entry(Some(60.0), 1)), Some((0.55, 9))), Some((60, false, Some(0.55))));
        assert_eq!(says(Some(entry(Some(30.0), 2)), Some((0.3, 9))), Some((100, true, Some(0.3))), "marked as read, and its place is kept");
        assert_eq!(says(Some(Entry { is_unread: true, ..entry(Some(60.0), 2) }), Some((0.6, 9))), None);
        assert_eq!(combined(Some(&entry(Some(60.0), 1)), Some(page((0.6, 9)))).unwrap().opened, 9);
    }

    #[test]
    fn a_kobo_says_where_reading_stopped() {
        let (library, spare) = (place("kobo.sqlite"), place("kobo-spare"));
        let db = Connection::open(&library).unwrap();
        // Kept open, so that what is new stays in the other file.
        db.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
             CREATE TABLE content (ContentID, ContentType, ReadStatus, ___PercentRead, DateLastRead, ChapterIDBookmarked);
             INSERT INTO content VALUES ('file:///mnt/onboard/A & B/Half.kepub.epub', 6, 1, 42, '2026-12-30T01:24:26Z', 'OEBPS/c26.xhtml#kobo.35.5'),
                ('file:///mnt/onboard/Read.epub', 6, 2, 0, '2026-12-06T01:20:42.328', '#'), ('file:///mnt/onboard/New.epub', 6, 0, 0, NULL, NULL),
                ('3e8228fe-ae8b', 6, 2, 0, NULL, '#'), ('file:///mnt/onboard/Read.epub', 9, 1, 5, NULL, NULL);",
        )
        .unwrap();
        let files = || ["", "-wal"].map(|end| std::fs::read(format!("{}{end}", library.display())).unwrap());
        let before = files();
        let found = kobo_books(&library, &spare).unwrap();
        forget(&spare);
        assert_eq!(files(), before, "it is as it was");
        assert!(!spare.exists());
        assert_eq!(found.len(), 2);
        let half = &found[Path::new("/mnt/onboard/A & B/Half.kepub.epub")];
        assert_eq!((half.percent, half.finished, half.opened), (42, false, 1_798_593_866));
        assert_eq!(half.left, Some(Left { share: 0.42, link: Some("OEBPS/c26.xhtml#kobo.35.5".into()), position: None }));
        let read = &found[Path::new("/mnt/onboard/Read.epub")];
        assert_eq!((read.percent, read.finished, &read.left), (100, true, &None));
        assert_eq!(kobo(library.clone(), spare)(Path::new("/mnt/onboard/Read.epub")).as_ref(), Some(read));
        drop(db);
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", library.display()));
        }
    }
}
