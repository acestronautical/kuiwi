//! Breaking words at the end of a line. Added for Kuiwi.
//!
//! Line breaks inside words are offered to Parley as extra opportunities, so the text itself never gets hyphens or soft
//! hyphens, and offsets into it mean the same with hyphenation on or off. Whoever paints the lines draws the hyphens,
//! asking [`is_break`] where they go.

use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

use hypher::Lang;
use parley::LineBreakContext;

/// The language's two letters, or 0 for no hyphenation. One book is open at a time.
static LANGUAGE: AtomicU16 = AtomicU16::new(0);

/// Shorter words stay whole, and so do short pieces.
const SHORTEST_WORD: usize = 7;
const SHORTEST_PIECE: usize = 3;
/// Bytes in the shortest paragraph that is hyphenated. Shorter ones are mostly headings.
const SHORTEST_TEXT: usize = 120;

const SOFT_HYPHEN: char = '\u{AD}';

/// Sets the language for paragraphs laid out from now on, as in "en" or "en-GB". Returns whether its rules are known.
pub fn set_hyphenation(language: Option<&str>) -> bool {
    let code = language.and_then(|language| {
        let code: [u8; 2] = language.get(..2)?.to_ascii_lowercase().into_bytes().try_into().ok()?;
        let whole = language[2..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        (whole && Lang::from_iso(code).is_some()).then_some(code)
    });
    LANGUAGE.store(code.map_or(0, u16::from_be_bytes), Ordering::Relaxed);
    code.is_some()
}

fn language() -> Option<Lang> {
    match LANGUAGE.load(Ordering::Relaxed) {
        0 => None,
        code => Lang::from_iso(code.to_be_bytes()),
    }
}

/// Where a word may be broken, as byte offsets inside it.
fn word_breaks(word: &str, language: Lang) -> impl Iterator<Item = usize> + '_ {
    let length = word.chars().count();
    // Not for initials and other words in capitals.
    let fits = length >= SHORTEST_WORD && !word.chars().skip(1).any(char::is_uppercase);
    let mut at = 0;
    let pieces = fits.then(|| hypher::hyphenate(word, language)).into_iter().flatten();
    pieces
        .map(move |piece| {
            at += piece.len();
            at
        })
        .filter(move |at| {
            let before = word[..*at].chars().count();
            before >= SHORTEST_PIECE && length - before >= SHORTEST_PIECE
        })
}

/// The word around an offset, when it can be broken at all.
fn word_at(text: &str, offset: usize) -> Option<(usize, &str)> {
    let start = text[..offset].char_indices().rev().take_while(|(_, c)| c.is_alphabetic()).last()?.0;
    let end = offset + text[offset..].find(|c: char| !c.is_alphabetic()).unwrap_or(text.len() - offset);
    // A word that has a hyphen of its own is broken there.
    let hyphen = |c: Option<char>| matches!(c, Some('-' | '\u{2010}' | '\u{2011}' | SOFT_HYPHEN));
    let joined = hyphen(text[..start].chars().next_back()) || hyphen(text[end..].chars().next());
    (offset < end && !joined).then_some((start, &text[start..end]))
}

/// Whether a line that ends at this offset ends with a broken word, and so needs a hyphen.
pub fn is_break(text: &str, offset: usize) -> bool {
    if offset == 0 || offset >= text.len() || !text.is_char_boundary(offset) {
        return false;
    }
    if text[..offset].ends_with(SOFT_HYPHEN) {
        return text[offset..].starts_with(char::is_alphabetic);
    }
    let Some(language) = language() else {
        return false;
    };
    word_at(text, offset).is_some_and(|(start, word)| word_breaks(word, language).any(|at| start + at == offset))
}

/// Answers Parley's questions about each pair of letters, which come in the order of the text.
pub(crate) struct Breaks {
    letters: Vec<char>,
    /// Indexes of the letters a new line may start with.
    starts: Vec<usize>,
    at: AtomicUsize,
}

impl Breaks {
    /// Nothing when there is no need to ask.
    pub(crate) fn find(text: &str) -> Option<Self> {
        let language = language()?;
        if text.len() < SHORTEST_TEXT {
            return None;
        }
        let mut starts = Vec::new();
        let (mut offset, mut index) = (0, 0);
        for word in text.split_inclusive(|c: char| !c.is_alphabetic()) {
            let letters = word.trim_end_matches(|c: char| !c.is_alphabetic());
            if letters.len() >= SHORTEST_WORD && word_at(text, offset + letters.chars().next().map_or(0, char::len_utf8)).is_some() {
                starts.extend(word_breaks(letters, language).map(|at| index + letters[..at].chars().count()));
            }
            offset += word.len();
            index += word.chars().count();
        }
        (!starts.is_empty()).then(|| Self { letters: text.chars().collect(), starts, at: AtomicUsize::new(0) })
    }

    pub(crate) fn decide(&self, pair: LineBreakContext) -> Option<bool> {
        // Pairs around a forced line break are never asked about, so some may have to be passed over.
        let from = self.at.load(Ordering::Relaxed);
        let found = self.letters.get(from..)?.windows(2).position(|two| two[0] == pair.before && two[1] == pair.after);
        let next = found.map_or(self.letters.len(), |found| from + found + 1);
        self.at.store(next, Ordering::Relaxed);
        self.starts.binary_search(&next).is_ok().then_some(true)
    }
}

#[cfg(test)]
mod tests {
    use hypher::Lang;

    use super::{is_break, set_hyphenation, word_breaks};

    fn split(word: &str, language: Lang) -> Vec<&str> {
        let breaks: Vec<usize> = word_breaks(word, language).collect();
        breaks.iter().map(|at| &word[..*at]).collect()
    }

    #[test]
    fn long_words_break_where_dictionaries_break_them() {
        assert_eq!(split("extraordinary", Lang::English), ["extra", "extraor", "extraordi"]);
        assert!(split("rabbit", Lang::English).is_empty(), "too short to be worth it");
        assert!(split("WONDERLAND", Lang::English).is_empty());
        assert!(!split("Versicherung", Lang::German).is_empty());
    }

    #[test]
    fn hyphens_go_only_where_a_word_was_broken() {
        assert!(set_hyphenation(Some("en-GB")));
        let text = "an extraordinary well-established day";
        let at = text.find("ordinary").unwrap();
        assert!(is_break(text, at) || is_break(text, at + 2));
        assert!(!is_break(text, 3) && !is_break(text, 5) && !is_break(text, text.len()));
        assert!(!(text.find("established").unwrap() + 1..text.find(" day").unwrap()).any(|at| is_break(text, at)));
        assert!(is_break("soft\u{AD}ly", 6));
        assert!(!set_hyphenation(Some("xx")) && !set_hyphenation(Some("english")) && !set_hyphenation(None));
        assert!(!is_break(text, at));
    }
}
