//! The library in someone's own Calibre, through its Content server.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use kuiwi_ui::{
    catalog::{Entry, Feed, Source},
    related::read_number,
    state::CalibreSort,
};
use serde::{Deserialize, de::DeserializeOwned};
use url::Url;

use super::{Client, LARGEST_LIST, bytes};

/// The kinds of file Kuiwi opens, the best first.
const KINDS: [&str; 13] = ["epub", "azw3", "mobi", "azw", "prc", "fb2", "html", "txt", "md", "cbz", "cbr", "cbt", "pdf"];
/// Books in one part of a list.
const COUNT: usize = 30;

#[derive(Deserialize)]
struct Libraries {
    library_map: BTreeMap<String, String>,
    default_library: String,
}

#[derive(Deserialize)]
struct Found {
    book_ids: Vec<u64>,
    offset: usize,
    total_num: usize,
    library_id: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Book {
    title: String,
    authors: Vec<String>,
    series: Option<String>,
    series_index: Option<f32>,
    comments: Option<String>,
    thumbnail: Option<String>,
    /// The path of each file, by its kind.
    main_format: Option<HashMap<String, String>>,
    other_formats: Option<HashMap<String, String>>,
    format_metadata: HashMap<String, File>,
}

#[derive(Deserialize)]
struct File {
    size: Option<u64>,
}

fn json<T: DeserializeOwned>(client: &Client, url: &str) -> Result<T> {
    let (found, _) = bytes(client, url, LARGEST_LIST)?;
    serde_json::from_slice(&found).context("This is not Calibre")
}

fn entry(book: Book, home: &Url) -> Entry {
    let there = |path: &String| home.join(path).ok().map(String::from);
    let paths: HashMap<String, String> = book.main_format.into_iter().chain(book.other_formats).flatten().collect();
    let file = |kind: &&str| {
        let size = book.format_metadata.get(*kind).and_then(|file| file.size);
        Some(Source { kind: kind.to_string(), url: there(paths.get(*kind)?)?, size })
    };
    Entry {
        title: book.title,
        author: book.authors.join(" & "),
        // Every book has a number, also those without a series.
        number: book.series.as_ref().and(book.series_index).map_or(0, |number| read_number(&number.to_string())),
        series: book.series.unwrap_or_default(),
        about: book.comments.map(|text| kuiwi_book::unmarked(&text)).unwrap_or_default(),
        cover: book.thumbnail.as_ref().and_then(there),
        more: None,
        files: KINDS.iter().filter_map(file).collect(),
        ..Entry::default()
    }
}

/// Where Calibre is, without what comes after it in the address of its lists.
fn home(url: &str) -> &str {
    let url = url.trim_end_matches('/');
    url.strip_suffix("/opds").unwrap_or(url)
}

/// The address of the same search, further on.
fn at(url: &str, offset: usize) -> Result<Url> {
    let mut url = Url::parse(url)?;
    let kept: Vec<(String, String)> = url.query_pairs().into_owned().filter(|(name, _)| name != "offset").collect();
    url.query_pairs_mut().clear().extend_pairs(kept).append_pair("offset", &offset.to_string());
    Ok(url)
}

const SERIES: &str = " series:true";

/// The same search for books that are in no series, after a search for those that are.
fn without_series(url: &str) -> Result<Option<Url>> {
    let mut url = at(url, 0)?;
    let query = url.query_pairs().find_map(|(name, text)| (name == "query").then(|| text.strip_suffix(SERIES).map(str::to_string))?);
    let Some(text) = query else { return Ok(None) };
    let kept: Vec<(String, String)> = url.query_pairs().into_owned().filter(|(name, _)| name != "query").collect();
    url.query_pairs_mut().clear().append_pair("query", &format!("{text} series:false")).extend_pairs(kept);
    Ok(Some(url))
}

/// The start of a list.
pub fn list(client: &Client, address: &str, text: &str, sort: CalibreSort, descending: bool, library: Option<&str>) -> Result<Feed> {
    let home = home(address);
    let Libraries { library_map, default_library } = json(client, &format!("{home}/ajax/library-info"))?;
    let library = library.filter(|library| library_map.contains_key(*library)).unwrap_or(&default_library);
    let sort = match sort {
        CalibreSort::Recent => "timestamp",
        CalibreSort::Title => "title",
        CalibreSort::Author => "authors",
        CalibreSort::Series => "series",
        CalibreSort::Published => "pubdate",
    };
    // Calibre begins with those that are in none.
    let text = if sort == "series" { format!("{}{SERIES}", if text.is_empty() { String::new() } else { format!("({text})") }) } else { text.into() };
    let mut url = Url::parse(&format!("{home}/ajax/search"))?;
    url.path_segments_mut().ok().context("this is not an address")?.push(library);
    url.query_pairs_mut()
        .append_pair("query", &text)
        .append_pair("sort", sort)
        .append_pair("sort_order", if descending { "desc" } else { "asc" })
        .append_pair("num", &COUNT.to_string())
        .append_pair("offset", "0");
    let feed = page(client, url.as_str())?;
    Ok(Feed { libraries: library_map.into_iter().collect(), ..feed })
}

/// A part of a list.
pub fn page(client: &Client, url: &str) -> Result<Feed> {
    let found: Found = json(client, url)?;
    let rest = without_series(url)?.map(String::from);
    if found.book_ids.is_empty() {
        return rest.map_or(Ok(Feed::default()), |rest| page(client, &rest));
    }
    let (home, _) = url.split_once("/ajax/").context("this is not an address")?;
    let mut books = Url::parse(&format!("{home}/ajax/books"))?;
    books.path_segments_mut().ok().context("this is not an address")?.push(&found.library_id);
    let ids: Vec<String> = found.book_ids.iter().map(u64::to_string).collect();
    books.query_pairs_mut().append_pair("ids", &ids.join(","));
    let mut about: HashMap<String, Option<Book>> = json(client, books.as_str())?;
    let end = found.offset + ids.len();
    Ok(Feed {
        entries: ids.iter().filter_map(|id| Some(entry(about.remove(id)??, &books))).collect(),
        next: if end < found.total_num { Some(at(url, end)?.into()) } else { rest },
        ..Feed::default()
    })
}

/// Calibre makes small covers of any size. Others stay as they are.
pub fn sized(url: &str, width: u32, height: u32) -> String {
    if url.contains("/get/thumb/") { format!("{url}?sz={width}x{height}") } else { url.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_has_its_files_the_best_first() {
        let book = r#"{"title": "Moby Dick", "authors": ["Herman Melville", "Someone"], "comments": "<p>A <b>whale</b>.</p>", "series": null, "series_index": 1.0,
            "thumbnail": "/get/thumb/7/My_Books", "main_format": {"docx": "/get/docx/7/My_Books"},
            "other_formats": {"mobi": "/get/mobi/7/My_Books", "epub": "/get/epub/7/My_Books"}, "format_metadata": {"epub": {"size": 5}}}"#;
        let book = entry(serde_json::from_str(book).unwrap(), &Url::parse("http://me:pw@192.168.0.5:8080/ajax/books/x").unwrap());
        assert_eq!((book.author.as_str(), book.about.as_str()), ("Herman Melville & Someone", "A whale ."));
        let files: Vec<_> = book.files.iter().map(|file| (file.kind.as_str(), file.url.as_str(), file.size)).collect();
        assert_eq!(files, [("epub", "http://me:pw@192.168.0.5:8080/get/epub/7/My_Books", Some(5)), ("mobi", "http://me:pw@192.168.0.5:8080/get/mobi/7/My_Books", None)]);
        assert_eq!((book.series.as_str(), book.number), ("", 0));
        let part = entry(serde_json::from_str(r#"{"title": "7th Circle", "series": "Hades", "series_index": 1.5}"#).unwrap(), &Url::parse("http://a").unwrap());
        assert_eq!((part.series.as_str(), part.number), ("Hades", 150));
        assert_eq!(sized(book.cover.as_deref().unwrap(), 30, 40), "http://me:pw@192.168.0.5:8080/get/thumb/7/My_Books?sz=30x40");
        assert!(entry(serde_json::from_str(r#"{"title": "None", "main_format": null}"#).unwrap(), &Url::parse("http://a").unwrap()).files.is_empty());
    }

    #[test]
    fn addresses_lead_to_the_same_calibre() {
        assert_eq!([home("http://a:8080/opds"), home("http://a:8080/"), home("https://b/calibre")], ["http://a:8080", "http://a:8080", "https://b/calibre"]);
        assert_eq!(at("http://a/ajax/search/x?query=a+b&offset=0", 30).unwrap().as_str(), "http://a/ajax/search/x?query=a+b&offset=30");
    }

    #[test]
    fn books_in_no_series_come_after_the_others() {
        let after = without_series("http://a/ajax/search/x?query=%28whale%29+series%3Atrue&sort=series&offset=30").unwrap().unwrap();
        assert_eq!(after.query_pairs().map(|(_, value)| value.into_owned()).collect::<Vec<_>>(), ["(whale) series:false", "series", "0"]);
        assert_eq!(without_series(after.as_str()).unwrap(), None);
    }
}
