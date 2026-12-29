//! Looks for a cover: inside the book, and online when asked.

use std::{
    io::Read,
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread,
    time::Duration,
};

use anyhow::{Context, Result};
use serde::Deserialize;

const AGENT: &str = concat!("Kuiwi/", env!("CARGO_PKG_VERSION"), " (+https://github.com/acestronautical/kuiwi)");
const MOST: usize = 6;
/// Larger files are not covers.
const LARGEST: u64 = 6 * 1024 * 1024;

/// Pictures, as files.
pub type Pictures = Vec<Vec<u8>>;

#[derive(Deserialize)]
struct Answer {
    docs: Vec<Work>,
}

#[derive(Deserialize)]
struct Work {
    cover_i: Option<i64>,
}

fn ask(title: &str, author: &str) -> Result<Pictures> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).user_agent(AGENT).build();
    // Subtitles are written in many ways, and names of several people even more so.
    let title = title.split([':', '(', ';']).next().unwrap_or(title).trim();
    let author = author.split([';', '&']).next().unwrap_or("").trim();
    let mut request = agent.get("https://openlibrary.org/search.json").query("title", title).query("fields", "cover_i").query("limit", "20");
    if !author.is_empty() {
        request = request.query("author", author);
    }
    let answer: Answer = request.call().context("Open Library did not answer")?.into_json()?;
    let mut numbers: Vec<i64> = answer.docs.iter().filter_map(|work| work.cover_i).filter(|number| *number > 0).collect();
    let mut seen = std::collections::HashSet::new();
    numbers.retain(|number| seen.insert(*number));
    let mut found = Vec::new();
    for number in numbers.into_iter().take(MOST) {
        let url = format!("https://covers.openlibrary.org/b/id/{number}-L.jpg?default=false");
        // One that is missing should not hide the others.
        let Ok(answer) = agent.get(&url).call() else { continue };
        let mut file = Vec::new();
        if answer.into_reader().take(LARGEST).read_to_end(&mut file).is_ok() {
            found.push(file);
        }
    }
    Ok(found)
}

/// A search that goes on while the screen stays usable.
pub struct Search(Receiver<Result<Pictures>>);

impl Search {
    fn start(work: impl FnOnce() -> Result<Pictures> + Send + 'static) -> Self {
        let (send, receive) = channel();
        thread::spawn(move || {
            // Nobody is listening once the pane is closed.
            let _ = send.send(work());
        });
        Self(receive)
    }

    pub fn inside(book: PathBuf) -> Self {
        Self::start(move || Ok(kuiwi_book::pictures(&book, MOST)))
    }

    pub fn online(title: String, author: String) -> Self {
        Self::start(move || ask(&title, &author))
    }

    pub fn answer(&self) -> Option<Result<Pictures>> {
        match self.0.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Ok(Vec::new())),
        }
    }
}
