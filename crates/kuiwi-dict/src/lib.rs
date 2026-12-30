//! Looks words up in Kuiwi's own dictionary, and in StarDict dictionaries people add.

mod built;
pub mod language;
mod markup;
mod stardict;
mod words;

use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;

use built::Built;
use stardict::StarDict;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// Noun, verb and so on, with how the word is said when that is known.
    Part { name: String, said: String },
    Definition(String),
    Example(String),
    /// Words with the same meaning.
    Similar(String),
    /// Where the word comes from.
    Origin(String),
    /// Anything else.
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub word: String,
    pub lines: Vec<Line>,
}

pub const BUILT_IN: &str = "English: WordNet and Wiktionary";
/// Where that is among the others, when it was deleted and downloaded again.
pub const AGAIN: &str = "Kuiwi English/english.dict";

/// Every dictionary there is. The one that comes with Kuiwi is first.
#[derive(Default)]
pub struct Dictionaries {
    built: Option<Built>,
    added: Vec<StarDict>,
    /// Whether their indexes have been asked for.
    prepared: Cell<bool>,
}

/// Where a dictionary is while it is being added.
pub const NEW: &str = ".new";

/// StarDict descriptions in a folder and those inside it.
fn descriptions(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        match entry.file_type() {
            Ok(kind) if kind.is_dir() && !hidden => descriptions(&path, found),
            Ok(kind) if kind.is_file() && !hidden && path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("ifo")) => {
                found.push(path);
            }
            _ => {}
        }
    }
}

/// Makes the indexes of dictionaries that are about to be added. They are found again after the folder has been moved.
pub fn prepare(folder: &Path, cache: &Path) {
    let mut paths = Vec::new();
    descriptions(folder, &mut paths);
    for path in paths {
        match StarDict::open(&path, cache) {
            Ok(dictionary) => dictionary.prepare(),
            Err(e) => eprintln!("{}: {e:#}", path.display()),
        }
    }
}

impl Dictionaries {
    /// `cache` is a folder for the indexes of dictionaries in `folder`. One that cannot be read is left out.
    pub fn open(built: &Path, folder: &Path, cache: &Path) -> Self {
        let built = Built::open(built).map_err(|e| eprintln!("{e:#}")).ok();
        // One that is being added may have its index already. It is looked for first, as it can move to its place meanwhile.
        let mut coming = Vec::new();
        descriptions(&folder.join(NEW), &mut coming);
        let coming: Vec<StarDict> = coming.iter().filter_map(|path| StarDict::open(path, cache).ok()).collect();
        let mut paths = Vec::new();
        descriptions(folder, &mut paths);
        paths.sort();
        let added: Vec<StarDict> = paths
            .iter()
            .filter_map(|path| StarDict::open(path, cache).map_err(|e| eprintln!("{}: {e:#}", path.display())).ok())
            .collect();
        // Indexes of dictionaries that have gone.
        for file in fs::read_dir(cache).into_iter().flatten().flatten() {
            let path = file.path();
            if !added.iter().chain(&coming).any(|dictionary| dictionary.index_file().file_stem() == path.file_stem()) {
                let _ = fs::remove_file(path);
            }
        }
        Self { built, added, prepared: Cell::new(false) }
    }

    pub fn names(&self) -> Vec<String> {
        self.built.iter().map(|_| BUILT_IN.to_string()).chain(self.added.iter().map(|dictionary| dictionary.name.clone())).collect()
    }

    /// Makes the indexes that are missing, one after the other. Each can take half a minute, so nobody waits for them.
    pub fn prepare(&self) {
        if self.prepared.replace(true) {
            return;
        }
        let missing: Vec<StarDict> = self.added.iter().filter(|dictionary| !dictionary.has_index()).map(StarDict::again).collect();
        if missing.is_empty() {
            return;
        }
        let work = move || missing.iter().for_each(StarDict::prepare);
        #[cfg(target_family = "wasm")]
        work();
        #[cfg(not(target_family = "wasm"))]
        std::thread::spawn(move || {
            // Whatever is on the screen goes first. On Linux, this is for one thread only.
            #[cfg(target_os = "linux")]
            let _ = rustix::process::setpriority_process(None, 10);
            work();
        });
    }

    /// Looks a word up as it stands in a book, in one dictionary.
    pub fn look_in(&self, name: &str, text: &str) -> Result<Vec<Entry>> {
        if name == BUILT_IN {
            return self.built.as_ref().map_or(Ok(Vec::new()), |built| words::find(text, |key, asked| built.entries(key, asked)));
        }
        match self.added.iter().find(|dictionary| dictionary.name == name) {
            Some(dictionary) => words::find(text, |key, _| dictionary.entries(key)),
            None => Ok(Vec::new()),
        }
    }

    /// Whether this is one that was added, and so can be taken away.
    pub fn is_added(&self, name: &str) -> bool {
        name != BUILT_IN
    }

    /// Every file of a dictionary that was added.
    pub fn files(&self, name: &str) -> Vec<PathBuf> {
        self.added.iter().filter(|dictionary| dictionary.name == name).flat_map(StarDict::files).collect()
    }

    fn language(&self, name: &str) -> Option<&str> {
        if name == BUILT_IN { Some("en") } else { self.added.iter().find(|dictionary| dictionary.name == name)?.language }
    }

