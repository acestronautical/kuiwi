//! Gets lists of books from Project Gutenberg, from someone's own Calibre, server or drive, and from another reader, and the books
//! themselves.

mod calibre;
pub mod cloud;
mod gutenberg;
mod near;
mod opds;
mod sign_in;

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

use anyhow::{Result, anyhow, bail, ensure};
use cloud::Cloud;
use kuiwi_ui::catalog::{Ask, Feed, News, Search, Source, Trouble};
use near::Near;
use sign_in::SignIn;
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
        Some(ureq::Error::Status(401, _)) => "The name or the password is wrong.".into(),
        Some(ureq::Error::Status(403, _)) => "The server does not allow this.".into(),
        Some(ureq::Error::Status(404, _)) => "The server has nothing there.".into(),
        Some(ureq::Error::Status(..)) => "The server has a problem. Try again later.".into(),
        Some(ureq::Error::Transport(_)) => "The server does not answer. Check the Wi-Fi and the address.".into(),
        None => {
            let text = format!("{error:#}.");
            text.chars().take(1).flat_map(char::to_uppercase).chain(text.chars().skip(1)).collect()
        }
    }
}

/// What everything is loaded with.
#[derive(Clone)]
struct Client {
    agent: ureq::Agent,
    sign_in: SignIn,
}

fn bytes(client: &Client, url: &str, most: u64) -> Result<(Vec<u8>, Url)> {
    let answer = client.sign_in.call(&client.agent, url)?;
    let from = Url::parse(answer.get_url())?;
    let mut found = Vec::new();
    answer.into_reader().take(most + 1).read_to_end(&mut found)?;
    ensure!(found.len() as u64 <= most, "it is too large");
    Ok((found, from))
}

/// Why a list did not come, and whether signing in would help.
fn trouble(error: anyhow::Error, signed_in: bool) -> Trouble {
    let sign_in = matches!(error.downcast_ref(), Some(ureq::Error::Status(401, _)));
    let why = if sign_in && !signed_in { "The server asks for a name and a password.".into() } else { why(error) };
    Trouble { why, sign_in }
}

