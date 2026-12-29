//! Fonts and dictionaries, those that come with Kuiwi and those people add to its folders.

use std::{
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    time::SystemTime,
};

use anyhow::{Context, Result, bail};
use kuiwi_book::{Family, families, font_files, is_book};
use kuiwi_dict::Dictionaries;
use kuiwi_ui::{Arrival, Extra, ExtraKind};

use crate::fetch::Fetcher;

pub struct Extras {
    /// The last of these is where people add theirs.
    font_folders: Vec<PathBuf>,
    /// The dictionary that comes with Kuiwi.
    dictionary: PathBuf,
    dictionary_folder: PathBuf,
    cache: PathBuf,
    /// What was there last time.
    seen: Vec<(PathBuf, u64, Option<SystemTime>)>,
    pub families: Vec<Family>,
    pub dictionaries: Rc<Dictionaries>,
}

fn look(folder: &Path, seen: &mut Vec<(PathBuf, u64, Option<SystemTime>)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.metadata() {
            Ok(about) if about.is_dir() => look(&entry.path(), seen),
            Ok(about) => seen.push((entry.path(), about.len(), about.modified().ok())),
            Err(_) => {}
        }
    }
}

impl Extras {
    /// `folder` is where `fonts` and `dictionaries` are, or will be. What is made from them goes in `data`.
    pub fn new(mut font_folders: Vec<PathBuf>, dictionary: PathBuf, folder: &Path, data: &Path) -> Result<Self> {
        let (fonts, dictionary_folder, cache) = (folder.join("fonts"), folder.join("dictionaries"), data.join("indexes"));
        for folder in [&fonts, &dictionary_folder, &cache] {
            fs::create_dir_all(folder).with_context(|| format!("cannot create {}", folder.display()))?;
        }
        font_folders.push(fonts);
        let mut extras = Self {
            font_folders,
            dictionary,
            dictionary_folder,
            cache,
            seen: Vec::new(),
            families: Vec::new(),
            dictionaries: Rc::default(),
        };
        extras.read();
        Ok(extras)
    }

    fn read(&mut self) {
        self.families = families(&self.font_folders);
        self.dictionaries = Rc::new(Dictionaries::open(&self.dictionary, &self.dictionary_folder, &self.cache));
        self.seen = self.look();
    }

    fn look(&self) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
        let mut seen = Vec::new();
        look(&self.dictionary_folder, &mut seen);
        for folder in &self.font_folders {
            look(folder, &mut seen);
        }
        seen.sort();
        seen
    }

    /// Reads them again if any have come, gone or changed.
    pub fn refresh(&mut self) {
        if self.look() != self.seen {
            self.read();
        }
    }

    pub fn has_news(&self) -> bool {
        self.look() != self.seen
    }

    pub fn list(&self) -> Vec<Extra> {
        let own = self.font_folders.last();
        let fonts = self.families.iter().map(|family| Extra {
            kind: ExtraKind::Font,
            name: family.name.clone(),
            added: own.is_some_and(|folder| family.files[0].starts_with(folder)),
        });
        let dictionaries = self.dictionaries.names().into_iter().map(|name| Extra {
            kind: ExtraKind::Dictionary,
            added: self.dictionaries.is_added(&name),
            name,
        });
        fonts.chain(dictionaries).collect()
    }

    pub fn delete(&mut self, extra: &Extra) -> Result<()> {
        let files = match extra.kind {
            // Every weight, not only the ones that are used.
            ExtraKind::Font => self.font_folders.last().map(|folder| font_files(folder, &extra.name)).unwrap_or_default(),
            ExtraKind::Dictionary => self.dictionaries.files(&extra.name),
        };
        for file in files {
            fs::remove_file(&file).with_context(|| format!("cannot delete {}", file.display()))?;
        }
        self.read();
        Ok(())
    }

    /// What gets more of them.
    pub fn fetcher(&self) -> Fetcher {
        Fetcher::new(self.font_folders.last().cloned(), self.dictionary_folder.clone(), self.cache.clone())
    }

    /// Where files that are given to Kuiwi belong. Books go to `books`.
    pub fn folders(&self, books: &Path) -> Folders {
        Folders { fonts: self.font_folders.last().cloned(), dictionaries: self.dictionary_folder.clone(), books: books.into() }
    }
}

