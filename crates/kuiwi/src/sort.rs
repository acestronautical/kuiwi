//! One folder on the drive to drop anything into. Kuiwi puts what is in it where it belongs, books by author and series, once the
//! cable is out. Books, fonts and dictionaries at the top of the drive count too.
//!
//! Things are only ever moved. Nothing is put in the place of something else, and nothing is deleted but what computers leave in
//! every folder they look at.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{BufReader, Read, Seek},
    path::{Component, Path, PathBuf},
    sync::mpsc::{Receiver, channel},
};

use anyhow::{Context, Result, bail, ensure};
use kuiwi_book::{details, is_book, is_document};

use crate::{extras::Folders, receive::free, shelf::DROP};

/// Archives, once what is in them has been put away.
const UNPACKED: &str = "Unpacked";
/// What was here before.
const TWICE: &str = "Already here";
/// Where archives are unpacked. Hidden, and gone afterwards.
const WORK: &str = ".unpacking";
/// Left free, as a full drive does not work well.
const SPARE: u64 = 40_000_000;
/// The parts of a StarDict dictionary. They share a name.
const PARTS: [&str; 6] = ["idx", "idx.gz", "dict", "dict.dz", "syn", "syn.dz"];

/// What was done.
#[derive(Debug, Default, PartialEq, Eq)]
struct Sorted {
    books: usize,
    fonts: usize,
    dictionaries: usize,
    twice: usize,
    /// Names of what Kuiwi can do nothing with, and of what did not work.
    unknown: BTreeSet<String>,
    failed: BTreeSet<String>,
}

struct Sorter {
    drive: PathBuf,
    folder: PathBuf,
    folders: Folders,
    done: Sorted,
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn ends(path: &Path, endings: &[&str]) -> bool {
    let name = name(path).to_lowercase();
    endings.iter().any(|ending| name.len() > ending.len() + 1 && name.ends_with(ending) && name.as_bytes()[name.len() - ending.len() - 1] == b'.')
}

fn is_font(path: &Path) -> bool {
    ends(path, &["ttf", "otf", "ttc"])
}

fn is_archive(path: &Path) -> bool {
    ends(path, &["zip", "tar.gz", "tgz", "tar.xz", "txz"])
}

/// Computers leave these in every folder they look at.
fn is_litter(name: &str) -> bool {
    name.starts_with("._") || matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini")
}

/// As the name of a folder on any computer.
fn folder_name(text: &str) -> Option<String> {
    let clean: String = text.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let mut clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    while clean.len() > 80 {
        clean.pop();
    }
    let clean = clean.trim_matches(['.', ' ']);
    (!clean.is_empty()).then(|| clean.to_string())
}

/// The first of several authors, as nobody looks for a book under all of them.
fn first_author(authors: &str) -> &str {
    let end = [" & ", ";", " and "].iter().filter_map(|between| authors.find(between)).min().unwrap_or(authors.len());
    authors[..end].trim()
}

/// Files in a folder and those inside it, without hidden ones.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        if name.starts_with('.') || is_litter(&name) || name == "__MACOSX" {
            continue;
        }
        match entry.file_type() {
            // These belong to a book or a saved page.
            Ok(kind) if kind.is_dir() && (name.ends_with(".sdr") || name.ends_with("_files")) => {}
            Ok(kind) if kind.is_dir() => files(&path, found),
            Ok(kind) if kind.is_file() => found.push(path),
            _ => {}
        }
    }
    found.sort();
}

fn is_same(a: &Path, b: &Path) -> Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut one, mut other) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let count = a.read(&mut one)?;
        if count == 0 {
            return Ok(true);
        }
        b.read_exact(&mut other[..count])?;
        if one[..count] != other[..count] {
            return Ok(false);
        }
    }
}

/// A name in a folder that nothing has yet.
fn free_name(folder: &Path, name: &str) -> PathBuf {
    let (stem, end) = name.split_once('.').map_or((name, String::new()), |(stem, end)| (stem, format!(".{end}")));
    let more = (2..).map(|n| folder.join(format!("{stem} ({n}){end}")));
    std::iter::once(folder.join(name)).chain(more).find(|path| !path.exists()).unwrap_or_else(|| folder.join(name))
}

