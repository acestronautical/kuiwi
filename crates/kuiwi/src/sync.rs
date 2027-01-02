//! Keeps someone's place in each book the same on all their devices, by way of a KOReader sync server.
//!
//! Such a server keeps one note for each book and account. Kuiwi leaves two. One is as KOReader does it, which goes by the contents
//! of the file. The other goes by the title and the author, so that a book is the same in every format, and says when it was read,
//! as the server only knows when a note came.

use crate::{backoff::Backoff, backup::Backup};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use kuiwi_ui::{BookInfo, Elsewhere, Syncing};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const SERVER: &str = "https://sync.koreader.rocks";
/// How long to wait after something did not work, at first and at most.
const AGAIN: [Duration; 2] = [Duration::from_secs(120), Duration::from_secs(30 * 60)];
/// Clocks of devices differ a little.
const SLACK: u64 = 60;
// Separate from both file fingerprints and Kuiwi's title/author notes.
const KIWI: &str = "kuiwiburrow";
const PREFIX: &str = "kiwi1:";
const MAX_NOTE: usize = 512 * 1024;
const MAX_JSON: usize = 4 * 1024 * 1024;

fn pack(backup: &Backup) -> Result<String> {
    use std::io::Write;
    anyhow::ensure!(backup.kiwi.can_move_in(), "Incompatible Kiwi copy");
    let text = backup.text()?;
    anyhow::ensure!(text.len() <= MAX_JSON, "The reading list is too large to send");
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gzip.write_all(text.as_bytes())?;
    let note = format!("{PREFIX}{}", STANDARD.encode(gzip.finish()?));
    anyhow::ensure!(note.len() <= MAX_NOTE, "The reading list is too large to send");
    Ok(note)
}

fn unpack(note: &str) -> Result<Backup> {
    anyhow::ensure!(note.len() <= MAX_NOTE, "The copy is too large");
    let bytes = STANDARD.decode(note.strip_prefix(PREFIX).context("Unknown Kiwi version")?)?;
    let mut gzip = flate2::bufread::GzDecoder::new(bytes.as_slice());
    let mut text = Vec::new();
    gzip.by_ref().take(MAX_JSON as u64 + 1).read_to_end(&mut text)?;
    anyhow::ensure!(text.len() <= MAX_JSON && gzip.into_inner().is_empty(), "Invalid Kiwi copy");
    let backup: Backup = serde_json::from_slice(&text)?;
    anyhow::ensure!(backup.kiwi.can_move_in(), "Incompatible Kiwi copy");
    Ok(backup)
}

/// Where someone was in a book.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Note {
    /// The book by its title and author, and where its file is.
    id: String,
    path: PathBuf,
    share: f32,
    begin: Option<f32>,
    place: Option<String>,
    when: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Empty for KOReader's own.
    server: String,
    name: String,
    /// What the server takes for the password.
    key: String,
    /// So that this device knows its own notes.
    id: String,
    /// Not sent yet.
    waiting: Vec<Note>,
}

#[derive(Default)]
struct State {
    kept: Kept,
    busy: bool,
    failed: Option<String>,
    transferring: bool,
    transfer: Option<Result<Option<Backup>>>,
    received: Option<Backup>,
}

