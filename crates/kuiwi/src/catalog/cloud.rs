//! Someone's books on a drive of their own in the cloud: Nextcloud, Koofr, a NAS at home, and whatever else speaks WebDAV.

// The errors are ureq's own.
#![allow(clippy::result_large_err)]

use std::{
    collections::{HashMap, VecDeque},
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use kuiwi_ui::{
    Upload,
    catalog::{Entry, Source},
    state::{CloudDrive, CloudSort},
};
use percent_encoding::percent_decode_str;
use url::Url;

use super::{Client, agent, sign_in::SignIn, why};

const LARGEST_LIST: u64 = 16_000_000;
const MOST_FILES: usize = 5000;
/// Where to stop looking, on a drive with everything on it.
const MOST_FOLDERS: usize = 150;
const DEEPEST: usize = 5;
const LONGEST: Duration = Duration::from_secs(45);
/// Where books are, or go, when the address is that of a whole drive.
const BOOKS: &str = "Books";
const NO_DRIVE: &str = "there is no WebDAV at this address";
const WANTED: &str = r#"<?xml version="1.0" encoding="utf-8"?><propfind xmlns="DAV:"><prop><resourcetype/><getcontentlength/><getlastmodified/><permissions xmlns="http://owncloud.org/ns"/></prop></propfind>"#;

/// A book that is there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    url: String,
    name: String,
    size: Option<u64>,
    /// In seconds since 1970.
    changed: u64,
    can_delete: bool,
}

struct Thing {
    url: Url,
    is_folder: bool,
    item: Item,
}

pub struct Cloud {
    client: Client,
    drive: CloudDrive,
    /// The folder with the books, once it is known.
    base: Option<Url>,
    /// That is a whole drive without a folder for books, so one is made before anything is added.
    is_whole: bool,
    items: Vec<Item>,
}

/// With a slash at the end, as only then what is in it can be named from there.
fn as_folder(mut url: Url) -> Url {
    if !url.path().ends_with('/') {
        url.set_path(&format!("{}/", url.path()));
    }
    url
}

fn within(folder: &Url, name: &str) -> Result<Url> {
    let mut url = folder.clone();
    url.path_segments_mut().ok().context(NO_DRIVE)?.pop_if_empty().push(name);
    Ok(url)
}

/// Servers do not agree on which letters to write as numbers.
fn path(url: &Url) -> String {
    percent_decode_str(url.path().trim_end_matches('/')).decode_utf8_lossy().into_owned()
}

/// Whether this is all of a drive, and not a folder that someone chose.
fn is_whole(url: &Url) -> bool {
    let parts: Vec<&str> = url.path_segments().into_iter().flatten().filter(|part| !part.is_empty()).collect();
    match parts[..] {
        [] | ["dav" | "webdav"] | [.., "remote.php", "webdav"] | [.., "remote.php", "dav", "files", _] => true,
        ["dav", _] => url.host_str() == Some("app.koofr.net"),
        _ => false,
    }
}

fn status(error: &anyhow::Error) -> Option<u16> {
    match error.downcast_ref() {
        Some(ureq::Error::Status(status, _)) => Some(*status),
        _ => None,
    }
}

fn read(text: &str, asked: &Url) -> Result<Vec<Thing>> {
    let document = roxmltree::Document::parse(text).context(NO_DRIVE)?;
    let is = |node: &roxmltree::Node, name: &str| node.tag_name().name() == name && node.tag_name().namespace() == Some("DAV:");
    ensure!(is(&document.root_element(), "multistatus"), NO_DRIVE);
    let things = document.descendants().filter(|node| is(node, "response")).filter_map(|answer| {
        let find = |name: &str| answer.descendants().find(|node| is(node, name));
        let url = asked.join(find("href")?.text()?.trim()).ok()?;
        // Nothing else gets to see the password. A folder also lists itself.
        if url.origin() != asked.origin() || path(&url) == path(asked) {
            return None;
        }
        let date = find("getlastmodified").and_then(|node| chrono::DateTime::parse_from_rfc2822(node.text()?.trim()).ok());
        // Only Nextcloud and its relatives say this.
        let allowed = answer.descendants().find(|node| node.tag_name().name() == "permissions").and_then(|node| node.text());
        let item = Item {
            name: path(&url).rsplit('/').next().unwrap_or_default().into(),
            size: find("getcontentlength").and_then(|node| node.text()?.trim().parse().ok()),
            changed: date.map_or(0, |date| date.timestamp().max(0) as u64),
            can_delete: allowed.is_none_or(|allowed| allowed.contains('D')),
            url: url.to_string(),
        };
        Some(Thing { is_folder: find("collection").is_some(), url, item })
    });
    Ok(things.collect())
}

