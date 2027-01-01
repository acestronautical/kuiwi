//! Takes in files from a phone or a computer on the same network, through a web page that Kuiwi serves while its screen is open.
//!
//! The address has a random code in it, which only someone who can see the Kindle knows. Without it there is no page.

use std::{
    fs::{self, File},
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use kuiwi_ui::{Arrival, Receiving};
use ring::rand::{SecureRandom, SystemRandom};

use crate::{backup, door::Door, extras::Folders};

const PAGE: &str = include_str!("receive.html");
const PORTS: [u16; 3] = [8080, 8088, 8765];
/// Letters and digits that are not taken for each other.
const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz23456789x";
const CODE: usize = 6;
/// Browsers open several connections at once, some of them only in case.
const MOST: usize = 8;
/// Left free, as a full Kindle does not work well.
const SPARE: u64 = 20_000_000;

#[derive(Default)]
pub struct Receiver {
    state: Arc<Mutex<Receiving>>,
    stop: Arc<AtomicBool>,
}

fn lock(of: &Mutex<Receiving>) -> MutexGuard<'_, Receiving> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Short words that are easy to read and type, joined by hyphens. From the Electronic Frontier Foundation's list for passwords
/// (CC BY 3.0), without a few that nobody wants to see on a screen.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn words(count: usize) -> Result<String> {
    let all: Vec<&str> = include_str!("words.txt").lines().collect();
    let mut chosen: Vec<&str> = Vec::new();
    while chosen.len() < count {
        let mut bytes = [0; 2];
        SystemRandom::new().fill(&mut bytes).ok().context("no password could be made")?;
        // Those past the end are drawn again, so that every word is as likely.
        chosen.extend(all.get(usize::from(u16::from_le_bytes(bytes) & 2047)));
    }
    Ok(chosen.join("-"))
}

/// Letters nobody can guess.
fn code(long: usize) -> Result<String> {
    let mut bytes = vec![0; long];
    SystemRandom::new().fill(&mut bytes).ok().context("no code could be made")?;
    Ok(bytes.iter().map(|byte| char::from(LETTERS[usize::from(*byte) % LETTERS.len()])).collect())
}

/// This device's address on its network.
pub fn own_address() -> Result<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    // Nothing is sent. It only chooses the way there, which any address outside does for.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok().context("there is no network")?;
    match socket.local_addr()? {
        SocketAddr::V4(at) => Ok(*at.ip()),
        SocketAddr::V6(_) => bail!("there is no network"),
    }
}

impl Receiver {
    pub fn state(&self) -> Receiving {
        lock(&self.state).clone()
    }

    /// `past` is a file with what someone has read and `kiwi` a backup of the kiwi, for whoever has the address.
    pub fn start(&mut self, folders: Folders, drive: PathBuf, past: Option<String>, kiwi: Option<String>) {
        if matches!(self.state(), Receiving::On { .. }) {
            return;
        }
        self.stop = Arc::default();
        let started = || -> Result<(TcpListener, String, String)> {
            let address = own_address()?;
            let any = |port: u16| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).ok();
            let listener = PORTS.into_iter().chain([0]).find_map(any).context("no address is free")?;
            listener.set_nonblocking(true)?;
            let (port, code) = (listener.local_addr()?.port(), code(CODE)?);
            Ok((listener, format!("http://{address}:{port}/{code}"), code))
        };
        let (listener, address, code) = match started() {
            Ok(started) => started,
            Err(e) => {
                *lock(&self.state) = Receiving::Failed(format!("{e:#}."));
                return;
            }
        };
        *lock(&self.state) = Receiving::On { address, received: Vec::new(), now: None };
        let desk = Arc::new(Desk { code, folders, drive, past, kiwi, state: self.state.clone(), stop: self.stop.clone(), open: AtomicUsize::new(0) });
        thread::spawn(move || desk.serve(&listener));
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        *lock(&self.state) = Receiving::Off;
    }
}

struct Desk {
    code: String,
    past: Option<String>,
    kiwi: Option<String>,
    folders: Folders,
    /// Where a backup of the kiwi goes.
    drive: PathBuf,
    state: Arc<Mutex<Receiving>>,
    stop: Arc<AtomicBool>,
    /// Connections there are now.
    open: AtomicUsize,
}

