//! Which books belong together, although what they say about themselves may not agree: a series can be spelled in several ways, or only be
//! named in the title.

use std::collections::HashMap;

use crate::BookInfo;

/// A number in a series, in hundredths, as some come between two others. 0 is none.
pub type Number = u32;

pub fn show_number(number: Number) -> String {
    let (whole, part) = (number / 100, number % 100);
    match (part, part % 10) {
        (0, _) => whole.to_string(),
        (_, 0) => format!("{whole}.{}", part / 10),
        _ => format!("{whole}.{part:02}"),
    }
}

/// From a number as books give it, such as "3", "3.0" or "2.5".
pub fn read_number(text: &str) -> Number {
    text.trim().parse::<f32>().ok().filter(|number| (0.0..10_000.0).contains(number)).map_or(0, |number| (number * 100.0).round() as Number)
}

/// Letters without what is above or below them, for the languages Kuiwi's readers use most.
fn plain(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' => 's',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

fn words(text: &str) -> Vec<String> {
    let text: String = text.to_lowercase().chars().filter(|c| !matches!(c, '\'' | '’' | '‘')).map(plain).collect();
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect()
}

/// The words of a series' name that tell it from others.
fn key(name: &str) -> String {
    let all = words(name);
    let telling: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|word| !matches!(*word, "the" | "a" | "an" | "series" | "saga" | "trilogy" | "cycle" | "chronicles" | "novel" | "novels" | "book" | "books"))
        .collect();
    if telling.is_empty() { all.join(" ") } else { telling.join(" ") }
}

/// How many letters have to change to get from one to the other.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (n, from) in a.chars().enumerate() {
        let mut before = std::mem::replace(&mut row[0], n + 1);
        for (m, to) in b.iter().enumerate() {
            let here = (before + usize::from(from != *to)).min(row[m] + 1).min(row[m + 1] + 1);
            before = std::mem::replace(&mut row[m + 1], here);
        }
    }
    row[b.len()]
}

/// Whether two names may be the same one, spelled differently. Short ones have to be the same.
fn alike(a: &str, b: &str) -> bool {
    if a == b {
        return !a.is_empty();
    }
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    // As in "Stormlight" and "Stormlight Archive".
    let begins = short.len() >= 5 && short.len() * 2 >= long.len() && long.strip_prefix(short).is_some_and(|rest| rest.starts_with(' '));
    begins || short.len() >= 6 && distance(a, b) * 100 <= long.len() * 15
}

/// The number that a word stands for. Roman ones and words only after something like "Book", as in `after`.
fn number(word: &str, after: bool) -> Option<Number> {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    if word.starts_with(|c: char| c.is_ascii_digit()) {
        // Longer ones are years.
        let whole = word.split('.').next().unwrap_or("");
        return (whole.len() <= 3).then(|| read_number(word)).filter(|number| *number > 0);
    }
    if !after {
        return None;
    }
    const WORDS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    const ROMAN: [&str; 12] = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii"];
    let word = word.to_lowercase();
    [WORDS, ROMAN].iter().find_map(|list| list.iter().position(|known| *known == word)).map(|at| (at as Number + 1) * 100)
}

fn is_marker(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    matches!(word.as_str(), "book" | "vol" | "volume" | "part" | "no" | "number" | "episode")
}

/// The name and the number in one part of a title, such as "Cradle 03", "Cradle #3", "Book 3 of Cradle" or "Book 3".
fn numbered(part: &str) -> Option<(String, Number)> {
    let all: Vec<&str> = part.split_whitespace().collect();
    if all.len() >= 2 && is_marker(all[0]) {
        let found = number(all[1], true)?;
        let rest = &all[2..];
        let rest = if rest.first().is_some_and(|word| matches!(word.to_lowercase().as_str(), "of" | "in")) { &rest[1..] } else { rest };
        return Some((rest.join(" "), found));
    }
    let (last, before) = all.split_last()?;
    let marked = before.last().is_some_and(|word| is_marker(word));
    let found = number(last, marked)?;
    let name = if marked { &before[..before.len() - 1] } else { before };
    Some((name.join(" "), found))
}

