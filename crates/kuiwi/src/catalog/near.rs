//! The books on another reader.

use std::{fs::File, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, Ordering}, mpsc::Sender}};

use anyhow::{Context, Result, ensure};
use kuiwi_book::Page;
use kuiwi_ui::{catalog::{Entry, Feed, News, Source}, state::CloudSort};

use crate::twin::{Guest, Volume};

const PLACE: &str = "reader:";

/// Another reader, for as long as someone looks at its books.
#[derive(Clone)]
pub struct Near {
    pub guest: Arc<Mutex<Option<Guest>>>,
    pub data: PathBuf,
    /// What the other one is told that this one is.
    pub name: String,
    pub stop: Arc<AtomicBool>,
    pub tell: Sender<News>,
}

pub fn has(url: &str) -> bool {
    url.starts_with(PLACE)
}

fn place(url: &str) -> Option<usize> {
    url.strip_prefix(PLACE)?.parse().ok()
}

fn entry(n: usize, book: &Volume) -> Entry {
    let url = format!("{PLACE}{n}");
    Entry {
        title: book.title.clone(),
        author: book.author.clone(),
        series: book.series.clone(),
        number: book.number,
        about: book.about.clone(),
        cover: Some(url.clone()),
        files: vec![Source { kind: book.kind.clone(), url, size: Some(book.size) }],
        ..Entry::default()
    }
}

/// Those that match, in order.
fn shown(books: &[Volume], text: &str, sort: CloudSort, descending: bool) -> Vec<Entry> {
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(str::to_string).collect();
    let matches = |(_, book): &(usize, &Volume)| {
        let about = format!("{} {} {}", book.title, book.author, book.series).to_lowercase();
        words.iter().all(|word| about.contains(word))
    };
    // Another version may open more than this one.
    let opens = |(_, book): &(usize, &Volume)| kuiwi_book::is_book(Path::new(&format!("book.{}", book.kind)));
    let mut found: Vec<(usize, &Volume)> = books.iter().enumerate().filter(opens).filter(matches).collect();
    found.sort_by_cached_key(|(_, book)| (book.title.to_lowercase(), book.author.to_lowercase()));
    match sort {
        CloudSort::Title => {}
        CloudSort::Author => found.sort_by_cached_key(|(_, book)| (book.author.is_empty(), book.author.to_lowercase())),
        CloudSort::Recent => found.sort_by_key(|(_, book)| book.added),
        CloudSort::Size => found.sort_by_key(|(_, book)| book.size),
    }
    if descending {
        found.reverse();
    }
    found.into_iter().map(|(n, book)| entry(n, book)).collect()
}

impl Near {
    fn guest(&self) -> MutexGuard<'_, Option<Guest>> {
        self.guest.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Looks for a reader first, unless there is one already.
    pub fn list(&self, text: &str, sort: CloudSort, descending: bool) -> Result<Feed> {
        let mut guest = self.guest();
        if guest.is_none() {
            let tell = |name: &str, sentence: &str| {
                let _ = self.tell.send(News::Nearby { name: name.into(), sentence: sentence.into() });
            };
            *guest = Some(Guest::arrive(&self.data, &self.name, &|| self.is_stopped(), tell)?);
        }
        let books = guest.as_ref().map(|guest| &guest.books[..]).unwrap_or_default();
        Ok(Feed { entries: shown(books, text, sort, descending), ..Feed::default() })
    }

    pub fn cover(&self, url: &str, width: u32, height: u32) -> Option<Page> {
        let mut guest = self.guest();
        let found = guest.as_mut()?.cover(place(url)?, width, height);
        found.unwrap_or_else(|e| {
            println!("twin: {e:#}");
            *guest = None;
            None
        })
    }

    pub fn book(&self, url: &str, file: &mut File, mut tell: impl FnMut(u64)) -> Result<()> {
        let mut guest = self.guest();
        let place = place(url).context("it is not there")?;
        let copied = guest.as_mut().context("the other reader is gone. Go back, and look for it again")?.book(place, file, |more| {
            ensure!(!self.is_stopped(), "it was stopped");
            tell(more);
            Ok(())
        });
        if copied.is_err() {
            *guest = None;
        }
        copied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn books_of_another_reader_are_found_and_sorted() {
        let book = |title: &str, author: &str, added, kind: &str| Volume { title: title.into(), author: author.into(), added, kind: kind.into(), ..Volume::default() };
        let books = [book("Egg", "Bo", 3, "epub"), book("Nest", "Ann", 9, "mobi"), book("Wing", "Bo", 5, "epub"), book("Song", "Bo", 5, "mp3")];
        let urls = |text: &str, sort, descending| shown(&books, text, sort, descending).into_iter().map(|entry| entry.files[0].url.clone()).collect::<Vec<_>>();
        assert_eq!(urls("", CloudSort::Recent, true), ["reader:1", "reader:2", "reader:0"]);
        assert_eq!(urls("bo", CloudSort::Title, false), ["reader:0", "reader:2"]);
    }
}
