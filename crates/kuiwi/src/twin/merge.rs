//! What two readers have to say to each other, and what becomes of it. Each works that out for itself and comes to the same, so that
//! neither has to trust the other with its files.

use std::collections::{BTreeMap, BTreeSet};

use kuiwi_ui::{
    burrow::Burrow,
    state::{BookState, Highlight, Left, Settings},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::mark;
use crate::{history::History, shelf::Chosen};

/// How someone reads, whatever the device.
pub const READING: [&str; 13] = ["look", "themes", "progress", "reading_speed", "clock", "whole_day_clock", "fine_sizes", "annotation_menu", "marks", "about", "dictionaries", "web", "searches"];
pub const SIGN_INS: [&str; 3] = ["own_calibre", "cloud", "server"];
/// That for keeping places the same, which is kept elsewhere.
pub const ACCOUNT: &str = "account";

/// Details and a cover that someone chose for a book.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Details {
    pub chosen: Chosen,
    /// What the picture is like, or nothing without one.
    pub cover: String,
}

/// One book, and what someone has done with it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Copy {
    pub id: String,
    /// The same for every format of it, where it says what it is.
    pub key: String,
    /// Where it is, from the folder for books.
    pub name: String,
    pub size: u64,
    pub title: String,
    pub author: String,
    /// In seconds since 1970.
    pub added: u64,
    /// The rest is there only for someone's own other reader.
    pub state: BookState,
    pub details: Details,
    /// What is not as it was the last time.
    pub read_on: bool,
    pub changed_details: bool,
    /// Marks of highlights and bookmarks that went away since then.
    pub gone: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub name: String,
    pub size: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub books: Vec<Copy>,
    pub fonts: Vec<Piece>,
    pub dictionaries: Vec<Piece>,
    pub read: History,
    pub unread: Vec<String>,
    pub settings: Map<String, Value>,
    /// Those that are not as they were the last time.
    pub touched: Vec<String>,
    /// There was no last time.
    pub new: bool,
    pub kiwi: Option<Burrow>,
}

/// How a book was the last time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Before {
    pub read: String,
    pub marks: Vec<String>,
    pub details: String,
}

/// How everything was the last time, to tell what has changed since and on which side.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Last {
    pub books: BTreeMap<String, Before>,
    /// Files that were here or there then. Whatever is missing now was deleted, and is not copied again.
    pub had: BTreeSet<String>,
    /// Books that someone did not want to have copied.
    pub left_out: BTreeSet<String>,
    pub read: Vec<String>,
    pub settings: Map<String, Value>,
}

/// The parts of a state that go together. The rest is about the device, or adds up.
fn core(state: &BookState) -> String {
    mark(&(&state.place, state.percent, state.opened, state.finished, state.parts, &state.columns, state.backwards, state.font_chosen, &state.replaced_fonts))
}

pub fn marks(state: &BookState) -> Vec<String> {
    state.highlights.iter().map(mark).chain(state.bookmarks.iter().map(mark)).collect()
}

impl Before {
    pub fn of(state: &BookState, details: &Details) -> Self {
        Self { read: core(state), marks: marks(state), details: mark(details) }
    }
}

impl Copy {
    /// Notes what has changed since the last time.
    pub fn since(&mut self, before: Option<&Before>) {
        let (fresh, now) = (Before::of(&BookState::default(), &Details::default()), Before::of(&self.state, &self.details));
        let before = before.unwrap_or(&fresh);
        self.read_on = before.read != now.read;
        self.changed_details = before.details != now.details;
        self.gone = before.marks.iter().filter(|mark| !now.marks.contains(mark)).cloned().collect();
    }

    /// Whether what someone did with it on the other reader counts, and not what they did here.
    fn follows(&self, other: &Self, first: bool) -> bool {
        match (self.read_on, other.read_on) {
            (true, false) => false,
            (false, true) => true,
            _ => {
                let key = |copy: &Self| (copy.state.opened, copy.state.percent);
                if key(self) == key(other) { !first } else { key(self) < key(other) }
            }
        }
    }
}