    /// The names in the order to ask them: the one someone prefers, those for the language of the book, and the rest.
    pub fn order(&self, preferred: Option<&str>, language: Option<&str>) -> Vec<String> {
        let mut names = self.names();
        names.sort_by_key(|name| (Some(name.as_str()) != preferred, language.is_none() || self.language(name) != language));
        names
    }

    /// Looks a word up in each dictionary in turn. Returns the first that has it.
    pub fn look_up(&self, preferred: Option<&str>, language: Option<&str>, text: &str) -> Result<Option<(String, Vec<Entry>)>> {
        let names = self.order(preferred, language);
        for name in names {
            // One that is not ready is worth waiting for if it is the right one, but not for a word that is in none.
            let waits = self.added.iter().any(|dictionary| dictionary.name == name && !dictionary.has_index());
            if waits && Some(name.as_str()) != preferred && (language.is_none() || self.language(&name) != language) {
                continue;
            }
            let found = self.look_in(&name, text)?;
            if !found.is_empty() {
                return Ok(Some((name, found)));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, io::Write, path::Path};

    use super::{BUILT_IN, Dictionaries, Line};

    /// A small dictionary, with its words out of order and one form of a word.
    fn write_stardict(folder: &Path, zipped: bool) {
        fs::create_dir_all(folder).unwrap();
        let entries = [("Katze", "<b>noun</b><br>cat"), ("Äpfel", "apples"), ("gehen", "<ol><li>to go</li><li>to walk</li></ol>")];
        let (mut idx, mut dict) = (Vec::new(), Vec::new());
        for (word, article) in entries {
            idx.extend(word.as_bytes());
            idx.push(0);
            idx.extend((dict.len() as u32).to_be_bytes());
            idx.extend((article.len() as u32).to_be_bytes());
            dict.extend(article.as_bytes());
        }
        fs::write(folder.join("de.ifo"), "StarDict's dict ifo file\nbookname=German\nwordcount=3\nsametypesequence=h\n").unwrap();
        let zip = |name: &str, bytes: &[u8]| {
            let mut out = flate2::write::GzEncoder::new(fs::File::create(folder.join(name)).unwrap(), flate2::Compression::default());
            out.write_all(bytes).unwrap();
            out.finish().unwrap();
        };
        if zipped {
            zip("de.idx.gz", &idx);
            zip("de.dict.dz", &dict);
        } else {
            fs::write(folder.join("de.idx"), &idx).unwrap();
            fs::write(folder.join("de.dict"), &dict).unwrap();
        }
        fs::write(folder.join("de.syn"), b"ging\0\0\0\0\x02").unwrap();
    }

    #[test]
    fn an_added_dictionary_answers_what_the_built_in_one_cannot() {
        let folder = std::env::temp_dir().join(format!("kuiwi-stardict-{}", std::process::id()));
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/dictionary/english.dict");
        for zipped in [false, true] {
            let _ = fs::remove_dir_all(&folder);
            write_stardict(&folder.join("dictionaries/german"), zipped);
            fs::write(folder.join("dictionaries/broken.ifo"), "bookname=Broken").unwrap();
            fs::create_dir_all(folder.join("cache")).unwrap();
            fs::write(folder.join("cache/old.index"), "").unwrap();
            let open = || Dictionaries::open(&built, &folder.join("dictionaries"), &folder.join("cache"));
            let all = open();
            assert_eq!(all.names(), [BUILT_IN, "German"]);
            assert!(!folder.join("cache/old.index").exists());
            assert!(all.look_up(None, None, "Katze").unwrap().is_none(), "it is not ready, and may not have it");
            assert!(all.look_up(None, Some("de"), "Katze").unwrap().is_some(), "it is in the language of the book");

            let (name, found) = all.look_up(None, None, "„Katze“").unwrap().unwrap();
            assert_eq!((name.as_str(), found[0].word.as_str()), ("German", "Katze"));
            assert_eq!(found[0].lines, [Line::Part { name: "noun".into(), said: String::new() }, Line::Text("cat".into())]);
            assert_eq!(all.look_in("German", "ging").unwrap()[0].word, "gehen");
            assert_eq!(all.look_in("German", "äpfel").unwrap()[0].word, "Äpfel");
            assert_eq!(all.look_up(None, None, "cat").unwrap().unwrap().0, BUILT_IN);
            assert_eq!(all.order(None, Some("de"))[0], "German");
            assert_eq!(all.order(Some(BUILT_IN), Some("de"))[0], BUILT_IN);
            assert_eq!(all.files("German").len(), 4);
            assert!(all.look_up(Some("German"), None, "zzyzxq").unwrap().is_none());
            // The second time, the index is there already, also if the drive has rounded the times of its files.
            let later = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
            for file in all.files("German") {
                fs::File::options().write(true).open(file).unwrap().set_modified(later).unwrap();
            }
            assert!(open().added[0].has_index());
            // One that is being added keeps its index.
            let (place, new) = (folder.join("dictionaries/german"), folder.join("dictionaries").join(super::NEW));
            fs::rename(&place, &new).unwrap();
            assert_eq!(open().names(), [BUILT_IN]);
            fs::rename(&new, &place).unwrap();
            assert!(open().added[0].has_index());
            assert_eq!(open().look_in("German", "gehen").unwrap()[0].lines[1], Line::Definition("to walk".into()));
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