/// `%20` and the like, turned back.
fn decoded(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, others @ ..] = rest {
        let hex = others.get(..2).filter(|_| *first == b'%');
        let byte = hex.and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        out.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { &others[2..] } else { others };
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Desk {
    fn serve(self: &Arc<Self>, listener: &TcpListener) {
        let _door = listener.local_addr().map(|at| Door::open("tcp", at.port()));
        while !self.stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) if self.open.load(Ordering::Relaxed) < MOST => {
                    self.open.fetch_add(1, Ordering::Relaxed);
                    let desk = self.clone();
                    thread::spawn(move || {
                        if let Err(e) = desk.answer(&stream) {
                            eprintln!("receive: {e:#}");
                        }
                        finish(&stream);
                        desk.open.fetch_sub(1, Ordering::Relaxed);
                    });
                }
                Ok(_) => {}
                Err(_) => thread::sleep(Duration::from_millis(100)),
            }
        }
    }

    fn answer(&self, stream: &TcpStream) -> Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(20)))?;
        stream.set_write_timeout(Some(Duration::from_secs(20)))?;
        let mut from = BufReader::new(stream);
        let (first, length) = {
            let mut head = (&mut from).take(16 * 1024);
            let mut first = String::new();
            if head.read_line(&mut first)? == 0 {
                return Ok(());
            }
            let (mut length, mut line) = (None, String::new());
            while head.read_line(&mut line)? > 2 {
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse::<u64>().ok();
                }
                line.clear();
            }
            (first, length)
        };
        let mut words = first.split(' ');
        let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let (path, name) = target.split_once("?name=").unwrap_or((target, ""));
        for (file, name, kind) in [(&self.past, "/reading-list.csv", "text/csv"), (&self.kiwi, "/kiwi.json", "application/json")] {
            if let Some(file) = file
                && method == "GET"
                && path.trim_matches('/').strip_suffix(name) == Some(&self.code)
            {
                return reply(stream, "200 OK", kind, file);
            }
        }
        if path.trim_matches('/') != self.code {
            return reply(stream, "404 Not Found", "text/plain", "There is nothing here. Check the address Kuiwi shows.");
        }
        match method {
            "GET" => {
                let mut page = PAGE.to_string();
                for (file, id) in [(&self.past, "past"), (&self.kiwi, "kiwi")] {
                    if file.is_some() {
                        page = page.replace(&format!("id=\"{id}\" hidden"), &format!("id=\"{id}\""));
                    }
                }
                reply(stream, "200 OK", "text/html", &page)
            }
            "POST" => match self.take(&decoded(name), length, &mut from) {
                // Two lines for the page there.
                Ok(file) => reply(stream, "200 OK", "text/plain", &format!("{}\n{}", file.name, file.about())),
                Err(e) => {
                    self.show(|_, now| *now = None);
                    reply(stream, "400 Bad Request", "text/plain", &format!("{e:#}"))
                }
            },
            _ => reply(stream, "405 Method Not Allowed", "text/plain", ""),
        }
    }

    fn show(&self, change: impl FnOnce(&mut Vec<Arrival>, &mut Option<(String, u8)>)) {
        if let Receiving::On { received, now, .. } = &mut *lock(&self.state) {
            change(received, now);
        }
    }

    /// Puts a file where it belongs.
    fn take(&self, name: &str, length: Option<u64>, from: &mut impl Read) -> Result<Arrival> {
        let length = length.context("the browser did not say how big it is")?;
        let is_kiwi = backup::is_backup(name);
        let to = if is_kiwi { self.drive.join(backup::NAME) } else { self.folders.place(name)? };
        ensure!(is_kiwi || !to.exists(), "there already is a file with this name");
        let folder = to.parent().context("it has no folder")?;
        fs::create_dir_all(folder)?;
        ensure!(length + SPARE < free(folder), "there is not enough room");
        let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.show(|_, now| *now = Some((name.clone(), 0)));
        // Not a name of a book, so that half of one never shows up in the library.
        let part = folder.join(format!("{name}.part"));
        let copied = self.copy(length, from, &part).and_then(|()| Ok(fs::rename(&part, &to)?));
        if copied.is_err() {
            let _ = fs::remove_file(&part);
        }
        copied?;
        let file = if is_kiwi { Arrival { name: "The kiwi".into(), author: String::new(), kind: None, is_kiwi } } else { self.folders.about(&to, name) };
        self.show(|received, now| {
            received.push(file.clone());
            *now = None;
        });
        Ok(file)
    }

    fn copy(&self, length: u64, from: &mut impl Read, to: &Path) -> Result<()> {
        let mut file = File::create(to)?;
        let mut buffer = vec![0; 64 * 1024];
        let mut left = length;
        while left > 0 {
            ensure!(!self.stop.load(Ordering::Relaxed), "Kuiwi has stopped receiving");
            let most = left.min(buffer.len() as u64) as usize;
            let count = match from.read(&mut buffer[..most]) {
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                other => other.context("the connection was lost")?,
            };
            ensure!(count > 0, "the connection was lost");
            file.write_all(&buffer[..count])?;
            left -= count as u64;
            // In tenths, as each change is drawn, and the screen is slow.
            let tenths = ((length - left) * 10 / length) as u8 * 10;
            self.show(|_, now| {
                if let Some((_, percent)) = now {
                    *percent = tenths;
                }
            });
        }
        Ok(file.sync_all()?)
    }
}

