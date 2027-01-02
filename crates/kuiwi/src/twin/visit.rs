//! Someone who looks at the books on another reader, as at those of a server, while its owner reads on.

use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use kuiwi_book::{Page, cover, fit_cover};
use kuiwi_ui::Twin;
use serde::{Deserialize, Serialize};

use super::{Desk, Here, Kept, Own, Role, find::{self, Found}, line::{self, Line, Me}, lock};
use crate::door::Door;

/// Someone who has not touched anything for so long has put the reader away.
const QUIET: Duration = Duration::from_secs(10 * 60);
const LARGEST_COVER: u64 = 8_000_000;

/// A book on the other reader.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Volume {
    pub title: String,
    pub author: String,
    pub series: String,
    pub number: u32,
    pub about: String,
    pub size: u64,
    pub added: u64,
    /// As in "epub".
    pub kind: String,
}

/// What a visitor wants, by its place in the list.
#[derive(Serialize, Deserialize)]
enum Ask {
    Cover { book: usize, width: u32, height: u32 },
    Book(usize),
}

/// A visit to another reader.
pub struct Guest {
    line: Line,
    /// What the other reader says gets in for as long as this is here.
    _doors: Option<[Door; 2]>,
    pub books: Vec<Volume>,
}

impl Guest {
    /// Finds a reader that is open, and waits to be let in. `tell` hears its name and what its owner should see. `data` is the folder
    /// where it is kept what others know this reader by.
    pub fn arrive(data: &Path, name: &str, stopped: &dyn Fn() -> bool, tell: impl FnOnce(&str, &str)) -> Result<Self> {
        let id = Kept::with_id(&data.join("twins.json"))?.id;
        let Found { stream, called, doors } = find::other(&id, Role::Visit, stopped)?;
        let line = Line::open(stream, called.is_some(), &Me { id: &id, name }, called.as_deref(), |_| None)?;
        tell(&line.name, line.sentence.as_deref().unwrap_or_default());
        Ok(Self { _doors: Some(doors), ..Self::wait(line, stopped)? })
    }

    fn wait(mut line: Line, stopped: &dyn Fn() -> bool) -> Result<Self> {
        while !line.has_news()? {
            ensure!(!stopped(), "stopped");
        }
        let books = line.hear::<Option<Vec<Volume>>>()?.context("you were not let in")?;
        Ok(Self { line, _doors: None, books })
    }

    fn ask(&mut self, ask: &Ask) -> Result<Option<u64>> {
        self.line.say(ask)?;
        self.line.hear()
    }

    pub fn cover(&mut self, book: usize, width: u32, height: u32) -> Result<Option<Page>> {
        let Some(length) = self.ask(&Ask::Cover { book, width, height })? else { return Ok(None) };
        ensure!(length <= LARGEST_COVER, "a cover is too large");
        let mut packed = Vec::new();
        self.line.receive(&mut packed, length, |_| Ok(()))?;
        Ok(Page::unpacked(&packed))
    }

    /// Copies a book. `tell` hears how many more bytes have come. Once this fails, the visit is over.
    pub fn book(&mut self, book: usize, to: impl Write, tell: impl FnMut(u64) -> Result<()>) -> Result<()> {
        let length = self.ask(&Ask::Book(book))?.context("the book is no longer there")?;
        self.line.receive(to, length, tell)
    }
}

/// The cover of a book here in the size of another screen. Making one takes a second or so, and there often is one that will do.
fn cover_of(here: &Here, book: &Own, width: u32, height: u32) -> Option<Vec<u8>> {
    if let Some(known) = here.store.cover(&crate::shelf::cover_name(&book.id, width, height)) {
        return known?.packed();
    }
    let similar = here.store.similar_cover(&book.id, width).and_then(|file| fit_cover(&file, width, height));
    let picked = || here.store.picked_cover(&book.id).and_then(|file| fit_cover(&file, width, height));
    similar.or_else(picked).or_else(|| cover(&book.path, width, height))?.packed()
}

impl Desk {
    /// One after the other, until nobody has come for a while.
    pub(super) fn receive_visitors(&self, here: &Here) {
        while !self.is_stopped() {
            lock(&self.state).agreed = None;
            self.show(Twin::Looking);
            let found = Kept::with_id(&self.file).and_then(|kept| Ok((find::other(&kept.id, Role::Open, &|| self.is_stopped())?, kept)));
            let (found, kept) = match found {
                Ok(found) => found,
                Err(e) => {
                    println!("twin: no longer open: {e:#}");
                    break;
                }
            };
            let line = Line::open(found.stream, found.called.is_some(), &Me { id: &kept.id, name: &here.name }, found.called.as_deref(), |_| None);
            match line.and_then(|line| self.receive_visitor(line, here)) {
                Ok(copied) => println!("twin: a visitor has left with {copied} books"),
                Err(e) => println!("twin: a visit ended: {e:#}"),
            }
            // Whatever went wrong may go wrong again at once.
            thread::sleep(Duration::from_secs(1));
        }
        if !self.is_stopped() {
            lock(&self.state).shown = Twin::Off;
        }
    }