/// Unpacks an archive, with the folders in it. Only what Kuiwi can use.
fn unpack(archive: &Path, to: &Path) -> Result<()> {
    let wanted = |path: &Path| {
        let hidden = path.components().any(|part| part.as_os_str().to_string_lossy().starts_with(['.', '_']) && part.as_os_str() != "_");
        // Text in an archive is about what else is in it.
        !hidden && (is_font(path) || ends(path, &["ifo"]) || ends(path, &PARTS) || is_book(path) && !is_document(path))
    };
    let mut room = free(to).saturating_sub(SPARE);
    let mut put = |path: &Path, from: &mut dyn Read| -> Result<()> {
        let path = to.join(path);
        fs::create_dir_all(path.parent().context("a file without a folder")?)?;
        let mut file = File::create(&path)?;
        let copied = std::io::copy(&mut from.take(room + 1), &mut file)?;
        ensure!(copied <= room, "there is not enough room");
        room -= copied;
        Ok(file.sync_all()?)
    };
    if ends(archive, &["zip"]) {
        let mut zip = zip::ZipArchive::new(BufReader::new(File::open(archive)?))?;
        for n in 0..zip.len() {
            let mut entry = zip.by_index(n)?;
            if let Some(path) = entry.enclosed_name().filter(|path| !entry.is_dir() && wanted(path)) {
                put(&path, &mut entry)?;
            }
        }
        return Ok(());
    }
    let mut file = File::open(archive)?;
    let mut start = [0; 6];
    file.read_exact(&mut start)?;
    file.rewind()?;
    let file = BufReader::new(file);
    let full: Box<dyn Read> = if &start == b"\xfd7zXZ\0" { Box::new(lzma_rust2::XzReader::new(file, true)) } else { Box::new(flate2::read::GzDecoder::new(file)) };
    let mut tar = tar::Archive::new(full);
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path: PathBuf = entry.path()?.components().filter(|part| *part != Component::CurDir).collect();
        ensure!(path.components().all(|part| matches!(part, Component::Normal(_))), "it has a file with a strange name");
        if entry.header().entry_type().is_file() && wanted(&path) {
            put(&path, &mut entry)?;
        }
    }
    Ok(())
}

impl Sorter {
    /// Moves a file into a folder. If it is there already, it goes to those instead. Returns whether it is new.
    fn put(&mut self, from: &Path, folder: &Path) -> Result<bool> {
        let name = name(from);
        let there = folder.join(&name);
        let twice = there.exists() && is_same(from, &there)?;
        let folder = if twice { self.folder.join(TWICE) } else { folder.to_path_buf() };
        fs::create_dir_all(&folder).with_context(|| format!("cannot create {}", folder.display()))?;
        fs::rename(from, free_name(&folder, &name)).with_context(|| format!("cannot move {name}"))?;
        // What a Mac puts beside a file that it copies to such a drive.
        let _ = fs::remove_file(from.with_file_name(format!("._{name}")));
        self.done.twice += usize::from(twice);
        Ok(!twice)
    }

    fn book(&mut self, path: &Path) -> Result<bool> {
        let about = details(path).unwrap_or_default();
        let part = |text: Option<&str>| text.and_then(folder_name);
        let mut folder = self.folders.books.clone();
        folder.extend(part(about.author.as_deref().map(first_author)));
        folder.extend(part(about.series.as_deref()));
        let new = self.put(path, &folder)?;
        // The pictures of a saved web page.
        let beside = path.with_file_name(format!("{}_files", path.file_stem().unwrap_or_default().to_string_lossy()));
        let to = folder.join(beside.file_name().unwrap_or_default());
        if new && is_document(path) && beside.is_dir() && !to.exists() {
            fs::rename(&beside, to)?;
        }
        Ok(new)
    }

    /// `ifo` describes a dictionary. Moves all of its parts to a folder of their own.
    fn dictionary(&mut self, ifo: &Path) -> Result<bool> {
        let stem = ifo.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let parts: Vec<PathBuf> = PARTS.iter().map(|part| ifo.with_file_name(format!("{stem}.{part}"))).filter(|path| path.exists()).collect();
        let has = |kind: &str| parts.iter().any(|part| ends(part, &[kind, &format!("{kind}.gz"), &format!("{kind}.dz")]));
        if !has("idx") || !has("dict") {
            bail!("parts of the dictionary are missing");
        }
        // Some are all called the same, and only their folder says which it is.
        let above = ifo.parent().filter(|above| *above != self.folder && *above != self.drive).map(name);
        let called = above.filter(|_| matches!(stem.as_str(), "stardict" | "dict" | "dictionary")).unwrap_or(stem);
        let called = folder_name(&called).context("it has no name")?;
        let folder = self.folders.dictionaries.join(&called);
        if folder.join(name(ifo)).exists() {
            let twice = free_name(&self.folder.join(TWICE), &called);
            for part in parts.iter().map(PathBuf::as_path).chain([ifo]) {
                self.put(part, &twice)?;
            }
            self.done.twice += 1;
            return Ok(false);
        }
        // Its description goes last, as that is what makes it one.
        for part in parts.iter().map(PathBuf::as_path).chain([ifo]) {
            self.put(part, &folder)?;
        }
        Ok(true)
    }

