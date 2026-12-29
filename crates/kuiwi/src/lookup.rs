//! Looks for a book's cover and details: inside the book, and online when asked.

use std::{
    io::Read,
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread,
    time::Duration,
};

use anyhow::{Context, Result};
use kuiwi_ui::Offer;
use serde::{Deserialize, de::DeserializeOwned};

const AGENT: &str = concat!("Kuiwi/", env!("CARGO_PKG_VERSION"), " (+https://github.com/acestronautical/kuiwi)");
/// Covers shown from inside a book.
const INSIDE: usize = 6;
/// Books taken from each place.
const EACH: usize = 4;
/// Larger files are not covers.
const LARGEST: u64 = 6 * 1024 * 1024;

/// What to look for.
struct Wanted {
    title: String,
    author: String,
    language: String,
}

/// Words without case or signs, for comparing names.
fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace(['’', '\''], "");
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect()
}

impl Wanted {
    fn new(title: &str, author: &str, language: &str) -> Self {
        // Subtitles are written in many ways, and names of several people even more so.
        let title = title.split([':', '(', ';']).next().unwrap_or(title).trim();
        let author = author.split([';', '&']).next().unwrap_or("").trim();
        // Part of a web address.
        let known = language.len() == 2 && language.bytes().all(|b| b.is_ascii_lowercase());
        Self { title: title.into(), author: author.into(), language: if known { language } else { "en" }.into() }
    }

    /// Whether a title is this one, and a text about it names the author.
    fn is(&self, title: &str, about: &str) -> bool {
        let about = words(about);
        let title = title.split(" (").next().unwrap_or(title);
        words(title) == words(&self.title) && words(&self.author).iter().filter(|word| word.chars().count() > 2).all(|word| about.contains(word))
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).user_agent(AGENT).build()
}

fn get<T: DeserializeOwned>(request: ureq::Request) -> Result<T> {
    Ok(request.call()?.into_json()?)
}

fn picture(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    agent.get(url).call().ok()?.into_reader().take(LARGEST).read_to_end(&mut file).ok()?;
    Some(file)
}

/// Plain text from the light markup people write descriptions in.
fn plain(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    // Lists of other editions follow a line of dashes.
    let text = text.split("\n---").next().unwrap_or("");
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('#').trim();
        // Where numbered links go.
        let is_target = line.starts_with('[') && line.contains("]:");
        if line.is_empty() || is_target || line.starts_with("This description comes from") {
            continue;
        }
        let (mut out, mut rest) = (String::new(), line);
        while let Some((before, link)) = rest.split_once('[') {
            out.push_str(before);
            let Some((name, after)) = link.split_once(']') else {
                rest = link;
                continue;
            };
            out.push_str(name);
            let close = match after.chars().next() {
                Some('(') => after.find(')'),
                Some('[') => after.find(']'),
                _ => None,
            };
            rest = close.map_or(after, |close| &after[close + 1..]);
        }
        out.push_str(rest);
        let out = out.replace('*', "").replace("(source)", "").replace("(Source)", "");
        // An underscore inside a word is part of it.
        let letters: Vec<char> = out.chars().collect();
        let is_letter = |n: Option<usize>| n.and_then(|n| letters.get(n)).is_some_and(|c| c.is_alphanumeric());
        let kept = letters.iter().enumerate().filter(|(n, c)| **c != '_' || is_letter(n.checked_sub(1)) && is_letter(Some(n + 1)));
        let out: String = kept.map(|(_, c)| c).collect();
        let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
        if !out.is_empty() {
            lines.push(out);
        }
    }
    lines.join("\n")
}

#[derive(Deserialize)]
struct Works {
    docs: Vec<Work>,
}

#[derive(Deserialize)]
struct Work {
    key: String,
    title: String,
    #[serde(default)]
    author_name: Vec<String>,
    first_publish_year: Option<i64>,
    cover_i: Option<i64>,
}