    /// Returns how many books went there.
    fn receive_visitor(&self, mut line: Line, here: &Here) -> Result<usize> {
        self.show(Twin::Compare { name: line.name.clone(), sentence: line.sentence.clone().unwrap_or_default() });
        let comes_in = self.wait_for(&line, |state| state.agreed)?;
        self.show(Twin::Waiting { name: line.name.clone() });
        let volume = |book: &Own| Volume {
            title: book.title.clone(),
            author: book.author.clone(),
            series: book.series.clone(),
            number: book.number,
            about: book.about.clone(),
            size: book.size,
            added: book.added,
            kind: book.path.extension().unwrap_or_default().to_string_lossy().to_lowercase(),
        };
        line.say(&comes_in.then(|| here.books.iter().map(volume).collect::<Vec<_>>()))?;
        if !comes_in {
            line.finish();
            bail!("nobody was let in");
        }
        let (mut since, mut copied) = (Instant::now(), 0);
        loop {
            match line.has_news() {
                Ok(true) => {}
                Ok(false) => {
                    self.go_on()?;
                    ensure!(since.elapsed() < QUIET, "nothing was wanted for a while");
                    continue;
                }
                Err(_) => return Ok(copied),
            }
            match line.hear()? {
                Ask::Cover { book, width, height } => {
                    let is_sane = width.max(height) <= 4000 && width.min(height) > 0;
                    let cover = here.books.get(book).filter(|_| is_sane).and_then(|book| cover_of(here, book, width, height));
                    line.say(&cover.as_ref().map(Vec::len))?;
                    if let Some(cover) = cover {
                        line.send(&cover[..], cover.len() as u64, |_| Ok(()))?;
                    }
                }
                Ask::Book(book) => {
                    let file = here.books.get(book).and_then(|book| Some((fs::metadata(&book.path).ok()?.len(), File::open(&book.path).ok()?)));
                    line.say(&file.as_ref().map(|(length, _)| *length))?;
                    if let Some((length, file)) = file {
                        line.send(file, length, |_| self.go_on())?;
                        copied += 1;
                    }
                }
            }
            since = Instant::now();
        }
    }
}

impl Kept {
    /// What is kept here, with a name for this reader.
    pub(super) fn with_id(file: &Path) -> Result<Self> {
        let mut kept = Self::open(file);
        if kept.id.is_empty() {
            kept.id = line::name_yourself()?;
            kept.save(file)?;
        }
        Ok(kept)
    }
}

#[cfg(test)]
mod tests {
    use std::{net::{TcpListener, TcpStream}, path::PathBuf, sync::{Arc, Mutex}};

    use super::{super::{State, tests::Reader}, *};

    fn visit(welcome: bool) -> (Result<usize>, Option<Vec<u8>>) {
        let mut owner = Reader::new(&format!("owner-{welcome}"));
        owner.add("Egg.md", "");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let desk = Desk { file: PathBuf::new(), state: Arc::new(Mutex::new(State { agreed: Some(welcome), ..State::default() })), stop: Arc::default() };
        let seen = thread::scope(|scope| {
            let here = &owner.here;
            let visit = scope.spawn(move || {
                let line = Line::open(listener.accept().unwrap().0, false, &Me { id: "a", name: "Kobo Libra 2" }, None, |_| None).unwrap();
                desk.receive_visitor(line, here)
            });
            let line = Line::open(TcpStream::connect(at).unwrap(), true, &Me { id: "b", name: "Kindle" }, Some("a"), |_| None).unwrap();
            assert_eq!(line.name, "Kobo Libra 2");
            let copy = Guest::wait(line, &|| false).ok().map(|mut guest| {
                assert_eq!(guest.books.iter().map(|book| (book.title.as_str(), book.kind.as_str())).collect::<Vec<_>>(), [("Egg.md", "md")]);
                let mut copy = Vec::new();
                guest.book(0, &mut copy, |_| Ok(())).unwrap();
                assert!(guest.book(1, Vec::new(), |_| Ok(())).is_err() && guest.cover(1, 60, 90).unwrap().is_none());
                copy
            });
            (visit.join().unwrap(), copy)
        });
        fs::remove_dir_all(owner.home).unwrap();
        seen
    }

    #[test]
    fn a_visitor_sees_and_copies_books_once_let_in() {
        let (copied, copy) = visit(true);
        assert_eq!((copied.unwrap(), copy.unwrap()), (1, b"The story of Egg.md".to_vec()));
        let (copied, copy) = visit(false);
        assert!(copied.is_err() && copy.is_none());
    }
}
