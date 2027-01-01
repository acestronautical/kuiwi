//! Someone's own book server: Calibre-Web, Kavita, Komga and whatever else has a catalogue in OPDS, which is Atom with links to
//! covers, files and further lists.

use anyhow::{Result, bail, ensure};
use kuiwi_ui::{
    catalog::{Entry, Feed, Source},
    state::CloudDrive,
};
use percent_encoding::percent_decode_str;
use roxmltree::{Document, Node};
use url::Url;

use super::{Client, LARGEST_LIST, bytes, squeezed, why};

const ACQUISITION: &str = "http://opds-spec.org/acquisition";
const NO_LIST: &str = "no list of books was found there. Look for an OPDS address in the settings of the server";
/// Where servers have their lists, for those who type only where the server is: most of them, Komga, BookLore and COPS.
const USUAL: [&str; 4] = ["opds", "opds/v1.2/catalog", "api/v1/opds", "feed.php"];

/// The kinds of file Kuiwi opens, the best first, and what servers call them.
const KINDS: [(&str, &[&str]); 8] = [
    ("epub", &["application/epub+zip"]),
    ("azw3", &["application/vnd.amazon.ebook", "application/x-mobi8-ebook", "application/vnd.amazon.mobi8-ebook"]),
    ("mobi", &["application/x-mobipocket-ebook"]),
    ("fb2", &["application/fb2+xml", "application/x-fictionbook+xml", "text/fb2+xml"]),
    ("cbz", &["application/vnd.comicbook+zip", "application/x-cbz"]),
    ("cbr", &["application/vnd.comicbook-rar", "application/x-cbr"]),
    ("pdf", &["application/pdf"]),
    ("txt", &["text/plain"]),
];

fn children<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |child| child.tag_name().name() == name)
}

fn text(node: Node) -> String {
    squeezed(&node.descendants().filter(Node::is_text).filter_map(|node| node.text()).collect::<String>())
}

/// What a file is called there, if its address says so.
fn file_name(url: &Url) -> Option<(String, &'static str)> {
    let last = url.path_segments()?.rfind(|part| !part.is_empty())?;
    let name = percent_decode_str(last).decode_utf8().ok()?.into_owned();
    let (stem, end) = name.rsplit_once('.')?;
    let kind = KINDS.iter().find(|(kind, _)| end.eq_ignore_ascii_case(kind))?.0;
    (!stem.is_empty()).then_some((name, kind))
}

fn is_list(kind: &str) -> bool {
    kind.contains("application/atom+xml")
}

fn read_entry(node: Node, base: &Url) -> Option<Entry> {
    let of = |name| children(node, name).next().map(text).unwrap_or_default();
    let (mut cover, mut picture, mut more, mut folder) = (None, None, None, None);
    let mut files: Vec<(Source, Option<String>)> = Vec::new();
    for link in children(node, "link") {
        let (rel, kind) = (link.attribute("rel").unwrap_or(""), link.attribute("type").unwrap_or("").to_lowercase());
        // Some servers put small pictures into the address itself.
        let Some(to) = link.attribute("href").and_then(|href| base.join(href).ok()).filter(|to| matches!(to.scheme(), "http" | "https")) else { continue };
        if rel.ends_with("/image/thumbnail") {
            cover.get_or_insert(to);
        } else if rel.ends_with("/image") {
            picture.get_or_insert(to);
        } else if rel == ACQUISITION || rel == "http://opds-spec.org/acquisition/open-access" {
            let named = file_name(&to);
            let plain = kind.split(';').next().unwrap_or("").trim();
            let known = KINDS.iter().find(|(_, kinds)| kinds.contains(&plain)).map(|(kind, _)| *kind);
            if let Some(kind) = known.or(named.as_ref().map(|(_, kind)| *kind)) {
                let size = link.attribute("length").and_then(|size| size.parse().ok());
                files.push((Source { kind: kind.into(), url: to.into(), size }, named.map(|(name, _)| name)));
            }
        } else if is_list(&kind) && kind.contains("type=entry") {
            more.get_or_insert(to);
        } else if is_list(&kind) && !matches!(rel, "self" | "alternate" | "related" | "up" | "start") {
            folder.get_or_insert(to);
        }
    }
    files.sort_by_key(|(file, _)| KINDS.iter().position(|(kind, _)| *kind == file.kind));
    let folder = folder.filter(|_| files.is_empty() && more.is_none());
    if files.is_empty() && more.is_none() && folder.is_none() {
        return None;
    }
    let authors: Vec<String> = children(node, "author").filter_map(|author| children(author, "name").next()).map(text).filter(|name| !name.is_empty()).collect();
    let about = children(node, "summary").chain(children(node, "content")).map(|node| {
        // It may be web page or text that holds one.
        let whole: String = node.descendants().filter(Node::is_text).filter_map(|node| node.text()).collect();
        kuiwi_book::unmarked(&whole)
    });
    Some(Entry {
        title: of("title"),
        author: authors.join(" & "),
        about: about.into_iter().find(|about| !about.is_empty()).unwrap_or_default(),
        cover: cover.or(picture).filter(|_| folder.is_none()).map(Into::into),
        more: more.map(Into::into),
        folder: folder.map(Into::into),
        // Comics are often only called by their number, so the name of the file tells them apart.
        file: files.first().and_then(|(_, name)| name.clone()),
        files: files.into_iter().map(|(file, _)| file).collect(),
        ..Entry::default()
    })
}

