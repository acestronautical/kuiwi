//! Reads StarDict dictionaries, which most free dictionaries come as.
//!
//! One is a few files with the same name: `.ifo` describes it, `.idx` lists its words, `.dict` holds the articles, and
//! `.syn` may list other forms of the words. `.idx` can be large and is not always in order, so the first time, it is
//! turned into an index of Kuiwi's own. That has a record for each word, sorted by a hash of it:
//!     "KUIWIIDX1\n", count (u32), then for each word its hash (u64), where its article is (u64), how long that is (u32)
//!     and where its spelling is (u32), then the spellings (u16 length, then UTF-8). All little-endian.

use std::{
    cell::OnceCell,
    fs::{self, File},
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use anyhow::{Context, Result, bail};
use flate2::{Decompress, FlushDecompress, read::GzDecoder};

use crate::{Entry, Line, language, markup, words::key};

const MAGIC: &[u8] = b"KUIWIIDX1\n";
const RECORD: u64 = 24;
/// Longer articles are cut short. Some hold whole encyclopedia pages.
const LONGEST: u32 = 64 * 1024;
/// Held while an index is made. That takes a lot of memory, and two of the same would be in each other's way.
static TURN: Mutex<()> = Mutex::new(());
/// Entries shown for one word.
const MOST: usize = 12;

fn hash(text: &str) -> u64 {
    // FNV-1a
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn read_at(mut file: &File, at: u64, bytes: &mut [u8]) -> Result<()> {
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(bytes)?;
    Ok(())
}

/// The file with this ending beside another.
fn beside(ifo: &Path, ending: &str) -> Option<PathBuf> {
    let mut name = ifo.file_stem()?.to_os_string();
    name.push(ending);
    let path = ifo.with_file_name(name);
    path.is_file().then_some(path)
}

/// Articles in a `.dict.dz`: a gzip file in chunks that can be unpacked one at a time.
struct Chunks {
    size: u64,
    /// Where each starts, and where the last ends.
    starts: Vec<u64>,
}

impl Chunks {
    /// Nothing for ordinary gzip files, which have to be unpacked whole.
    fn read(file: &File) -> Result<Option<Self>> {
        let mut head = [0; 12];
        read_at(file, 0, &mut head)?;
        let flags = head[3];
        if head[..2] != [0x1f, 0x8b] {
            bail!("not a gzip file");
        }
        if flags & 4 == 0 {
            return Ok(None);
        }
        let mut extra = vec![0; u16::from_le_bytes([head[10], head[11]]).into()];
        read_at(file, 12, &mut extra)?;
        let short = |bytes: &[u8]| u64::from(u16::from_le_bytes([bytes[0], bytes[1]]));
        let mut rest = &extra[..];
        while rest.len() >= 4 {
            let length = short(&rest[2..]) as usize;
            let Some(field) = rest.get(4..4 + length) else { break };
            if &rest[..2] == b"RA" && length >= 6 {
                let mut at = 12 + extra.len() as u64;
                // The original name and a comment may come before the chunks, each ending in a zero.
                for flag in [8, 16] {
                    if flags & flag != 0 {
                        let mut byte = [1];
                        while byte[0] != 0 {
                            read_at(file, at, &mut byte)?;
                            at += 1;
                        }
                    }
                }
                at += if flags & 2 != 0 { 2 } else { 0 };
                let mut starts = vec![at];
                for size in field[6..].as_chunks::<2>().0.iter().take(short(&field[4..]) as usize) {
                    at += short(size);
                    starts.push(at);
                }
                return Ok(Some(Self { size: short(&field[2..]), starts }));
            }
            rest = &rest[4 + length..];
        }
        Ok(None)
    }

    fn article(&self, file: &File, at: u64, length: u32) -> Result<Vec<u8>> {
        if self.size == 0 {
            bail!("the dictionary is damaged");
        }
        let first = at / self.size;
        let last = (at + u64::from(length)).div_ceil(self.size);
        let mut out = Vec::new();
        for chunk in first..last {
            let (Some(start), Some(end)) = (self.starts.get(chunk as usize), self.starts.get(chunk as usize + 1)) else {
                break;
            };
            let mut packed = vec![0; (end - start) as usize];
            read_at(file, *start, &mut packed)?;
            let mut full = Vec::with_capacity(self.size as usize);
            Decompress::new(false).decompress_vec(&packed, &mut full, FlushDecompress::Sync)?;
            out.extend(full);
        }
        let from = (at - first * self.size) as usize;
        let to = (from + length as usize).min(out.len());
        Ok(out.get(from..to).unwrap_or_default().to_vec())
    }
}

/// What is needed to look words up, once the index is there.
struct Ready {
    index: File,
    count: u64,
    articles: File,
    chunks: Option<Chunks>,
}

pub struct StarDict {
    pub name: String,
    /// The language of its words, in two letters, when its name says so.
    pub language: Option<&'static str>,
    ifo: PathBuf,
    idx: PathBuf,
    dict: PathBuf,
    /// Kinds of the parts of each article, when they are all alike.
    kinds: String,
    /// Offsets of 64 bits instead of 32.
    wide: bool,
    /// Kuiwi's own index.
    index: PathBuf,
    /// Nothing inside when it turned out to be unreadable.
    ready: OnceCell<Option<Ready>>,
}

impl StarDict {
    /// Only reads the description. `cache` is where indexes are kept.
    pub fn open(ifo: &Path, cache: &Path) -> Result<Self> {
        let text = String::from_utf8_lossy(&fs::read(ifo)?).into_owned();
        let field = |name: &str| text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('=')).map(str::trim);
        let idx = beside(ifo, ".idx").or_else(|| beside(ifo, ".idx.gz")).context("its .idx file is missing")?;
        let dict = beside(ifo, ".dict").or_else(|| beside(ifo, ".dict.dz")).context("its .dict file is missing")?;
        // A changed dictionary gets a new index, and one that has only been moved keeps its own. Times do not count, as those on
        // the drive are rounded once it has been away.
        let mut about = format!("{}|{text}", ifo.file_name().unwrap_or_default().to_string_lossy());
        for file in [Some(&idx), Some(&dict), beside(ifo, ".syn").as_ref()].into_iter().flatten() {
            about += &format!("|{}", fs::metadata(file)?.len());
        }
        let stem = ifo.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let name = field("bookname").filter(|name| !name.is_empty()).map_or_else(|| stem.clone(), markup::unmarked);
        Ok(Self {
            language: language::of_dictionary(&name).or_else(|| language::of_dictionary(&stem)).or_else(|| {
                // Kuiwi names the folder of one it downloads after its language.
                language::of_dictionary(ifo.parent()?.file_name()?.to_str()?)
            }),
            name,
            kinds: field("sametypesequence").unwrap_or_default().into(),
            wide: field("idxoffsetbits") == Some("64"),
            ifo: ifo.into(),
            idx,
            dict,
            index: cache.join(format!("{:016x}.index", hash(&about))),
            ready: OnceCell::new(),
        })
    }

    /// Every file it is made of.
    pub fn files(&self) -> Vec<PathBuf> {
        let endings = [".ifo", ".idx", ".idx.gz", ".dict", ".dict.dz", ".syn"];
        endings.iter().filter_map(|ending| beside(&self.ifo, ending)).collect()
    }

    /// The file this keeps in the cache.
    pub fn index_file(&self) -> &Path {
        &self.index
    }

    /// Whether looking something up does not have to wait for the index.
    pub fn has_index(&self) -> bool {
        self.index.is_file()
    }

    /// The same dictionary, for another thread.
    pub fn again(&self) -> Self {
        let (ifo, idx, dict, index) = (self.ifo.clone(), self.idx.clone(), self.dict.clone(), self.index.clone());
        Self { name: self.name.clone(), language: self.language, kinds: self.kinds.clone(), wide: self.wide, ifo, idx, dict, index, ready: OnceCell::new() }
    }

    /// Makes the index, if there is none yet.
    pub fn prepare(&self) {
        self.ready();
    }

    fn ready(&self) -> Option<&Ready> {
        self.ready
            .get_or_init(|| {
                self.make_ready().map_err(|e| eprintln!("{}: {e:#}", self.ifo.display())).ok()
            })
            .as_ref()
    }

    fn make_ready(&self) -> Result<Ready> {
        if !self.has_index() {
            let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
            if !self.has_index() {
                self.make_index()?;
            }
        }
        let index = File::open(&self.index)?;
        let mut head = [0; MAGIC.len() + 4];
        read_at(&index, 0, &mut head)?;
        let count = u64::from(u32::from_le_bytes(head[MAGIC.len()..].try_into()?));
        if &head[..MAGIC.len()] != MAGIC || index.metadata()?.len() < head.len() as u64 + count * RECORD {
            // Left over from a crash, perhaps. The next start makes a new one.
            fs::remove_file(&self.index)?;
            bail!("its index was damaged");
        }
        let mut articles = File::open(&self.dict)?;
        let mut chunks = None;
        if self.dict.extension().is_some_and(|ending| ending == "dz") {
            chunks = Chunks::read(&articles)?;
            if chunks.is_none() {
                let whole = self.index.with_extension("dict");
                let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
                if !whole.is_file() {
                    let part = self.index.with_extension("part");
                    std::io::copy(&mut GzDecoder::new(BufReader::new(&File::open(&self.dict)?)), &mut File::create(&part)?)?;
                    fs::rename(&part, &whole)?;
                }
                articles = File::open(whole)?;
            }
        }
        Ok(Ready { index, count, articles, chunks })
    }

    fn make_index(&self) -> Result<()> {
        let file = BufReader::new(File::open(&self.idx)?);
        let zipped = self.idx.extension().is_some_and(|ending| ending == "gz");
        let mut words: Box<dyn Read> = if zipped { Box::new(BufReader::new(GzDecoder::new(file))) } else { Box::new(file) };
        let mut spellings: Vec<u8> = Vec::new();
        let mut records: Vec<(u64, u64, u32, u32)> = Vec::new();
        let mut byte = [0];
        let mut word = Vec::new();
        // Each word ends in a zero, then come where its article is and how long.
        while words.read(&mut byte)? == 1 {
            if byte[0] != 0 {
                word.push(byte[0]);
                if word.len() > 4096 {
                    bail!("its .idx file is damaged");
                }
                continue;
            }
            let mut place = [0; 12];
            let place = &mut place[if self.wide { 0 } else { 4 }..];
            if words.read_exact(place).is_err() {
                break;
            }
            let (at, length) = place.split_at(place.len() - 4);
            let at = at.iter().fold(0, |sum, byte| sum << 8 | u64::from(*byte));
            let text = String::from_utf8_lossy(&word);
            records.push((hash(&key(&text)), at, u32::from_be_bytes(length.try_into()?), u32::try_from(spellings.len())?));
            let text = &text.as_bytes()[..text.len().min(u16::MAX.into())];
            spellings.extend((text.len() as u16).to_le_bytes());
            spellings.extend(text);
            word.clear();
        }
        // Other forms: a word, a zero, and the number of the entry it belongs to.
        if let Some(forms) = beside(&self.ifo, ".syn") {
            let forms = fs::read(forms)?;
            let mut rest = &forms[..];
            while let Some(end) = rest.iter().position(|byte| *byte == 0) {
                let Some(number) = rest.get(end + 1..end + 5) else { break };
                let number = u32::from_be_bytes(number.try_into()?) as usize;
                if let Some((_, at, length, spelling)) = records.get(number).copied() {
                    records.push((hash(&key(&String::from_utf8_lossy(&rest[..end]))), at, length, spelling));
                }
                rest = &rest[end + 5..];
            }
        }
        if records.is_empty() {
            bail!("it has no words");
        }
        // Stable, so that entries for one word stay in the dictionary's order.
        records.sort_by_key(|record| record.0);
        let part = self.index.with_extension("part");
        let mut out = BufWriter::new(File::create(&part).with_context(|| format!("cannot write {}", part.display()))?);
        out.write_all(MAGIC)?;
        out.write_all(&u32::try_from(records.len())?.to_le_bytes())?;
        for (hash, at, length, spelling) in &records {
            out.write_all(&hash.to_le_bytes())?;
            out.write_all(&at.to_le_bytes())?;
            out.write_all(&length.to_le_bytes())?;
            out.write_all(&spelling.to_le_bytes())?;
        }
        out.write_all(&spellings)?;
        out.into_inner()?.sync_all()?;
        fs::rename(&part, &self.index)?;
        Ok(())
    }

    /// The entries listed under exactly this key.
    pub fn entries(&self, wanted: &str) -> Result<Vec<Entry>> {
        let Some(ready) = self.ready() else {
            return Ok(Vec::new());
        };
        let start = MAGIC.len() as u64 + 4;
        let record = |n: u64| -> Result<[u8; RECORD as usize]> {
            let mut bytes = [0; RECORD as usize];
            read_at(&ready.index, start + n * RECORD, &mut bytes)?;
            Ok(bytes)
        };
        let number = |bytes: &[u8]| bytes.iter().rev().fold(0u64, |sum, byte| sum << 8 | u64::from(*byte));
        let hash = hash(wanted);
        let (mut low, mut high) = (0, ready.count);
        while low < high {
            let middle = (low + high) / 2;
            if number(&record(middle)?[..8]) < hash { low = middle + 1 } else { high = middle }
        }
        let mut found: Vec<Entry> = Vec::new();
        let mut seen = Vec::new();
        while low < ready.count && found.len() < MOST {
            let bytes = record(low)?;
            low += 1;
            if number(&bytes[..8]) != hash {
                break;
            }
            let (at, length, spelling) = (number(&bytes[8..16]), number(&bytes[16..20]) as u32, number(&bytes[20..]));
            // A form is often listed under a word it also is.
            if seen.contains(&at) {
                continue;
            }
            seen.push(at);
            let spelling = start + ready.count * RECORD + spelling;
            let mut size = [0; 2];
            read_at(&ready.index, spelling, &mut size)?;
            let mut word = vec![0; u16::from_le_bytes(size).into()];
            read_at(&ready.index, spelling + 2, &mut word)?;
            let length = length.min(LONGEST);
            let article = match &ready.chunks {
                Some(chunks) => chunks.article(&ready.articles, at, length)?,
                None => {
                    let mut bytes = vec![0; length as usize];
                    read_at(&ready.articles, at, &mut bytes)?;
                    bytes
                }
            };
            let lines = self.lines(&article);
            if !lines.is_empty() {
                found.push(Entry { word: String::from_utf8_lossy(&word).into_owned(), lines });
            }
        }
        Ok(found)
    }

    /// An article is one or more parts, each of a kind: plain text, HTML and so on.
    fn lines(&self, article: &[u8]) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut rest = article;
        let mut kinds = self.kinds.chars();
        while !rest.is_empty() {
            let kind = if self.kinds.is_empty() {
                let kind = char::from(rest[0]);
                rest = &rest[1..];
                kind
            } else {
                match kinds.next() {
                    Some(kind) => kind,
                    None => break,
                }
            };
            // The last part of a known sequence goes on to the end.
            let is_last = !self.kinds.is_empty() && kinds.as_str().is_empty();
            let part;
            if is_last {
                (part, rest) = (rest, &[]);
            } else if kind.is_ascii_uppercase() {
                let Some(size) = rest.get(..4) else { break };
                let end = (4 + u32::from_be_bytes([size[0], size[1], size[2], size[3]]) as usize).min(rest.len());
                (part, rest) = (&rest[4..end], &rest[end..]);
            } else {
                let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
                (part, rest) = (&rest[..end], &rest[(end + 1).min(rest.len())..]);
            }
            let text = String::from_utf8_lossy(part);
            match kind {
                'h' | 'g' | 'x' => lines.extend(markup::lines(&text)),
                'm' | 'l' | 'n' | 'w' | 'k' => {
                    lines.extend(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(|line| {
                        // Quoted sentences are examples in every dictionary that has them.
                        let quoted = line.len() > 2 && line.starts_with(['"', '“']) && line.ends_with(['"', '”']);
                        if quoted { Line::Example(line.trim_matches(['"', '“', '”']).into()) } else { Line::Text(line.into()) }
                    }));
                }
                't' | 'y' => lines.push(Line::Text(format!("/{}/", text.trim().trim_matches('/')))),
                // Pictures and sounds.
                _ => {}
            }
        }
        lines
    }
}
