//! Gets fonts and dictionaries that people choose from a list, and puts them where their own go.
//!
//! The list is `catalogue.json`. It has a checksum for every file, so nothing but what was meant is ever kept.

use std::{
    collections::HashMap,
    fs::{self, File},
    io::{BufReader, Read, Seek},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use anyhow::{Result, ensure};
use flate2::read::GzDecoder;
use kuiwi_ui::{ExtraKind, Fetch, Offered};
use serde::Deserialize;

use crate::{receive::free, update::fetch};

const CATALOGUE: &str = include_str!("catalogue.json");
/// Left free, as a full Kindle does not work well.
const SPARE: u64 = 40_000_000;

#[derive(Clone, Debug, Deserialize)]
struct Item {
    name: String,
    /// The name written in the font itself, made by `tools/catalogue.py`.
    #[serde(default)]
    look: Arc<str>,
    #[serde(default)]
    group: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    about: String,
    files: Vec<Source>,
}

#[derive(Clone, Debug, Deserialize)]
struct Source {
    url: String,
    size: u64,
    /// SHA-256, or SHA-512 where that is what a project says itself.
    sum: String,
    /// Without one it is an archive, and what is in it counts.
    file: Option<String>,
}

#[derive(Deserialize)]
struct Catalogue {
    fonts: Vec<Item>,
    dictionaries: Vec<Item>,
}

type States = Mutex<HashMap<(ExtraKind, String), Fetch>>;

pub struct Fetcher {
    items: Vec<(ExtraKind, Item)>,
    states: Arc<States>,
    /// One at a time, as a Kindle has little memory.
    turn: Arc<Mutex<()>>,
    done: Arc<AtomicBool>,
    fonts: Option<PathBuf>,
    dictionaries: PathBuf,
    /// Where indexes of dictionaries are kept.
    indexes: PathBuf,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn has_files(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|entries| entries.flatten().any(|entry| entry.path().is_file()))
}

/// The files in an archive, without the folders they are in.
fn unpack(archive: &Path, to: &Path) -> Result<()> {
    let mut file = File::open(archive)?;
    let mut start = [0; 6];
    file.read_exact(&mut start)?;
    file.rewind()?;
    let file = BufReader::new(file);
    let full: Box<dyn Read> = if &start == b"\xfd7zXZ\0" { Box::new(lzma_rust2::XzReader::new(file, true)) } else { Box::new(GzDecoder::new(file)) };
    let mut archive = tar::Archive::new(full);
    for entry in archive.entries()? {
        let mut entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path()?.into_owned();
        let Some(Component::Normal(name)) = path.components().next_back() else { continue };
        let mut file = File::create(to.join(name))?;
        std::io::copy(&mut entry, &mut file)?;
        file.sync_all()?;
    }
    Ok(())
}

/// Puts an item in a folder of its own, all at once.
fn get(item: &Item, kind: ExtraKind, into: &Path, indexes: &Path, mut progress: impl FnMut(u8)) -> Result<()> {
    let size: u64 = item.files.iter().map(|file| file.size).sum();
    // Hidden, so that half of it is never taken for the whole.
    let new = into.join(kuiwi_dict::NEW);
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new)?;
    // Dictionaries unpack to about six times their size, and their index comes on top.
    let needed = if kind == ExtraKind::Dictionary { size * 9 } else { size };
    ensure!(free(into) > needed + SPARE, "there is not enough room");
    let mut before = 0;
    for file in &item.files {
        let to = new.join(file.file.as_deref().unwrap_or("archive"));
        fetch(&file.url, file.size, &file.sum, &to, |here| progress(((before + here) * 100 / size.max(1)).min(99) as u8))?;
        before += file.size;
        if file.file.is_none() {
            unpack(&to, &new)?;
            fs::remove_file(&to)?;
        }
    }
    if kind == ExtraKind::Dictionary {
        // Takes some seconds, which someone would have to wait for otherwise.
        kuiwi_dict::prepare(&new, indexes);
    }
    let folder = into.join(&item.name);
    let _ = fs::remove_dir_all(&folder);
    fs::rename(&new, &folder)?;
    Ok(())
}

impl Fetcher {
    pub fn new(fonts: Option<PathBuf>, dictionaries: PathBuf, indexes: PathBuf) -> Self {
        let Catalogue { fonts: some, dictionaries: others } = serde_json::from_str(CATALOGUE).expect("catalogue.json is checked by a test");
        let items = some.into_iter().map(|item| (ExtraKind::Font, item)).chain(others.into_iter().map(|item| (ExtraKind::Dictionary, item)));
        Self { items: items.collect(), states: Arc::default(), turn: Arc::default(), done: Arc::default(), fonts, dictionaries, indexes }
    }

    fn folder(&self, kind: ExtraKind) -> Option<&Path> {
        match kind {
            ExtraKind::Font => self.fonts.as_deref(),
            ExtraKind::Dictionary => Some(&self.dictionaries),
        }
    }