/// A list, with where its search is.
fn read(xml: &str, base: &Url) -> Result<(Feed, Option<Url>)> {
    let Ok(document) = Document::parse(xml) else { bail!(NO_LIST) };
    let feed = document.root_element();
    ensure!(feed.tag_name().name() == "feed", NO_LIST);
    let link = |rel: &'static str| children(feed, "link").filter(|link| link.attribute("rel") == Some(rel));
    // `join` would take the braces of a template for letters.
    let search = link("search").filter_map(|link| base.join(link.attribute("href")?).ok()).next();
    let next = link("next").find_map(|link| base.join(link.attribute("href")?).ok());
    let entries = children(feed, "entry").filter_map(|entry| read_entry(entry, base)).collect();
    Ok((Feed { entries, next: next.map(Into::into), ..Feed::default() }, search))
}

pub fn page(client: &Client, url: &str) -> Result<Feed> {
    let (found, base) = bytes(client, url, LARGEST_LIST)?;
    Ok(read(&String::from_utf8_lossy(&found), &base)?.0)
}

pub fn book(client: &Client, url: &str) -> Result<Entry, String> {
    let found = bytes(client, url, LARGEST_LIST).and_then(|(found, base)| {
        let found = String::from_utf8_lossy(&found);
        let document = Document::parse(&found)?;
        Ok(read_entry(document.root_element(), &base))
    });
    found.map_err(why)?.filter(|entry| !entry.files.is_empty()).ok_or_else(|| "There is no format of it that Kuiwi opens.".into())
}

/// Where to look for the list, which may be at the address itself.
fn places(address: &str) -> Vec<String> {
    let mut places = vec![address.to_string()];
    if !address.contains("opds") && !address.contains(['?', '#']) {
        places.extend(USUAL.map(|usual| format!("{}/{usual}", address.trim_end_matches('/'))));
    }
    places
}

/// The first list of a server, with where that was and its search.
fn first(client: &Client, address: &str) -> Result<(String, Feed, Option<Url>)> {
    let mut wrong = None;
    for place in places(address) {
        let found = bytes(client, &place, LARGEST_LIST).and_then(|(found, base)| read(&String::from_utf8_lossy(&found), &base));
        match found {
            Ok((feed, search)) => return Ok((place, feed, search)),
            // It is there, or nothing is.
            Err(e) if matches!(e.downcast_ref(), Some(ureq::Error::Status(401, _) | ureq::Error::Transport(_))) => return Err(e),
            Err(e) => wrong = wrong.or(Some(e)),
        }
    }
    // A server without a list often has nothing but a page for browsers, or nothing at all.
    match wrong {
        Some(e) if !matches!(e.downcast_ref(), Some(ureq::Error::Status(404 | 405, _))) => Err(e),
        _ => bail!(NO_LIST),
    }
}

