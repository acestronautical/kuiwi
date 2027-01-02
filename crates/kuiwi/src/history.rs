//! What someone has read and when, as a list that stays when the books themselves are deleted.

use chrono::{Datelike, NaiveDate};
use kuiwi_ui::{BookInfo, Past, burrow::Tally};
use serde::{Deserialize, Serialize};

use crate::store::Store;

/// In percent. Whoever has read less has only had a look.
const BEGUN: usize = 2;
/// The columns of Goodreads, as every other service takes those.
const COLUMNS: &str = "Book Id,Title,Author,Author l-f,Additional Authors,ISBN,ISBN13,My Rating,Average Rating,Publisher,Binding,Number of Pages,Year Published,Original Publication Year,Date Read,Date Added,Bookshelves,Bookshelves with positions,Exclusive Shelf,My Review,Spoiler,Private Notes,Read Count,Owned Copies";

/// Dates are as in "2026-12-30", or empty where nobody knows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    title: String,
    author: String,
    isbn: String,
    started: String,
    finished: Option<String>,
    /// Most of it was not read here. The list has it all the same, but not the kiwi.
    said: bool,
    /// The kiwi of that time has moved out. The list has it all the same.
    before: bool,
    /// Someone took it off the list. It is kept so that it does not come back.
    hidden: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct History {
    list: Vec<Entry>,
}

fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect();
    words.sort();
    words
}

pub fn date(text: &str) -> Option<String> {
    Some(NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?.format("%b %-d, %Y").to_string())
}

impl Entry {
    fn earned(&self) -> Option<&str> {
        self.finished.as_deref().filter(|day| !day.is_empty() && !self.hidden && !self.said && !self.before)
    }

    fn new(book: &BookInfo, started: String, finished: Option<String>) -> Self {
        let isbn = kuiwi_book::details(&book.path).ok().and_then(|details| details.isbn).unwrap_or_default();
        Self { title: book.title.clone(), author: book.author.clone(), isbn, started, finished, said: false, before: false, hidden: false }
    }

    /// In another format it is still the same book.
    fn is(&self, book: &BookInfo) -> bool {
        let (ours, theirs) = (words(&self.author), words(&book.author));
        words(&self.title) == words(&book.title) && (ours.is_empty() || theirs.is_empty() || ours.iter().any(|word| word.len() > 2 && theirs.contains(word)))
    }

    fn is_same(&self, other: &Self) -> bool {
        words(&self.title) == words(&other.title) && words(&self.author) == words(&other.author)
    }

    fn when(&self) -> String {
        match (date(&self.started), self.finished.as_deref().map(date)) {
            (Some(started), None) => format!("Reading since {started}"),
            (None, None) => "Reading".into(),
            (Some(started), Some(Some(finished))) if started != finished => format!("{started} to {finished}"),
            (_, Some(Some(finished))) => format!("Finished {finished}"),
            (_, Some(None)) => "Finished".into(),
        }
    }

    /// As a line for `COLUMNS`.
    fn line(&self) -> String {
        let quoted = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
        // So that spreadsheets leave the zeros in front.
        let number = |text: &str| quoted(&format!("=\"{text}\""));
        let day = |text: &str| text.replace('-', "/");
        let (ten, thirteen) = if self.isbn.len() == 10 { (self.isbn.as_str(), "") } else { ("", self.isbn.as_str()) };
        let finished = self.finished.as_deref().unwrap_or_default();
        let added = if self.started.is_empty() { finished } else { &self.started };
        let (shelf, count) = if self.finished.is_some() { ("read", "1") } else { ("currently-reading", "0") };
        let fields = [
            String::new(), quoted(&self.title), quoted(&self.author), String::new(), String::new(), number(ten), number(thirteen), "0".into(),
            String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), day(finished), day(added),
            String::new(), String::new(), shelf.into(), String::new(), String::new(), String::new(), count.into(), "0".into(),
        ];
        fields.join(",")
    }
}

impl History {
    pub fn shared(&self) -> Self {
        Self { list: self.list.iter().filter(|entry| !entry.hidden).cloned().collect() }
    }

    pub fn open(store: &Store) -> Self {
        Self { list: store.history() }
    }

    pub fn save(&self, store: &Store) -> anyhow::Result<()> {
        store.save_history(&self.list)
    }

    /// A new kiwi moves in, and starts with nothing.
    pub fn start_over(&mut self) {
        self.list.iter_mut().filter(|entry| entry.finished.is_some()).for_each(|entry| entry.before = true);
    }

