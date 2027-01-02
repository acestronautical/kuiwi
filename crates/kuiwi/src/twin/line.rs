//! A private line between two readers on the same network.
//!
//! The first time, both show a number made from the keys they have agreed on. Someone in the middle would have to agree on other keys
//! with each of them, and the numbers would differ. The caller is bound to its key before it has seen the other one, so nobody can try
//! keys until the numbers match by chance. From then on both also need the secret they have kept since.

use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey},
    agreement::{EphemeralPrivateKey, UnparsedPublicKey, X25519, agree_ephemeral},
    digest::{SHA256, digest},
    hkdf::{HKDF_SHA256, KeyType, Salt},
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};

/// Both must have the same.
const VERSION: u32 = 1;
/// The most in one piece.
const PIECE: usize = 256 * 1024;
const TAG: usize = 16;
/// What comes first in a piece.
const PLAIN: u8 = 0;
const PACKED: u8 = 1;
/// The other one may be busy putting away what it has.
const PATIENCE: Duration = Duration::from_secs(120);

pub type Secret = [u8; 32];

#[derive(Serialize, Deserialize)]
struct Hello {
    kuiwi: u32,
    id: String,
    name: String,
    /// Whether it has kept a secret with the other one.
    knows: bool,
    /// Of the caller, what binds it to what it says next. Of the other one, its key.
    key: String,
    salt: String,
}

#[derive(Serialize, Deserialize)]
struct Reveal {
    key: String,
    salt: String,
}

/// Who this is, for the other one.
pub struct Me<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

pub struct Line {
    stream: TcpStream,
    out: (LessSafeKey, u64),
    back: (LessSafeKey, u64),
    pub id: String,
    pub name: String,
    /// The number to compare. Nothing if both have kept a secret.
    pub number: Option<String>,
    /// To keep for the next time.
    pub secret: Secret,
}

struct Long(usize);

impl KeyType for Long {
    fn len(&self) -> usize {
        self.0
    }
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).ok().context("no key could be made")?;
    Ok(bytes)
}