/// Files are named after the title and then the author, as Calibre and Kuiwi do it.
fn entry(item: &Item) -> Entry {
    let path = Path::new(&item.name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().replace('_', " ");
    let (title, author) = stem.rsplit_once(" - ").map_or((stem.as_str(), ""), |(title, author)| (title.trim(), author.trim()));
    let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    Entry {
        title: title.into(),
        author: author.into(),
        file: Some(item.name.clone()),
        can_delete: item.can_delete,
        files: vec![Source { kind, url: item.url.clone(), size: item.size }],
        ..Entry::default()
    }
}

/// Those that match, in order.
fn shown(items: &[Item], text: &str, sort: CloudSort, descending: bool) -> Vec<Entry> {
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(str::to_string).collect();
    let matches = |item: &&Item| {
        let name = item.name.to_lowercase().replace('_', " ");
        words.iter().all(|word| name.contains(word))
    };
    let mut found: Vec<(Entry, &Item)> = items.iter().filter(matches).map(|item| (entry(item), item)).collect();
    found.sort_by_cached_key(|(entry, _)| (entry.title.to_lowercase(), entry.author.to_lowercase()));
    match sort {
        CloudSort::Title => {}
        CloudSort::Author => found.sort_by_cached_key(|(entry, _)| (entry.author.is_empty(), entry.author.to_lowercase())),
        CloudSort::Recent => found.sort_by_key(|(_, item)| item.changed),
        CloudSort::Size => found.sort_by_key(|(_, item)| item.size),
    }
    if descending {
        found.reverse();
    }
    found.into_iter().map(|(entry, _)| entry).collect()
}

impl Cloud {
    pub(super) fn new(client: Client, drive: CloudDrive) -> Self {
        let login = Some((drive.name.clone(), drive.password.clone())).filter(|(name, _)| !name.is_empty());
        client.sign_in.set(&drive.address, login.as_ref());
        Self { client, drive, base: None, is_whole: false, items: Vec::new() }
    }

    pub fn is(&self, drive: &CloudDrive) -> bool {
        self.drive == *drive
    }

    fn look(&self, url: &Url, depth: &str) -> Result<Vec<Thing>> {
        let answer = self.client.sign_in.send(&self.client.agent, "PROPFIND", url, |request| {
            request.set("Depth", depth).set("Content-Type", "application/xml; charset=utf-8").send_string(WANTED)
        })?;
        ensure!(answer.status() == 207, NO_DRIVE);
        let mut text = String::new();
        answer.into_reader().take(LARGEST_LIST).read_to_string(&mut text)?;
        read(&text, url)
    }

    /// Finds the folder with the books: where the address leads, or where Nextcloud has its files, and in there `Books`.
    fn base(&mut self) -> Result<Url> {
        if let Some(base) = &self.base {
            return Ok(base.clone());
        }
        let typed = as_folder(Url::parse(&self.drive.address).context(NO_DRIVE)?);
        let mut tries = vec![typed.clone()];
        if !typed.path().contains("/remote.php") {
            // The first only works with the name of the account, and the second also with an email address.
            tries.push(as_folder(within(&typed.join("remote.php/dav/files/")?, &self.drive.name)?));
            tries.push(typed.join("remote.php/webdav/")?);
        }
        for url in tries {
            match self.look(&url, "1") {
                Ok(things) => {
                    let books = things.into_iter().find(|thing| thing.is_folder && thing.item.name.eq_ignore_ascii_case(BOOKS));
                    let whole = is_whole(&url);
                    self.is_whole = whole && books.is_none();
                    let base = books.filter(|_| whole).map_or(url, |books| as_folder(books.url));
                    self.base = Some(base.clone());
                    return Ok(base);
                }
                Err(e) if status(&e) == Some(401) || matches!(e.downcast_ref(), Some(ureq::Error::Transport(_))) => return Err(e),
                Err(_) => {}
            }
        }
        anyhow::bail!(NO_DRIVE)
    }

    /// Takes in what is there.
    pub fn load(&mut self) -> Result<()> {
        let begun = Instant::now();
        let mut folders = VecDeque::from([(self.base()?, 0)]);
        let mut looked = 0;
        self.items.clear();
        while let Some((folder, depth)) = folders.pop_front() {
            if looked == MOST_FOLDERS || begun.elapsed() > LONGEST || self.items.len() >= MOST_FILES {
                break;
            }
            let things = match self.look(&folder, "1") {
                // One that nobody may look into does not hide the others.
                Err(e) if looked > 0 && status(&e).is_some() => Vec::new(),
                things => things?,
            };
            looked += 1;
            for thing in things.into_iter().filter(|thing| !thing.item.name.starts_with('.')) {
                if thing.is_folder {
                    if depth < DEEPEST {
                        folders.push_back((as_folder(thing.url), depth + 1));
                    }
                } else if kuiwi_book::is_book(Path::new(&thing.item.name)) {
                    self.items.push(thing.item);
                }
            }
        }
        Ok(())
    }

    pub fn shown(&self, text: &str, sort: CloudSort, descending: bool) -> Vec<Entry> {
        shown(&self.items, text, sort, descending)
    }

    /// Returns whether it was added. It is not if there is one of that name already.
    fn put(&mut self, name: &str, book: &mut Reading) -> Result<bool> {
        let mut base = self.base()?;
        if self.is_whole {
            base = as_folder(within(&base, BOOKS)?);
            match self.client.sign_in.send(&self.client.agent, "MKCOL", &base, |request| request.call()) {
                // It is there after all.
                Err(e) if status(&e) != Some(405) => return Err(e),
                _ => {}
            }
            (self.base, self.is_whole) = (Some(base.clone()), false);
        }
        let to = within(&base, name)?;
        match self.look(&to, "0") {
            Ok(_) => return Ok(false),
            Err(e) if status(&e) == Some(404) => {}
            Err(e) => return Err(e),
        }
        let size = book.size.to_string();
        self.client.sign_in.send(&self.client.agent, "PUT", &to, |request| {
            book.again()?;
            request.set("Content-Type", "application/octet-stream").set("Content-Length", &size).send(&mut *book)
        })?;
        Ok(true)
    }

    pub fn delete(&mut self, url: &str) -> Result<()> {
        // Only what was listed as a book, so never a folder.
        ensure!(self.items.iter().any(|item| item.url == url), "it is not there any more");
        self.client.sign_in.send(&self.client.agent, "DELETE", &Url::parse(url)?, |request| request.call())?;
        self.items.retain(|item| item.url != url);
        Ok(())
    }
}

/// A file on its way out, which says how far it is.
struct Reading<'a> {
    path: &'a Path,
    file: File,
    size: u64,
    here: u64,
    progress: &'a mut dyn FnMut(u8),
}