    /// Adds what was read on another device. Whatever is on both lists is there once.
    pub fn join(&mut self, other: Self) {
        for entry in other.list {
            let mut ours = self.list.iter_mut().filter(|known| known.is_same(&entry));
            if entry.finished.is_none() {
                if ours.next().is_none() {
                    self.list.push(entry);
                }
                continue;
            }
            let mut ours: Vec<_> = ours.collect();
            if ours.iter().any(|known| known.finished == entry.finished && known.said == entry.said) {
                continue;
            }
            // Here it was only marked as read, and there it was read.
            match ours.iter_mut().find(|known| known.said || known.finished.as_deref() == Some("")) {
                Some(known) => **known = entry,
                None => self.list.push(entry),
            }
        }
    }

    /// Something short for each of these, to tell later which are gone or have changed.
    pub fn marks(&self) -> Vec<String> {
        self.list.iter().map(crate::twin::mark).collect()
    }

    /// The list for two devices that are kept in step. `gone` are the marks of what either of them has taken off or changed since the
    /// last time. Both come to the same, whichever is which.
    pub fn in_step(&self, other: &Self, gone: &[String]) -> Self {
        let mut all: Vec<Entry> = [&self.list[..], &other.list].concat();
        all.retain(|entry| !gone.contains(&crate::twin::mark(entry)));
        // Those that say most about a book come first, and the others have nothing to add.
        all.sort_by_cached_key(|entry| (!entry.hidden, entry.finished.as_deref().is_none_or(str::is_empty), entry.said, entry.started.is_empty(), crate::twin::mark(entry)));
        let mut list: Vec<Entry> = Vec::new();
        for entry in all {
            let day = entry.finished.as_deref();
            let adds_nothing = |known: &Entry| known.is_same(&entry) && match day {
                Some("") => known.finished.is_some(),
                Some(day) => known.finished.as_deref() == Some(day) || entry.said && known.finished.is_some(),
                // It may be read again since.
                None => known.finished.as_deref().is_none_or(|finished| entry.started.as_str() <= finished || entry.started.is_empty()),
            };
            if !list.iter().any(adds_nothing) {
                list.push(entry);
            }
        }
        list.sort_by_cached_key(|entry| (entry.finished.is_none(), entry.finished.clone(), entry.started.clone(), entry.title.clone()));
        Self { list }
    }

    /// Takes in how far someone is in a book, which was at `book` when it was opened, and whether they have read most of it. Returns
    /// whether anything is new.
    pub fn follow(&mut self, book: &BookInfo, percent: usize, finished: bool, mostly: bool, today: impl Fn() -> String) -> bool {
        let again = book.finished && !finished;
        if book.document || percent < BEGUN && !finished && !again {
            return false;
        }
        if let Some(open) = self.list.iter_mut().find(|entry| entry.finished.is_none() && entry.is(book)) {
            if finished {
                open.finished = Some(today());
                open.said = !mostly;
            }
            return finished;
        }
        if again {
            // Imported completions may exist only on the shelf until now.
            self.keep(book);
            self.list.push(Entry::new(book, today(), None));
            return true;
        }
        // One that was only marked as read, or looked into at the end, and now has been read.
        if finished && mostly && let Some(last) = self.list.iter_mut().rfind(|entry| entry.is(book)) && last.said {
            (last.said, last.finished) = (false, Some(today()));
            return true;
        }
        // Looking something up in a book is not reading it again.
        if (book.finished || finished) && self.list.iter().any(|entry| entry.is(book)) {
            return false;
        }
        let is_new = book.percent < BEGUN && !book.finished;
        let started = if is_new { today() } else { String::new() };
        let said = finished && !book.finished && !mostly;
        let finished = if book.finished { Some(String::new()) } else { finished.then(&today) };
        self.list.push(Entry { said, ..Entry::new(book, started, finished) });
        true
    }

    /// Someone marked a book as read, or as unread, having read most of it or not.
    pub fn mark(&mut self, book: &BookInfo, read: bool, mostly: bool, today: &str) {
        if book.document {
            return;
        }
        if !read {
            // What was finished on another day was read all the same.
            if let Some(last) = self.list.iter().rposition(|entry| entry.is(book)).filter(|last| self.list[*last].finished.as_deref().is_none_or(|day| day.is_empty() || day == today)) {
                self.list.remove(last);
            }
        } else if let Some(open) = self.list.iter_mut().find(|entry| entry.finished.is_none() && entry.is(book)) {
            open.finished = Some(today.into());
            open.said = !mostly;
        } else if mostly && let Some(said) = self.list.iter_mut().find(|entry| entry.said && entry.is(book)) {
            // Another format of it, which is the one that was read.
            (said.said, said.finished) = (false, Some(today.into()));
        } else if !self.list.iter().any(|entry| entry.is(book)) {
            // One that was never opened here was read elsewhere, at some other time.
            let day = if book.is_new() { "" } else { today };
            self.list.push(Entry { said: !mostly, ..Entry::new(book, String::new(), Some(day.into())) });
        }
    }