pub struct Sync {
    file: PathBuf,
    /// What others call this device.
    device: String,
    state: Arc<Mutex<State>>,
    /// Only one at a time talks to the server.
    turn: Arc<Mutex<()>>,
    tell: Sender<(PathBuf, Elsewhere)>,
    found: Receiver<(PathBuf, Elsewhere)>,
    /// When something was last sent, and how long to leave it at that.
    tried: Option<(Instant, Duration)>,
    again: Backoff,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A book by its words, so that it is the same in every format. Nobody can read the title from this.
pub fn id(book: &BookInfo) -> String {
    let words = |text: &str| {
        let mut words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect();
        words.sort();
        words
    };
    // Files do not agree on initials and on who else had a part in it.
    let author = words(book.author.split(['&', ';']).next().unwrap_or_default()).into_iter().max_by_key(String::len).unwrap_or_default();
    format!("kuiwi{:x}", md5::compute(format!("{}/{author}", words(&book.title).join(" "))))
}

/// A file as KOReader knows it: by a few parts of it, further and further apart.
fn fingerprint(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut parts = Vec::new();
    for n in 0..12 {
        file.seek(SeekFrom::Start(256 << (2 * n)))?;
        let before = parts.len();
        (&mut file).take(1024).read_to_end(&mut parts)?;
        if parts.len() == before {
            break;
        }
    }
    Ok(format!("{:x}", md5::compute(parts)))
}

/// The server, with someone signed in.
struct Desk {
    agent: ureq::Agent,
    server: String,
    name: String,
    key: String,
    id: String,
    device: String,
}

/// What a server says about a book.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Answer {
    percentage: Option<f32>,
    progress: Option<Value>,
    device: Option<String>,
    device_id: Option<String>,
    timestamp: Option<u64>,
}

impl Desk {
    fn kiwi_note(&self) -> Result<String> {
        // Unlike reading positions, a copy can also come back to its sender.
        let response = self.ask("GET", &format!("/syncs/progress/{KIWI}")).call()?;
        let answer: Answer = serde_json::from_reader(response.into_reader().take((MAX_NOTE + 4096) as u64))?;
        match answer.progress {
            Some(Value::String(note)) => Ok(note),
            _ => bail!("There is no Kiwi copy on this account"),
        }
    }

    fn transfer(&self, send: Option<Backup>) -> Result<Option<Backup>> {
        if let Some(backup) = send {
            let note = pack(&backup)?;
            self.put(KIWI, &note, 0.0)?;
            anyhow::ensure!(self.kiwi_note()? == note, "The server did not keep the same copy");
            Ok(None)
        } else {
            Ok(Some(unpack(&self.kiwi_note()?)?))
        }
    }

    fn new(kept: &Kept, device: &str) -> Self {
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(20)).user_agent(concat!("Kuiwi/", env!("CARGO_PKG_VERSION"))).build();
        let server = if kept.server.is_empty() { SERVER } else { &kept.server };
        Self { agent, server: server.trim_end_matches('/').into(), name: kept.name.clone(), key: kept.key.clone(), id: kept.id.clone(), device: device.into() }
    }

    fn ask(&self, method: &str, path: &str) -> ureq::Request {
        self.agent.request(method, &format!("{}{path}", self.server)).set("Accept", "application/vnd.koreader.v1+json").set("x-auth-user", &self.name).set("x-auth-key", &self.key)
    }

    fn sign_in(&self, is_new: bool) -> Result<()> {
        let answer = if is_new { self.ask("POST", "/users/create").send_json(json!({ "username": self.name, "password": self.key })) } else { self.ask("GET", "/users/auth").call() };
        match answer {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(402, _)) if is_new => bail!("Someone has this name already, or the server takes no new accounts"),
            Err(ureq::Error::Status(401, _)) => bail!("The name or the password is wrong"),
            Err(ureq::Error::Status(..)) => bail!("The server does not take this. Check its address"),
            Err(ureq::Error::Transport(_)) => bail!("The server does not answer. Check the Wi-Fi, or try again later"),
        }
    }

    /// The note about a book from another device, if that is the last one.
    fn get(&self, document: &str) -> Result<Option<Answer>> {
        let answer: Answer = self.ask("GET", &format!("/syncs/progress/{document}")).call()?.into_json()?;
        Ok(Some(answer).filter(|answer| answer.percentage.is_some() && answer.device_id.as_deref() != Some(&self.id)))
    }

    fn put(&self, document: &str, progress: &str, share: f32) -> Result<()> {
        let note = json!({ "document": document, "progress": progress, "percentage": share, "device": self.device, "device_id": self.id });
        self.ask("PUT", "/syncs/progress").send_json(note)?;
        Ok(())
    }

    fn send(&self, note: &Note) -> Result<()> {
        // Someone may have read on elsewhere before this one was on its way.
        let ours = self.get(&note.id)?.and_then(|answer| read_ours(&answer, None));
        if ours.is_none_or(|other| other.when <= note.when) {
            let more = json!({ "when": note.when, "begin": note.begin, "place": note.place, "file": fingerprint(&note.path).unwrap_or_default() });
            self.put(&note.id, &more.to_string(), note.share)?;
        }
        let Ok(file) = fingerprint(&note.path) else { return Ok(()) };
        if self.get(&file)?.and_then(|answer| answer.timestamp).is_none_or(|when| when <= note.when + SLACK) {
            // Without a place, KOReader goes by how much was read.
            self.put(&file, "", note.share)?;
        }
        Ok(())
    }

    fn look(&self, book: &BookInfo) -> Result<Option<Elsewhere>> {
        let file = fingerprint(&book.path).ok();
        let ours = self.get(&id(book))?.and_then(|answer| read_ours(&answer, file.as_deref()));
        let theirs = file.map(|file| self.get(&file)).transpose()?.flatten().and_then(read_theirs);
        // Kuiwi leaves both, and its own says more.
        Ok(match (ours, theirs) {
            (Some(ours), Some(theirs)) if theirs.when > ours.when + SLACK && theirs.device != ours.device => Some(theirs),
            (ours, theirs) => ours.or(theirs),
        })
    }
}