/// Bytes free where a folder is.
pub fn free(folder: &Path) -> u64 {
    rustix::fs::statvfs(folder).map_or(0, |about| about.f_bavail * about.f_frsize)
}

fn reply(mut stream: &TcpStream, status: &str, kind: &str, body: &str) -> Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    Ok(())
}

/// Waits until the other side has read everything. Once this side closes, nothing gets past Unkindle's firewall any more.
fn finish(mut stream: &TcpStream) {
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut rest = [0; 64 * 1024];
    // A file that was turned down may still be on its way.
    for _ in 0..4096 {
        match stream.read(&mut rest) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use kuiwi_ui::ExtraKind;

    use super::*;

    fn ask(port: u16, request: &str, body: &[u8]) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stream, "{request} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
        stream.write_all(body).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn files_get_in_only_with_the_code() {
        let folder = std::env::temp_dir().join(format!("kuiwi-receive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let folders = Folders { fonts: Some(folder.join("fonts")), dictionaries: folder.join("dictionaries"), books: folder.join("documents") };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let state = Arc::new(Mutex::new(Receiving::On { address: "a".into(), received: Vec::new(), now: None }));
        let stop = Arc::new(AtomicBool::new(false));
        let desk = Arc::new(Desk { code: "k7q2mm".into(), past: Some("Title\nEmma\n".into()), kiwi: Some("{}".into()), drive: folder.clone(), folders, state: state.clone(), stop: stop.clone(), open: AtomicUsize::new(0) });
        let served = thread::spawn(move || desk.serve(&listener));

        assert!(ask(port, "GET /", b"").starts_with("HTTP/1.1 404"));
        assert!(ask(port, "POST /wrong1?name=a.epub", b"abc").starts_with("HTTP/1.1 404"));
        assert!(ask(port, "GET /k7q2mm", b"").contains("<html"));
        assert!(ask(port, "GET /k7q2mm/reading-list.csv", b"").ends_with("\r\n\r\nTitle\nEmma\n"));
        assert!(ask(port, "GET /wrong1/reading-list.csv", b"").starts_with("HTTP/1.1 404"));
        assert!(ask(port, "GET /k7q2mm/kiwi.json", b"").ends_with("\r\n\r\n{}"));
        for text in [&b"old"[..], b"new"] {
            assert!(ask(port, "POST /k7q2mm?name=Kiwi%20(1).json", text).ends_with("The kiwi\nOpen Settings, Extras, Kiwi, Back up Kiwi to let him in"));
            assert_eq!(fs::read(folder.join("Kiwi.json")).unwrap(), text);
        }
        let book = vec![b'x'; 200_000];
        assert!(ask(port, "POST /k7q2mm?name=Moby%20Dick%20%C3%A9.epub", &book).starts_with("HTTP/1.1 200"));
        assert_eq!(fs::read(folder.join("documents/Moby Dick é.epub")).unwrap(), book);
        assert!(ask(port, "POST /k7q2mm?name=Moby%20Dick%20%C3%A9.epub", b"abc").contains("already"));
        assert!(ask(port, "POST /k7q2mm?name=..%2F..%2Fa.ttf", b"abc").starts_with("HTTP/1.1 200"));
        assert!(folder.join("fonts/a.ttf").exists(), "folders in names do not count");
        assert!(ask(port, "POST /k7q2mm?name=virus.exe", b"abc").starts_with("HTTP/1.1 400"));
        let Receiving::On { received, now: None, .. } = lock(&state).clone() else { panic!() };
        let names: Vec<_> = received.iter().map(|file| (file.name.as_str(), file.kind)).collect();
        assert_eq!(names, [("The kiwi", None), ("The kiwi", None), ("Moby Dick é", None), ("a.ttf", Some(ExtraKind::Font))]);

        stop.store(true, Ordering::Relaxed);
        served.join().unwrap();
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(code(CODE).unwrap().len(), CODE);
        let (one, other) = (words(3).unwrap(), words(3).unwrap());
        assert!(one != other && one.split('-').count() == 3 && one.len() >= 11 && one.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{one}");
    }
}
