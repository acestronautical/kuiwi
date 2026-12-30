//! HUFF/CDIC, the denser compression of many books from Amazon's shop: Huffman codes, where each stands for a phrase of a
//! dictionary, and phrases may be packed the same way themselves.

use crate::{be16, be32};
use anyhow::{Context, Result, bail};

/// How deep phrases may be packed within phrases, which keeps broken files from going round in circles.
const DEEPEST: usize = 32;
/// What one record may grow to. They hold 4 KB.
const LARGEST: usize = 1 << 20;

struct Phrase {
    bytes: Vec<u8>,
    packed: bool,
}

pub struct Huff {
    /// By the first 8 bits of a code: its length, whether that is certain, and the largest code of that length.
    starts: Vec<(u32, bool, u32)>,
    /// By length: the smallest and the largest code.
    lengths: Vec<(u32, u32)>,
    phrases: Vec<Phrase>,
}

/// The largest code of a length, with every bit after it set.
fn largest(code: u32, length: u32) -> u32 {
    (((u64::from(code) + 1) << (32 - length)) - 1) as u32
}

impl Huff {
    /// From the record with the codes, and those with the phrases that follow it.
    pub fn new<'a>(codes: &[u8], dictionaries: impl Iterator<Item = &'a [u8]>) -> Result<Self> {
        if !codes.starts_with(b"HUFF") {
            bail!("the codes of the compressed text are missing");
        }
        let (first, second) = (be32(codes, 8)? as usize, be32(codes, 12)? as usize);
        let mut starts = Vec::with_capacity(256);
        for n in 0..256 {
            let value = be32(codes, first + n * 4)?;
            let length = value & 0x1F;
            if length == 0 {
                bail!("a code of the compressed text has no length");
            }
            starts.push((length, value & 0x80 != 0, largest(value >> 8, length)));
        }
        let mut lengths = vec![(0, 0)];
        for length in 1..=32 {
            let at = second + (length as usize - 1) * 8;
            let smallest = u64::from(be32(codes, at)?) << (32 - length);
            lengths.push((smallest as u32, largest(be32(codes, at + 4)?, length)));
        }
        let mut phrases = Vec::new();
        for record in dictionaries {
            if !record.starts_with(b"CDIC") {
                bail!("the phrases of the compressed text are missing");
            }
            let (all, bits) = (be32(record, 8)? as usize, be32(record, 12)?);
            let here = all.saturating_sub(phrases.len()).min(1usize.checked_shl(bits).unwrap_or(usize::MAX));
            for n in 0..here {
                let at = 16 + be16(record, 16 + n * 2)? as usize;
                let size = be16(record, at)?;
                let bytes = record.get(at + 2..at + 2 + (size & 0x7FFF) as usize).context("a phrase of the compressed text is cut off")?;
                phrases.push(Phrase { bytes: bytes.to_vec(), packed: size & 0x8000 == 0 });
            }
        }
        Ok(Self { starts, lengths, phrases })
    }

    pub fn unpack_into(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<()> {
        self.unpack(data, out, 0)
    }

    fn unpack(&mut self, data: &[u8], out: &mut Vec<u8>, depth: usize) -> Result<()> {
        if depth > DEEPEST {
            bail!("the phrases of the compressed text go too deep");
        }
        let before = out.len();
        let end = data.len() * 8;
        let mut at = 0;
        while at < end {
            let mut window = [0; 8];
            let rest = &data[at / 8..];
            let there = rest.len().min(8);
            window[..there].copy_from_slice(&rest[..there]);
            let code = (u64::from_be_bytes(window) << (at % 8) >> 32) as u32;

            let (mut length, certain, mut most) = self.starts[(code >> 24) as usize];
            if !certain {
                while length < 32 && code < self.lengths[length as usize].0 {
                    length += 1;
                }
                most = self.lengths[length as usize].1;
            }
            at += length as usize;
            if at > end {
                break;
            }
            let number = (most.wrapping_sub(code) >> (32 - length)) as usize;
            let phrase = self.phrases.get_mut(number).context("a phrase of the compressed text is missing")?;
            if phrase.packed {
                let packed = std::mem::take(&mut phrase.bytes);
                let mut bytes = Vec::new();
                self.unpack(&packed, &mut bytes, depth + 1)?;
                self.phrases[number] = Phrase { bytes, packed: false };
            }
            out.extend_from_slice(&self.phrases[number].bytes);
            if out.len() - before > LARGEST {
                bail!("the compressed text grows too large");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All codes have two bits: 11 is "na", 10 is "ba", and 01 is "bananana", packed.
    #[test]
    fn unpacks_phrases_within_phrases() {
        let mut codes = b"HUFF\0\0\0\x18".to_vec();
        codes.extend(24u32.to_be_bytes());
        codes.extend((24 + 1024u32).to_be_bytes());
        codes.extend([0; 8]);
        for _ in 0..256 {
            codes.extend(((3u32 << 8) | 0x80 | 2).to_be_bytes());
        }
        codes.extend([0; 256]);
        let phrases: [(&[u8], u16); 3] = [(b"na", 0x8002), (b"ba", 0x8002), (&[0b1011_1111], 1)];
        let mut record = b"CDIC\0\0\0\x10".to_vec();
        record.extend(3u32.to_be_bytes());
        record.extend(2u32.to_be_bytes());
        for at in [6u16, 10, 14] {
            record.extend(at.to_be_bytes());
        }
        for (bytes, size) in &phrases {
            record.extend(size.to_be_bytes());
            record.extend(*bytes);
        }
        let mut huff = Huff::new(&codes, std::iter::once(record.as_slice())).unwrap();
        let mut out = Vec::new();
        huff.unpack_into(&[0b0111_1111], &mut out).unwrap();
        assert_eq!(out, b"banananananana");
        assert!(huff.unpack_into(&[0], &mut out).is_err());
    }
}