/// The note of another Kuiwi. Its place is only good in the same `file`.
fn read_ours(answer: &Answer, file: Option<&str>) -> Option<Elsewhere> {
    let more: Value = serde_json::from_str(answer.progress.as_ref()?.as_str()?).ok()?;
    let is_same = file.is_some() && more["file"].as_str() == file;
    let place = more["place"].as_str().filter(|_| is_same).map(str::to_string);
    Some(Elsewhere { device: answer.device.clone().unwrap_or_default(), share: answer.percentage?.clamp(0.0, 1.0), begin: more["begin"].as_f64().map(|begin| begin.clamp(0.0, 1.0) as f32), place, when: more["when"].as_u64()? })
}

/// The note of a KOReader. Its places are like those here.
fn read_theirs(answer: Answer) -> Option<Elsewhere> {
    let place = answer.progress.as_ref().and_then(Value::as_str).filter(|place| place.starts_with("/body/")).map(str::to_string);
    Some(Elsewhere { device: answer.device.unwrap_or_default().replace('_', " "), share: answer.percentage?.clamp(0.0, 1.0), begin: None, place, when: answer.timestamp? })
}

impl Sync {
    pub fn open(data: &Path, device: &str) -> Self {
        let file = data.join("sync.json");
        let kept: Kept = std::fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        let (tell, found) = channel();
        Self { file, device: device.into(), state: Arc::new(Mutex::new(State { kept, ..State::default() })), turn: Arc::default(), tell, found, tried: None, again: Backoff::new(AGAIN[0], AGAIN[1]) }
    }

    pub fn state(&self) -> Syncing {
        let state = lock(&self.state);
        let server = if state.kept.server.is_empty() { SERVER } else { &state.kept.server }.to_string();
        match &state.failed {
            _ if state.transferring => Syncing::Transferring,
            _ if !state.kept.key.is_empty() => Syncing::On { name: state.kept.name.clone(), failed: state.failed.clone() },
            _ if state.busy => Syncing::Busy,
            failed => Syncing::Off { server, failed: failed.clone() },
        }
    }

    pub fn is_busy(&self) -> bool {
        let state = lock(&self.state);
        state.busy || state.transferring
    }

    fn is_on(&self) -> bool {
        !lock(&self.state).kept.key.is_empty()
    }