/// The address for searching, from a description of that or from the address itself.
fn fill(template: &str, text: &str) -> Option<String> {
    let words: String = url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>().replace('+', "%20");
    let (before, after) = template.split_once("{searchTerms}").or_else(|| template.split_once("%7BsearchTerms%7D"))?;
    // What else could be asked for is left out.
    let mut rest = String::new();
    let mut after = after;
    while let Some((kept, more)) = after.split_once('{') {
        rest.push_str(kept);
        after = more.split_once('}').map_or("", |(_, after)| after);
    }
    Some(format!("{before}{words}{rest}{after}"))
}

fn search_address(client: &Client, search: &Url, text: &str) -> Result<String> {
    if let Some(url) = fill(search.as_str(), text) {
        return Ok(url);
    }
    let (found, base) = bytes(client, search.as_str(), LARGEST_LIST)?;
    let found = String::from_utf8_lossy(&found);
    let document = Document::parse(&found)?;
    let urls: Vec<Node> = document.descendants().filter(|node| node.tag_name().name() == "Url").collect();
    let best = urls.iter().find(|url| url.attribute("type").is_some_and(is_list)).and_then(|url| fill(url.attribute("template")?, text));
    let Some(url) = best else { bail!("this server has no search") };
    Ok(base.join(&url)?.into())
}

