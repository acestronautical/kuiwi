//! Reads a file made by `tools/dictionary/build.py`, which describes its layout. Only the first word of each
//! block is kept in memory, and a lookup reads one block.

use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};

use anyhow::{Context, Result, bail};

use crate::{Entry, Line, words::key};

const MAGIC: &[u8] = b"KUIWIDICT1\n";
/// Larger than any block the builder makes. A damaged file should not use up the memory.
const LARGEST: usize = 4 * 1024 * 1024;

struct Block {
    offset: u64,
    packed: usize,
    full: usize,
    first: String,
}

pub struct Built {
    file: File,
    blocks: Vec<Block>,
}

struct Record {
    word: String,
    body: String,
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
            '~' => lines.push(Line::Origin(text)),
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

impl Built {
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
    pub fn entries(&self, key_wanted: &str, asked: &str) -> Result<Vec<Entry>> {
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
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Built;
    use crate::{Entry, Line, words};

    fn dictionary() -> Built {
        Built::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/dictionary/english.dict")).unwrap()
    }

    fn look_up(dictionary: &Built, text: &str) -> Vec<Entry> {
        words::find(text, |key, asked| dictionary.entries(key, asked)).unwrap()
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
            let found = look_up(&dictionary, written);
            let words: Vec<String> = found.iter().map(|entry| entry.word.to_lowercase().replace('-', " ")).collect();
            assert!(words.iter().any(|word| word == listed), "{written}: {words:?}");
        }
        assert!(look_up(&dictionary, "zzyzxq").is_empty());
        assert!(look_up(&dictionary, "—").is_empty());
    }

    #[test]
    fn what_was_meant_comes_first() {
        let dictionary = dictionary();
        let first = |word: &str| look_up(&dictionary, word)[0].clone();
        assert!(matches!(&first("he").lines[0], Line::Part { name, .. } if name == "pronoun"), "not helium");
        assert_eq!(first("march").word, "march");
        assert_eq!(first("March").word, "March");
        assert!(first("welcome").lines.iter().any(|line| matches!(line, Line::Definition(_))));
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let path = std::env::temp_dir().join(format!("kuiwi-dict-{}", std::process::id()));
        std::fs::write(&path, b"KUIWIDICT1\n\xff\xff\xff\xff").unwrap();
        assert!(Built::open(&path).is_err());
        std::fs::remove_file(&path).unwrap();
    }
}