    /// A book is about to be deleted. Returns whether it was not on the list yet.
    pub fn keep(&mut self, book: &BookInfo) -> bool {
        let missing = self.missing(book);
        if missing {
            self.list.push(Entry::new(book, String::new(), book.finished.then(String::new)));
        }
        missing
    }

    fn missing(&self, book: &BookInfo) -> bool {
        !book.document && !book.dictionary && (book.finished || book.percent >= BEGUN) && !self.list.iter().any(|entry| entry.is(book))
    }

    /// Everything that was read, what is being read first and then the latest, with what was read before there was a list.
    fn all(&self, books: &[BookInfo], with_isbn: bool) -> Vec<Entry> {
        let mut all: Vec<Entry> = self.list.iter().filter(|entry| !entry.hidden).cloned().collect();
        for book in books.iter().filter(|book| self.missing(book)) {
            if !all.iter().any(|entry| entry.is(book)) {
                let finished = book.finished.then(String::new);
                let plain = || Entry { title: book.title.clone(), author: book.author.clone(), finished: finished.clone(), ..Entry::default() };
                all.push(if with_isbn { Entry::new(book, String::new(), finished) } else { plain() });
            }
        }
        all.sort_by(|a, b| {
            let key = |entry: &Entry| (entry.finished.is_none(), entry.finished.clone().unwrap_or_default(), entry.started.clone());
            key(b).cmp(&key(a))
        });
        all
    }

    pub fn shown(&self, books: &[BookInfo]) -> Vec<Past> {
        self.all(books, false).into_iter().map(|entry| Past { when: entry.when(), title: entry.title, author: entry.author }).collect()
    }

    /// What was finished while there was a list, so not what came onto it later without a day.
    pub fn tally(&self, today: &str) -> Tally {
        /// Long enough to tell how much someone reads, and short enough to notice when that changes.
        const LATELY: i64 = 90;
        let date = |day: &str| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok();
        let now = date(today);
        let mut tally = Tally::default();
        for day in self.list.iter().filter_map(Entry::earned) {
            tally.finished += 1;
            tally.this_year += usize::from(day.get(..4) == today.get(..4));
            if let Some((now, then)) = now.zip(date(day)) {
                tally.lately += usize::from((now - then).num_days() < LATELY);
                if then <= now {
                    tally.this_week += usize::from(then.iso_week() == now.iso_week());
                    tally.this_month += usize::from(then.year() == now.year() && then.month() == now.month());
                }
            }
        }
        tally
    }