    fn save(file: &Path, kept: &Kept) {
        let new = file.with_extension("new");
        let saved = serde_json::to_vec_pretty(kept).map_err(anyhow::Error::from).and_then(|text| Ok(std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, file))?));
        if let Err(e) = saved {
            eprintln!("sync: {e:#}");
        }
    }

    pub fn set_server(&mut self, address: &str) {
        let address = address.trim().trim_end_matches('/');
        let whole = if address.is_empty() || address.contains("://") { address.to_string() } else { format!("https://{address}") };
        let mut state = lock(&self.state);
        state.kept.server = if whole == SERVER { String::new() } else { whole };
        state.failed = None;
        Self::save(&self.file, &state.kept);
    }

    /// Runs with the server, one after the other.
    fn run(&self, what: impl FnOnce(&Desk, &Mutex<State>) -> Result<()> + Send + 'static) {
        let (state, turn, device) = (self.state.clone(), self.turn.clone(), self.device.clone());
        lock(&state).busy = true;
        thread::spawn(move || {
            let _turn = lock(&turn);
            let desk = Desk::new(&lock(&state).kept, &device);
            let done = what(&desk, &state);
            let mut state = lock(&state);
            state.busy = false;
            state.failed = done.err().map(|e| {
                eprintln!("sync: {e:#}");
                match e.downcast_ref::<ureq::Error>() {
                    Some(ureq::Error::Status(401, _)) => "The server no longer knows the name and password. Sign out, and in again.".into(),
                    Some(_) => "The server did not answer the last time. Kuiwi will try again.".into(),
                    None => format!("{e:#}."),
                }
            });
        });
    }

    pub fn sign_in(&mut self, name: &str, password: &str, is_new: bool) {
        let mut id = [0; 16];
        let made = SystemRandom::new().fill(&mut id).ok().context("no number could be made");
        let kept = {
            let state = lock(&self.state);
            let id = if state.kept.id.is_empty() { id.iter().map(|byte| format!("{byte:02x}")).collect() } else { state.kept.id.clone() };
            Kept { server: state.kept.server.clone(), name: name.trim().into(), key: format!("{:x}", md5::compute(password)), id, waiting: Vec::new() }
        };
        let (file, device) = (self.file.clone(), self.device.clone());
        self.run(move |_, state| {
            made?;
            Desk::new(&kept, &device).sign_in(is_new)?;
            Self::save(&file, &kept);
            lock(state).kept = kept;
            Ok(())
        });
    }

    /// Who is signed in and where, for someone's other reader. Nothing if nobody is.
    pub fn account(&self) -> Value {
        let state = lock(&self.state);
        if state.kept.key.is_empty() { Value::Null } else { json!({ "server": state.kept.server, "name": state.kept.name, "key": state.kept.key }) }
    }

    pub fn set_account(&mut self, account: &Value) {
        let part = |name: &str| account[name].as_str().unwrap_or_default().to_string();
        if part("key").is_empty() {
            return self.sign_out();
        }
        let mut state = lock(&self.state);
        if state.kept.id.is_empty() {
            state.kept.id = crate::twin::new_name();
        }
        state.kept = Kept { server: part("server"), name: part("name"), key: part("key"), id: std::mem::take(&mut state.kept.id), waiting: Vec::new() };
        state.failed = None;
        Self::save(&self.file, &state.kept);
    }

    pub fn sign_out(&mut self) {
        let mut state = lock(&self.state);
        state.received = None;
        state.transfer = None;
        state.transferring = false;
        state.kept = Kept { server: std::mem::take(&mut state.kept.server), id: std::mem::take(&mut state.kept.id), ..Kept::default() };
        state.failed = None;
        Self::save(&self.file, &state.kept);
    }

    /// An explicit, single attempt. Never put a snapshot in the progress retry queue.
    pub fn transfer(&mut self, send: Option<Backup>) -> Result<()> {
        let mut state = lock(&self.state);
        anyhow::ensure!(!state.kept.key.is_empty(), "Sign in first");
        anyhow::ensure!(!state.transferring && state.transfer.is_none(), "A Kiwi transfer is already in progress");
        let desk = Desk::new(&state.kept, &self.device);
        state.received = None;
        state.transferring = true;
        let (shared, turn) = (self.state.clone(), self.turn.clone());
        thread::spawn(move || {
            let _turn = lock(&turn);
            let result = desk.transfer(send);
            let mut state = lock(&shared);
            if state.transferring && state.kept.name == desk.name && state.kept.key == desk.key {
                state.transfer = Some(result);
                state.transferring = false;
            }
        });
        Ok(())
    }

    pub fn transferred(&mut self) -> Option<Result<Option<kuiwi_ui::KeptKiwi>>> {
        let mut state = lock(&self.state);
        Some(state.transfer.take()?.map(|received| {
            state.received = received;
            state.received.as_ref().map(Backup::about)
        }))
    }

    pub fn take_kiwi(&mut self) -> Option<Backup> {
        lock(&self.state).received.take()
    }

    /// Someone stops reading. It is sent now or later.
    pub fn left_off(&mut self, book: &BookInfo, here: Elsewhere, online: bool) {
        if !self.is_on() || book.document {
            return;
        }
        let note = Note { id: id(book), path: book.path.clone(), share: here.share, begin: here.begin, place: here.place, when: here.when };
        {
            let mut state = lock(&self.state);
            state.kept.waiting.retain(|other| other.id != note.id);
            state.kept.waiting.push(note);
            Self::save(&self.file, &state.kept);
        }
        self.tried = None;
        self.again.reset();
        self.follow(|| online);
    }

    /// Sends what is waiting, now and then.
    pub fn follow(&mut self, online: impl FnOnce() -> bool) {
        let due = self.tried.is_none_or(|(tried, wait)| tried.elapsed() >= wait);
        let waits = || {
            let state = lock(&self.state);
            !state.kept.key.is_empty() && !state.kept.waiting.is_empty() && !state.busy
        };
        if !due || !waits() || !online() {
            return;
        }
        // What has been sent no longer waits, so this only comes back to what has not.
        self.tried = Some((Instant::now(), self.again.again()));
        let file = self.file.clone();
        self.run(move |desk, state| {
            let waiting = lock(state).kept.waiting.clone();
            for note in waiting {
                desk.send(&note)?;
                let mut state = lock(state);
                // Not a newer one for the same book.
                state.kept.waiting.retain(|other| *other != note);
                Self::save(&file, &state.kept);
            }
            Ok(())
        });
    }

    /// Looks where a book was left on other devices.
    pub fn ask(&mut self, book: &BookInfo) {
        if !self.is_on() || book.document {
            return;
        }
        let (book, tell) = (book.clone(), self.tell.clone());
        self.run(move |desk, _| {
            if let Some(found) = desk.look(&book)? {
                // The other end is only gone when Kuiwi is.
                let _ = tell.send((book.path, found));
            }
            Ok(())
        });
    }

    /// The answer to that.
    pub fn found(&mut self) -> Option<(PathBuf, Elsewhere)> {
        self.found.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        fs,
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    use super::*;
    use crate::shelf::now;

    /// A small sync server. Returns its address.
    fn server() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut users, mut notes) = (HashMap::<String, String>::new(), HashMap::<String, Value>::new());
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
                let header = |name: &str| lines.iter().find_map(|line| line.to_lowercase().starts_with(name).then(|| line[name.len()..].trim().to_string())).unwrap_or_default();
                let mut body = String::new();
                from.take(header("content-length:").parse().unwrap_or(0)).read_to_string(&mut body).unwrap();
                let body: Value = serde_json::from_str(&body).unwrap_or_default();
                let text = |name: &str| body[name].as_str().unwrap_or_default().to_string();
                let is_in = users.get(&header("x-auth-user:")).is_some_and(|key| *key == header("x-auth-key:"));
                let target = lines[0].split(' ').nth(1).unwrap().to_string();
                let (status, answer) = match lines[0].split(' ').next().unwrap() {
                    "POST" if users.contains_key(&text("username")) => (402, json!({})),
                    "POST" => {
                        users.insert(text("username"), text("password"));
                        (201, json!({}))
                    }
                    _ if !is_in => (401, json!({})),
                    "PUT" => {
                        let mut note = body.clone();
                        note["timestamp"] = json!(now());
                        notes.insert(text("document"), note);
                        (200, json!({}))
                    }
                    _ => (200, target.strip_prefix("/syncs/progress/").and_then(|document| notes.get(document).cloned()).unwrap_or(json!({}))),
                };
                let answer = answer.to_string();
                let _ = write!(&stream, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
            }
        });
        url
    }

    fn settle(sync: &Sync) {
        while sync.is_busy() {
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn kiwi_is_a_manual_copy_checked_before_it_moves_in() {
        use kuiwi_ui::burrow::{BORN, Burrow};
        let folder = std::env::temp_dir().join(format!("kuiwi-transfer-{}", std::process::id()));
        let url = server();
        let reader = |name: &str, new| {
            let data = folder.join(name);
            fs::create_dir_all(&data).unwrap();
            let mut sync = Sync::open(&data, name);
            sync.set_server(&url);
            sync.sign_in("reader", "test", new);
            settle(&sync);
            sync
        };
        let (mut one, mut two) = (reader("one", true), reader("two", false));
        two.transfer(None).unwrap();
        settle(&two);
        assert!(two.transferred().unwrap().is_err());
        assert!(two.take_kiwi().is_none());

        let kiwi = Burrow { born: BORN, coins: Some(19), coin_pages: 24, owned: vec!["rug".into()], earned: 20, ..Burrow::default() };
        let mut history = crate::history::History::default();
        history.mark(&BookInfo { title: "A walk".into(), opened: 1, percent: 100, ..BookInfo::default() }, true, true, "2026-12-20");
        let backup = Backup::new("2026-12-31".into(), kiwi, history.shared());
        let expected = backup.text().unwrap();
        let note = pack(&backup).unwrap();
        assert!(unpack(&note[..note.len() - 4]).is_err());
        assert!(unpack("kiwi2:unknown").is_err());
        assert!(unpack(&"A".repeat(MAX_NOTE + 1)).is_err());
        one.transfer(Some(backup)).unwrap();
        settle(&one);
        assert!(one.transferred().unwrap().unwrap().is_none());
        assert!(lock(&one.state).kept.waiting.is_empty());
        for reader in [&mut two, &mut one] {
            reader.transfer(None).unwrap();
            settle(reader);
            let preview = reader.transferred().unwrap().unwrap().unwrap();
            assert_eq!(preview.books, 1);
            assert_eq!(reader.take_kiwi().unwrap().text().unwrap(), expected);
            assert!(reader.take_kiwi().is_none());
        }
        two.transfer(None).unwrap();
        settle(&two);
        two.sign_out();
        assert!(two.transferred().is_none() && two.take_kiwi().is_none());
        assert!(two.transfer(None).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_book_goes_on_where_another_device_left_it() {
        let folder = std::env::temp_dir().join(format!("kuiwi-sync-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for name in ["one", "two", "three"] {
            fs::create_dir_all(folder.join(name)).unwrap();
        }
        let (epub, azw3) = (folder.join("a.epub"), folder.join("a.azw3"));
        fs::write(&epub, vec![7; 90_000]).unwrap();
        fs::write(&azw3, vec![8; 50_000]).unwrap();
        let book = |path: &Path, author: &str| BookInfo { title: "The Kiwi's Egg".into(), author: author.into(), path: path.into(), ..BookInfo::default() };
        let url = server();
        let device = |name: &str, is_new: bool, password: &str| {
            let mut sync = Sync::open(&folder.join(name), name);
            sync.set_server(&url);
            sync.sign_in("ann", password, is_new);
            settle(&sync);
            sync
        };
        let mut one = device("one", true, "secret");
        assert_eq!(one.state(), Syncing::On { name: "ann".into(), failed: None });
        assert!(matches!(device("three", true, "other").state(), Syncing::Off { failed: Some(_), .. }), "the name is taken");
        assert!(matches!(device("three", false, "wrong").state(), Syncing::Off { failed: Some(_), .. }));
        assert!(!fs::read_to_string(folder.join("one/sync.json")).unwrap().contains("secret"));
        let mut two = device("two", false, "secret");

        let here = Elsewhere { device: String::new(), share: 0.42, begin: Some(0.4), place: Some("/body/p[9]".into()), when: now() };
        one.left_off(&book(&epub, "Doe, Ann"), here, false);
        assert_eq!(lock(&one.state).kept.waiting.len(), 1, "without Wi-Fi it waits");
        one.follow(|| true);
        settle(&one);
        assert!(lock(&one.state).kept.waiting.is_empty());
        let look = |sync: &mut Sync, path: &Path, author: &str| {
            sync.ask(&book(path, author));
            settle(sync);
            sync.found().map(|(_, found)| (found.device, found.share, found.place))
        };
        assert_eq!(look(&mut two, &epub, "Ann Doe"), Some(("one".into(), 0.42, Some("/body/p[9]".into()))));
        assert_eq!(look(&mut two, &azw3, "Ann Doe"), Some(("one".into(), 0.42, None)), "in another format, places are others");
        assert_eq!(look(&mut one, &epub, "Doe, Ann"), None, "its own note is no news");

        // What was read earlier but sent later does not take the place of that.
        let mut old = Note { id: id(&book(&epub, "Ann Doe")), path: epub.clone(), share: 0.1, begin: None, place: None, when: now() - 5000 };
        lock(&two.state).kept.waiting.push(old.clone());
        two.follow(|| true);
        settle(&two);
        assert_eq!(look(&mut two, &epub, "Ann Doe").unwrap().1, 0.42);
        (old.when, old.share) = (now() + 10, 0.6);
        lock(&two.state).kept.waiting.push(old);
        two.tried = None;
        two.follow(|| true);
        settle(&two);
        assert_eq!(look(&mut one, &azw3, "Doe, Ann").unwrap().1, 0.6);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn notes_of_koreader_are_understood() {
        let answer: Answer = serde_json::from_str(r#"{"percentage":0.31,"progress":"/body/DocFragment[3]/body/p[2]/text().0","device":"Kobo_monza","device_id":"X","timestamp":1798632000,"document":"d"}"#).unwrap();
        let found = read_theirs(answer).unwrap();
        assert_eq!((found.device.as_str(), found.share, found.when), ("Kobo monza", 0.31, 1_798_632_000));
        assert!(found.place.is_some());
        let page: Answer = serde_json::from_str(r#"{"percentage":0.5,"progress":"12","timestamp":5}"#).unwrap();
        assert_eq!(read_theirs(page).unwrap().place, None);
    }

    #[test]
    fn files_have_the_fingerprints_that_koreader_gives_them() {
        // As its `util.partialMD5` does it: 1024 bytes each from 256, 1024, 4096 and so on, up to the end.
        let path = std::env::temp_dir().join(format!("kuiwi-print-{}", std::process::id()));
        let bytes: Vec<u8> = (0..20_000u32).map(|n| (n % 251) as u8).collect();
        fs::write(&path, &bytes).unwrap();
        let parts: Vec<u8> = [256, 1024, 4096, 16384].iter().flat_map(|from| bytes[*from..(*from + 1024).min(bytes.len())].to_vec()).collect();
        assert_eq!(fingerprint(&path).unwrap(), format!("{:x}", md5::compute(parts)));
        fs::remove_file(path).unwrap();
    }
}