/// The series that a title seems to name, and the number in it. It can be wrong, as in "Catch 22", so it only counts when another book
/// says the same.
fn from_title(title: &str) -> Option<(String, Number)> {
    let mut parts: Vec<String> = Vec::new();
    let (mut outside, mut inside, mut depth) = (String::new(), String::new(), 0);
    for c in title.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' if depth > 0 => {
                depth -= 1;
                parts.push(std::mem::take(&mut inside));
            }
            _ if depth > 0 => inside.push(c),
            _ => outside.push(c),
        }
    }
    parts.extend(outside.replace(" - ", "\n").replace(" – ", "\n").replace(" — ", "\n").replace([':', ',', ';'], "\n").split('\n').map(str::to_string));
    let parts: Vec<&str> = parts.iter().map(|part| part.trim()).filter(|part| !part.is_empty()).collect();
    let (at, (name, found)) = parts.iter().enumerate().find_map(|(at, part)| Some((at, numbered(part)?)))?;
    let name = name.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    if !name.is_empty() {
        return Some((name, found));
    }
    // Only "Book 3": the name is beside it.
    let beside = at.checked_sub(1).or((parts.len() > 1).then_some(1)).map(|at| parts[at].to_string())?;
    Some((beside, found))
}

/// Everyone who wrote it, each as the words of the name in alphabetical order, so that "Last, First" is the same.
fn authors(text: &str) -> Vec<Vec<String>> {
    let mut names = Vec::new();
    for name in text.replace(" and ", "&").split(['&', ';', '/']) {
        let parts: Vec<&str> = name.split(',').collect();
        // "Pratchett, Terry", but also "Terry Pratchett, Neil Gaiman".
        let several = parts.len() > 2 || parts.len() == 2 && parts.iter().all(|part| part.split_whitespace().count() > 1);
        for name in if several { parts } else { vec![name] } {
            let mut name = words(name);
            name.sort();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

fn same_person(a: &[String], b: &[String]) -> bool {
    // Initials can be together or apart, and stand for a name or be left out.
    let split = |name: &[String]| -> (Vec<String>, Vec<char>) {
        let (long, short): (Vec<String>, Vec<String>) = name.iter().cloned().partition(|word| word.chars().count() > 2);
        (long, short.concat().chars().collect())
    };
    let ((mut long_a, short_a), (mut long_b, short_b)) = (split(a), split(b));
    let equal = |a: &str, b: &str| a == b || a.len() >= 6 && distance(a, b) <= 1;
    long_a.retain(|word| match long_b.iter().position(|other| equal(word, other)) {
        Some(at) => {
            long_b.remove(at);
            false
        }
        None => true,
    });
    let shared = a.iter().any(|word| word.chars().count() > 2 && b.iter().any(|other| equal(word, other)));
    let stands = |rest: &[String], initials: &[char]| rest.iter().all(|word| word.chars().next().is_some_and(|first| initials.contains(&first)));
    let initials = short_a.is_empty() || short_b.is_empty() || short_a.iter().any(|letter| short_b.contains(letter));
    shared && stands(&long_a, &short_b) && stands(&long_b, &short_a) && initials
}

/// Nothing if either does not say.
fn same_author(a: &[Vec<String>], b: &[Vec<String>]) -> Option<bool> {
    (!a.is_empty() && !b.is_empty()).then(|| a.iter().any(|a| b.iter().any(|b| same_person(a, b))))
}

/// How much two titles have in common, up to 1.
fn title_likeness(a: &[String], b: &[String]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.iter().filter(|word| b.contains(word)).count() as f32;
    let both = 2.0 * shared / (a.len() + b.len()) as f32;
    // Series often begin the same, as in "Guild Mage: Apprentice".
    let same = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    if same >= 2 { both.max(0.8) } else { both }
}

/// What a book says about where it belongs, ready to be compared.
struct About {
    /// The series it names itself, or an empty text.
    own: String,
    guessed: String,
    number: Number,
    authors: Vec<Vec<String>>,
    /// The words of the title that say something, for how much two have in common.
    title: Vec<String>,
    /// All of it, as series are compared.
    whole: String,
}

impl About {
    fn new(book: &BookInfo) -> Self {
        let guess = from_title(&book.title);
        let title = words(&book.title)
            .into_iter()
            .filter(|word| !matches!(word.as_str(), "the" | "a" | "an" | "of" | "and" | "in" | "to" | "book" | "novel" | "volume" | "part") && word.parse::<u32>().is_err())
            .collect();
        Self {
            own: key(&book.series),
            number: if book.number > 0 { book.number } else { guess.as_ref().map_or(0, |(_, number)| *number) },
            guessed: guess.map_or(String::new(), |(name, _)| key(&name)),
            authors: authors(&book.author),
            title,
            whole: format!(" {} ", key(&book.title)),
        }
    }

    /// Whether the title has the name of this series in it.
    fn names(&self, series: &str) -> bool {
        (series.contains(' ') || series.len() >= 5) && self.whole.contains(&format!(" {series} "))
    }
}

/// How closely another book belongs to this one: the higher, the closer. The second number orders those that are as close.
fn closeness(book: &About, other: &About) -> (u8, u32) {
    let author = same_author(&book.authors, &other.authors);
    let series = alike(&book.own, &other.own);
    let named = || {
        let each = [(book, other), (other, book)];
        alike(&book.guessed, &other.guessed)
            || each.iter().any(|(a, b)| !a.own.is_empty() && (alike(&a.own, &b.guessed) || b.names(&a.own)))
            || each.iter().any(|(a, b)| !a.guessed.is_empty() && b.names(&a.guessed))
    };
    let title = title_likeness(&book.title, &other.title);
    let score = (title * 1000.0) as u32;
    match author {
        _ if series => (4, 0),
        Some(true) | None if named() => (4, 0),
        Some(true) if title >= 0.34 => (3, score),
        Some(true) => (2, score),
        _ if title >= 0.75 || named() => (1, score),
        _ => (0, 0),
    }
}

/// Every book, from those that belong to this one to those that have nothing to do with it. Books of its series are in the order to
/// read them.
pub fn related(books: &[BookInfo], to: usize) -> Vec<usize> {
    let all: Vec<About> = books.iter().map(About::new).collect();
    let mut order: Vec<(usize, u8, u32)> = all
        .iter()
        .enumerate()
        .map(|(index, about)| {
            let (close, score) = if index == to { (4, 0) } else { closeness(&all[to], about) };
            (index, close, score)
        })
        .collect();
    order.sort_by_key(|(index, close, score)| {
        let number = match all[*index].number {
            // Without a number, the book itself comes first, and others after those that have one.
            0 if *index == to => 0,
            0 => Number::MAX,
            number => number,
        };
        (u8::MAX - close, u32::MAX - score, if *close == 4 { number } else { 0 }, books[*index].title.to_lowercase())
    });
    order.into_iter().map(|(index, ..)| index).collect()
}

/// The series of each book, by a name that is the same for all in it, with its number there. One that only a title names counts if
/// another book by the same author is in it too, with another number: "Catch 22" may be here twice.
pub fn series(books: &[BookInfo]) -> Vec<Option<(String, Number)>> {
    struct Group {
        key: String,
        authors: Vec<Vec<String>>,
        members: Vec<usize>,
        /// A book says itself that it is in this series.
        sure: bool,
    }
    let all: Vec<About> = books.iter().map(About::new).collect();
    let mut groups: Vec<Group> = Vec::new();
    let mut exact: HashMap<String, Vec<usize>> = HashMap::new();
    let mut join = |index: usize, key: &str, sure: bool| {
        let about = &all[index];
        let fits = |group: &Group| same_author(&group.authors, &about.authors) != Some(false);
        // A series by several authors says so itself, with the very same name.
        let known = exact.get(key).into_iter().flatten().copied().find(|at| fits(&groups[*at]) || sure && groups[*at].sure);
        let found = known.or_else(|| groups.iter().position(|group| fits(group) && alike(&group.key, key)));
        match found {
            Some(at) => {
                groups[at].members.push(index);
                groups[at].sure |= sure;
            }
            None => {
                exact.entry(key.to_string()).or_default().push(groups.len());
                groups.push(Group { key: key.to_string(), authors: about.authors.clone(), members: vec![index], sure });
            }
        }
    };
    for (index, about) in all.iter().enumerate().filter(|(_, about)| !about.own.is_empty()) {
        join(index, &about.own, true);
    }
    for (index, about) in all.iter().enumerate().filter(|(_, about)| about.own.is_empty() && !about.guessed.is_empty()) {
        join(index, &about.guessed, false);
    }
    // Or the name is somewhere in the title, as in "Dungeon Crawler Carl: An Adventure Book 1".
    let mut placed: Vec<bool> = vec![false; books.len()];
    groups.iter().filter(|group| group.sure).flat_map(|group| &group.members).for_each(|index| placed[*index] = true);
    for (index, about) in all.iter().enumerate().filter(|(index, _)| !placed[*index]) {
        let named = groups.iter_mut().find(|group| group.sure && about.names(&group.key) && same_author(&group.authors, &about.authors) == Some(true));
        if let Some(group) = named {
            group.members.push(index);
        }
    }
    let mut found = vec![None; books.len()];
    for group in groups.into_iter().filter(|group| group.sure || group.members.iter().any(|index| all[*index].number != all[group.members[0]].number)) {
        for index in group.members {
            found[index] = Some((group.key.clone(), all[index].number));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(title: &str, author: &str, series: &str, number: &str) -> BookInfo {
        BookInfo { title: title.into(), author: author.into(), series: series.into(), number: read_number(number), ..BookInfo::default() }
    }

    #[test]
    fn titles_say_which_series_they_are_in() {
        for (title, name, number) in [
            ("Cradle 03 - Blackflame", "Cradle", 300),
            ("Blackflame (Cradle #3)", "Cradle", 300),
            ("Blackflame [Cradle, Book 3]", "Cradle", 300),
            ("The Way of Kings: Book One of The Stormlight Archive", "The Stormlight Archive", 100),
            ("Mistborn: Book III", "Mistborn", 300),
            ("Edgedancer (Stormlight Archive 2.5)", "Stormlight Archive", 250),
            ("Logic Beach: Part I", "Logic Beach", 100),
        ] {
            assert_eq!(from_title(title), Some((name.into(), number)), "{title}");
        }
        for title in ["1984", "Emma", "2001: A Space Odyssey", "Part of Your World", "The Fifth Science"] {
            assert_eq!(from_title(title), None, "{title}");
        }
        assert_eq!(["3", "2.5", "0.25"].map(|number| show_number(read_number(number))), ["3", "2.5", "0.25"]);
    }

    #[test]
    fn people_are_the_same_however_they_are_written() {
        let same = |a: &str, b: &str| same_author(&authors(a), &authors(b));
        for (a, b) in [
            ("J.R.R. Tolkien", "J. R. R. Tolkien"),
            ("Phoenix, Uranium", "Uranium Phoenix"),
            ("Terry Pratchett & Neil Gaiman", "Pratchett, Terry"),
            ("Terry Pratchett, Neil Gaiman", "Neil Gaiman"),
            ("Steven Erikson", "Steven Ericson"),
            ("Ursula K. Le Guin", "Ursula Le Guin"),
            ("John Tolkien", "J. Tolkien"),
        ] {
            assert_eq!(same(a, b), Some(true), "{a}, {b}");
        }
        for (a, b) in [("James Hunter", "James Clavell"), ("Will Wight", "Will Wells"), ("Stephen King", "Owen King")] {
            assert_eq!(same(a, b), Some(false), "{a}, {b}");
        }
        assert_eq!(same("", "Emma"), None);
    }

    #[test]
    fn a_series_is_found_although_its_books_do_not_agree() {
        let books = [
            book("Emma", "Jane Austen", "", ""),
            book("Oathbringer", "Brandon Sanderson", "Stormlight Archive", "3"),
            book("Cat’s Cradle", "Kurt Vonnegut", "", ""),
            book("The Way of Kings (The Stormlight Archive, Book 1)", "Sanderson, Brandon", "", ""),
            book("Elantris", "Brandon Sanderson", "", ""),
            book("Words of Radiance", "Brandon Sanderson", "The Stormlight Archve", "2"),
            book("The Stormlight Archive: An Epic Fantasy Book 4", "Brandon Sanderson", "", ""),
        ];
        let titles: Vec<&str> = related(&books, 1).into_iter().map(|index| books[index].title.as_str()).collect();
        assert_eq!(titles[..2], ["The Way of Kings (The Stormlight Archive, Book 1)", "Words of Radiance"]);
        assert_eq!(titles[2..5], ["Oathbringer", "The Stormlight Archive: An Epic Fantasy Book 4", "Elantris"]);
        let found = series(&books);
        assert!(found[1].as_ref().is_some_and(|(name, _)| [3, 5, 6].iter().all(|other| found[*other].as_ref().is_some_and(|(other, _)| other == name))));
        assert_eq!([0, 2, 4].map(|index| found[index].is_some()), [false; 3]);
    }

    #[test]
    fn a_number_in_a_title_is_not_a_series_by_itself() {
        let books = [book("Catch 22", "Joseph Heller", "", ""), book("Catch 22", "Heller, Joseph", "", ""), book("Carl 1", "Matt Dinniman", "", ""), book("Carl 2", "Matt Dinniman", "", "")];
        let numbers: Vec<_> = series(&books).into_iter().map(|found| found.map(|(_, number)| number)).collect();
        assert_eq!(numbers, [None, None, Some(100), Some(200)]);
    }

    #[test]
    fn titles_that_begin_the_same_come_before_the_rest_of_an_author() {
        let books = [
            book("Guild Mage: Apprentice", "David Niemitz", "", ""),
            book("Another Tale", "David Niemitz", "", ""),
            book("Guild Mage: Journeyman", "David Niemitz", "", ""),
            book("Guild Hall", "Someone Else", "", ""),
        ];
        assert_eq!(related(&books, 0), [0, 2, 1, 3]);
    }
}
