//! Gets lists of books from Project Gutenberg and other servers, and the books themselves. The lists are OPDS, which is Atom with
//! links to covers and files.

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
use kuiwi_ui::catalog::{Ask, Entry, Feed, LIBRARY, News, Source};
use roxmltree::{Document, Node};
use url::Url;

use crate::{find, receive::free};

/// The kinds of file Kuiwi opens, the best first.
const KINDS: [(&str, &[&str]); 4] = [
    ("epub", &["application/epub+zip"]),
    ("azw3", &["application/x-mobi8-ebook", "application/vnd.amazon.mobi8-ebook", "application/vnd.amazon.ebook"]),
    ("mobi", &["application/x-mobipocket-ebook"]),
    ("fb2", &["application/x-fictionbook+xml", "application/fb2", "text/fb2+xml"]),
];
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

fn child<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|child| child.tag_name().name() == name)
}

fn text(node: Node) -> String {
    node.descendants().filter(Node::is_text).filter_map(|node| node.text()).collect()
}

/// Whether this is a line such as "TAGS: Fantasy", which Calibre puts before what a book is about.
fn is_label(node: &Node) -> bool {
    let name = node.text().and_then(|text| text.trim().split_once(": ")).map_or("", |(name, _)| name);
    let ends = node.next_sibling().is_some_and(|next| next.tag_name().name() == "br");
    ends && !name.is_empty() && !name.contains(char::is_lowercase)
}

/// What a book is about, without markup.
fn about(entry: Node) -> String {
    let Some(content) = child(entry, "content").or_else(|| child(entry, "summary")) else { return String::new() };
    let mut whole: String = content.descendants().filter(|node| node.is_text() && !is_label(node)).filter_map(|node| node.text()).collect();
    if content.attribute("type") == Some("html") {
        let mut inside = false;
        whole.retain(|letter| {
            inside = letter == '<' || inside && letter != '>';
            !inside && letter != '>'
        });
        whole = whole.replace("&nbsp;", " ").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    }
    // Project Gutenberg lists everything it knows, of which only this is about the book.
    if let Some((_, rest)) = whole.split_once("Summary:\n") {
        return squeezed(rest.split("Reading Level:").next().unwrap_or(rest));
    }
    squeezed(&whole)
}

/// The number of one of Project Gutenberg's books, from the address of its own list.
fn gutenberg(url: &Url) -> Option<&str> {
    let is_theirs = url.host_str().is_some_and(|host| host == "gutenberg.org" || host.ends_with(".gutenberg.org"));
    let number = url.path().strip_prefix("/ebooks/")?.strip_suffix(".opds")?;
    (is_theirs && !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())).then_some(number)
}

/// Sorts the best file first. Project Gutenberg has some without pictures, which are not always the smallest.
fn worth(file: &Source) -> (Option<usize>, bool, bool, std::cmp::Reverse<Option<u64>>) {
    let kind = KINDS.iter().position(|(kind, _)| *kind == file.kind);
    (kind, file.url.ends_with(".noimages"), !file.url.contains(".epub3"), std::cmp::Reverse(file.size))
}

fn entry(node: Node, base: &Url) -> Entry {
    let of = |name: &str| child(node, name).map(|node| squeezed(&text(node))).unwrap_or_default();
    let authors = node.children().filter(|child| child.tag_name().name() == "author").filter_map(|author| child(author, "name"));
    let mut found = Entry {
        title: of("title"),
        author: authors.map(|name| squeezed(&text(name))).collect::<Vec<_>>().join(" & "),
        about: about(node),
        ..Entry::default()
    };
    let mut thumbnail = None;
    for link in node.children().filter(|child| child.tag_name().name() == "link") {
        let (rel, kind) = (link.attribute("rel").unwrap_or(""), link.attribute("type").unwrap_or(""));
        let Some(to) = link.attribute("href").and_then(|href| base.join(href).ok()) else { continue };
        // Some put small pictures in the list itself, which are only signs.
        let is_web = matches!(to.scheme(), "http" | "https");
        if let Some(how) = rel.strip_prefix("http://opds-spec.org/acquisition") {
            let kind = kind.split(';').next().unwrap_or(kind).trim();
            if matches!(how, "" | "/open-access")
                && is_web
                && let Some((kind, _)) = KINDS.iter().find(|(_, types)| types.contains(&kind))
            {
                found.files.push(Source { kind: (*kind).into(), url: to.into(), size: link.attribute("length").and_then(|size| size.parse().ok()) });
            }
        } else if rel.starts_with("http://opds-spec.org/image") && is_web {
            if rel.ends_with("thumbnail") { thumbnail = Some(to.to_string()) } else { found.cover = Some(to.into()) }
        } else if kind.starts_with("application/atom+xml") && matches!(rel, "subsection" | "" | "http://opds-spec.org/sort/new" | "http://opds-spec.org/sort/popular" | "http://opds-spec.org/featured") {
            if let Some(number) = gutenberg(&to) {
                found.is_book = true;
                found.cover = Some(format!("https://www.gutenberg.org/cache/epub/{number}/pg{number}.cover.medium.jpg"));
                // They put the author where others say what a book is about.
                found.author = std::mem::take(&mut found.about);
            }
            found.list = Some(to.into());
        }
    }
    found.is_book |= !found.files.is_empty();
    found.files.sort_by_key(worth);
    found.cover = found.cover.or(thumbnail);
    found
}