impl<'a> Reading<'a> {
    fn new(path: &'a Path, progress: &'a mut dyn FnMut(u8)) -> io::Result<Self> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        Ok(Self { path, file, size, here: 0, progress })
    }

    /// From the beginning, as it may have to be sent again.
    fn again(&mut self) -> io::Result<()> {
        (self.file, self.here) = (File::open(self.path)?, 0);
        Ok(())
    }
}

impl Read for Reading<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.file.read(buffer)?;
        self.here += count as u64;
        (self.progress)((self.here * 100 / self.size.max(1)).min(99) as u8 / 10 * 10);
        Ok(count)
    }
}

/// A book, and the address of the drive it goes to.
type Key = (PathBuf, String);

/// Books on their way to a drive, one after the other.
#[derive(Default)]
pub struct Uploads {
    states: Arc<Mutex<HashMap<Key, Upload>>>,
    queue: Option<Sender<(PathBuf, CloudDrive)>>,
}

fn lock(states: &Mutex<HashMap<Key, Upload>>) -> MutexGuard<'_, HashMap<Key, Upload>> {
    states.lock().unwrap_or_else(PoisonError::into_inner)
}

fn send(book: &Path, drive: CloudDrive, progress: &mut dyn FnMut(u8)) -> Result<bool> {
    let name = book.file_name().and_then(|name| name.to_str()).context("the file has no name")?;
    let client = Client { agent: agent(), sign_in: SignIn::default() };
    Cloud::new(client, drive).put(name, &mut Reading::new(book, progress)?)
}