/// How a book is from now on. `first` is for one of the two readers, which has its way where nothing else decides.
pub fn join_book(mine: &Copy, theirs: &Copy, first: bool, new: bool) -> (BookState, bool) {
    let mut state = mine.state.clone();
    if mine.follows(theirs, first) {
        let other = &theirs.state;
        state = BookState {
            seconds_per_page: if state.turns_seen > 0 { state.seconds_per_page } else { other.seconds_per_page },
            turns_seen: state.turns_seen,
            slow: state.slow,
            highlights: state.highlights,
            bookmarks: state.bookmarks,
            paged: state.paged,
            ..other.clone()
        };
    }
    if new {
        // Nobody knows yet which of them was first.
        state.finished = mine.state.finished || theirs.state.finished;
    }
    state.join_paged(&theirs.state.paged);
    let is_gone = |what: String| mine.gone.contains(&what) || theirs.gone.contains(&what);
    for highlight in &theirs.state.highlights {
        match state.highlights.iter_mut().find(|known| (&known.start, &known.end) == (&highlight.start, &highlight.end)) {
            Some(known) if known.note != highlight.note => {
                // Either one is newer, or someone wrote on both.
                if is_gone(mark(known)) || known.note.is_empty() {
                    *known = highlight.clone();
                } else if !is_gone(mark(highlight)) && !highlight.note.is_empty() {
                    let (one, two) = if first { (&known.note, &highlight.note) } else { (&highlight.note, &known.note) };
                    known.note = format!("{one}\n{two}");
                }
            }
            Some(_) => {}
            None => state.highlights.push(highlight.clone()),
        }
    }
    for bookmark in &theirs.state.bookmarks {
        if !state.bookmarks.iter().any(|known| known.place == bookmark.place) {
            state.bookmarks.push(bookmark.clone());
        }
    }
    state.highlights.retain(|highlight: &Highlight| !is_gone(mark(highlight)));
    state.bookmarks.retain(|bookmark| !is_gone(mark(bookmark)));
    let details = match (mine.changed_details, theirs.changed_details) {
        (true, false) => false,
        (false, true) => true,
        _ => !first && theirs.details != Details::default(),
    };
    (state, details && mine.details != theirs.details)
}

/// The same for another format of the book, where a place means nothing and only how far someone is counts.
pub fn follow_format(mine: &Copy, theirs: &Copy, first: bool) -> Option<BookState> {
    let other = &theirs.state;
    if theirs.key.is_empty() || mine.key != theirs.key || !mine.follows(theirs, first) || (mine.state.percent, mine.state.finished) == (other.percent, other.finished) {
        return None;
    }
    let left = (other.percent > 0).then_some(Left { share: other.percent as f32 / 100.0, link: None, position: None });
    Some(BookState { place: None, left, percent: other.percent, finished: other.finished, opened: other.opened, parts: other.parts, asked: other.asked, ..mine.state.clone() })
}

/// What is missing here, without what was here and is not wanted any more.
pub fn missing<'a>(mine: &[Copy], theirs: &'a [Copy], had: &BTreeSet<String>) -> Vec<&'a Copy> {
    let here = |other: &Copy| mine.iter().any(|copy| copy.id == other.id || !copy.key.is_empty() && copy.key == other.key);
    let mut seen = BTreeSet::new();
    theirs.iter().filter(|other| !here(other) && !had.contains(&other.id) && seen.insert(&other.id)).collect()
}

/// The settings with these names, as they would be written down.
pub fn pick(settings: &Settings, names: &[&str]) -> Map<String, Value> {
    let Ok(Value::Object(all)) = serde_json::to_value(settings) else { return Map::new() };
    all.into_iter().filter(|(name, _)| names.contains(&name.as_str())).collect()
}

/// Which of them have changed since the last time, or if there was none, are not as they come.
pub fn touched(now: &Map<String, Value>, last: &Map<String, Value>) -> Vec<String> {
    let mut fresh = pick(&Settings { marks: Some(false), ..Settings::default() }, &[&READING[..], &SIGN_INS].concat());
    fresh.insert(ACCOUNT.into(), Value::Null);
    now.iter().filter(|(name, value)| last.get(*name).or_else(|| fresh.get(*name)) != Some(value)).map(|(name, _)| name.clone()).collect()
}

/// What changes here. Two sets that someone chose before they were ever in step both stay.
pub fn join_settings(mine: &Manifest, theirs: &Manifest, first: bool) -> Map<String, Value> {
    let follows = |name: &String| match (mine.touched.contains(name), theirs.touched.contains(name)) {
        (false, true) => true,
        (true, true) => !first && !mine.new && !theirs.new,
        _ => false,
    };
    theirs.settings.iter().filter(|(name, value)| mine.settings.get(*name).is_some_and(|own| own != *value) && follows(name)).map(|(name, value)| (name.clone(), value.clone())).collect()
}

#[cfg(test)]
mod tests {
    use kuiwi_ui::state::Bookmark;

    use super::*;

    fn highlight(at: &str, note: &str) -> Highlight {
        Highlight { start: at.into(), end: at.into(), text: at.into(), note: note.into(), at: 1 }
    }