fn read(xml: &str, base: &Url) -> Result<Feed> {
    let document = Document::parse(xml)?;
    let feed = document.root_element();
    ensure!(matches!(feed.tag_name().name(), "feed" | "entry"), "it is not a list of books");
    let link = |wanted: &str| {
        let mut links = feed.children().filter(|child| child.tag_name().name() == "link" && child.attribute("rel") == Some(wanted));
        links.find_map(|link| Some((link.attribute("href")?.to_string(), link.attribute("type").unwrap_or("").to_string())))
    };
    let entries = if feed.tag_name().name() == "entry" { vec![feed] } else { feed.children().filter(|child| child.tag_name().name() == "entry").collect() };
    let search = if gutenberg_site(base) {
        // The description they link to is not there.
        Some("https://www.gutenberg.org/ebooks/search.opds/?query={searchTerms}".into())
    } else {
        link("search").and_then(|(href, kind)| {
            // Joining would hide the braces.
            let (start, end) = href.split_once("{searchTerms}").map_or((href.as_str(), None), |(start, end)| (start, Some(end)));
            let start = base.join(start).ok()?;
            match end {
                Some(end) => Some(format!("{start}{{searchTerms}}{end}")),
                None => kind.contains("opensearchdescription").then(|| start.to_string()),
            }
        })
    };
    Ok(Feed {
        title: child(feed, "title").map(|title| squeezed(&text(title))).unwrap_or_default(),
        entries: entries.into_iter().map(|node| entry(node, base)).filter(|entry| !entry.title.is_empty() && (entry.is_book || entry.list.is_some())).collect(),
        next: link("next").and_then(|(href, _)| Some(base.join(&href).ok()?.into())),
        search,
    })
}