fn list(client: &Client, search: Search, next: Option<&str>, home: &mut Option<String>, cloud: &mut Option<Cloud>, server: &mut (String, Option<String>), near: &Near) -> Result<Feed, Trouble> {
    match search {
        Search::Reader { text, sort, descending } => near.list(&text, sort, descending).map_err(|e| trouble(e, false)),
        Search::Server { text, server: to, folder } => {
            let login = Some((to.name.clone(), to.password.clone())).filter(|(name, _)| !name.is_empty());
            client.sign_in.set(&to.address, login.as_ref());
            if server.0 != to.address {
                *server = (to.address.clone(), None);
            }
            let found = match next.or(folder.as_deref()) {
                Some(url) => opds::page(client, url),
                None => opds::list(client, &to, &text, &mut server.1),
            };
            found.map_err(|e| trouble(e, login.is_some()))
        }
        Search::Cloud { text, sort, descending, drive, again } => {
            if again || !cloud.as_ref().is_some_and(|cloud| cloud.is(&drive)) {
                let signed_in = !drive.name.is_empty();
                let mut new = Cloud::new(client.clone(), drive);
                *cloud = None;
                new.load().map_err(|e| trouble(e, signed_in))?;
                *cloud = Some(new);
            }
            Ok(Feed { entries: cloud.as_ref().map(|cloud| cloud.shown(&text, sort, descending)).unwrap_or_default(), ..Feed::default() })
        }
        Search::Gutenberg { text, sort, language, subject } => {
            let url = next.map_or_else(|| gutenberg::address(&text, sort, language.as_deref(), subject.as_deref()), str::to_string);
            gutenberg::list(client, &url).map_err(|e| trouble(e, false))
        }
        Search::Calibre { text, sort, descending, library, address, login } => {
            let trouble = |e| trouble(e, login.is_some());
            if let Some(next) = next {
                return calibre::page(client, next).map_err(trouble);
            }
            let ask = |home: &str| {
                client.sign_in.set(home, login.as_ref());
                calibre::list(client, home, &text, sort, descending, library.as_deref())
            };
            // Where it was typed, or where it was the last time, and else wherever it is found.
            let known = address.or_else(|| home.clone());
            let first = match known.map(|url| ask(&url)) {
                Some(Ok(feed)) => return Ok(feed),
                Some(Err(e)) => Some(trouble(e)),
                None => None,
            };
            // It is there, but does not let anyone in.
            if let Some(first) = first.as_ref().filter(|first| first.sign_in) {
                return Err(first.clone());
            }
            // It may only have been gone for a moment.
            *home = find::calibre().or(home.take());
            match (&*home, first) {
                (Some(url), _) => ask(url).map_err(trouble),
                (None, Some(first)) => Err(first),
                (None, None) => {
                    let why = "Calibre was not found. In Calibre, choose Connect/share, then Start Content server. Both have to be on the same Wi-Fi.";
                    Err(Trouble { why: why.into(), sign_in: false })
                }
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

fn download(client: &Client, near: &Near, source: &Source, name: &str, folder: &Path, mut progress: impl FnMut(u8)) -> Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let to = folder.join(name);
    if to.exists() {
        return Ok(to);
    }
    let answer = if near::has(&source.url) { None } else { Some(client.sign_in.call(&client.agent, &source.url)?) };
    let promised: Option<u64> = answer.as_ref().and_then(|answer| answer.header("Content-Length")).and_then(|size| size.parse().ok());
    let size = promised.or(source.size);
    ensure!(free(folder) > size.unwrap_or(0) + SPARE, "there is not enough room");
    let mut tell = |here: u64| progress(size.map_or(0, |size| (here * 100 / size.max(1)).min(99) as u8) / 10 * 10);
    // Not a name of a book, so that half of one never shows up in the library.
    let part = folder.join(format!("{name}.part"));
    let copied = (|| -> Result<()> {
        let mut file = File::create(&part)?;
        let mut here = 0;
        let Some(answer) = answer else {
            near.book(&source.url, &mut file, |more| {
                here += more;
                tell(here);
            })?;
            file.sync_all()?;
            return Ok(fs::rename(&part, &to)?);
        };
        let (mut from, mut buffer) = (answer.into_reader(), vec![0; 64 * 1024]);
        loop {
            ensure!(!near.stop.load(Ordering::Relaxed), "it was stopped");
            let count = from.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            file.write_all(&buffer[..count])?;
            here += count as u64;
            tell(here);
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
    data: PathBuf,
    running: Option<Running>,
}

impl Catalog {
    /// Books go to `folder`, and `data` is where Kuiwi keeps what it knows.
    pub fn new(folder: PathBuf, data: PathBuf) -> Self {
        Self { folder, data, running: None }
    }

    fn start(&self, name: &str) -> Running {
        let (asks, asked) = channel::<Ask>();
        let (covers, wanted) = channel::<Ask>();
        let (tell, news) = channel();
        let stop = Arc::<AtomicBool>::default();
        // Covers come beside everything else, and only two at a time, out of courtesy.
        let wanted = Arc::new(Mutex::new(wanted));
        let client = Client { agent: agent(), sign_in: SignIn::default() };
        let near = Near { guest: Arc::default(), data: self.data.clone(), name: name.into(), stop: stop.clone(), tell: tell.clone() };
        for _ in 0..2 {
            let (wanted, tell, stop, client, near) = (wanted.clone(), tell.clone(), stop.clone(), client.clone(), near.clone());
            thread::spawn(move || {
                loop {
                    let next = wanted.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(Ask::Cover { url, width, height }) = next else { return };
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let cover = if near::has(&url) {
                        near.cover(&url, width, height)
                    } else {
                        bytes(&client, &calibre::sized(&url, width, height), LARGEST_COVER).ok().and_then(|(file, _)| kuiwi_book::fit_cover(&file, width, height))
                    };
                    let _ = tell.send(News::Cover { url, cover });
                }
            });
        }
        let folder = self.folder.clone();
        thread::spawn(move || {
            // Where Calibre was found.
            let mut home = None;
            let mut cloud = None;
            let mut server = Default::default();
            while let Ok(ask) = asked.recv() {
                let news = match ask {
                    Ask::List { number, search, next } => News::List { number, found: list(&client, search, next.as_deref(), &mut home, &mut cloud, &mut server, &near) },
                    Ask::Book { url } => News::Book { found: if gutenberg::has(&url) { gutenberg::book(&client, &url) } else { opds::book(&client, &url) }, url },
                    Ask::Remove { url } => {
                        let removed = cloud.as_mut().ok_or_else(|| anyhow!("it is not there any more")).and_then(|cloud: &mut Cloud| cloud.delete(&url));
                        News::Removed { url, done: removed.map_err(why) }
                    }
                    Ask::Get { title, author, file, source } => {
                        let name = match file.as_deref().and_then(|file| Path::new(file).file_stem()?.to_str()) {
                            Some(stem) => file_name(stem, "", &source.kind),
                            None => file_name(&title, &author, &source.kind),
                        };
                        let mut said = None;
                        let got = download(&client, &near, &source, &name, &folder, |percent| {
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

    /// `name` is what another reader is told that this one is.
    pub fn ask(&mut self, ask: Ask, name: &str) {
        if self.running.is_none() {
            self.running = Some(self.start(name));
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
    }
}
