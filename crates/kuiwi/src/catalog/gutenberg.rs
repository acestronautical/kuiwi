//! Project Gutenberg's own catalogue for apps. It is OPDS, which is Atom with links to covers and files.

use std::cmp::Reverse;

use anyhow::{Result, ensure};
use kuiwi_ui::{
    catalog::{Entry, Feed, Source},
    state::FreeSort,
};
use roxmltree::{Document, Node};
use url::Url;

use super::{Client, LARGEST_LIST, bytes, squeezed, why};

/// The kinds of file Kuiwi opens, the best first.
const KINDS: [(&str, &str); 2] = [("epub", "application/epub+zip"), ("mobi", "application/x-mobipocket-ebook")];

fn child<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|child| child.tag_name().name() == name)
}

fn text(node: Node) -> String {
    node.descendants().filter(Node::is_text).filter_map(|node| node.text()).collect()
}

/// What a book is about, from everything they know of it.
fn about(entry: Node) -> String {
    let whole = child(entry, "content").map(text).unwrap_or_default();
    let Some((_, rest)) = whole.split_once("Summary:\n") else { return String::new() };
    squeezed(rest.split("Reading Level:").next().unwrap_or(rest))
}

/// The number of a book, from the address of its own list.
fn number(url: &Url) -> Option<&str> {
    let number = url.path().strip_prefix("/ebooks/")?.strip_suffix(".opds")?;
    (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())).then_some(number)
}

/// Sorts the best file first. Some are without pictures, and those are not always the smallest.
fn worth(file: &Source) -> (Option<usize>, bool, bool, Reverse<Option<u64>>) {
    let kind = KINDS.iter().position(|(kind, _)| *kind == file.kind);
    (kind, file.url.ends_with(".noimages"), !file.url.contains(".epub3"), Reverse(file.size))
}

/// One of the books in a list, where links that are not to books are left out.
fn listed(node: Node, base: &Url) -> Option<Entry> {
    let of = |name: &str| child(node, name).map(|node| squeezed(&text(node))).unwrap_or_default();
    let mut links = node.children().filter(|child| child.tag_name().name() == "link").filter_map(|link| base.join(link.attribute("href")?).ok());
    let (more, number) = links.find_map(|to| Some((to.to_string(), number(&to)?.to_string())))?;
    Some(Entry {
        title: of("title"),
        // Where others say what a book is about.
        author: of("content"),
        cover: Some(format!("https://www.gutenberg.org/cache/epub/{number}/pg{number}.cover.medium.jpg")),
        more: Some(more),
        ..Entry::default()
    })
}

/// The files of a book, from a list of its own.
fn whole(node: Node, base: &Url) -> Entry {
    let mut files: Vec<Source> = Vec::new();
    for link in node.children().filter(|child| child.tag_name().name() == "link") {
        let kind = link.attribute("type").unwrap_or("");
        if link.attribute("rel") == Some("http://opds-spec.org/acquisition")
            && let Some((kind, _)) = KINDS.iter().find(|(_, known)| *known == kind)
            && let Some(to) = link.attribute("href").and_then(|href| base.join(href).ok())
        {
            files.push(Source { kind: (*kind).into(), url: to.into(), size: link.attribute("length").and_then(|size| size.parse().ok()) });
        }
    }
    files.sort_by_key(worth);
    Entry { about: about(node), files, ..Entry::default() }
}

fn read<T>(xml: &str, entry: impl Fn(Node) -> Option<T>) -> Result<(Vec<T>, Option<String>)> {
    let document = Document::parse(xml)?;
    let feed = document.root_element();
    ensure!(feed.tag_name().name() == "feed", "it is not a list of books");
    let next = feed.children().find(|child| child.tag_name().name() == "link" && child.attribute("rel") == Some("next"));
    Ok((feed.children().filter(|child| child.tag_name().name() == "entry").filter_map(entry).collect(), next.and_then(|link| Some(link.attribute("href")?.into()))))
}

/// Where a list begins.
pub fn address(text: &str, sort: FreeSort, language: Option<&str>, subject: Option<&str>) -> String {
    let mut query: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    query.extend(language.map(|language| format!("l.{language}")));
    query.extend(subject.into_iter().flat_map(str::split_whitespace).map(|word| format!("s.{word}")));
    let sort = match sort {
        FreeSort::Popular => "downloads",
        FreeSort::Newest => "release_date",
        FreeSort::Title => "title",
        FreeSort::Random => "random",
    };
    let mut url = Url::parse("https://www.gutenberg.org/ebooks/search.opds/").expect("it is an address");
    url.query_pairs_mut().append_pair("query", &query.join(" ")).append_pair("sort_order", sort);
    url.into()
}

pub fn list(client: &Client, url: &str) -> Result<Feed> {
    let (found, base) = bytes(client, url, LARGEST_LIST)?;
    let (entries, next) = read(&String::from_utf8_lossy(&found), |node| listed(node, &base))?;
    let next = next.and_then(|next| Some(base.join(&next).ok()?.into()));
    Ok(Feed { entries, next, ..Feed::default() })
}

/// Whether this is the address of a book there.
pub fn has(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| url.host_str() == Some("www.gutenberg.org"))
}

pub fn book(client: &Client, url: &str) -> Result<Entry, String> {
    let (found, base) = bytes(client, url, LARGEST_LIST).map_err(why)?;
    let (versions, _) = read(&String::from_utf8_lossy(&found), |node| Some(whole(node, &base))).map_err(why)?;
    // It may be there with and without pictures.
    let best = versions.into_iter().filter(|version| !version.files.is_empty()).min_by_key(|version| worth(&version.files[0]));
    best.ok_or_else(|| "There is no format of it that Kuiwi opens.".into())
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
    fn only_books_are_listed() {
        let base = Url::parse("https://www.gutenberg.org/ebooks/search.opds/?query=dracula").unwrap();
        let (books, next) = read(GUTENBERG, |node| listed(node, &base)).unwrap();
        assert_eq!(next.as_deref(), Some("/ebooks/search.opds/?query=dracula&start_index=26"));
        let [book] = &books[..] else { panic!("{books:?}") };
        assert_eq!((book.title.as_str(), book.author.as_str()), ("Dracula", "Bram Stoker"));
        assert_eq!(book.more.as_deref(), Some("https://www.gutenberg.org/ebooks/345.opds"));
        assert_eq!(book.cover.as_deref(), Some("https://www.gutenberg.org/cache/epub/345/pg345.cover.medium.jpg"));
        assert!(read("<html><body/></html>", |node| listed(node, &base)).is_err());
    }

    #[test]
    fn filters_go_into_the_search() {
        let is = |url: String, end: &str| assert_eq!(url, format!("https://www.gutenberg.org/ebooks/search.opds/?query={end}"));
        is(address("", FreeSort::Popular, None, None), "&sort_order=downloads");
        is(address(" jules  verne", FreeSort::Title, Some("fr"), Some("science fiction")), "jules+verne+l.fr+s.science+s.fiction&sort_order=title");
    }

    #[test]
    fn a_book_comes_with_its_pictures() {
        let file = |url: &str, kind: &str, size: u64| Source { kind: kind.into(), url: url.into(), size: Some(size) };
        let mut files = [file("1.kf8.images", "mobi", 9), file("1.epub.noimages", "epub", 7), file("1.epub.images", "epub", 6), file("1.epub3.images", "epub", 5)];
        files.sort_by_key(worth);
        assert_eq!(files.map(|file| file.url), ["1.epub3.images", "1.epub.images", "1.epub.noimages", "1.kf8.images"]);
    }
}