fn gutenberg_site(url: &Url) -> bool {
    url.host_str().is_some_and(|host| host == "gutenberg.org" || host.ends_with(".gutenberg.org"))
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

fn list(agent: &ureq::Agent, url: &str) -> Result<Feed> {
    let get = |url: &str| -> Result<Feed> {
        let (found, from) = bytes(agent, url, LARGEST_LIST)?;
        read(&String::from_utf8_lossy(&found), &from)
    };
    let mut feed = match get(url) {
        Ok(feed) => feed,
        // Someone may only know the address of the site, as with Calibre's.
        Err(first) => {
            let site = Url::parse(url)?;
            if site.path() != "/" {
                return Err(first);
            }
            get(site.join("/opds")?.as_str()).map_err(|_| first)?
        }
    };
    // The search may be described in a file of its own.
    if let Some(description) = feed.search.take_if(|search| !search.contains("{searchTerms}")) {
        feed.search = bytes(agent, &description, LARGEST_LIST).ok().and_then(|(found, from)| {
            let xml = String::from_utf8_lossy(&found).into_owned();
            let document = Document::parse(&xml).ok()?;
            let ways = document.descendants().filter(|node| node.tag_name().name() == "Url" && node.attribute("type").is_some_and(|kind| kind.contains("atom+xml")));
            let (start, end) = ways.filter_map(|way| way.attribute("template")).find_map(|template| template.split_once("{searchTerms}"))?;
            // Whatever else can be filled in may stay empty.
            let end = end.split('{').next().unwrap_or(end);
            Some(format!("{}{{searchTerms}}{end}", from.join(start).ok()?))
        });
    }
    Ok(feed)
}

/// The library in someone's Calibre, at the address they typed or else wherever it is found.
fn library(agent: &ureq::Agent, typed: Option<&str>) -> Result<Feed, String> {
    let there = typed.map(|url| list(agent, url));
    if let Some(Ok(feed)) = there {
        return Ok(feed);
    }
    match (find::calibre(), there) {
        (Some(url), _) => list(agent, &url).map_err(why),
        (None, Some(Err(e))) => Err(why(e)),
        (None, _) => Err("Calibre was not found. In Calibre, choose Connect/share, then Start Content server. Both have to be on the same Wi-Fi.".into()),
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
                    let cover = bytes(&agent, &url, LARGEST_COVER).ok().and_then(|(file, _)| kuiwi_book::fit_cover(&file, width, height));
                    let _ = tell.send(News::Cover { url, cover });
                }
            });
        }
        let (folder, halt) = (self.folder.clone(), stop.clone());
        thread::spawn(move || {
            let agent = agent();
            while let Ok(ask) = asked.recv() {
                let news = match ask {
                    Ask::List { url } => News::List { found: list(&agent, &url).map_err(why), url },
                    Ask::Library { typed } => News::List { found: library(&agent, typed.as_deref()), url: LIBRARY.into() },
                    Ask::Book { url } => {
                        // The same book may be there with and without pictures.
                        let best = |feed: Feed| {
                            let books = feed.entries.into_iter().filter(|entry| !entry.files.is_empty());
                            books.min_by_key(|entry| worth(&entry.files[0]))
                        };
                        let found = list(&agent, &url).map_err(why).and_then(|feed| best(feed).ok_or_else(|| "There is no format of it that Kuiwi opens.".to_string()));
                        News::Book { url, found }
                    }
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

    const GUTENBERG: &str = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Books: dracula</title>
        <link rel="search" type="application/opensearchdescription+xml" href="https://www.gutenberg.org/catalog/osd-books.xml"/>
        <link rel="next" type="application/atom+xml" href="/ebooks/search.opds/?query=dracula&amp;start_index=26"/>
        <entry><title>Subjects</title><content type="text">One subject.</content><link type="application/atom+xml;profile=opds-catalog" rel="subsection" href="/ebooks/subjects/search.opds/?query=dracula"/></entry>
        <entry><title>Dracula</title><content type="text">Bram Stoker</content><link type="application/atom+xml;profile=opds-catalog" rel="subsection" href="/ebooks/345.opds"/><link type="image/png" rel="http://opds-spec.org/image/thumbnail" href="data:image/png;base64,AAAA"/></entry></feed>"#;

    #[test]
    fn project_gutenberg_is_understood() {
        let feed = read(GUTENBERG, &Url::parse("https://www.gutenberg.org/ebooks/search.opds/?query=dracula").unwrap()).unwrap();
        assert_eq!(feed.next.as_deref(), Some("https://www.gutenberg.org/ebooks/search.opds/?query=dracula&start_index=26"));
        assert!(feed.search.unwrap().ends_with("?query={searchTerms}"));
        let [subjects, book] = &feed.entries[..] else { panic!() };
        assert!(!subjects.is_book && subjects.list.is_some());
        assert!(book.is_book && book.author == "Bram Stoker" && book.about.is_empty());
        assert_eq!(book.cover.as_deref(), Some("https://www.gutenberg.org/cache/epub/345/pg345.cover.medium.jpg"));
    }

    #[test]
    fn other_servers_are_understood() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>calibre Library</title>
            <link rel="search" type="application/atom+xml" href="/opds/search/{searchTerms}?library_id=x"/>
            <entry><title>Moby  Dick</title><author><name>Herman Melville</name></author><author><name>Someone</name></author>
            <content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml">TAGS: Sea<br/><p>A whale.</p></div></content>
            <link type="application/pdf" rel="http://opds-spec.org/acquisition" href="/get/pdf/7/x"/>
            <link type="application/x-mobipocket-ebook" rel="http://opds-spec.org/acquisition" length="9" href="/get/mobi/7/x"/>
            <link type="application/epub+zip" rel="http://opds-spec.org/acquisition" length="5" href="/get/epub/7/x"/>
            <link type="application/epub+zip" rel="http://opds-spec.org/acquisition/buy" href="/buy"/>
            <link type="image/jpeg" rel="http://opds-spec.org/image/thumbnail" href="/get/thumb/7/x"/></entry></feed>"#;
        let feed = read(xml, &Url::parse("http://192.168.0.5:8080/opds").unwrap()).unwrap();
        assert_eq!(feed.search.as_deref(), Some("http://192.168.0.5:8080/opds/search/{searchTerms}?library_id=x"));
        let book = &feed.entries[0];
        assert_eq!((book.title.as_str(), book.author.as_str()), ("Moby Dick", "Herman Melville & Someone"));
        assert_eq!(book.files.iter().map(|file| file.kind.as_str()).collect::<Vec<_>>(), ["epub", "mobi"]);
        assert_eq!(book.cover.as_deref(), Some("http://192.168.0.5:8080/get/thumb/7/x"));
        assert_eq!(book.about, "A whale.");
        assert!(read("<html><body/></html>", &Url::parse("http://a.b").unwrap()).is_err());
    }

    #[test]
    fn a_book_comes_with_its_pictures() {
        let file = |url: &str, kind: &str, size: u64| Source { kind: kind.into(), url: url.into(), size: Some(size) };
        let mut files = [file("1.kf8.images", "mobi", 9), file("1.epub.noimages", "epub", 7), file("1.epub.images", "epub", 6), file("1.epub3.images", "epub", 5)];
        files.sort_by_key(worth);
        assert_eq!(files.map(|file| file.url), ["1.epub3.images", "1.epub.images", "1.epub.noimages", "1.kf8.images"]);
    }

    #[test]
    fn names_of_files_are_safe() {
        assert_eq!(file_name("What: a \"title\"/..?", "A. B.", "epub"), "What a title .. - A. B.epub");
        assert_eq!(file_name("...", "", "mobi"), "Book.mobi");
        assert_eq!([base64(b"a:b"), base64(b"user:pw"), base64(b"ab")], ["YTpi", "dXNlcjpwdw==", "YWI="]);
    }
}
