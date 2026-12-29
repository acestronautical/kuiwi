//! Looks words up in a file made by `tools/dictionary/build.py`, which describes its layout. Only the first word of each
//! block is kept in memory, and a lookup reads one block.

use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};

use anyhow::{Context, Result, bail};

const MAGIC: &[u8] = b"KUIWIDICT1\n";
/// Larger than any block the builder makes. A damaged file should not use up the memory.
const LARGEST: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// Noun, verb and so on, with how the word is said when that is known.
    Part { name: String, said: String },
    Definition(String),
    Example(String),
    /// Words with the same meaning.
    Similar(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub word: String,
    pub lines: Vec<Line>,
}

struct Block {
    offset: u64,
    packed: usize,
    full: usize,
    first: String,
}

pub struct Dictionary {
    file: File,
    blocks: Vec<Block>,
}

struct Record {
    word: String,
    body: String,
}

/// How words are compared: without capitals, and with plain apostrophes.
fn key(word: &str) -> String {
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

fn parse(record: &Record) -> Entry {
    let mut lines: Vec<Line> = Vec::new();
    for line in record.body.split('|') {
        let Some(kind) = line.chars().next() else { continue };
        let text = line[kind.len_utf8()..].to_string();
        match kind {
            '#' => lines.push(Line::Part { name: text, said: String::new() }),
            '/' => {
                if let Some(Line::Part { said, .. }) = lines.last_mut() {
                    *said = text;
                }
            }
            '-' => lines.push(Line::Definition(text)),
            '>' => lines.push(Line::Example(text)),
            '=' => lines.push(Line::Similar(text)),
            _ => {}
        }
    }
    Entry { word: record.word.clone(), lines }
}

fn number(reader: &mut impl Read) -> Result<u32> {
    let mut bytes = [0; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

impl Dictionary {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        let length = file.metadata()?.len();
        let mut reader = BufReader::new(&file);
        let mut magic = [0; MAGIC.len()];
        reader.read_exact(&mut magic)?;
        if magic != MAGIC {
            bail!("{} is not a Kuiwi dictionary", path.display());
        }
        let mut blocks = Vec::new();
        for _ in 0..number(&mut reader)? {
            let (offset, packed, full) = (number(&mut reader)?, number(&mut reader)?, number(&mut reader)?);
            let mut size = [0; 2];
            reader.read_exact(&mut size)?;
            let mut first = vec![0; u16::from_le_bytes(size).into()];
            reader.read_exact(&mut first)?;
            blocks.push(Block { offset: offset.into(), packed: packed as usize, full: full as usize, first: String::from_utf8(first)? });
        }
        let start = reader.stream_position()?;
        for block in &mut blocks {
            block.offset += start;
            if block.full > LARGEST || block.offset + block.packed as u64 > length {
                bail!("{} is damaged", path.display());
            }
        }
        Ok(Self { file, blocks })
    }

    /// Everything listed under exactly this key.
    fn records(&self, key: &str) -> Result<Vec<Record>> {
        let after = self.blocks.partition_point(|block| block.first.as_str() <= key);
        let Some(block) = after.checked_sub(1).map(|index| &self.blocks[index]) else {
            return Ok(Vec::new());
        };
        let mut packed = vec![0; block.packed];
        let mut file = &self.file;
        file.seek(SeekFrom::Start(block.offset))?;
        file.read_exact(&mut packed)?;
        let mut text = String::with_capacity(block.full);
        flate2::read::ZlibDecoder::new(&packed[..]).take(block.full as u64).read_to_string(&mut text)?;
        let found = text.lines().filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let (this, word, body) = (parts.next()?, parts.next()?, parts.next()?);
            (this == key).then(|| Record { word: word.into(), body: body.into() })
        });
        Ok(found.collect())
    }

    /// The entries listed under a key, following each form to the word it is a form of.
    fn entries(&self, key_wanted: &str, asked: &str) -> Result<Vec<Entry>> {
        let mut records = self.records(key_wanted)?;
        // "March" the month or "march" the walk, as it was written.
        records.sort_by_key(|record| (record.body.starts_with('@'), record.word != asked));
        let mut found: Vec<Entry> = Vec::new();
        for record in records {
            if let Some(target) = record.body.strip_prefix('@') {
                let whole = self.records(&key(target))?;
                found.extend(whole.iter().filter(|other| other.word == target && !other.body.starts_with('@')).map(parse));
            } else {
                found.push(parse(&record));
            }
        }
        Ok(found)
    }

    /// Looks a word up as it stands in a book: with capitals, punctuation or an ending.
    pub fn look_up(&self, text: &str) -> Result<Vec<Entry>> {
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
            let found = self.entries(&word, asked)?;
            if !found.is_empty() {
                return Ok(found);
            }
            seen.push(word);
        }
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Dictionary, Line};

    fn dictionary() -> Dictionary {
        Dictionary::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/dictionary/english.dict")).unwrap()
    }

    #[test]
    fn words_are_found_as_books_write_them() {
        let dictionary = dictionary();
        for (written, listed) in [
            ("“Welcome,", "welcome"),
            ("curtsied", "curtsy"),
            ("went", "go"),
            ("Rabbit’s", "rabbit"),
            ("stopped", "stop"),
            ("antipathies", "antipathy"),
            ("whom", "whom"),
            ("upon", "upon"),
            ("meetings", "meeting"),
            ("looking-glass", "looking glass"),
            ("happiest", "happy"),
        ] {
            let found = dictionary.look_up(written).unwrap();
            let words: Vec<String> = found.iter().map(|entry| entry.word.to_lowercase().replace('-', " ")).collect();
            assert!(words.iter().any(|word| word == listed), "{written}: {words:?}");
        }
        assert!(dictionary.look_up("zzyzxq").unwrap().is_empty());
        assert!(dictionary.look_up("—").unwrap().is_empty());
    }

    #[test]
    fn what_was_meant_comes_first() {
        let dictionary = dictionary();
        let first = |word: &str| dictionary.look_up(word).unwrap()[0].clone();
        assert!(matches!(&first("he").lines[0], Line::Part { name, .. } if name == "pronoun"), "not helium");
        assert_eq!(first("march").word, "march");
        assert_eq!(first("March").word, "March");
        assert!(first("welcome").lines.iter().any(|line| matches!(line, Line::Definition(_))));
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let path = std::env::temp_dir().join(format!("kuiwi-dict-{}", std::process::id()));
        std::fs::write(&path, b"KUIWIDICT1\n\xff\xff\xff\xff").unwrap();
        assert!(Dictionary::open(&path).is_err());
        std::fs::remove_file(&path).unwrap();
    }
}