    pub fn kiwi_book<'a>(&self, books: &'a [BookInfo], index: usize) -> Option<&'a BookInfo> {
        let mut earned: Vec<_> = self.list.iter().filter_map(|entry| Some((entry.earned()?, entry))).collect();
        earned.sort_by_key(|(day, _)| *day);
        let (_, entry) = earned.get(index)?;
        let mut candidates = books.iter().filter(|book| !book.document && !book.dictionary);
        candidates.clone().find(|book| book.title == entry.title && book.author == entry.author)
            .or_else(|| candidates.find(|book| entry.is(book)))
    }

    /// Takes one of `shown` off the list.
    pub fn forget(&mut self, books: &[BookInfo], n: usize) {
        let Some(entry) = self.all(books, false).into_iter().nth(n) else { return };
        match self.list.iter_mut().find(|known| **known == entry) {
            Some(known) => known.hidden = true,
            None => self.list.push(Entry { hidden: true, ..entry }),
        }
    }

    /// As a file for other services, unless there is nothing.
    pub fn file(&self, books: &[BookInfo]) -> Option<String> {
        let lines: Vec<String> = self.all(books, true).iter().map(Entry::line).collect();
        (!lines.is_empty()).then(|| format!("{COLUMNS}\n{}\n", lines.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(title: &str, percent: usize, finished: bool) -> BookInfo {
        BookInfo { title: title.into(), author: "Jane Austen".into(), percent, finished, opened: u64::from(percent > 0), ..BookInfo::default() }
    }

    fn shown(history: &History, books: &[BookInfo]) -> Vec<(String, String)> {
        history.shown(books).into_iter().map(|past| (past.title, past.when)).collect()
    }

    fn is(title: &str, when: &str) -> (String, String) {
        (title.into(), when.into())
    }

    #[test]
    fn a_book_goes_from_begun_to_finished_and_can_be_read_again() {
        let day = |day: &str| { let day = day.to_string(); move || day.clone() };
        let mut history = History { list: Vec::new() };
        let new = book("Emma", 0, false);
        assert!(!history.follow(&new, 1, false, false, day("2026-12-01")), "only a look");
        assert!(history.follow(&new, 2, false, false, day("2026-12-03")));
        assert!(!history.follow(&new, 50, false, true, day("2026-12-10")));
        assert_eq!(shown(&history, &[]), [is("Emma", "Reading since Dec 3, 2026")]);
        assert!(history.follow(&book("Emma", 50, false), 100, true, true, day("2026-12-30")));
        assert!(!history.follow(&book("Emma", 50, false), 100, true, true, day("2026-12-31")), "the last page again");
        assert!(!history.follow(&book("Emma", 100, true), 40, true, false, day("2027-01-05")), "looking something up");
        assert_eq!(shown(&history, &[]), [is("Emma", "Dec 3, 2026 to Dec 30, 2026")]);

        history.mark(&book("Emma", 100, true), false, true, "2027-02-01");
        assert!(history.follow(&new, 5, false, false, day("2027-02-02")));
        assert_eq!(shown(&history, &[]).len(), 2);
        history.mark(&new, true, true, "2027-02-03");
        history.mark(&new, false, true, "2027-02-03");
        assert_eq!(shown(&history, &[]).len(), 1, "a mistake that was put right at once");
    }

    #[test]
    fn read_again_preserves_the_previous_completion_and_starts_only_once() {
        let done = book("Emma", 100, true);
        for marked in [false, true] {
            let mut history = History { list: Vec::new() };
            if marked {
                history.mark(&done, true, false, "2026-12-03");
            }
            let before = shown(&history, std::slice::from_ref(&done));
            assert!(history.follow(&done, 1, false, false, || "2026-12-03".into()));
            assert!(!history.follow(&done, 4, false, false, || "2026-12-03".into()));
            assert!(history.follow(&done, 100, true, true, || "2026-12-04".into()));
            assert!(!history.follow(&done, 100, true, true, || "2026-12-05".into()));
            let after = shown(&history, &[]);
            assert_eq!(after[0], is("Emma", "Dec 3, 2026 to Dec 4, 2026"));
            assert_eq!(after[1..], before);
        }
    }

    #[test]
    fn lists_of_two_devices_join_without_counting_anything_twice() {
        let entry = |title: &str, finished: Option<&str>, said| Entry { title: title.into(), author: "Jane Austen".into(), finished: finished.map(Into::into), said, ..Entry::default() };
        let mut here = History { list: vec![entry("Emma", Some("2027-01-02"), true), entry("Persuasion", None, false), entry("New", Some("2027-01-03"), false)] };
        let there = History { list: vec![entry("Emma", Some("2026-12-01"), false), entry("Persuasion", None, false), entry("Sanditon", None, false), entry("Old", Some("2026-11-01"), false)] };
        here.join(there.clone());
        here.join(there);
        let all: Vec<_> = here.list.iter().map(|entry| (entry.title.as_str(), entry.finished.as_deref())).collect();
        assert_eq!(all, [("Emma", Some("2026-12-01")), ("Persuasion", None), ("New", Some("2027-01-03")), ("Sanditon", None), ("Old", Some("2026-11-01"))]);
        assert_eq!(here.tally("2027-01-05").finished, 3);
    }

    #[test]
    fn two_devices_in_step_have_one_list_and_forget_together() {
        let entry = |title: &str, started: &str, finished: Option<&str>| Entry { title: title.into(), started: started.into(), finished: finished.map(Into::into), ..Entry::default() };
        let list = |list: &[Entry]| History { list: list.to_vec() };
        let a = list(&[entry("One", "2026-01-01", Some("2026-01-05")), entry("Two", "2026-02-01", None)]);
        let b = list(&[entry("Two", "2026-02-01", None), entry("One", "2026-03-01", None), entry("One", "", Some(""))]);
        let both = a.in_step(&b, &[]);
        assert_eq!(both.list, b.in_step(&a, &[]).list);
        assert_eq!(both.list, [entry("One", "2026-01-01", Some("2026-01-05")), entry("Two", "2026-02-01", None), entry("One", "2026-03-01", None)]);
        // One is finished there, and another was taken back here.
        let (mut here, mut there) = (both.clone(), both.clone());
        here.list.remove(2);
        there.list[1].finished = Some("2026-04-01".into());
        let gone = |now: &History| both.marks().into_iter().filter(|mark| !now.marks().contains(mark)).collect::<Vec<_>>();
        let gone = [gone(&here), gone(&there)].concat();
        let both = here.in_step(&there, &gone);
        assert_eq!(both.list, [entry("One", "2026-01-01", Some("2026-01-05")), entry("Two", "2026-02-01", Some("2026-04-01"))]);
    }

    #[test]
    fn what_was_read_before_shows_without_dates_and_can_be_taken_off() {
        let books = [book("Old", 100, true), book("Half", 40, false), book("New", 0, false), BookInfo { document: true, ..book("Page", 100, true) }];
        let mut history = History { list: Vec::new() };
        assert_eq!(shown(&history, &books), [is("Half", "Reading"), is("Old", "Finished")]);
        history.forget(&books, 1);
        assert_eq!(shown(&history, &books), [is("Half", "Reading")]);
        assert!(history.keep(&books[1]) && !history.keep(&books[0]));
        assert_eq!(shown(&history, &[]), [is("Half", "Reading")], "also without the book");
    }

    #[test]
    fn the_kiwi_counts_only_what_was_finished_since_it_moved_in() {
        let mut history = History { list: Vec::new() };
        assert!(history.keep(&book("Before", 100, true)));
        history.mark(&book("Elsewhere", 0, false), true, false, "2026-12-30");
        assert_eq!(history.tally("2026-12-31"), Tally::default());
        history.follow(&book("Emma", 0, false), 5, false, false, || "2026-12-01".into());
        assert_eq!(history.tally("2026-12-31"), Tally::default());
        let books = [book("Before", 100, true), book("Elsewhere", 0, true), book("Emma", 5, false)];
        assert!(history.kiwi_book(&books, 0).is_none());
        history.follow(&book("Emma", 5, false), 100, true, true, || "2026-12-31".into());
        assert_eq!(history.tally("2027-01-05"), Tally { finished: 1, this_year: 0, lately: 1, ..Default::default() });
        let new_year = history.tally("2027-01-01");
        assert_eq!((new_year.this_week, new_year.this_month), (1, 0));
        assert_eq!(history.kiwi_book(&books, 0).unwrap().title, "Emma");
        assert!(history.kiwi_book(&books[..2], 0).is_none());
        history.start_over();
        assert!(history.kiwi_book(&books, 0).is_none());
    }

    #[test]
    fn marking_as_read_counts_for_the_kiwi_only_when_most_of_it_was() {
        let mut history = History { list: Vec::new() };
        for (title, percent) in [("Begun", 10), ("Nearly", 92)] {
            history.follow(&book(title, 0, false), percent, false, percent >= 50, || "2026-12-01".into());
            history.mark(&book(title, percent, false), true, percent >= 50, "2026-12-30");
        }
        assert_eq!((history.tally("2026-12-31").finished, shown(&history, &[]).len()), (1, 2));
        assert!(!history.follow(&book("Begun", 10, true), 60, true, false, || "2026-12-31".into()));
        assert!(history.follow(&book("Begun", 60, true), 100, true, true, || "2027-01-02".into()));
        assert_eq!(history.tally("2027-01-05"), Tally { finished: 2, this_week: 0, this_month: 1, this_year: 1, lately: 2 });
        history.follow(&book("Jumped", 0, false), 3, false, false, || "2027-01-02".into());
        assert!(history.follow(&book("Jumped", 3, false), 100, true, false, || "2027-01-02".into()));
        assert_eq!((history.tally("2027-01-05").finished, shown(&history, &[]).len()), (2, 3), "only a look at the end");
        history.mark(&book("Begun", 100, true), false, true, "2027-01-02");
        assert_eq!(history.tally("2027-06-01").lately, 0);
        assert_eq!(history.tally("2027-01-05").finished, 1, "marked as unread the same day");
    }

    #[test]
    fn the_file_is_like_that_of_goodreads() {
        let entry = Entry { title: "Say \"Hi\", All".into(), author: "Ann".into(), isbn: "9780141439518".into(), started: "2026-12-03".into(), finished: Some("2026-12-30".into()), said: false, before: false, hidden: false };
        let file = History { list: vec![entry] }.file(&[]).unwrap();
        let lines: Vec<&str> = file.lines().collect();
        let line = r#","Say ""Hi"", All","Ann",,,"=""""","=""9780141439518""",0,,,,,,,2026/12/30,2026/12/03,,,read,,,,1,0"#;
        assert_eq!((lines[1], lines[0].split(',').count()), (line, 24));
        assert_eq!(History { list: Vec::new() }.file(&[]), None);
    }
}
