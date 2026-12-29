//! Gets lists of books from Project Gutenberg and from someone's own Calibre, and the books themselves.

mod calibre;
mod gutenberg;

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use anyhow::{Result, bail, ensure};
use kuiwi_ui::catalog::{Ask, Feed, News, Search, Source};
use url::Url;

use crate::{find, receive::free};

const LARGEST_LIST: u64 = 8_000_000;
const LARGEST_COVER: u64 = 8_000_000;
/// Left free, as a full Kindle does not work well.
const SPARE: u64 = 20_000_000;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(concat!("Kuiwi/", env!("CARGO_PKG_VERSION"), " (github.com/acestronautical/kuiwi)"))
        .build()
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn why(error: anyhow::Error) -> String {
    match error.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::Status(401 | 403, _)) => "The server wants a name and a password.".into(),
        Some(ureq::Error::Status(404, _)) => "The server has nothing there.".into(),
        Some(ureq::Error::Status(..)) => "The server has a problem. Try again later.".into(),
        Some(ureq::Error::Transport(_)) => "The server does not answer. Check the Wi-Fi and the address.".into(),
        None => format!("{error:#}."),
    }
}

fn call(agent: &ureq::Agent, url: &str) -> Result<ureq::Response> {
    let url = Url::parse(url)?;
    let mut request = agent.request_url("GET", &url);
    // As in http://name:password@server.
    if let Some(password) = url.password() {
        let decode = |text: &str| url::form_urlencoded::parse(format!("x={}", text.replace('+', "%2B")).as_bytes()).next().map(|(_, value)| value.into_owned()).unwrap_or_default();
        request = request.set("Authorization", &format!("Basic {}", base64(format!("{}:{}", decode(url.username()), decode(password)).as_bytes())));
    }
    Ok(request.call()?)
}

fn bytes(agent: &ureq::Agent, url: &str, most: u64) -> Result<(Vec<u8>, Url)> {
    let answer = call(agent, url)?;
    let from = Url::parse(answer.get_url())?;
    let mut found = Vec::new();
    answer.into_reader().take(most + 1).read_to_end(&mut found)?;
    ensure!(found.len() as u64 <= most, "it is too large");
    Ok((found, from))
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for part in bytes.chunks(3) {
        let number = part.iter().fold(0u32, |sum, byte| sum << 8 | u32::from(*byte)) << (8 * (3 - part.len()));
        for n in 0..4 {
            out.push(if n <= part.len() { char::from(LETTERS[(number >> (18 - 6 * n)) as usize & 63]) } else { '=' });
        }
    }
    out
}

fn list(agent: &ureq::Agent, search: Search, next: Option<&str>, home: &mut Option<String>) -> Result<Feed, String> {
    match search {
        Search::Gutenberg { text, sort, language, subject } => {
            let url = next.map_or_else(|| gutenberg::address(&text, sort, language.as_deref(), subject.as_deref()), str::to_string);
            gutenberg::list(agent, &url).map_err(why)
        }
        Search::Calibre { text, sort, descending, library, address } => {
            if let Some(next) = next {
                return calibre::page(agent, next).map_err(why);
            }
            let ask = |home: &str| calibre::list(agent, home, &text, sort, descending, library.as_deref());
            // Where it was typed, or where it was the last time, and else wherever it is found.
            let known = address.or_else(|| home.clone());
            let first = known.map(|url| ask(&url));
            if let Some(Ok(feed)) = first {
                return Ok(feed);
            }
            *home = find::calibre();
            match (&*home, first) {
                (Some(url), _) => ask(url).map_err(why),
                (None, Some(Err(e))) => Err(why(e)),
                (None, _) => Err("Calibre was not found. In Calibre, choose Connect/share, then Start Content server. Both have to be on the same Wi-Fi.".into()),
            }
        }
    }
}

/// A name for a file that every computer allows.
fn file_name(title: &str, author: &str, kind: &str) -> String {
    let whole = if author.is_empty() { title.to_string() } else { format!("{title} - {author}") };
    let name: String = whole.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).take(100).collect();
    let name = squeezed(&name);
    let name = name.trim_matches('.').trim();
    format!("{}.{kind}", if name.is_empty() { "Book" } else { name })
}

