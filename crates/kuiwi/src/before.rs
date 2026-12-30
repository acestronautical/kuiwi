//! What the maker's software knew about books: which were read, and how far. It is only looked at, and never changed.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use kuiwi_ui::state::{BookState, Left};
use rusqlite::{Connection, OpenFlags};

pub type Before = HashMap<PathBuf, BookState>;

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

/// Where reading stopped. `percent` is from 0 to 100, and `opened` is in seconds since 1970.
fn state(percent: f64, finished: bool, opened: u64, link: Option<String>) -> Option<BookState> {
    let percent = percent.clamp(0.0, 100.0);
    // The last pages are often left out.
    let finished = finished || percent >= 99.0;
    let started = finished || percent > 0.0 || link.is_some();
    // One that is read starts over.
    let left = (!finished).then_some(Left { share: (percent / 100.0) as f32, link });
    started.then(|| BookState { percent: if finished { 100 } else { (percent.round() as usize).max(1) }, finished, opened, left, ..BookState::default() })
}

/// From the library of a Kindle, `cc.db`, and where newer ones note what someone marks as read, `fmcache.db`.
#[cfg_attr(feature = "kobo", allow(dead_code))]
pub fn kindle(library: &Path, marks: &Path, spare: &Path) -> Result<Before> {
    let marks = marked(marks, spare).unwrap_or_default();
    forget(spare);
    let read = || -> Result<Before> {
        let library = open(library, spare)?;
        // Older ones do not have this.
        let has_state = library.prepare("SELECT p_readState FROM Entries LIMIT 0").is_ok();
        let state_of = if has_state { "p_readState" } else { "NULL" };
        let mut books = library.prepare(&format!("SELECT p_location, p_percentFinished, p_lastAccess, {state_of}, p_cdeKey FROM Entries WHERE p_location IS NOT NULL"))?;
        let books = books.query_map([], |book| {
            let number = |n: usize| book.get::<_, Option<f64>>(n).ok().flatten().unwrap_or(0.0);
            let marked = book.get::<_, Option<String>>(4).ok().flatten().and_then(|key| marks.get(&key).copied());
            let (percent, stage) = (number(1), number(3));
            let known = match marked {
                Some(false) => None,
                marked => state(percent.max(if stage > 0.0 { 0.5 } else { 0.0 }), marked == Some(true) || stage >= 2.0, number(2).max(0.0) as u64, None),
            };
            Ok((PathBuf::from(book.get::<_, String>(0)?), known))
        })?;
        Ok(books.flatten().filter_map(|(path, known)| Some((path, known?))).collect())
    };
    let found = read();
    forget(spare);
    found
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
pub fn kobo(library: &Path, spare: &Path) -> Result<Before> {
    let read = || -> Result<Before> {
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
            let known = if status > 0.0 { state(percent, status == 2.0, opened, link) } else { None };
            Ok((PathBuf::from(book.get::<_, String>(0)?.trim_start_matches("file://")), known))
        })?;
        Ok(books.flatten().filter_map(|(path, known)| Some((path, known?))).collect())
    };
    let found = read();
    forget(spare);
    found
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
        let found = kindle(&library, &marks, &spare).unwrap();
        let book = |name: &str| found.get(Path::new(&format!("/mnt/us/documents/{name}"))).map(|book| (book.percent, book.finished, book.opened));
        assert_eq!((book("Half.azw3"), book("New.azw3"), book("Read.mobi")), (Some((48, false, 1_700_000_000)), None, Some((100, true, 1_700_000_002))));
        assert_eq!((book("Marked.mobi"), book("End.azw3"), book("Unmarked.azw3")), (Some((100, true, 1_700_000_003)), Some((100, true, 1_700_000_004)), None));
        assert_eq!((book("Opened.azw3"), found.len()), (Some((1, false, 1_700_000_006)), 5));
        assert_eq!(std::fs::read(&library).unwrap(), before, "it is as it was");
        // One without that note, and none at all.
        assert_eq!(kindle(&library, Path::new("/nowhere"), &spare).unwrap()[Path::new("/mnt/us/documents/Unmarked.azw3")].percent, 100);
        assert!(kindle(Path::new("/nowhere"), &marks, &spare).is_err());
        [library, marks].iter().for_each(|file| std::fs::remove_file(file).unwrap());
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
        let found = kobo(&library, &spare).unwrap();
        assert_eq!(files(), before, "it is as it was");
        assert!(!spare.exists());
        assert_eq!(found.len(), 2);
        let half = &found[Path::new("/mnt/onboard/A & B/Half.kepub.epub")];
        assert_eq!((half.percent, half.finished, half.opened), (42, false, 1_798_593_866));
        assert_eq!(half.left, Some(Left { share: 0.42, link: Some("OEBPS/c26.xhtml#kobo.35.5".into()) }));
        let read = &found[Path::new("/mnt/onboard/Read.epub")];
        assert_eq!((read.percent, read.finished, &read.left), (100, true, &None));
        drop(db);
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", library.display()));
        }
    }
}