impl Uploads {
    pub fn add(&mut self, book: &Path, drive: &CloudDrive) {
        let key = (book.to_path_buf(), drive.address.clone());
        if matches!(lock(&self.states).get(&key), Some(Upload::Waiting | Upload::Percent(_))) {
            return;
        }
        lock(&self.states).insert(key, Upload::Waiting);
        let states = &self.states;
        let queue = self.queue.get_or_insert_with(|| {
            let (queue, wanted) = channel::<(PathBuf, CloudDrive)>();
            let states = states.clone();
            thread::spawn(move || {
                while let Ok((book, drive)) = wanted.recv() {
                    let key = (book.clone(), drive.address.clone());
                    let set = |state| {
                        lock(&states).insert(key.clone(), state);
                    };
                    let sent = send(&book, drive, &mut |percent| set(Upload::Percent(percent)));
                    set(match sent {
                        Ok(true) => Upload::Done,
                        Ok(false) => Upload::There,
                        Err(e) => Upload::Failed(why(e)),
                    });
                }
            });
            queue
        });
        // The thread only ends with this.
        let _ = queue.send((book.into(), drive.clone()));
    }

    pub fn state(&self, book: &Path, drive: &CloudDrive) -> Option<Upload> {
        lock(&self.states).get(&(book.into(), drive.address.clone())).cloned()
    }