/// Where each kind of file belongs.
#[derive(Clone)]
pub struct Folders {
    pub fonts: Option<PathBuf>,
    pub dictionaries: PathBuf,
    pub books: PathBuf,
}

impl Folders {
    /// Where a file with this name goes. Any folders in the name are left out.
    pub fn place(&self, name: &str) -> Result<PathBuf> {
        let name = Path::new(name).file_name().and_then(|name| name.to_str()).filter(|name| !name.starts_with('.')).context("it has no name")?;
        let lower = name.to_ascii_lowercase();
        let is = |endings: &[&str]| endings.iter().any(|ending| lower.ends_with(ending));
        let folder = if is(&[".ttf", ".otf", ".ttc"]) {
            self.fonts.as_ref().context("there is no folder for fonts")?
        } else if is(&[".ifo", ".idx", ".idx.gz", ".dict", ".dict.dz", ".syn"]) {
            &self.dictionaries
        } else if is_book(Path::new(&lower)) {
            &self.books
        } else if is(&[".zip", ".gz", ".xz", ".bz2", ".7z", ".rar"]) {
            bail!("unpack it first, and drop what is inside")
        } else {
            bail!("it is not a book, a font or a StarDict dictionary")
        };
        Ok(folder.join(name))
    }

    /// What someone who sent a file to `place` wants to know about it.
    pub fn about(&self, place: &Path, name: String) -> Arrival {
        let folder = place.parent();
        if folder == self.fonts.as_deref() {
            return Arrival { name, author: String::new(), kind: Some(ExtraKind::Font) };
        }
        if folder == Some(&self.dictionaries) {
            return Arrival { name, author: String::new(), kind: Some(ExtraKind::Dictionary) };
        }
        let found = kuiwi_book::details(place).unwrap_or_default();
        let title = found.title.filter(|title| !title.is_empty());
        let title = title.or_else(|| Some(place.file_stem()?.to_string_lossy().into_owned())).unwrap_or(name);
        Arrival { name: title, author: found.author.unwrap_or_default(), kind: None }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::Extras;

    #[test]
    fn what_is_added_shows_up_and_goes_where_it_belongs() {
        let folder = std::env::temp_dir().join(format!("kuiwi-extras-{}", std::process::id()));
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut extras = Extras::new(Vec::new(), assets.join("dictionary/english.dict"), &folder, &folder).unwrap();
        assert!(extras.families.is_empty());
        let books = folder.join("books");
        let to = extras.folders(&books).place("Some Font.TTF").unwrap();
        assert_eq!(to, folder.join("fonts/Some Font.TTF"));
        fs::copy(assets.join("fonts/Charis/Regular.ttf"), to).unwrap();
        extras.refresh();
        assert_eq!(extras.families[0].name, "Charis");
        let charis = extras.list().into_iter().find(|extra| extra.name == "Charis").unwrap();
        assert!(charis.added && extras.list().iter().any(|extra| !extra.added));
        extras.delete(&charis).unwrap();
        assert!(extras.families.is_empty() && !extras.has_news());
        assert_eq!(extras.folders(&books).place("de.dict.dz").unwrap(), folder.join("dictionaries/de.dict.dz"));
        assert_eq!(extras.folders(&books).place("../../sneaky.epub").unwrap(), books.join("sneaky.epub"));
        assert!(extras.folders(&books).place("de.tar.xz").unwrap_err().to_string().contains("unpack"));
        assert!(extras.folders(&books).place("COPYING").is_err() && extras.folders(&books).place(".hidden.ttf").is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
