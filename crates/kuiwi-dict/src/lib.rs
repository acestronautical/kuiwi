//! Looks words up in Kuiwi's own dictionary, and in StarDict dictionaries people add.

mod built;
pub mod language;
mod markup;
mod stardict;
mod words;

use std::{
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
    /// Anything else.
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub word: String,
    pub lines: Vec<Line>,
}

const BUILT_IN: &str = "English: WordNet and Wiktionary";

/// Every dictionary there is. The one that comes with Kuiwi is first.
#[derive(Default)]
pub struct Dictionaries {
    built: Option<Built>,
    added: Vec<StarDict>,
}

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
            if !added.iter().any(|dictionary| dictionary.index_file().file_stem() == path.file_stem()) {
                let _ = fs::remove_file(path);
            }
        }
        Self { built, added }
    }

    pub fn names(&self) -> Vec<String> {
        self.built.iter().map(|_| BUILT_IN.to_string()).chain(self.added.iter().map(|dictionary| dictionary.name.clone())).collect()
    }

    /// Gets one new dictionary ready, which can take seconds, so that the first lookup does not have to. Returns whether
    /// there was one.
    pub fn prepare(&self) -> bool {
        let next = self.added.iter().find(|dictionary| !dictionary.is_ready());
        next.inspect(|dictionary| dictionary.prepare()).is_some()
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
            assert!(all.prepare() && !all.prepare());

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
            // The second time, the index is there already.
            assert_eq!(open().look_in("German", "gehen").unwrap()[0].lines[1], Line::Definition("to walk".into()));
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
