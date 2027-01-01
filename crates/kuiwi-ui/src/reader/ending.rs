//! Where the book itself ends, and what publishers put after it begins.

use kuiwi_book::Chapter;

/// How what comes after the end is called, as it begins.
const AFTER: [&str; 75] = [
    "about the", "about author", "also by", "also available", "other books", "other titles", "other works", "more from", "more by", "more books",
    "books by", "novels by", "works by", "by the same", "by this author", "acknowledg", "author's note", "authors note", "note from the author",
    "a note from", "a note on", "afterword", "copyright", "credits", "colophon", "newsletter", "mailing list", "sign up", "thank you", "thanks for",
    "excerpt", "an excerpt", "preview", "a preview", "sneak peek", "a sneak peek", "teaser", "read on", "coming soon", "discussion questions",
    "reading group", "a reading group", "reader's guide", "book club", "questions for", "glossary", "appendix", "appendices", "index", "bibliography",
    "selected bibliography", "notes", "endnotes", "footnotes", "sources", "references", "further reading", "back cover", "back ad", "advert",
    "meet the author", "an interview", "landmarks", "table of contents", "contents", "back matter", "leave a review", "permissions", "praise for",
    "extras", "patreon", "follow the author", "follow me", "join the", "join my",
];
/// Those with chapters of another book behind them.
const ANOTHER: [&str; 10] = ["excerpt", "an excerpt", "preview", "a preview", "sneak peek", "a sneak peek", "teaser", "read on", "extras", "back matter"];

fn plain(title: &str) -> String {
    title.to_lowercase().replace('’', "'").trim_start_matches(|c: char| !c.is_alphabetic()).into()
}

/// The page where that begins, in a book of so many pages. Nothing if the names of its chapters do not say.
pub fn ending(chapters: &[Chapter], pages: usize) -> Option<usize> {
    let mut known: Vec<(usize, String)> = chapters.iter().filter_map(|chapter| Some((chapter.page?, plain(&chapter.title)))).collect();
    known.sort_by_key(|(page, _)| *page);
    let is_late = |page: usize| page * 5 > pages * 4;
    let starts = |title: &str, with: &[&str]| with.iter().any(|start| title.starts_with(start));
    // Some stories have excerpts and notes of their own all along.
    let is_new = |title: &str| !known.iter().any(|(page, earlier)| !is_late(*page) && ANOTHER.iter().any(|start| title.starts_with(start) && earlier.starts_with(start)));
    let another = known.iter().position(|(page, title)| is_late(*page) && starts(title, &ANOTHER) && is_new(title)).unwrap_or(known.len());
    let mut first = another;
    while let Some((page, title)) = first.checked_sub(1).map(|n| &known[n])
        && is_late(*page)
        && starts(title, &AFTER)
        && is_new(title)
    {
        first -= 1;
    }
    known.get(first).map(|(page, _)| *page)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(titles: &[(&str, usize)]) -> Option<usize> {
        let chapters: Vec<_> = titles.iter().map(|(title, page)| Chapter { title: (*title).into(), depth: 0, page: Some(*page) }).collect();
        ending(&chapters, 100)
    }

    #[test]
    fn a_book_ends_before_what_publishers_add() {
        assert_eq!(of(&[("Copyright", 1), ("Chapter 1", 3), ("Epilogue", 90), ("Acknowledgments", 95), ("About the Author", 97)]), Some(95));
        assert_eq!(of(&[("One", 1), ("Two", 50), ("An Excerpt from Book Two", 92), ("Chapter 1", 93), ("Chapter 2", 97)]), Some(92));
        assert_eq!(of(&[("One", 1), ("Author’s Note", 90), ("Preview: Next", 92), ("1", 93), ("Also by", 99)]), Some(90));
        assert_eq!(of(&[("One", 1), ("Two", 50), ("Epilogue", 95)]), None);
        assert_eq!(of(&[("Notes", 2), ("One", 3)]), None, "those at the beginning are something else");
    }

    #[test]
    fn excerpts_within_a_story_are_part_of_it() {
        assert_eq!(of(&[("Excerpt from A Past", 20), ("One", 30), ("Excerpt from A Past", 85), ("Two", 88)]), None);
        assert_eq!(of(&[("Excerpt from A Past", 20), ("Excerpt from A Past", 85), ("Two", 88), ("Afterword", 97)]), Some(97));
        assert_eq!(of(&[("One", 1), ("Notes", 85), ("Two", 90)]), None, "the story goes on after it");
    }
}