    fn note(&mut self, path: &Path, result: Result<()>) {
        if let Err(e) = result {
            println!("{}: {e:#}", path.display());
            self.done.failed.insert(name(path));
        }
    }

    /// Puts files away that are not archives. `from` is the name of the one they came out of. Its fonts stay together, and the rest
    /// of what is in it does not matter.
    fn place(&mut self, found: &[PathBuf], from: Option<&str>) {
        for ifo in found.iter().filter(|path| ends(path, &["ifo"])) {
            let result = self.dictionary(ifo).map(|new| self.done.dictionaries += usize::from(new));
            self.note(ifo, result);
        }
        for path in found.iter().filter(|path| path.exists() && !ends(path, &["ifo"])) {
            let result = if is_font(path) {
                let folder = self.folders.fonts.as_ref().map(|folder| from.and_then(folder_name).map_or(folder.clone(), |from| folder.join(from)));
                folder.context("there is no folder for fonts").and_then(|folder| self.put(path, &folder)).map(|new| self.done.fonts += usize::from(new))
            } else if is_book(path) {
                self.book(path).map(|new| self.done.books += usize::from(new))
            } else {
                if from.is_none() && !is_archive(path) {
                    self.done.unknown.insert(name(path));
                }
                Ok(())
            };
            self.note(path, result);
        }
    }

    fn archive(&mut self, path: &Path) -> Result<()> {
        let work = self.folder.join(WORK);
        // Only what an earlier try left there, which is still in its archive.
        let _ = fs::remove_dir_all(&work);
        fs::create_dir_all(&work)?;
        let unpacked = unpack(path, &work);
        if unpacked.is_ok() {
            let mut found = Vec::new();
            files(&work, &mut found);
            if found.is_empty() {
                self.done.unknown.insert(name(path));
            } else {
                let failed = self.done.failed.len();
                let from = name(path);
                self.place(&found, Some(from.split_once('.').map_or(from.as_str(), |(stem, _)| stem)));
                // Otherwise it stays, to try again.
                if self.done.failed.len() == failed {
                    let twice = self.done.twice;
                    self.put(path, &self.folder.join(UNPACKED))?;
                    self.done.twice = twice;
                }
            }
        }
        let _ = fs::remove_dir_all(&work);
        unpacked
    }

    /// Takes away folders that are empty now.
    fn sweep(&self, folder: &Path) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())) {
            let path = entry.path();
            self.sweep(&path);
            let left: Vec<_> = fs::read_dir(&path).into_iter().flatten().flatten().collect();
            if left.iter().all(|entry| is_litter(&entry.file_name().to_string_lossy())) {
                left.iter().for_each(|entry| drop(fs::remove_file(entry.path())));
                // This fails for one that is not empty.
                let _ = fs::remove_dir(path);
            }
        }
    }

    fn sort(mut self) -> Sorted {
        let mut found = Vec::new();
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && !name.starts_with('.') && name != UNPACKED && name != TWICE && !name.ends_with("_files") => files(&entry.path(), &mut found),
                Ok(kind) if kind.is_file() && !name.starts_with('.') && !is_litter(&name) => found.push(entry.path()),
                _ => {}
            }
        }
        // Text and pages there belong to something else, and so may archives.
        let top = fs::read_dir(&self.drive).into_iter().flatten().flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
        let top = top.map(|entry| entry.path()).filter(|path| !name(path).starts_with('.'));
        let mut loose: Vec<PathBuf> = top.filter(|path| is_font(path) || ends(path, &["ifo"]) || is_book(path) && !is_document(path)).collect();
        loose.sort();
        found.sort();
        found.extend(loose.into_iter().filter(|_| self.takes_loose()));
        self.place(&found, None);
        for path in found.iter().filter(|path| is_archive(path)) {
            let result = self.archive(path);
            self.note(path, result);
        }
        self.sweep(&self.folder);
        self.done
    }

    /// On a Kobo, the top of the drive is where many people keep their books.
    fn takes_loose(&self) -> bool {
        self.folders.books != self.drive
    }
}