    pub fn is_busy(&self) -> bool {
        lock(&self.states).values().any(|state| matches!(state, Upload::Waiting | Upload::Percent(_)))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    use super::*;

    type Files = Arc<Mutex<BTreeMap<String, String>>>;

    const HOME: &str = "/remote.php/dav/files/ann/";

    /// What a small Nextcloud says. Files that end in a slash are folders, and those with "locked" in their name stay.
    fn answer(files: &Files, method: &str, asked: &str, signed_in: bool, body: Vec<u8>) -> (&'static str, String) {
        if !asked.starts_with(HOME) {
            return ("405 No", String::new());
        }
        if !signed_in {
            return ("401 Who\r\nWWW-Authenticate: Basic realm=\"x\"", String::new());
        }
        let mut files = files.lock().unwrap();
        let path = percent_decode_str(asked).decode_utf8_lossy().into_owned();
        let there = files.contains_key(&path) || path == HOME;
        match method {
            "PROPFIND" if there => {
                let own = format!("<d:response><d:href>{asked}</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>");
                let inside = files.iter().filter(|(name, _)| name.len() > path.len() && name.starts_with(&path) && !name[path.len()..].trim_end_matches('/').contains('/'));
                let inside = inside.map(|(name, text)| {
                    let kind = if name.ends_with('/') { "<d:collection/>" } else { "" };
                    let allowed = if name.contains("locked") { "RGW" } else { "RGDNVW" };
                    let href = name.replace('%', "%25").replace('?', "%3F").replace(' ', "%20").replace('é', "%C3%A9");
                    let props = format!("<d:resourcetype>{kind}</d:resourcetype><d:getcontentlength>{}</d:getcontentlength><d:getlastmodified>Wed, 30 Dec 2026 12:00:00 GMT</d:getlastmodified><o:permissions>{allowed}</o:permissions>", text.len());
                    format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop></d:propstat></d:response>")
                });
                let inside: String = inside.collect();
                ("207 Multi-Status", format!("<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\" xmlns:o=\"http://owncloud.org/ns\">{own}{inside}</d:multistatus>"))
            }
            "GET" if there => ("200 OK", files[&path].clone()),
            "PUT" | "MKCOL" => {
                files.insert(path, String::from_utf8(body).unwrap());
                ("201 Created", String::new())
            }
            "DELETE" if there => {
                files.remove(&path);
                ("204 Gone", String::new())
            }
            _ => ("404 No", String::new()),
        }
    }

    fn nextcloud(files: &[(&str, &str)]) -> (String, Files) {
        let files: Files = Arc::new(Mutex::new(files.iter().map(|(path, text)| (format!("{HOME}{path}"), text.to_string())).collect()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let kept = files.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut from = BufReader::new(&stream);
                let mut lines = Vec::new();
                loop {
                    let mut line = String::new();
                    if from.read_line(&mut line).unwrap_or(0) < 3 {
                        break;
                    }
                    lines.push(line.trim().to_string());
                }
                let header = |name: &str| lines.iter().find_map(|line| line.to_lowercase().starts_with(name).then(|| line[name.len()..].trim().to_string()));
                let mut body = vec![0; header("content-length:").and_then(|size| size.parse().ok()).unwrap_or(0)];
                from.read_exact(&mut body).unwrap();
                let mut first = lines[0].split(' ');
                let (method, path) = (first.next().unwrap(), first.next().unwrap());
                // "ann:a pass"
                let signed_in = header("authorization:").as_deref() == Some("Basic YW5uOmEgcGFzcw==");
                let (head, body) = answer(&kept, method, path, signed_in, body);
                let _ = write!(&stream, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        (url, files)
    }

    fn cloud(address: &str, password: &str) -> Cloud {
        let client = Client { agent: agent(), sign_in: SignIn::default() };
        Cloud::new(client, CloudDrive { address: address.into(), name: "ann".into(), password: password.into() })
    }

    fn put(cloud: &mut Cloud, name: &str, text: &str) -> bool {
        let path = std::env::temp_dir().join(format!("kuiwi-put-{}-{text}", std::process::id()));
        fs::write(&path, text).unwrap();
        let done = cloud.put(name, &mut Reading::new(&path, &mut |_| {}).unwrap()).unwrap();
        fs::remove_file(&path).unwrap();
        done
    }

    fn names(cloud: &mut Cloud) -> Vec<String> {
        cloud.load().unwrap();
        cloud.shown("", CloudSort::Title, false).into_iter().filter_map(|entry| entry.file).collect()
    }

    #[test]
    fn books_come_from_the_folder_for_them_and_go_there() {
        let (url, files) = nextcloud(&[
            ("Books/", ""),
            ("Books/Café - Zoé.epub", "café"),
            ("Books/More/", ""),
            ("Books/More/B locked.mobi", "b"),
            ("Books/list.xlsx", ""),
            ("Taxes.pdf", "no"),
        ]);
        let mut cloud = cloud(&url, "a pass");
        assert_eq!(names(&mut cloud), ["B locked.mobi", "Café - Zoé.epub"]);
        let entries = cloud.shown("zoé", CloudSort::Title, false);
        assert_eq!((entries.len(), entries[0].title.as_str(), entries[0].author.as_str(), entries[0].files[0].size), (1, "Café", "Zoé", Some(5)));
        assert_eq!(cloud.shown("", CloudSort::Title, false).iter().map(|entry| entry.can_delete).collect::<Vec<_>>(), [false, true]);

        assert!(put(&mut cloud, "What? 100%.epub", "new"));
        assert!(!put(&mut cloud, "What? 100%.epub", "other"), "it is there already");
        assert_eq!(files.lock().unwrap()[&format!("{HOME}Books/What? 100%.epub")], "new");
        assert_eq!(names(&mut cloud), ["B locked.mobi", "Café - Zoé.epub", "What? 100%.epub"]);

        cloud.delete(&entries[0].files[0].url).unwrap();
        assert!(cloud.delete(&format!("{url}{HOME}Books/")).is_err(), "never a folder");
        assert_eq!(names(&mut cloud), ["B locked.mobi", "What? 100%.epub"]);
        assert_eq!(files.lock().unwrap().len(), 6);
    }

    #[test]
    fn a_drive_without_a_folder_for_books_gets_one_with_the_first_book() {
        let (url, files) = nextcloud(&[("Photos/", ""), ("Loose.epub", "x")]);
        let mut cloud = cloud(&url, "a pass");
        assert_eq!(names(&mut cloud), ["Loose.epub"]);
        assert_eq!(files.lock().unwrap().len(), 2, "looking changes nothing");
        assert!(put(&mut cloud, "A.epub", "a"));
        assert!(files.lock().unwrap().contains_key(&format!("{HOME}Books/A.epub")));
        let whole = |url: &str| is_whole(&Url::parse(url).unwrap());
        assert!(whole("https://app.koofr.net/dav/Dropbox/") && !whole("https://app.koofr.net/dav/Dropbox/Novels/"));
    }

    #[test]
    fn a_wrong_password_and_a_wrong_address_are_told_apart() {
        let (url, _) = nextcloud(&[]);
        assert_eq!(status(&cloud(&url, "wrong").load().unwrap_err()), Some(401));
        assert_eq!(why(cloud(&format!("{url}/other"), "a pass").load().unwrap_err()), "There is no WebDAV at this address.");
    }

    #[test]
    fn lists_are_in_the_order_that_was_chosen() {
        let item = |name: &str, changed, size| Item { url: name.into(), name: name.into(), size: Some(size), changed, can_delete: true };
        let items = [item("Emma - Jane Austen.epub", 3, 10), item("Notes.txt", 1, 30), item("A - B - Carl Doe.mobi", 2, 20)];
        let titles = |sort, descending| shown(&items, "", sort, descending).into_iter().map(|entry| entry.title).collect::<Vec<_>>();
        assert_eq!(titles(CloudSort::Recent, true), ["Emma", "A - B", "Notes"]);
        assert_eq!(titles(CloudSort::Author, false), ["A - B", "Emma", "Notes"], "those without one come last");
        assert_eq!(titles(CloudSort::Size, true), ["Notes", "A - B", "Emma"]);
    }
}