#[derive(Deserialize)]
struct WorkDetails {
    description: Option<Text>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Text {
    Plain(String),
    Typed { value: String },
}

fn open_library(wanted: &Wanted) -> Result<Vec<Offer>> {
    let agent = agent();
    let fields = "key,title,author_name,first_publish_year,cover_i";
    let mut request = agent.get("https://openlibrary.org/search.json").query("title", &wanted.title).query("fields", fields).query("limit", "8");
    if !wanted.author.is_empty() {
        request = request.query("author", &wanted.author);
    }
    let mut found = Vec::new();
    for work in get::<Works>(request)?.docs {
        // One that is missing should not hide the others.
        let details = get::<WorkDetails>(agent.get(&format!("https://openlibrary.org{}.json", work.key))).ok();
        let description = match details.and_then(|details| details.description) {
            Some(Text::Plain(text) | Text::Typed { value: text }) => plain(&text),
            None => String::new(),
        };
        let number = work.cover_i.filter(|number| *number > 0);
        let cover = number.and_then(|number| picture(&agent, &format!("https://covers.openlibrary.org/b/id/{number}-L.jpg?default=false")));
        if description.is_empty() && cover.is_none() {
            continue;
        }
        found.push(Offer {
            source: "Open Library".into(),
            title: work.title,
            author: work.author_name.into_iter().take(3).collect::<Vec<_>>().join(" & "),
            published: work.first_publish_year.map_or(String::new(), |year| year.to_string()),
            description,
            cover,
        });
        if found.len() == EACH {
            break;
        }
    }
    Ok(found)
}

#[derive(Deserialize)]
struct Entities {
    results: Vec<Entity>,
}

#[derive(Deserialize)]
struct Entity {
    #[serde(default)]
    label: String,
    /// As in "2015 novel by N. K. Jemisin".
    #[serde(default)]
    description: String,
    image: Option<String>,
}

fn inventaire(wanted: &Wanted) -> Result<Vec<Offer>> {
    let agent = agent();
    let search = format!("{} {}", wanted.title, wanted.author);
    let request = agent.get("https://inventaire.io/api/search").query("types", "works").query("lang", "en").query("limit", "8").query("search", &search);
    let right = get::<Entities>(request)?.results.into_iter().filter(|entity| wanted.is(&entity.label, &entity.description));
    let offers = right.take(EACH).filter_map(|entity| {
        let image = entity.image.filter(|image| image.starts_with("/img/"))?;
        let cover = picture(&agent, &format!("https://inventaire.io{image}"))?;
        let year = entity.description.get(..4).filter(|year| year.bytes().all(|b| b.is_ascii_digit()));
        let author = entity.description.split_once(" by ").map_or("", |(_, author)| author);
        Some(Offer { source: "Inventaire".into(), title: entity.label, author: author.into(), published: year.unwrap_or("").into(), description: String::new(), cover: Some(cover) })
    });
    Ok(offers.collect())
}

#[derive(Deserialize)]
struct Articles {
    query: Option<Pages>,
}

#[derive(Deserialize)]
struct Pages {
    pages: Vec<Article>,
}

#[derive(Deserialize)]
struct Article {
    index: i64,
    title: String,
    #[serde(default)]
    extract: String,
}

fn wikipedia(wanted: &Wanted) -> Result<Vec<Offer>> {
    let search = format!("intitle:\"{}\" {}", wanted.title.replace('"', " "), wanted.author);
    let request = agent()
        .get(&format!("https://{}.wikipedia.org/w/api.php", wanted.language))
        .query("action", "query")
        .query("format", "json")
        .query("formatversion", "2")
        .query("generator", "search")
        .query("gsrlimit", "5")
        .query("gsrsearch", &search)
        .query("prop", "extracts")
        .query("exintro", "1")
        .query("explaintext", "1")
        .query("exlimit", "5");
    let mut pages = get::<Articles>(request)?.query.map_or_else(Vec::new, |query| query.pages);
    pages.sort_by_key(|page| page.index);
    let page = pages.into_iter().find(|page| !page.extract.is_empty() && wanted.is(&page.title, &page.extract));
    let offer = page.map(|page| {
        let title = page.title.split(" (").next().unwrap_or(&page.title).to_string();
        let text: Vec<&str> = page.extract.lines().map(str::trim).filter(|line| !line.is_empty()).take(2).collect();
        // Its licence asks for the source to be named.
        Offer { source: "Wikipedia".into(), title, description: format!("{} (From Wikipedia, CC BY-SA)", text.join("\n")), ..Offer::default() }
    });
    Ok(offer.into_iter().collect())
}

/// Asks everywhere at once. Fails only if nobody answered.
fn ask(wanted: &Wanted) -> Result<Vec<Offer>> {
    let places: [fn(&Wanted) -> Result<Vec<Offer>>; 3] = [open_library, inventaire, wikipedia];
    let answers: Vec<_> = thread::scope(|scope| {
        let asked: Vec<_> = places.map(|place| scope.spawn(move || place(wanted))).into();
        asked.into_iter().filter_map(|answer| answer.join().ok()).collect()
    });
    let (mut found, mut problem, mut answered) = (Vec::new(), None, false);
    for answer in answers {
        match answer {
            Ok(offers) => {
                answered = true;
                found.extend(offers);
            }
            Err(e) => {
                eprintln!("{e:#}");
                problem = Some(e);
            }
        }
    }
    match problem {
        Some(e) if !answered => Err(e).context("The online libraries did not answer"),
        _ => Ok(found),
    }
}

/// A search that goes on while the screen stays usable.
pub struct Search(Receiver<Result<Vec<Offer>>>);

impl Search {
    fn start(work: impl FnOnce() -> Result<Vec<Offer>> + Send + 'static) -> Self {
        let (send, receive) = channel();
        thread::spawn(move || {
            // Nobody is listening once the pane is closed.
            let _ = send.send(work());
        });
        Self(receive)
    }