fn several(count: usize, one: &str, more: &str) -> Option<String> {
    (count > 0).then(|| if count == 1 { format!("1 {one}") } else { format!("{count} {more}") })
}

/// A few names, and how many others.
fn names(names: &BTreeSet<String>) -> String {
    const SHOWN: usize = 3;
    let shown = names.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > SHOWN { format!("{shown} and {} more", names.len() - SHOWN) } else { shown }
}

impl Sorted {
    fn has_moved(&self) -> bool {
        self.books + self.fonts + self.dictionaries + self.twice > 0
    }

    /// In words, for whoever dropped them there.
    fn say(&self) -> String {
        let new: Vec<String> = [several(self.books, "book", "books"), several(self.fonts, "font file", "font files"), several(self.dictionaries, "dictionary", "dictionaries")].into_iter().flatten().collect();
        let mut text = Vec::new();
        match &new[..] {
            [] => {}
            [one] => text.push(format!("{one} added.")),
            [some @ .., last] => text.push(format!("{} and {last} added.", some.join(", "))),
        }
        if self.twice > 0 {
            text.push(format!("{} here already.", if self.twice == 1 { "1 was".into() } else { format!("{} were", self.twice) }));
        }
        if !self.unknown.is_empty() {
            text.push(format!("Kuiwi has no use for {}.", names(&self.unknown)));
        }
        if !self.failed.is_empty() {
            text.push(format!("This did not work: {}.", names(&self.failed)));
        }
        text.join(" ")
    }
}

