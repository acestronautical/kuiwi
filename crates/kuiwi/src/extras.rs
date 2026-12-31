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

/// The font that stays, so that there always is one.
const KEPT: &str = "Libron";

/// The fonts for reading that are on Kindles, with their files: plain, italic, bold, and both. The other fonts there are for menus and symbols.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
const STOCK: [(&str, [&str; 4]); 8] = [
    ("Amazon Ember", ["Amazon-Ember-Regular.ttf", "Amazon-Ember-RegularItalic.ttf", "Amazon-Ember-Bold.ttf", "Amazon-Ember-BoldItalic.ttf"]),
    ("Baskerville", ["Baskerville-Regular.ttf", "Baskerville-Italic.ttf", "Baskerville-Bold.ttf", "Baskerville-BoldItalic.ttf"]),
    ("Bookerly", ["Bookerly-Regular.ttf", "Bookerly-Italic.ttf", "Bookerly-Bold.ttf", "Bookerly-BoldItalic.ttf"]),
    ("Caecilia", ["Caecilia_LT_65_Medium.ttf", "Caecilia_LT_66_Medium_Italic.ttf", "Caecilia_LT_75_Bold.ttf", "Caecilia_LT_76_Bold_Italic.ttf"]),
    ("Futura", ["Futura-Medium.ttf", "Futura-MediumOblique.ttf", "Futura-Bold.ttf", "Futura-BoldOblique.ttf"]),
    ("Helvetica", ["Helvetica_LT_65_Medium.ttf", "Helvetica_LT_66_Medium_Italic.ttf", "Helvetica_LT_75_Bold.ttf", "Helvetica_LT_76_Bold_Italic.ttf"]),
    ("OpenDyslexic", ["OpenDyslexic-Regular.otf", "OpenDyslexic-Italic.otf", "OpenDyslexic-Bold.otf", "OpenDyslexic-BoldItalic.otf"]),
    ("Palatino", ["Palatino-Regular.ttf", "Palatino-Italic.ttf", "Palatino-Bold.ttf", "Palatino-BoldItalic.ttf"]),
];