    /// Everything there is to download. `known` holds the names of fonts and dictionaries that are here in some other way.
    pub fn offered(&self, known: &[String]) -> Vec<Offered> {
        let states = lock(&self.states);
        let offer = |(kind, item): &(ExtraKind, Item)| {
            let state = states.get(&(*kind, item.name.clone())).copied();
            let here = || *kind == ExtraKind::Font && known.contains(&item.name) || self.folder(*kind).is_some_and(|folder| has_files(&folder.join(&item.name)));
            let state = match state {
                Some(state @ (Fetch::Waiting | Fetch::Getting(_))) => state,
                _ if here() => Fetch::Here,
                other => other.unwrap_or_default(),
            };
            let title = if item.title.is_empty() { &item.name } else { &item.title }.clone();
            let (group, about) = (item.group.clone(), item.about.clone());
            Offered { kind: *kind, name: item.name.clone(), group, title, about, look: item.look.clone(), size: item.files.iter().map(|file| file.size).sum(), state }
        };
        // Kuiwi's own dictionary is only for those who deleted it.
        let own = Path::new(kuiwi_dict::AGAIN).parent().and_then(Path::to_str);
        let has_own = known.iter().any(|name| name == kuiwi_dict::BUILT_IN);
        self.items.iter().filter(|(_, item)| !has_own || Some(item.name.as_str()) != own).map(offer).collect()
    }

    pub fn get(&self, kind: ExtraKind, name: &str) {
        let Some((_, item)) = self.items.iter().find(|(this, item)| *this == kind && item.name == name).cloned() else { return };
        let Some(into) = self.folder(kind).map(Path::to_path_buf) else { return };
        let key = (kind, item.name.clone());
        if matches!(lock(&self.states).get(&key), Some(Fetch::Waiting | Fetch::Getting(_))) {
            return;
        }
        lock(&self.states).insert(key.clone(), Fetch::Waiting);
        let (states, turn, done, indexes) = (self.states.clone(), self.turn.clone(), self.done.clone(), self.indexes.clone());
        thread::spawn(move || {
            let _turn = lock(&turn);
            let set = |state: Fetch| {
                lock(&states).insert(key.clone(), state);
            };
            set(Fetch::Getting(0));
            // In tens, as each change is drawn.
            match get(&item, kind, &into, &indexes, |percent| set(Fetch::Getting(percent / 10 * 10))) {
                Ok(()) => {
                    set(Fetch::Ready);
                    done.store(true, Ordering::Relaxed);
                }
                Err(e) => {
                    eprintln!("{}: {e:#}", item.name);
                    let _ = fs::remove_dir_all(into.join(".new"));
                    set(Fetch::Failed);
                }
            }
        });
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn is_busy(&self) -> bool {
        lock(&self.states).values().any(|state| matches!(state, Fetch::Waiting | Fetch::Getting(_)))
    }

    /// Whether something has come since the last time this was asked.
    pub fn has_come(&self) -> bool {
        self.done.swap(false, Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use ring::digest;

    use super::*;

    #[test]
    fn the_catalogue_can_be_read_and_is_safe() {
        let fetcher = Fetcher::new(None, "d".into(), "i".into());
        assert!(fetcher.items.len() > 30);
        for (kind, item) in &fetcher.items {
            assert!(!item.name.contains(['/', '.']) && !item.files.is_empty(), "{}", item.name);
            assert!(*kind == ExtraKind::Font || !item.group.is_empty(), "{}", item.name);
            assert_eq!(item.look.is_empty(), *kind == ExtraKind::Dictionary, "{} needs tools/catalogue.py", item.name);
            for file in &item.files {
                assert!(file.url.starts_with("https://") && [64, 128].contains(&file.sum.len()) && file.size > 1000);
                assert!(file.file.as_ref().is_none_or(|name| !name.contains('/')));
            }
        }
    }

    #[test]
    fn a_download_is_kept_only_when_it_is_the_right_one() {
        let folder = std::env::temp_dir().join(format!("kuiwi-fetch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let mut made = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (name, text) in [("a/b/Tiny.ifo", "StarDict's dict ifo file\nbookname=Tiny (cy-en)\nsametypesequence=m\n"), ("a/b/Tiny.idx", "cath\0\0\0\0\0\0\0\0\x03"), ("a/b/Tiny.dict", "cat")] {
            let mut head = tar::Header::new_gnu();
            head.set_size(text.len() as u64);
            head.set_mode(0o644);
            made.append_data(&mut head, name, text.as_bytes()).unwrap();
        }
        let archive = made.into_inner().unwrap().finish().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", listener.local_addr().unwrap());
        let sent = archive.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.read(&mut [0; 2048]);
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", sent.len());
                let _ = stream.write_all(&sent);
            }
        });
        let sum: String = digest::digest(&digest::SHA256, &archive).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        let item = |sum: String| Item {
            name: "Welsh".into(),
            look: "".into(),
            group: "Welsh".into(),
            title: String::new(),
            about: String::new(),
            files: vec![Source { url: url.clone(), size: archive.len() as u64, sum, file: None }],
        };
        let (into, indexes) = (folder.join("dictionaries"), folder.join("indexes"));
        fs::create_dir_all(&indexes).unwrap();

        assert!(get(&item("0".repeat(64)), ExtraKind::Dictionary, &into, &indexes, |_| {}).is_err());
        assert!(!into.join("Welsh").exists());
        get(&item(sum), ExtraKind::Dictionary, &into, &indexes, |_| {}).unwrap();
        assert!(!into.join(".new").exists());
        let indexed = || fs::read_dir(&indexes).unwrap().flatten().map(|file| file.path()).collect::<Vec<_>>();
        let before = indexed();
        assert_eq!(before.len(), 1);
        let found = kuiwi_dict::Dictionaries::open(Path::new("none"), &into, &indexes).look_up(None, Some("cy"), "cath").unwrap();
        assert_eq!(found.unwrap().0, "Tiny (cy-en)");
        assert_eq!(indexed(), before, "the index made while downloading is the one that is used");
        fs::remove_dir_all(&folder).unwrap();
    }
}