fn download(agent: &ureq::Agent, source: &Source, name: &str, folder: &Path, stop: &AtomicBool, mut progress: impl FnMut(u8)) -> Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let to = folder.join(name);
    if to.exists() {
        return Ok(to);
    }
    let answer = call(agent, &source.url)?;
    let promised: Option<u64> = answer.header("Content-Length").and_then(|size| size.parse().ok());
    let size = promised.or(source.size);
    ensure!(free(folder) > size.unwrap_or(0) + SPARE, "there is not enough room on the Kindle");
    // Not a name of a book, so that half of one never shows up in the library.
    let part = folder.join(format!("{name}.part"));
    let copied = (|| -> Result<()> {
        let mut from = answer.into_reader();
        let mut file = File::create(&part)?;
        let (mut buffer, mut here) = (vec![0; 64 * 1024], 0u64);
        loop {
            ensure!(!stop.load(Ordering::Relaxed), "it was stopped");
            let count = from.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            file.write_all(&buffer[..count])?;
            here += count as u64;
            progress(size.map_or(0, |size| (here * 100 / size.max(1)).min(99) as u8) / 10 * 10);
        }
        ensure!(here > 0 && promised.is_none_or(|promised| here >= promised), "it did not come whole");
        file.sync_all()?;
        let mut start = [0; 256];
        let count = File::open(&part)?.read(&mut start)?;
        if String::from_utf8_lossy(&start[..count]).to_lowercase().contains("<html") {
            bail!("the server sent a web page instead of the book");
        }
        Ok(fs::rename(&part, &to)?)
    })();
    if copied.is_err() {
        let _ = fs::remove_file(&part);
    }
    copied.map(|()| to)
}

struct Running {
    asks: Sender<Ask>,
    covers: Sender<Ask>,
    news: Receiver<News>,
    stop: Arc<AtomicBool>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub struct Catalog {
    folder: PathBuf,
    running: Option<Running>,
}

impl Catalog {
    /// Books go to `folder`.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, running: None }
    }

    fn start(&self) -> Running {
        let (asks, asked) = channel::<Ask>();
        let (covers, wanted) = channel::<Ask>();
        let (tell, news) = channel();
        let stop = Arc::<AtomicBool>::default();
        // Covers come beside everything else, and only two at a time, out of courtesy.
        let wanted = Arc::new(Mutex::new(wanted));
        for _ in 0..2 {
            let (wanted, tell, stop) = (wanted.clone(), tell.clone(), stop.clone());
            thread::spawn(move || {
                let agent = agent();
                loop {
                    let next = wanted.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(Ask::Cover { url, width, height }) = next else { return };
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let cover = bytes(&agent, &calibre::sized(&url, width, height), LARGEST_COVER).ok().and_then(|(file, _)| kuiwi_book::fit_cover(&file, width, height));
                    let _ = tell.send(News::Cover { url, cover });
                }
            });
        }
        let (folder, halt) = (self.folder.clone(), stop.clone());
        thread::spawn(move || {
            let agent = agent();
            // Where Calibre was found.
            let mut home = None;
            while let Ok(ask) = asked.recv() {
                let news = match ask {
                    Ask::List { number, search, next } => News::List { number, found: list(&agent, search, next.as_deref(), &mut home) },
                    Ask::Book { url } => News::Book { found: gutenberg::book(&agent, &url), url },
                    Ask::Get { title, author, source } => {
                        let name = file_name(&title, &author, &source.kind);
                        let mut said = None;
                        let got = download(&agent, &source, &name, &folder, &halt, |percent| {
                            if said.replace(percent) != Some(percent) {
                                let _ = tell.send(News::Getting(percent));
                            }
                        });
                        News::Got(got.map_err(why))
                    }
                    Ask::Cover { .. } => continue,
                };
                if tell.send(news).is_err() {
                    return;
                }
            }
        });
        Running { asks, covers, news, stop }
    }

    pub fn ask(&mut self, ask: Ask) {
        if self.running.is_none() {
            self.running = Some(self.start());
        }
        if let Some(running) = &self.running {
            // The threads only end with this.
            let _ = if matches!(ask, Ask::Cover { .. }) { running.covers.send(ask) } else { running.asks.send(ask) };
        }
    }

    pub fn news(&mut self) -> Option<News> {
        self.running.as_ref()?.news.try_recv().ok()
    }

    pub fn stop(&mut self) {
        self.running = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files_are_safe() {
        assert_eq!(file_name("What: a \"title\"/..?", "A. B.", "epub"), "What a title .. - A. B.epub");
        assert_eq!(file_name("...", "", "mobi"), "Book.mobi");
        assert_eq!([base64(b"a:b"), base64(b"user:pw"), base64(b"ab")], ["YTpi", "dXNlcjpwdw==", "YWI="]);
    }
}