pub struct Extras {
    /// The last of these is where people add theirs.
    font_folders: Vec<PathBuf>,
    /// The dictionary that comes with Kuiwi, and where it goes when it is downloaded again.
    dictionary: PathBuf,
    /// What came with Kuiwi and was deleted. An update brings the files back, and they go again.
    unwanted: PathBuf,
    dictionary_folder: PathBuf,
    cache: PathBuf,
    /// Fonts of the maker's software. They are read where they are, and never copied, changed or deleted.
    stock: Vec<Family>,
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

/// Up to 1.5, people's fonts and dictionaries were in Kuiwi's own folder. Moves them to the top of the drive, where they are easier
/// to find.
pub fn bring_up(home: &Path, drive: &Path) {
    for kind in ["fonts", "dictionaries"] {
        let (old, new) = (home.join(kind), drive.join(kind));
        for entry in fs::read_dir(&old).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            // Beside others of the same name, which may not be the same.
            let to = if new.join(&name).exists() { new.join("From Kuiwi") } else { new.clone() };
            if let Err(e) = fs::create_dir_all(&to).and_then(|()| fs::rename(entry.path(), to.join(&name))) {
                eprintln!("{} stays where it is: {e}", entry.path().display());
            }
        }
        // Only when nothing is left in it.
        let _ = fs::remove_dir(old);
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
            unwanted: data.join("unwanted"),
            stock: Vec::new(),
            seen: Vec::new(),
            families: Vec::new(),
            dictionaries: Rc::default(),
        };
        for name in extras.unwanted() {
            extras.built_in_files(&name).iter().for_each(|file| drop(fs::remove_file(file)));
        }
        extras.read();
        Ok(extras)
    }

    /// Has the fonts in the folder of a Kindle's own software show up too.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    pub fn use_stock(&mut self, folder: &Path) {
        let there = |(name, files): (&str, [&str; 4])| {
            let files: Vec<PathBuf> = files.iter().map(|file| folder.join(file)).filter(|file| file.is_file()).collect();
            // Without the plain one, which comes first, it is of no use.
            files.first().is_some_and(|file| file.to_string_lossy().contains("Medium") || file.to_string_lossy().contains("Regular")).then(|| Family { name: name.into(), files })
        };
        self.stock = STOCK.into_iter().filter_map(there).collect();
        self.read();
    }

    fn is_stock(&self, family: &Family) -> bool {
        self.stock.contains(family)
    }

    /// Fonts of the maker's software that someone has hidden.
    pub fn hidden(&self) -> Vec<String> {
        let unwanted = self.unwanted();
        self.stock.iter().map(|family| family.name.clone()).filter(|name| unwanted.contains(name) && !self.families.iter().any(|family| family.name == *name)).collect()
    }

    /// Shows one of those again. Returns whether it was one.
    pub fn show(&mut self, name: &str) -> bool {
        if !self.hidden().iter().any(|hidden| hidden == name) {
            return false;
        }
        let names: Vec<String> = self.unwanted().into_iter().filter(|other| other != name).collect();
        if let Err(e) = fs::write(&self.unwanted, names.join("\n")) {
            eprintln!("{name} stays hidden: {e}");
        }
        self.read();
        true
    }

    /// The names of what is not wanted, each on a line.
    fn unwanted(&self) -> Vec<String> {
        fs::read_to_string(&self.unwanted).unwrap_or_default().lines().map(String::from).collect()
    }

    /// The files of a font or dictionary that came with Kuiwi.
    fn built_in_files(&self, name: &str) -> Vec<PathBuf> {
        if name == kuiwi_dict::BUILT_IN {
            return Some(self.dictionary.clone()).filter(|file| file.exists()).into_iter().collect();
        }
        let folders = self.font_folders.split_last().map_or(&[][..], |(_, others)| others);
        folders.iter().filter(|_| name != KEPT).flat_map(|folder| font_files(folder, name)).collect()
    }

    fn read(&mut self) {
        self.families = families(&self.font_folders);
        let unwanted = self.unwanted();
        for family in &self.stock {
            // One that someone added, or that comes with Kuiwi, counts instead.
            if !unwanted.contains(&family.name) && !self.families.iter().any(|other| other.name == family.name) {
                self.families.push(family.clone());
            }
        }
        self.families.sort_by_key(|family| family.name.to_lowercase());
        let again = self.dictionary_folder.join(kuiwi_dict::AGAIN);
        let dictionary = if self.dictionary.exists() { &self.dictionary } else { &again };
        self.dictionaries = Rc::new(Dictionaries::open(dictionary, &self.dictionary_folder, &self.cache));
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
            kept: family.name == KEPT,
            stock: self.is_stock(family),
        });
        let dictionaries = self.dictionaries.names().into_iter().map(|name| Extra {
            kind: ExtraKind::Dictionary,
            added: self.dictionaries.is_added(&name),
            kept: false,
            stock: false,
            name,
        });
        fonts.chain(dictionaries).collect()
    }

    pub fn delete(&mut self, extra: &Extra) -> Result<()> {
        let mut files = match extra.kind {
            // Every weight, not only the ones that are used.
            ExtraKind::Font => self.font_folders.last().map(|folder| font_files(folder, &extra.name)).unwrap_or_default(),
            ExtraKind::Dictionary if extra.name == kuiwi_dict::BUILT_IN => {
                Some(self.dictionary_folder.join(kuiwi_dict::AGAIN)).filter(|file| file.exists()).into_iter().collect()
            }
            ExtraKind::Dictionary => self.dictionaries.files(&extra.name),
        };
        let built_in = self.built_in_files(&extra.name);
        if !built_in.is_empty() || extra.stock {
            let mut names = self.unwanted();
            names.push(extra.name.clone());
            // First, so that what is deleted does not come back.
            fs::write(&self.unwanted, names.join("\n")).context("cannot note what was deleted")?;
            files.extend(built_in);
        }
        for file in files {
            fs::remove_file(&file).with_context(|| format!("cannot delete {}", file.display()))?;
        }
        self.read();
        Ok(())
    }

    /// Where the indexes of dictionaries are.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    pub fn indexes(&self) -> &Path {
        &self.cache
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
            return Arrival { name, author: String::new(), kind: Some(ExtraKind::Font), is_kiwi: false };
        }
        if folder == Some(&self.dictionaries) {
            return Arrival { name, author: String::new(), kind: Some(ExtraKind::Dictionary), is_kiwi: false };
        }
        let found = kuiwi_book::details(place).unwrap_or_default();
        let title = found.title.filter(|title| !title.is_empty());
        let title = title.or_else(|| Some(place.file_stem()?.to_string_lossy().into_owned())).unwrap_or(name);
        Arrival { name: title, author: found.author.unwrap_or_default(), kind: None, is_kiwi: false }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Extras, bring_up};

    #[test]
    fn what_was_in_the_old_folders_comes_along() {
        let drive = std::env::temp_dir().join(format!("kuiwi-up-{}", std::process::id()));
        let _ = fs::remove_dir_all(&drive);
        let home = drive.join("kuiwi");
        for (file, text) in [("kuiwi/fonts/A/a.ttf", "ours"), ("kuiwi/fonts/b.ttf", "ours"), ("kuiwi/dictionaries/de/de.ifo", "ours"), ("fonts/b.ttf", "theirs")] {
            fs::create_dir_all(drive.join(file).parent().unwrap()).unwrap();
            fs::write(drive.join(file), text).unwrap();
        }
        bring_up(&home, &drive);
        bring_up(&home, &drive);
        let read = |file: &str| fs::read_to_string(drive.join(file)).unwrap();
        assert_eq!([read("fonts/A/a.ttf"), read("fonts/From Kuiwi/b.ttf"), read("fonts/b.ttf"), read("dictionaries/de/de.ifo")], ["ours", "ours", "theirs", "ours"]);
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
        fs::remove_dir_all(drive).unwrap();
    }

    #[test]
    fn what_is_added_shows_up_and_goes_where_it_belongs() {
        let folder = std::env::temp_dir().join(format!("kuiwi-extras-{}", std::process::id()));
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut extras = Extras::new(Vec::new(), assets.join("dictionary/english.dict"), &folder, &folder).unwrap();
        assert!(extras.families.is_empty());
        let books = folder.join("books");
        let to = extras.folders(&books).place("Some Font.TTF").unwrap();
        assert_eq!(to, folder.join("fonts/Some Font.TTF"));
        fs::copy(assets.join("fonts/Literata/Regular.ttf"), to).unwrap();
        extras.refresh();
        assert_eq!(extras.families[0].name, "Literata");
        let literata = extras.list().into_iter().find(|extra| extra.name == "Literata").unwrap();
        assert!(literata.added && extras.list().iter().any(|extra| !extra.added));
        extras.delete(&literata).unwrap();
        assert!(extras.families.is_empty() && !extras.has_news());
        assert_eq!(extras.folders(&books).place("de.dict.dz").unwrap(), folder.join("dictionaries/de.dict.dz"));
        assert_eq!(extras.folders(&books).place("../../sneaky.epub").unwrap(), books.join("sneaky.epub"));
        assert!(extras.folders(&books).place("de.tar.xz").unwrap_err().to_string().contains("unpack"));
        assert!(extras.folders(&books).place("COPYING").is_err() && extras.folders(&books).place(".hidden.ttf").is_err());
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Literata under the name of Bookerly, which is as long.
    fn renamed(font: &[u8]) -> Vec<u8> {
        let wide = |name: &str| name.bytes().flat_map(|letter| [0, letter]).collect::<Vec<u8>>();
        let mut font = font.to_vec();
        for (from, to) in [(wide("Literata"), wide("Bookerly")), (b"Literata".to_vec(), b"Bookerly".to_vec())] {
            let places: Vec<usize> = font.windows(from.len()).enumerate().filter(|(_, part)| *part == from).map(|(at, _)| at).collect();
            places.into_iter().for_each(|at| font[at..at + to.len()].copy_from_slice(&to));
        }
        font
    }

    #[test]
    fn fonts_of_the_makers_software_are_only_ever_hidden() {
        let folder = std::env::temp_dir().join(format!("kuiwi-stock-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        let stock = folder.join("stock");
        fs::create_dir_all(&stock).unwrap();
        for file in ["Bookerly-Regular.ttf", "Bookerly-Bold.ttf", "Caecilia_LT_76_Bold_Italic.ttf", "KindleBlackboxRegular.ttf"] {
            fs::copy(fonts.join("Literata/Regular.ttf"), stock.join(file)).unwrap();
        }
        let open = || {
            let mut extras = Extras::new(vec![fonts.clone()], folder.join("none"), &folder, &folder).unwrap();
            extras.use_stock(&stock);
            extras
        };
        let mut extras = open();
        let bookerly = |extras: &Extras| extras.list().into_iter().find(|extra| extra.name == "Bookerly");
        assert!(bookerly(&extras).unwrap().stock && !extras.families.iter().any(|family| family.name == "Caecilia"));
        extras.delete(&bookerly(&extras).unwrap()).unwrap();
        assert!(bookerly(&open()).is_none(), "also the next time");
        assert_eq!((fs::read_dir(&stock).unwrap().count(), extras.hidden()), (4, vec!["Bookerly".to_string()]));
        assert!(!extras.show("Caecilia") && extras.show("Bookerly"));
        assert!(bookerly(&open()).is_some() && extras.hidden().is_empty());

        // Someone's own copy counts instead, and only that one can go.
        let own = folder.join("fonts/Bookerly-Regular.ttf");
        fs::write(&own, renamed(&fs::read(fonts.join("Literata/Regular.ttf")).unwrap())).unwrap();
        extras.refresh();
        let copies: Vec<_> = extras.list().into_iter().filter(|extra| extra.name == "Bookerly").collect();
        assert!(copies.len() == 1 && copies[0].added && !copies[0].stock);
        extras.delete(&copies[0]).unwrap();
        assert!(!own.exists() && bookerly(&extras).unwrap().stock, "the other one is back");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_came_with_kuiwi_stays_deleted_after_an_update() {
        let folder = std::env::temp_dir().join(format!("kuiwi-unwanted-{}", std::process::id()));
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let (built, dictionary) = (folder.join("assets/fonts"), folder.join("assets/english.dict"));
        // An update puts all of it there again.
        let update = || {
            for font in ["Literata", "Libron"] {
                fs::create_dir_all(built.join(font)).unwrap();
                fs::copy(assets.join("fonts").join(font).join("Regular.ttf"), built.join(font).join("Regular.ttf")).unwrap();
            }
            fs::copy(assets.join("dictionary/english.dict"), &dictionary).unwrap();
            Extras::new(vec![built.clone()], dictionary.clone(), &folder, &folder).unwrap()
        };
        let mut extras = update();
        for extra in extras.list() {
            extras.delete(&extra).unwrap();
        }
        let names = |extras: &Extras| extras.list().into_iter().map(|extra| extra.name).collect::<Vec<_>>();
        assert_eq!(names(&extras), ["Libron"]);
        assert_eq!(names(&update()), ["Libron"]);
        let again = folder.join("dictionaries").join(kuiwi_dict::AGAIN);
        fs::create_dir_all(again.parent().unwrap()).unwrap();
        fs::copy(assets.join("dictionary/english.dict"), &again).unwrap();
        extras.refresh();
        assert_eq!(names(&extras), ["Libron", kuiwi_dict::BUILT_IN], "it can be downloaded again");
        let _ = fs::remove_dir_all(&folder);
    }
}
