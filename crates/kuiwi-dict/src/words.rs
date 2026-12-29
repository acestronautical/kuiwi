//! Finds the word a dictionary would list for one in a book.

use anyhow::Result;

use crate::Entry;

/// How words are compared: without capitals, and with plain apostrophes.
pub fn key(word: &str) -> String {
    word.replace('’', "'").to_lowercase()
}

/// What a word might be a form of, for those the dictionary does not list.
fn stems(word: &str) -> Vec<String> {
    // An ending to take off, and what may take its place.
    const ENDINGS: [(&str, &[&str]); 14] = [
        ("'s", &[""]),
        ("s'", &["s", ""]),
        ("ies", &["y", "ie"]),
        ("es", &["", "e"]),
        ("s", &[""]),
        ("ied", &["y"]),
        ("ed", &["", "e"]),
        ("ing", &["", "e"]),
        ("in'", &["ing"]),
        ("ier", &["y"]),
        ("iest", &["y"]),
        ("er", &["", "e"]),
        ("est", &["", "e"]),
        ("ly", &["", "le"]),
    ];
    let mut found = Vec::new();
    for (ending, instead) in ENDINGS {
        let Some(stem) = word.strip_suffix(ending).filter(|stem| stem.chars().count() >= 2) else {
            continue;
        };
        found.extend(instead.iter().map(|instead| format!("{stem}{instead}")));
        // "stopped" and "running" doubled their last letter.
        let mut last = stem.chars().rev();
        if let (Some(a), Some(b)) = (last.next(), last.next())
            && a == b
            && ending.starts_with(['e', 'i'])
        {
            found.push(stem[..stem.len() - a.len_utf8()].to_string());
        }
    }
    found
}

/// Looks a word up as it stands in a book: with capitals, punctuation or an ending.
/// `entries` gives those listed under a key, and is told how the word was written.
pub fn find(text: &str, entries: impl Fn(&str, &str) -> Result<Vec<Entry>>) -> Result<Vec<Entry>> {
    let asked = text.replace('’', "'");
    let asked = asked.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
    let whole = key(asked);
    // An apostrophe can be part of a word, as in "'tis", or only a quotation mark.
    let bare = whole.trim_matches('\'').to_string();
    if bare.is_empty() {
        return Ok(Vec::new());
    }
    let mut tries = vec![whole.clone(), bare.clone()];
    for word in [&whole, &bare] {
        let first = stems(word);
        // Twice, for words such as "meetings".
        let second: Vec<String> = first.iter().take(4).flat_map(|word| stems(word)).collect();
        tries.extend(first);
        tries.extend(second);
    }
    if bare.contains('-') {
        tries.extend([bare.replace('-', " "), bare.replace('-', "")]);
    }
    let mut seen: Vec<String> = Vec::new();
    for word in tries {
        if seen.contains(&word) {
            continue;
        }
        let found = entries(&word, asked)?;
        if !found.is_empty() {
            return Ok(found);
        }
        seen.push(word);
    }
    Ok(Vec::new())
}