/// Letters and digits that nobody else has.
pub fn name_yourself() -> Result<String> {
    Ok(random::<16>()?.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn write_plain(mut stream: &TcpStream, what: &impl Serialize) -> Result<Vec<u8>> {
    let text = serde_json::to_vec(what)?;
    stream.write_all(&[&(text.len() as u32).to_be_bytes(), &text[..]].concat())?;
    Ok(text)
}

fn read_exactly(mut stream: &TcpStream, length: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; length];
    stream.read_exact(&mut bytes).context("the other reader is gone")?;
    Ok(bytes)
}

fn length(stream: &TcpStream, most: usize) -> Result<usize> {
    let bytes = read_exactly(stream, 4)?;
    let length = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    ensure!(length <= most, "the other reader says something strange");
    Ok(length)
}

fn read_plain<T: for<'a> Deserialize<'a>>(stream: &TcpStream) -> Result<(T, Vec<u8>)> {
    let text = read_exactly(stream, length(stream, 4096)?)?;
    Ok((serde_json::from_slice(&text).context("the other reader says something strange")?, text))
}

fn pack(piece: &[u8]) -> Result<Vec<u8>> {
    let mut packed = flate2::write::DeflateEncoder::new(vec![PACKED], flate2::Compression::fast());
    packed.write_all(piece)?;
    Ok(packed.finish()?)
}

fn bound(key: &[u8], salt: &[u8]) -> String {
    STANDARD.encode(digest(&SHA256, &[b"kuiwi twin", key, salt].concat()))
}

impl Line {
    /// `kept` finds the secret kept with a reader, by its id.
    pub fn open(stream: TcpStream, calls: bool, me: &Me, other: Option<&str>, kept: impl Fn(&str) -> Option<Secret>) -> Result<Self> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(20)))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let own = EphemeralPrivateKey::generate(&X25519, &SystemRandom::new()).ok().context("no key could be made")?;
        let public = own.compute_public_key().ok().context("no key could be made")?;
        let salt: [u8; 32] = random()?;
        let hello = |knows, key: String, salt: String| Hello { kuiwi: VERSION, id: me.id.into(), name: me.name.into(), knows, key, salt };
        let check = |theirs: &Hello| {
            ensure!(theirs.kuiwi == VERSION, "update Kuiwi on both readers first");
            ensure!(theirs.id != me.id, "both readers have the same name");
            Ok(())
        };
        let (theirs, their_key, said, knows);
        if calls {
            let first = write_plain(&stream, &hello(other.is_some_and(|other| kept(other).is_some()), bound(public.as_ref(), &salt), String::new()))?;
            let (answer, second): (Hello, _) = read_plain(&stream)?;
            check(&answer)?;
            // It may be another one than it seemed from afar.
            knows = answer.knows && other == Some(&answer.id) && kept(&answer.id).is_some();
            let third = write_plain(&stream, &Reveal { key: STANDARD.encode(public), salt: STANDARD.encode(salt) })?;
            (their_key, said) = (STANDARD.decode(&answer.key)?, [first, second, third].concat());
            theirs = answer;
        } else {
            let (caller, first): (Hello, _) = read_plain(&stream)?;
            check(&caller)?;
            knows = caller.knows && kept(&caller.id).is_some();
            let second = write_plain(&stream, &hello(knows, STANDARD.encode(public), STANDARD.encode(salt)))?;
            let (reveal, third): (Reveal, _) = read_plain(&stream)?;
            their_key = STANDARD.decode(&reveal.key)?;
            ensure!(bound(&their_key, &STANDARD.decode(&reveal.salt)?) == caller.key, "the other reader has changed its key");
            (said, theirs) = ([first, second, third].concat(), caller);
        }
        let old = if knows { kept(&theirs.id).unwrap_or_default() } else { Secret::default() };
        let shared = agree_ephemeral(own, &UnparsedPublicKey::new(&X25519, their_key), |shared| [shared, &old].concat()).ok().context("the keys do not fit")?;
        let root = Salt::new(HKDF_SHA256, digest(&SHA256, &said).as_ref()).extract(&shared);
        let make = |what: &[u8]| -> Result<Secret> {
            let mut key = Secret::default();
            root.expand(&[what], Long(key.len())).and_then(|made| made.fill(&mut key)).ok().context("no key could be made")?;
            Ok(key)
        };
        let cipher = |what: &[u8]| -> Result<(LessSafeKey, u64)> { Ok((LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &make(what)?).ok().context("no key could be made")?), 0)) };
        let (out, back) = if calls { (b"caller", b"called") } else { (b"called", b"caller") };
        let digits = make(b"number")?;
        let number = u64::from_be_bytes([digits[0], digits[1], digits[2], digits[3], digits[4], digits[5], digits[6], digits[7]]) % 1_000_000;
        // Names end up on the screen.
        let name: String = theirs.name.chars().filter(|c| !c.is_control()).take(40).collect();
        Ok(Self {
            out: cipher(out)?,
            back: cipher(back)?,
            number: (!knows).then(|| format!("{:03} {:03}", number / 1000, number % 1000)),
            secret: if knows { old } else { make(b"secret")? },
            id: theirs.id,
            name,
            stream,
        })
    }

    /// Whether the other one has hung up. Only while nothing is expected from it.
    pub fn is_gone(&self) -> bool {
        let _ = self.stream.set_read_timeout(Some(Duration::from_millis(1)));
        let gone = matches!(self.stream.peek(&mut [0]), Ok(0)) || self.stream.take_error().is_ok_and(|e| e.is_some());
        let _ = self.stream.set_read_timeout(Some(PATIENCE));
        gone
    }

    /// Waits a little for the other one to say something.
    pub fn has_news(&self) -> Result<bool> {
        self.stream.set_read_timeout(Some(Duration::from_millis(250)))?;
        match self.stream.peek(&mut [0]) {
            Ok(0) => bail!("the other reader has stopped"),
            Ok(_) => Ok(true),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => Ok(false),
            Err(_) => bail!("the other reader is gone"),
        }
    }

    /// Hangs up once the other one has, too. After this side has gone, a Kindle's firewall keeps out whatever still comes, and nothing
    /// that was lost is sent again.
    pub fn finish(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Write);
        let _ = self.stream.set_read_timeout(Some(Duration::from_secs(5)));
        while matches!(self.stream.read(&mut [0; 1024]), Ok(1..)) {}
    }

    fn nonce(count: &mut u64) -> Nonce {
        let mut nonce = [0; 12];
        nonce[4..].copy_from_slice(&count.to_be_bytes());
        *count += 1;
        Nonce::assume_unique_for_key(nonce)
    }

    /// One piece, of at most `PIECE`.
    pub fn put(&mut self, piece: &[u8]) -> Result<()> {
        let mut sealed = piece.to_vec();
        self.out.0.seal_in_place_append_tag(Self::nonce(&mut self.out.1), Aad::empty(), &mut sealed).ok().context("it could not be locked")?;
        self.stream.write_all(&[&(sealed.len() as u32).to_be_bytes(), &sealed[..]].concat()).context("the other reader is gone")
    }

    pub fn take(&mut self) -> Result<Vec<u8>> {
        self.stream.set_read_timeout(Some(PATIENCE))?;
        let mut sealed = read_exactly(&self.stream, length(&self.stream, PIECE + TAG)?)?;
        let Ok(open) = self.back.0.open_in_place(Self::nonce(&mut self.back.1), Aad::empty(), &mut sealed) else { bail!("the two readers no longer know each other") };
        let length = open.len();
        sealed.truncate(length);
        Ok(sealed)
    }

    /// Sends `length` bytes of something in pieces. `tell` hears how many more have gone.
    pub fn send(&mut self, mut from: impl Read, length: u64, mut tell: impl FnMut(u64) -> Result<()>) -> Result<()> {
        let (mut left, mut piece) = (length, vec![0; PIECE - 1]);
        // Books are packed already, and lists of words are not. The first piece shows which it is.
        let mut packs = true;
        while left > 0 {
            let most = left.min(piece.len() as u64) as usize;
            from.read_exact(&mut piece[..most]).context("a file has changed meanwhile")?;
            let packed = if packs { pack(&piece[..most])? } else { Vec::new() };
            packs = packs && packed.len() < most / 10 * 9;
            if packs {
                self.put(&packed)?;
            } else {
                self.put(&[&[PLAIN], &piece[..most]].concat())?;
            }
            left -= most as u64;
            tell(most as u64)?;
        }
        Ok(())
    }

    pub fn receive(&mut self, mut to: impl Write, length: u64, mut tell: impl FnMut(u64) -> Result<()>) -> Result<()> {
        let mut left = length;
        while left > 0 {
            let piece = self.take()?;
            let strange = "the other reader says something strange";
            let (kind, rest) = piece.split_first().context(strange)?;
            let mut open = Vec::new();
            let bytes = if *kind == PLAIN {
                rest
            } else {
                flate2::read::DeflateDecoder::new(rest).take(PIECE as u64).read_to_end(&mut open).context(strange)?;
                &open
            };
            ensure!(!bytes.is_empty() && bytes.len() as u64 <= left, strange);
            to.write_all(bytes)?;
            left -= bytes.len() as u64;
            tell(bytes.len() as u64)?;
        }
        Ok(())
    }

    pub fn say(&mut self, what: &impl Serialize) -> Result<()> {
        use flate2::{Compression, write::GzEncoder};
        let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(&mut packed, what)?;
        let packed = packed.finish()?;
        self.put(&(packed.len() as u64).to_be_bytes())?;
        self.send(&packed[..], packed.len() as u64, |_| Ok(()))
    }

    pub fn hear<T: for<'a> Deserialize<'a>>(&mut self) -> Result<T> {
        const MOST: u64 = 64 * 1024 * 1024;
        let length = u64::from_be_bytes(self.take()?.try_into().ok().context("the other reader says something strange")?);
        ensure!(length <= MOST, "the other reader says too much");
        let mut packed = Vec::new();
        self.receive(&mut packed, length, |_| Ok(()))?;
        serde_json::from_reader(flate2::read::GzDecoder::new(&packed[..]).take(4 * MOST)).context("the other reader says something strange")
    }
}