    fn copy(opened: u64, percent: usize, highlights: &[Highlight]) -> Copy {
        let state = BookState { opened, percent, place: Some(format!("at {percent}")), highlights: highlights.to_vec(), ..BookState::default() };
        let mut copy = Copy { id: "x".into(), state, ..Copy::default() };
        copy.since(None);
        copy
    }

    /// Joins them on both readers, which have to come to the same.
    fn both(a: &Copy, b: &Copy, new: bool) -> BookState {
        let (one, _) = join_book(a, b, true, new);
        let (mut two, _) = join_book(b, a, false, new);
        two.highlights.sort_by(|a, b| a.start.cmp(&b.start));
        let mut sorted = one.clone();
        sorted.highlights.sort_by(|a, b| a.start.cmp(&b.start));
        assert_eq!(sorted, two);
        sorted
    }

    #[test]
    fn the_later_place_counts_and_highlights_add_up() {
        let mut later = copy(20, 30, &[highlight("b", "")]);
        later.state.bookmarks.push(Bookmark { place: "p".into(), text: String::new(), at: 2 });
        later.state.paged = vec![(0.2, 0.5)];
        let mut earlier = copy(10, 60, &[highlight("a", "mine")]);
        (earlier.state.finished, earlier.state.paged) = (true, vec![(0.0, 0.3), (0.8, 0.9)]);
        let state = both(&earlier, &later, true);
        assert_eq!((state.percent, state.finished, state.highlights.len(), state.bookmarks.len()), (30, true, 2, 1));
        assert_eq!(state.paged, [(0.0, 0.5), (0.8, 0.9)]);
    }

    #[test]
    fn what_was_deleted_or_started_over_stays_so() {
        let before = copy(20, 90, &[highlight("a", ""), highlight("b", ""), highlight("c", "")]);
        let last = Before::of(&before.state, &before.details);
        let since = |state: BookState| {
            let mut copy = Copy { state, ..before.clone() };
            copy.since(Some(&last));
            copy
        };
        // Here it starts over and a highlight goes. There, another one gets a note.
        let mut a = BookState { opened: 0, percent: 0, place: None, ..before.state.clone() };
        a.highlights.remove(0);
        let mut b = before.state.clone();
        b.highlights[1].note = "new".into();
        let state = both(&since(a), &since(b), false);
        assert_eq!((state.percent, state.place.clone()), (0, None));
        assert_eq!(state.highlights, [highlight("b", "new"), highlight("c", "")]);
        assert_eq!(both(&since(before.state.clone()), &since(before.state.clone()), false), before.state);
    }

    #[test]
    fn other_formats_are_not_copied_and_only_share_how_far_someone_is() {
        let named = |id: &str, key: &str, copy: Copy| Copy { id: id.into(), key: key.into(), ..copy };
        let (mine, theirs) = (named("1", "egg", copy(10, 5, &[])), named("2", "egg", copy(20, 40, &[])));
        let other = named("3", "", Copy::default());
        let had = BTreeSet::from(["4".to_string()]);
        let all = [theirs.clone(), other.clone(), other, named("4", "gone", Copy::default())];
        assert_eq!(missing(std::slice::from_ref(&mine), &all, &had).iter().map(|copy| copy.id.as_str()).collect::<Vec<_>>(), ["3"]);
        let state = follow_format(&mine, &theirs, true).unwrap();
        assert_eq!((state.percent, state.place, state.left.unwrap().share), (40, None, 0.4));
        assert!(follow_format(&theirs, &mine, false).is_none());
    }

    #[test]
    fn settings_follow_a_change_but_nothing_chosen_is_lost_the_first_time() {
        let say = |settings: &Settings, last: &Map<String, Value>| {
            let now = pick(settings, &[&READING[..], &SIGN_INS].concat());
            Manifest { touched: touched(&now, last), settings: now, new: last.is_empty(), ..Manifest::default() }
        };
        let none = Map::new();
        let plain = Settings { marks: Some(false), ..Settings::default() };
        let mut a = plain.clone();
        (a.look.size, a.cloud.drive.name) = (7, "ann".into());
        let mut b = plain.clone();
        (b.look.size, b.clock) = (2, true);
        let names = |a: &Manifest, b: &Manifest, first| join_settings(a, b, first).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        let (one, two) = (say(&a, &none), say(&b, &none));
        assert_eq!((names(&one, &two, true), names(&two, &one, false)), (vec!["clock".into()], vec!["cloud".into()]));
        // From now on, a change to one goes to the other.
        let mut changed = b.clone();
        changed.look.size = 4;
        let (one, two) = (say(&a, &one.settings), say(&changed, &two.settings));
        assert_eq!((names(&one, &two, true), names(&two, &one, false)), (vec!["look".into()], vec![]));
    }
}