/// Puts away what is in the folder, in the background. Says what it did, if there is anything new to say. `data` is where it notes
/// what it has said before.
pub fn start(drive: &Path, folders: Folders, data: &Path) -> Receiver<String> {
    let (say, heard) = channel();
    let (drive, noted) = (drive.to_path_buf(), data.join("not-sorted"));
    std::thread::spawn(move || {
        let folder = drive.join(DROP);
        // So that people find it.
        if let Err(e) = fs::create_dir_all(&folder) {
            println!("{}: {e}", folder.display());
            return;
        }
        let done = Sorter { drive, folder, folders, done: Sorted::default() }.sort();
        let left = done.unknown.iter().chain(&done.failed).cloned().collect::<Vec<_>>().join("\n");
        let is_new = left != fs::read_to_string(&noted).unwrap_or_default();
        if is_new && let Err(e) = fs::write(&noted, &left) {
            println!("{}: {e}", noted.display());
        }
        if done.has_moved() || is_new && !left.is_empty() {
            println!("sorted: {done:?}");
            let _ = say.send(done.say());
        }
    });
    heard
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn sorter(root: &Path) -> Sorter {
        let folders = Folders { fonts: Some(root.join("kuiwi/fonts")), dictionaries: root.join("kuiwi/dictionaries"), books: root.join("documents") };
        Sorter { drive: root.into(), folder: root.join(DROP), folders, done: Sorted::default() }
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Every file there is, by what is in it.
    fn all(root: &Path) -> Vec<String> {
        let mut found = Vec::new();
        files(root, &mut found);
        found.iter().map(|path| path.strip_prefix(root).unwrap().to_string_lossy().into_owned()).collect()
    }

    fn epub(path: &Path, author: &str, series: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        let container = r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="a.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let about = format!(r#"<package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>T</dc:title><dc:creator>{author}</dc:creator><meta name="calibre:series" content="{series}"/><meta name="calibre:series_index" content="1"/></metadata><manifest><item id="t" href="t.html" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="t"/></spine></package>"#);
        for (name, text) in [("META-INF/container.xml", container), ("a.opf", &about), ("t.html", "<html><body><p>Hello</p></body></html>")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn everything_goes_where_it_belongs_and_nothing_is_lost() {
        let root = std::env::temp_dir().join(format!("kuiwi-sort-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let drop = root.join(DROP);
        epub(&drop.join("From a friend/one.epub"), "Ann Author &amp; Bob", "The Saga: Part/One");
        put(&drop.join("From a friend/.DS_Store"), "litter");
        put(&drop.join("._one.epub"), "litter");
        put(&drop.join("notes.txt"), "my notes");
        put(&drop.join("Page.html"), "<p>Saved</p>");
        put(&drop.join("Page_files/a.png"), "picture");
        put(&drop.join("song.mp3"), "la la");
        put(&drop.join("Some Font.ttf"), "font");
        for part in ["ifo", "idx", "dict.dz"] {
            put(&drop.join(format!("words/stardict.{part}")), part);
        }
        put(&drop.join("half.ifo"), "no other parts");
        // Loose files count too, but not text, and not what is anywhere else.
        epub(&root.join("loose.epub"), "", "");
        put(&root.join("log.txt"), "not a book");
        put(&root.join("system/other.epub"), "not ours");
        // The same name, with something else in it, and the very same.
        put(&root.join("documents/notes.txt"), "older notes");
        put(&root.join("kuiwi/fonts/Some Font.ttf"), "font");
        let mut zip = zip::ZipWriter::new(File::create(drop.join("pack.zip")).unwrap());
        for (name, text) in [("Fonts/Other.otf", "otf"), ("LICENSE.txt", "licence"), ("__MACOSX/Fonts/._Other.otf", "x"), ("d/de.ifo", "i"), ("d/de.idx", "i"), ("d/de.dict", "d")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        put(&drop.join("broken.zip"), "this is no archive");

        let done = sorter(&root).sort();
        let here = all(&root);
        for path in [
            "documents/Ann Author/The Saga Part One/one.epub", "documents/loose.epub", "documents/notes.txt", "documents/notes (2).txt", "documents/Page.html",
            "kuiwi/fonts/Some Font.ttf", "kuiwi/fonts/pack/Other.otf", "kuiwi/dictionaries/words/stardict.ifo", "kuiwi/dictionaries/words/stardict.dict.dz",
            "kuiwi/dictionaries/de/de.ifo", "log.txt", "system/other.epub", "Add to Kuiwi/song.mp3", "Add to Kuiwi/half.ifo", "Add to Kuiwi/broken.zip",
            "Add to Kuiwi/Unpacked/pack.zip", "Add to Kuiwi/Already here/Some Font.ttf",
        ] {
            assert!(here.contains(&path.to_string()), "{path} is not in {here:#?}");
        }
        assert_eq!(fs::read_to_string(root.join("documents/notes.txt")).unwrap(), "older notes");
        assert_eq!(fs::read_to_string(root.join("documents/notes (2).txt")).unwrap(), "my notes");
        assert!(root.join("documents/Page_files/a.png").exists());
        assert!(!drop.join("From a friend").exists() && !drop.join(WORK).exists());
        assert_eq!((done.books, done.fonts, done.dictionaries, done.twice), (4, 1, 2, 1));
        assert_eq!(done.say(), "4 books, 1 font file and 2 dictionaries added. 1 was here already. Kuiwi has no use for song.mp3. This did not work: broken.zip, half.ifo.");

        // The next time there is nothing left to do.
        let again = sorter(&root).sort();
        assert!(!again.has_moved() && all(&root) == here, "{again:?}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn interrupted_mtp_uploads_stay_out_of_the_importer_and_library() {
        let root = std::env::temp_dir().join(format!("kuiwi-mtp-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let partial = root.join(".kuiwi-mtp/Author/book.epub");
        put(&partial, "unfinished");
        put(&root.join(DROP).join("ready.txt"), "complete");
        assert_eq!(sorter(&root).sort().books, 1);
        let mut shelf = crate::shelf::Shelf::new(vec![root.clone()], crate::store::Store::open(&root.join("data")).unwrap());
        let books = shelf.books();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].path, root.join("documents/ready.txt"));
        assert_eq!(fs::read_to_string(partial).unwrap(), "unfinished");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn names_of_folders_work_on_every_computer() {
        assert_eq!(folder_name("  A/B: \"C\"? ... ").as_deref(), Some("A B C"));
        assert_eq!((folder_name(" ./. "), folder_name(&"é".repeat(90)).map(|name| name.len())), (None, Some(80)));
        assert_eq!([first_author("Ann & Bob"), first_author("Ann; Bob"), first_author("Sanderson, Brandon")], ["Ann", "Ann", "Sanderson, Brandon"]);
    }
}