#[cfg(test)]
mod tests {
    use std::{net::TcpListener, thread};

    use super::*;

    fn both(kept: [Option<Secret>; 2]) -> [Result<Line>; 2] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let called = thread::spawn(move || Line::open(listener.accept().unwrap().0, false, &Me { id: "b", name: "Kobo" }, None, |_| kept[1]));
        let caller = Line::open(TcpStream::connect(at).unwrap(), true, &Me { id: "a", name: "Kindle" }, Some("b"), |_| kept[0]);
        [caller, called.join().unwrap()]
    }

    #[test]
    fn readers_compare_a_number_once_and_then_know_each_other() {
        let [a, b] = both([None, None]).map(Result::unwrap);
        assert!(a.number.is_some() && a.number == b.number && a.secret == b.secret);
        assert_eq!((a.name.as_str(), b.name.as_str(), b.id.as_str()), ("Kobo", "Kindle", "a"));
        let kept = a.secret;
        let [mut a, mut b] = both([Some(kept), Some(kept)]).map(Result::unwrap);
        assert!(a.number.is_none() && b.number.is_none() && a.secret == kept);
        let long = "kiwi".repeat(200_000);
        let other = thread::spawn(move || {
            let heard: String = b.hear().unwrap();
            b.say(&heard.len()).unwrap();
        });
        a.say(&long).unwrap();
        assert_eq!(a.hear::<usize>().unwrap(), long.len());
        other.join().unwrap();
        // One that has lost the secret is a stranger again.
        let [a, b] = both([Some(kept), None]).map(Result::unwrap);
        assert!(a.number.is_some() && a.number == b.number);
    }

    #[test]
    fn what_can_be_packed_is_and_arrives_as_it_was() {
        let [mut a, mut b] = both([None, None]).map(Result::unwrap);
        let words: Vec<u8> = (0..400_000_u32).flat_map(|n| format!("{n} ").into_bytes()).collect();
        let noise = random::<4096>().unwrap().to_vec();
        let all = [words, noise];
        assert!(pack(&all[0][..PIECE - 1]).unwrap().len() < PIECE / 4 * 3 && pack(&all[1]).unwrap().len() > 4000);
        let sent = all.clone();
        let other = thread::spawn(move || sent.iter().for_each(|what| a.send(&what[..], what.len() as u64, |_| Ok(())).unwrap()));
        for what in &all {
            let (mut got, mut told) = (Vec::new(), 0);
            b.receive(&mut got, what.len() as u64, |more| { told += more; Ok(()) }).unwrap();
            assert!(got == *what && told == what.len() as u64);
        }
        other.join().unwrap();
    }

    #[test]
    fn someone_with_another_secret_hears_nothing() {
        let [mut a, mut b] = both([Some([1; 32]), Some([2; 32])]).map(Result::unwrap);
        a.say(&"hello").unwrap();
        assert!(b.hear::<String>().is_err());
    }
}