    pub fn inside(book: PathBuf) -> Self {
        Self::start(move || {
            let pictures = kuiwi_book::pictures(&book, INSIDE).into_iter();
            Ok(pictures.map(|file| Offer { cover: Some(file), ..Offer::default() }).collect())
        })
    }

    pub fn online(title: &str, author: &str, language: &str) -> Self {
        let wanted = Wanted::new(title, author, language);
        Self::start(move || ask(&wanted))
    }

    pub fn answer(&self) -> Option<Result<Vec<Offer>>> {
        match self.0.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Ok(Vec::new())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Wanted, plain};

    #[test]
    fn descriptions_lose_their_markup() {
        let text = "**The *first* one.**\r\n\r\nBy [someone](https://a.b) with snake_case, _really_. ([source][1])\r\n\r\n[1]: https://a.b\r\n----------\r\nAlso in: more";
        assert_eq!(plain(text), "The first one.\nBy someone with snake_case, really.");
        assert_eq!(plain("An [unclosed link"), "An unclosed link");
    }

    #[test]
    fn other_books_with_the_same_words_are_left_out() {
        let wanted = Wanted::new("The Fifth Season: Book One", "N. K. Jemisin", "en-GB");
        assert_eq!(wanted.language, "en");
        assert!(wanted.is("The Fifth Season (novel)", "A 2015 novel by N. K. Jemisin."));
        assert!(!wanted.is("The Fifth Season", "novel by Mons Kallentoft"));
        assert!(!wanted.is("The Fifth Season Trilogy", "by N. K. Jemisin"));
        assert!(Wanted::new("Alice’s Adventures in Wonderland", "Carroll, Lewis", "").is("Alice's Adventures in Wonderland", "by Lewis Carroll"));
    }
}
