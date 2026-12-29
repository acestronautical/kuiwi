//! Saves settings, and what Kuiwi knows about each book, as small files.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use kuiwi_ui::state::{BookState, Settings};
use serde::{Serialize, de::DeserializeOwned};

pub struct Store {
    folder: PathBuf,
    book: PathBuf,
}

fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(text) = fs::read_to_string(path) else {
        return T::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        // Kept, so nothing is lost for good if this version cannot read it.
        eprintln!("cannot read {}: {e}", path.display());
        let _ = fs::rename(path, path.with_extension("unreadable"));
        T::default()
    })
}

/// Replaces the file in one step, so losing power never leaves half of one.
fn write(path: &Path, value: &impl Serialize) -> Result<()> {
    let new = path.with_extension("new");
    let mut file = fs::File::create(&new).with_context(|| format!("cannot write {}", new.display()))?;
    file.write_all(&serde_json::to_vec_pretty(value)?)?;
    file.sync_all()?;
    fs::rename(&new, path)?;
    Ok(())
}

/// Names a book by its contents, so moving or renaming the file keeps its highlights.
fn fingerprint(book: &Path) -> Result<String> {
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
    // FNV-1a
    let hash = start[..read].iter().chain(&length.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    Ok(format!("{hash:016x}"))
}

impl Store {
    pub fn open(folder: &Path, book: &Path) -> Result<Self> {
        let books = folder.join("books");
        fs::create_dir_all(&books).with_context(|| format!("cannot create {}", books.display()))?;
        Ok(Self { folder: folder.into(), book: books.join(fingerprint(book)?).with_extension("json") })
    }

    fn settings_file(&self) -> PathBuf {
        self.folder.join("settings.json")
    }

    pub fn load(&self) -> (Settings, BookState) {
        (read(&self.settings_file()), read(&self.book))
    }

    pub fn save(&self, settings: &Settings, state: &BookState) -> Result<()> {
        write(&self.settings_file(), settings)?;
        write(&self.book, state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_comes_back_even_after_renaming_the_book() {
        let folder = std::env::temp_dir().join(format!("kuiwi-test-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (a, b) = (folder.join("a.md"), folder.join("b.md"));
        fs::write(&a, "a book").unwrap();
        let settings = Settings { clock: true, ..Settings::default() };
        let state = BookState { percent: 42, ..BookState::default() };
        Store::open(&folder, &a).unwrap().save(&settings, &state).unwrap();
        fs::rename(&a, &b).unwrap();
        let store = Store::open(&folder, &b).unwrap();
        assert_eq!(store.load(), (settings, state));

        fs::write(&store.book, "{ broken").unwrap();
        assert_eq!(store.load().1, BookState::default());
        assert!(store.book.with_extension("unreadable").exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
