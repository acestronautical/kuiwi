//! Calibre's wireless connection: Calibre sends, lists and deletes books as if Kuiwi were on a cable.
//!
//! Kuiwi looks for Calibre by calling out on the network, and then only answers. Each message is a length, then a list of a
//! number that says what it is and what goes with it, as JSON. Calibre's side is in its `smart_device_app/driver.py`.

use std::{
    collections::HashMap,
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use kuiwi_ui::{BookInfo, Calibre};
use ring::digest;
use serde_json::{Map, Value, json};

/// Where Calibre listens for devices that look for it.
const CALIBRE_PORTS: [u16; 5] = [54982, 48123, 39001, 44044, 59678];
/// Where its answers come.
const OUR_PORT: u16 = 8134;
/// Best first: Calibre sends the first one that it has.
const FORMATS: [&str; 8] = ["epub", "azw3", "mobi", "azw", "prc", "fb2", "txt", "md"];
/// The most in one message. Covers come with the details of a book.
const LARGEST: usize = 16 * 1024 * 1024;

const OK: u64 = 0;
const SET_CALIBRE_DEVICE_INFO: u64 = 1;
const GET_DEVICE_INFORMATION: u64 = 3;
const TOTAL_SPACE: u64 = 4;
const FREE_SPACE: u64 = 5;
const GET_BOOK_COUNT: u64 = 6;
const SEND_BOOKLISTS: u64 = 7;
const SEND_BOOK: u64 = 8;
const GET_INITIALIZATION_INFO: u64 = 9;
const NOOP: u64 = 12;
const DELETE_BOOK: u64 = 13;
const GET_BOOK_FILE_SEGMENT: u64 = 14;
const SEND_BOOK_METADATA: u64 = 16;
const DISPLAY_MESSAGE: u64 = 17;
const CALIBRE_BUSY: u64 = 18;
const ERROR: u64 = 20;

/// A book as Calibre is told about it, unless it knows more from when it sent it.
#[derive(Clone)]
struct Held {
    path: PathBuf,
    title: String,
    author: String,
    size: u64,
}

pub struct Link {
    /// Where books are kept, and where to remember what Calibre said about them.
    folder: PathBuf,
    memory: PathBuf,
    state: Arc<Mutex<Calibre>>,
    books: Arc<Mutex<Vec<Held>>>,
    /// Tells the connection there is now, if any, to end.
    stop: Arc<AtomicBool>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Link {
    pub fn new(folder: &Path, data: &Path) -> Self {
        Self { folder: folder.into(), memory: data.join("calibre.json"), state: Arc::default(), books: Arc::default(), stop: Arc::default() }
    }

    pub fn state(&self) -> Calibre {
        lock(&self.state).clone()
    }

    /// Takes in which books there are now.
    pub fn know(&self, books: &[BookInfo]) {
        let held = |book: &BookInfo| Held { path: book.path.clone(), title: book.title.clone(), author: book.author.clone(), size: book.size };
        *lock(&self.books) = books.iter().map(held).collect();
    }

    fn talk(&self) -> Talk {
        Talk {
            stream: None,
            folder: self.folder.clone(),
            memory: Memory::read(&self.memory),
            file: self.memory.clone(),
            state: self.state.clone(),
            books: self.books.clone(),
            stop: self.stop.clone(),
        }
    }

    pub fn connect(&mut self) {
        if matches!(self.state(), Calibre::Looking | Calibre::Connected { .. }) {
            return;
        }
        self.stop = Arc::default();
        *lock(&self.state) = Calibre::Looking;
        let mut talk = self.talk();
        thread::spawn(move || {
            let ended = find(&talk.stop).and_then(|(at, name)| talk.hold(at, name));
            // After Disconnect there may be another connection already.
            if !talk.stop.load(Ordering::Relaxed) {
                *lock(&talk.state) = match ended {
                    Ok(()) => Calibre::Off,
                    Err(e) => Calibre::Failed(format!("{e:#}.")),
                };
            }
        });
    }

    pub fn disconnect(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        *lock(&self.state) = Calibre::Off;
    }
}

/// Lets answers in while looking. Kindles drop them otherwise, as they come from another address than the one asked.
struct Door(bool);

impl Door {
    fn rule(what: &str) -> bool {
        let port = OUR_PORT.to_string();
        let args = [what, "INPUT", "-p", "udp", "--dport", &port, "-j", "ACCEPT"];
        let mut command = Command::new("iptables");
        command.args(args).stdout(Stdio::null()).stderr(Stdio::null());
        cfg!(target_os = "linux") && command.status().is_ok_and(|status| status.success())
    }

    fn open() -> Self {
        Self(Self::rule("-I"))
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        if self.0 {
            Self::rule("-D");
        }
    }
}

/// Where Calibre is, and the name of its computer.
fn find(stop: &AtomicBool) -> Result<(SocketAddr, String)> {
    let _door = Door::open();
    let any = Ipv4Addr::UNSPECIFIED;
    let socket = UdpSocket::bind((any, OUR_PORT)).or_else(|_| UdpSocket::bind((any, 0)))?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;
    let began = Instant::now();
    let mut asked: Option<Instant> = None;
    while began.elapsed() < Duration::from_secs(12) {
        ensure!(!stop.load(Ordering::Relaxed), "stopped");
        if asked.is_none_or(|asked| asked.elapsed() > Duration::from_secs(3)) {
            asked = Some(Instant::now());
            for port in CALIBRE_PORTS {
                // The second is for Calibre on this same computer.
                for to in [Ipv4Addr::BROADCAST, Ipv4Addr::LOCALHOST] {
                    let _ = socket.send_to(b"hello", (to, port));
                }
            }
        }
        let mut answer = [0; 512];
        if let Ok((count, from)) = socket.recv_from(&mut answer)
            && let Some((port, name)) = answer_from(&String::from_utf8_lossy(&answer[..count]))
        {
            return Ok((SocketAddr::new(from.ip(), port), name));
        }
    }
    bail!(
        "Calibre did not answer. Check that its wireless connection is started, that both are on the same Wi-Fi, and that the \
         computer’s firewall lets Calibre through"
    )
}

/// Reads an answer such as "calibre wireless device client (on desk);8080,9090".
fn answer_from(text: &str) -> Option<(u16, String)> {
    let rest = text.strip_prefix("calibre wireless device client (on ")?;
    let (name, ports) = rest.split_once(");")?;
    Some((ports.rsplit(',').next()?.trim().parse().ok()?, name.into()))
}

/// What Calibre said before.
#[derive(Default)]
struct Memory {
    device: Value,
    /// Its details for each book it sent, by path.
    books: HashMap<String, Map<String, Value>>,
}

impl Memory {
    fn read(file: &Path) -> Self {
        let saved: Value = fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let books = saved["books"].as_object().into_iter().flatten();
        let books = books.filter_map(|(path, about)| Some((path.clone(), about.as_object()?.clone()))).collect();
        Self { books, device: saved["device"].clone() }
    }

    fn save(&self, file: &Path) -> Result<()> {
        let part = file.with_extension("part");
        fs::write(&part, serde_json::to_vec(&json!({ "device": self.device, "books": self.books }))?)?;
        Ok(fs::rename(part, file)?)
    }

    fn learn(&mut self, path: &str, about: &Value) {
        if let Some(about) = about.as_object() {
            let mut about = about.clone();
            // Kuiwi takes covers from the books.
            about.remove("thumbnail");
            self.books.insert(path.into(), about);
        }
    }
}

struct Talk {
    stream: Option<TcpStream>,
    folder: PathBuf,
    memory: Memory,
    file: PathBuf,
    state: Arc<Mutex<Calibre>>,
    books: Arc<Mutex<Vec<Held>>>,
    stop: Arc<AtomicBool>,
}

impl Talk {
    /// Keeps the connection until one side ends it.
    fn hold(&mut self, at: SocketAddr, name: String) -> Result<()> {
        let stream = TcpStream::connect_timeout(&at, Duration::from_secs(10));
        let stream = stream.ok().context("Calibre was found, but could not be reached")?;
        stream.set_read_timeout(Some(Duration::from_millis(500)))?;
        stream.set_write_timeout(Some(Duration::from_secs(30)))?;
        stream.set_nodelay(true)?;
        self.stream = Some(stream);
        *lock(&self.state) = Calibre::Connected { name, received: 0, now: None };
        while let Some((what, with)) = self.hear()? {
            if !self.answer(what, &with)? {
                break;
            }
        }
        Ok(())
    }

    fn stream(&mut self) -> Result<&mut TcpStream> {
        self.stream.as_mut().context("not connected")
    }

    /// Fills all of `buffer`. Returns whether it could: not if the other side has gone, or this side wants to.
    fn fill(&mut self, buffer: &mut [u8]) -> Result<bool> {
        let mut at = 0;
        while at < buffer.len() {
            if self.stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            match self.stream()?.read(&mut buffer[at..]) {
                Ok(0) => return Ok(false),
                Ok(count) => at += count,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                Err(e) if matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::BrokenPipe) => return Ok(false),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(true)
    }

    fn hear(&mut self) -> Result<Option<(u64, Value)>> {
        let mut length = 0;
        let mut byte = [0];
        loop {
            if !self.fill(&mut byte)? {
                return Ok(None);
            }
            match byte[0] {
                digit @ b'0'..=b'9' => length = length * 10 + usize::from(digit - b'0'),
                b'[' => break,
                _ => bail!("Calibre said something Kuiwi does not understand"),
            }
            ensure!(length <= LARGEST, "Calibre sent too much at once");
        }
        let mut message = vec![b'['; length.max(1)];
        if !self.fill(&mut message[1..])? {
            return Ok(None);
        }
        let mut message: Value = serde_json::from_slice(&message)?;
        Ok(Some((message[0].as_u64().context("a message without a number")?, message[1].take())))
    }

    fn say(&mut self, what: u64, with: &Value) -> Result<()> {
        let message = serde_json::to_vec(&json!([what, with]))?;
        let stream = self.stream()?;
        stream.write_all(message.len().to_string().as_bytes())?;
        Ok(stream.write_all(&message)?)
    }

    /// Where a path from Calibre is. Nothing for one that leads out of the books.
    fn place(&self, path: &str) -> Option<PathBuf> {
        let path = Path::new(path);
        let inside = |part: Component| matches!(part, Component::Normal(name) if !name.to_string_lossy().starts_with('.'));
        (path.components().next().is_some() && path.components().all(inside)).then(|| self.folder.join(path))
    }

    /// Bytes free, and in all.
    fn space(&self) -> (u64, u64) {
        let about = rustix::fs::statvfs(&self.folder);
        about.map_or((0, 0), |about| (about.f_bavail * about.f_frsize, about.f_blocks * about.f_frsize))
    }

    fn show(&self, change: impl FnOnce(&mut usize, &mut Option<String>)) {
        if let Calibre::Connected { received, now, .. } = &mut *lock(&self.state) {
            change(received, now);
        }
    }

    /// Returns whether to go on.
    fn answer(&mut self, what: u64, with: &Value) -> Result<bool> {
        let text = |name: &str| with[name].as_str().unwrap_or("");
        match what {
            GET_INITIALIZATION_INFO => {
                // Kuiwi has no password to give, which Calibre then says is wrong.
                let hash = hex(digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, text("passwordChallenge").as_bytes()).as_ref());
                let about = json!({
                    "versionOK": true,
                    "appName": "Kuiwi",
                    "deviceKind": "Kuiwi",
                    "deviceName": "Kuiwi",
                    "ccVersionNumber": 128,
                    "acceptedExtensions": FORMATS,
                    "maxBookContentPacketLen": 65536,
                    "canStreamBooks": true,
                    "canStreamMetadata": true,
                    "canReceiveBookBinary": true,
                    "canDeleteMultipleBooks": true,
                    "canUseCachedMetadata": false,
                    "cacheUsesLpaths": true,
                    "canSendOkToSendbook": true,
                    "canAcceptLibraryInfo": true,
                    "useUuidFileNames": false,
                    "coverHeight": 160,
                    "passwordHash": hash,
                });
                self.say(OK, &about)?;
            }
            GET_DEVICE_INFORMATION => {
                let version = env!("CARGO_PKG_VERSION");
                let device = if self.memory.device.is_object() { self.memory.device.clone() } else { json!({}) };
                self.say(OK, &json!({ "device_info": device, "device_version": version, "version": version }))?;
            }
            SET_CALIBRE_DEVICE_INFO => {
                self.memory.device = with.clone();
                self.memory.save(&self.file)?;
                self.say(OK, &json!({}))?;
            }
            TOTAL_SPACE => self.say(OK, &json!({ "total_space_on_device": self.space().1 }))?,
            FREE_SPACE => self.say(OK, &json!({ "free_space_on_device": self.space().0 }))?,
            GET_BOOK_COUNT => {
                let books = self.list();
                self.say(OK, &json!({ "willStream": true, "willScan": true, "count": books.len() }))?;
                for book in books {
                    self.say(OK, &book)?;
                }
            }
            SEND_BOOK => self.receive(with)?,
            // Calibre does not wait for an answer to these two.
            SEND_BOOKLISTS => {}
            SEND_BOOK_METADATA => {
                if let Some(path) = with["data"]["lpath"].as_str() {
                    self.memory.learn(path, &with["data"]);
                }
                if with["index"].as_u64().zip(with["count"].as_u64()).is_some_and(|(index, count)| index + 1 == count) {
                    self.memory.save(&self.file)?;
                }
            }
            DELETE_BOOK => {
                self.say(OK, &json!({}))?;
                for path in with["lpaths"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    if let Some(file) = self.place(path) {
                        let _ = fs::remove_file(file);
                    }
                    let about = self.memory.books.remove(path).unwrap_or_default();
                    self.say(OK, &json!({ "uuid": about.get("uuid").cloned().unwrap_or_default() }))?;
                }
                self.memory.save(&self.file)?;
            }
            GET_BOOK_FILE_SEGMENT => match self.place(text("lpath")).and_then(|path| File::open(path).ok()) {
                Some(file) => {
                    let length = file.metadata()?.len();
                    self.say(OK, &json!({ "willStream": true, "willStreamBinary": true, "fileLength": length }))?;
                    std::io::copy(&mut file.take(length), self.stream()?)?;
                }
                None => self.say(ERROR, &json!({ "message": "This book is no longer there." }))?,
            },
            DISPLAY_MESSAGE => {
                self.say(OK, &json!({}))?;
                ensure!(with["messageKind"] != 1, "Calibre asks for a password. Take it out of the settings of its wireless connection");
            }
            CALIBRE_BUSY => {
                self.say(OK, &json!({}))?;
                bail!("Calibre is busy with {}", text("otherDevice"));
            }
            NOOP if with["ejecting"] == true => {
                self.say(OK, &json!({}))?;
                return Ok(false);
            }
            NOOP if with["count"].is_number() || !with["priKey"].is_null() => {}
            _ => self.say(OK, &json!({}))?,
        }
        Ok(true)
    }

    /// Every book, with Calibre's own details where it sent the book.
    fn list(&self) -> Vec<Value> {
        let held = lock(&self.books).clone();
        let about = |book: Held| {
            // As Calibre writes paths, on any computer.
            let inside = book.path.strip_prefix(&self.folder).ok()?;
            let path = inside.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join("/");
            let mut about = self.memory.books.get(&path).cloned().unwrap_or_else(|| {
                let authors: Vec<&str> = book.author.split('&').map(str::trim).filter(|name| !name.is_empty()).collect();
                let authors = if authors.is_empty() { vec!["Unknown"] } else { authors };
                json!({ "title": book.title, "authors": authors }).as_object().cloned().unwrap_or_default()
            });
            about.insert("lpath".into(), path.into());
            about.insert("size".into(), book.size.into());
            Some(about.into())
        };
        held.into_iter().filter_map(about).collect()
    }

    /// Takes in a book.
    fn receive(&mut self, with: &Value) -> Result<()> {
        let path = with["lpath"].as_str().unwrap_or("").to_string();
        let length = with["length"].as_u64().context("a book without a size")?;
        let asked = with["wantsSendOkToSendbook"] == true;
        let to = self.place(&path);
        let problem = if to.is_none() {
            Some("Kuiwi cannot save a book with this name.")
        } else if length + 20_000_000 > self.space().0 {
            Some("There is not enough room on the Kindle.")
        } else {
            None
        };
        if let Some(problem) = problem {
            ensure!(asked, "{problem}");
            return self.say(ERROR, &json!({ "message": problem }));
        }
        if asked {
            self.say(OK, &json!({ "lpath": path }))?;
        }
        let title = with["metadata"]["title"].as_str().unwrap_or(&path).to_string();
        self.show(|_, now| *now = Some(title));
        let to = to.context("a book without a place")?;
        fs::create_dir_all(to.parent().context("a book without a folder")?)?;
        // Not a name of a book, so that half of one never shows up in the library.
        let part = to.with_file_name(format!("{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
        let mut file = File::create(&part)?;
        let mut left = length;
        let mut buffer = vec![0; 64 * 1024];
        while left > 0 {
            let count = left.min(buffer.len() as u64) as usize;
            if !self.fill(&mut buffer[..count])? {
                let _ = fs::remove_file(&part);
                bail!("The connection was lost while a book was on its way");
            }
            file.write_all(&buffer[..count])?;
            left -= count as u64;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&part, &to)?;
        self.memory.learn(&path, &with["metadata"]);
        self.memory.save(&self.file)?;
        self.show(|received, now| (*received, *now) = (*received + 1, None));
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn answers_say_where_calibre_is() {
        assert_eq!(answer_from("calibre wireless device client (on desk);8080,9090"), Some((9090, "desk".into())));
        assert_eq!(answer_from("calibre wireless device client (on desk);,9091"), Some((9091, "desk".into())));
        assert_eq!(answer_from("something else"), None);
    }

    /// Calibre's side: says something, and waits for the answer.
    struct Side(TcpStream);

    impl Side {
        fn hear(&mut self) -> (u64, Value) {
            let (mut byte, mut length) = ([0], 0);
            loop {
                self.0.read_exact(&mut byte).unwrap();
                if byte[0] == b'[' {
                    break;
                }
                length = length * 10 + usize::from(byte[0] - b'0');
            }
            let mut message = vec![b'['; length];
            self.0.read_exact(&mut message[1..]).unwrap();
            let mut message: Value = serde_json::from_slice(&message).unwrap();
            (message[0].as_u64().unwrap(), message[1].take())
        }

        fn ask(&mut self, what: u64, with: &Value) -> (u64, Value) {
            let message = json!([what, with]).to_string();
            write!(self.0, "{}{message}", message.len()).unwrap();
            self.hear()
        }
    }

    #[test]
    fn calibre_sends_lists_and_deletes_books() {
        let folder = std::env::temp_dir().join(format!("kuiwi-calibre-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let books = folder.join("documents");
        fs::create_dir_all(&books).unwrap();
        let link = Link::new(&books, &folder);
        let old = BookInfo { path: books.join("Old/Emma.mobi"), title: "Emma".into(), author: "Jane Austen & Someone".into(), size: 5, ..BookInfo::default() };
        link.know(std::slice::from_ref(&old));

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let mut talk = link.talk();
        let held = thread::spawn(move || talk.hold(at, "desk".into()));
        let mut side = Side(listener.accept().unwrap().0);

        let (_, info) = side.ask(GET_INITIALIZATION_INFO, &json!({ "passwordChallenge": "" }));
        assert_eq!((&info["versionOK"], &info["acceptedExtensions"][0]), (&json!(true), &json!("epub")));
        side.ask(SET_CALIBRE_DEVICE_INFO, &json!({ "device_store_uuid": "abc" }));
        assert_eq!(side.ask(GET_DEVICE_INFORMATION, &json!({})).1["device_info"]["device_store_uuid"], "abc");
        assert_eq!(side.ask(GET_BOOK_COUNT, &json!({})).1["count"], 1);
        let (_, emma) = side.hear();
        assert_eq!((&emma["lpath"], &emma["authors"]), (&json!("Old/Emma.mobi"), &json!(["Jane Austen", "Someone"])));

        let about = json!({ "title": "Moby Dick", "uuid": "m", "thumbnail": [1, 2, "x"] });
        let book = json!({ "lpath": "Melville/Moby.epub", "length": 100_000, "wantsSendOkToSendbook": true, "metadata": about });
        assert_eq!(side.ask(SEND_BOOK, &book).0, OK);
        side.0.write_all(&vec![7; 100_000]).unwrap();
        assert_eq!(side.ask(NOOP, &json!({})).0, OK, "after the book");
        assert_eq!(fs::read(books.join("Melville/Moby.epub")).unwrap(), vec![7; 100_000]);
        assert_eq!(link.state(), Calibre::Connected { name: "desk".into(), received: 1, now: None });
        link.know(&[old, BookInfo { path: books.join("Melville/Moby.epub"), title: "Other".into(), size: 100_000, ..BookInfo::default() }]);
        side.ask(GET_BOOK_COUNT, &json!({}));
        side.hear();
        let (_, moby) = side.hear();
        assert_eq!((&moby["title"], &moby["uuid"], &moby["thumbnail"]), (&json!("Moby Dick"), &json!("m"), &Value::Null));

        let away = json!({ "lpath": "../away.epub", "length": 3, "wantsSendOkToSendbook": true });
        assert_eq!(side.ask(SEND_BOOK, &away).0, ERROR);
        side.ask(DELETE_BOOK, &json!({ "lpaths": ["Melville/Moby.epub", "../away.epub"] }));
        assert_eq!((side.hear().1["uuid"].clone(), side.hear().1["uuid"].clone()), (json!("m"), Value::Null));
        assert!(!books.join("Melville/Moby.epub").exists());
        side.ask(NOOP, &json!({ "ejecting": true }));
        held.join().unwrap().unwrap();
        fs::remove_dir_all(folder).unwrap();
    }
}