/// The first list, or what was found for `text`. `root` is where the list was the last time.
pub fn list(client: &Client, server: &CloudDrive, text: &str, root: &mut Option<String>) -> Result<Feed> {
    let (place, feed, search) = first(client, root.as_deref().unwrap_or(&server.address))?;
    *root = Some(place);
    if text.is_empty() {
        return Ok(feed);
    }
    let Some(search) = search else { bail!("this server has no search") };
    page(client, &search_address(client, &search, text)?)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    use super::*;
    use crate::catalog::{agent, sign_in::SignIn};

    const ROOT: &str = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Library</title>
        <link rel="self" type="application/atom+xml" href="/opds"/><link rel="search" type="application/opensearchdescription+xml" href="/opds/osd"/>
        <entry><title>Authors</title><content type="text">By name</content><link rel="subsection" type="application/atom+xml;profile=opds-catalog" href="/opds/author"/></entry></feed>"#;
    const BOOKS: &str = r#"<feed xmlns="http://www.w3.org/2005/Atom"><link rel="next" type="application/atom+xml" href="?offset=2"/>
        <entry><title>Emma &amp; Co</title><author><name>Jane Austen</name></author><author><name>B</name></author><summary type="html">&lt;p&gt;A &lt;b&gt;match&lt;/b&gt;&lt;/p&gt;</summary>
          <link rel="http://opds-spec.org/image" type="image/jpeg" href="/cover/1"/><link rel="http://opds-spec.org/image/thumbnail" type="image/jpeg" href="/cover/1/small"/>
          <link rel="http://opds-spec.org/acquisition" type="application/pdf" href="/get/1/pdf/" length="9"/><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="/get/1/epub/" length="5"/></entry>
        <entry><title>Chapter 1</title><link rel="http://opds-spec.org/image/thumbnail" href="data:image/png;base64,AA"/>
          <link rel="http://opds-spec.org/acquisition/open-access" type="application/octet-stream" href="files/Saga%20001.cbz"/></entry>
        <entry><title>Only to buy</title><link rel="http://opds-spec.org/acquisition/buy" type="application/epub+zip" href="/buy"/></entry>
        <entry><title>Later</title><link rel="alternate" type="application/atom+xml;type=entry;profile=opds-catalog" href="/book/3"/></entry></feed>"#;

    #[test]
    fn books_and_further_lists_are_told_apart() {
        let base = Url::parse("http://nas:8083/opds/new?x=1").unwrap();
        let (root, search) = read(ROOT, &base).unwrap();
        assert_eq!(root.entries[0].folder.as_deref(), Some("http://nas:8083/opds/author"));
        assert_eq!(search.unwrap().as_str(), "http://nas:8083/opds/osd");
        let (feed, _) = read(BOOKS, &base).unwrap();
        assert_eq!(feed.next.as_deref(), Some("http://nas:8083/opds/new?offset=2"));
        let [emma, comic, later] = &feed.entries[..] else { panic!("{feed:?}") };
        assert_eq!((emma.title.as_str(), emma.author.as_str(), emma.about.as_str()), ("Emma & Co", "Jane Austen & B", "A match"));
        assert_eq!(emma.cover.as_deref(), Some("http://nas:8083/cover/1/small"));
        assert_eq!(emma.files.iter().map(|file| (file.kind.as_str(), file.size)).collect::<Vec<_>>(), [("epub", Some(5)), ("pdf", Some(9))]);
        assert_eq!((emma.folder.as_ref(), emma.file.as_ref()), (None, None));
        assert_eq!((comic.file.as_deref(), comic.files[0].kind.as_str(), comic.cover.as_ref()), (Some("Saga 001.cbz"), "cbz", None));
        assert_eq!((later.more.as_deref(), later.folder.as_ref()), (Some("http://nas:8083/book/3"), None));
        assert!(read("<!doctype html><html><body>Sign in</body></html>", &base).is_err());
    }

    #[test]
    fn searches_are_filled_in() {
        assert_eq!(fill("http://a/s?q={searchTerms}&page={startPage?}&n=2", "tea & cake").unwrap(), "http://a/s?q=tea%20%26%20cake&page=&n=2");
        assert_eq!(fill(Url::parse("http://a/search/{searchTerms}").unwrap().as_str(), "x").unwrap(), "http://a/search/x");
        assert_eq!(fill("http://a/osd", "x"), None);
    }

    /// Like Calibre-Web: a page for browsers at the top, and lists under `/opds` for those who sign in.
    #[test]
    fn a_server_is_found_signed_in_to_and_searched() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
                let path = lines.next().unwrap_or_default().split(' ').nth(1).unwrap_or("").to_string();
                let signed_in = lines.take_while(|line| !line.is_empty()).any(|line| line == "Authorization: Basic YW5uOnB3");
                let (head, body) = match path.as_str() {
                    "/" => ("200 OK", "<!doctype html><p>Hello"),
                    _ if !path.starts_with("/opds") => ("404 No", ""),
                    _ if !signed_in => ("401 No\r\nWWW-Authenticate: Basic realm=\"x\"", ""),
                    "/opds" => ("200 OK", ROOT),
                    "/opds/osd" => ("200 OK", r#"<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><Url type="text/html" template="/search?q={searchTerms}"/><Url type="application/atom+xml" template="/opds/search/{searchTerms}"/></OpenSearchDescription>"#),
                    "/opds/search/jane%20austen" => ("200 OK", BOOKS),
                    _ => ("404 No", ""),
                };
                let _ = write!(&stream, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let client = Client { agent: agent(), sign_in: SignIn::default() };
        let server = CloudDrive { address: address.clone(), ..CloudDrive::default() };
        let mut root = None;
        let refused = list(&client, &server, "", &mut root).unwrap_err();
        assert!(matches!(refused.downcast_ref(), Some(ureq::Error::Status(401, _))), "{refused:#}");
        client.sign_in.set(&address, Some(&("ann".into(), "pw".into())));
        assert_eq!(list(&client, &server, "", &mut root).unwrap().entries[0].title, "Authors");
        assert_eq!(root.as_deref(), Some(format!("{address}/opds").as_str()));
        assert_eq!(list(&client, &server, "jane austen", &mut root).unwrap().entries.len(), 3);
        let nothing = CloudDrive { address: format!("{address}/none"), ..server };
        assert!(list(&client, &nothing, "", &mut None).unwrap_err().to_string().contains("OPDS address"));
    }
}
