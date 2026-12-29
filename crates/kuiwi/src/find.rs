//! Finds Calibre's Content server on the network, where it says that it is there (mDNS, which Apple calls Bonjour).

use std::{
    io::ErrorKind,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    time::{Duration, Instant},
};

use crate::door::Door;

const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const PORT: u16 = 5353;
const SERVICE: &str = "_calibre._tcp.local";
const POINTER: u16 = 12;
const TEXT: u16 = 16;
const PLACE: u16 = 33;
/// Asks for an answer to come straight here.
const DIRECTLY: u16 = 0x8000;

/// Asks where every Calibre is.
fn question() -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for part in SERVICE.split('.') {
        out.push(part.len() as u8);
        out.extend(part.as_bytes());
    }
    out.push(0);
    out.extend(POINTER.to_be_bytes());
    out.extend((DIRECTLY | 1).to_be_bytes());
    out
}

fn number(message: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_be_bytes([*message.get(at)?, *message.get(at + 1)?])))
}

/// Reads a name, which may go on somewhere earlier. Returns where it ends too.
fn name(message: &[u8], mut at: usize) -> Option<(String, usize)> {
    let (mut parts, mut end) = (Vec::new(), None);
    // More would be a circle.
    for _ in 0..64 {
        let length = usize::from(*message.get(at)?);
        if length >= 0xC0 {
            end = end.or(Some(at + 2));
            at = number(message, at)? & 0x3FFF;
        } else if length == 0 {
            return Some((parts.join("."), end.unwrap_or(at + 1)));
        } else {
            parts.push(String::from_utf8_lossy(message.get(at + 1..at + 1 + length)?).into_owned());
            at += 1 + length;
        }
    }
    None
}

/// The port of Calibre and the path of its lists, if this is its answer.
fn read(message: &[u8]) -> Option<(u16, String)> {
    let mut at = 12;
    for _ in 0..number(message, 4)? {
        at = name(message, at)?.1 + 4;
    }
    let (mut port, mut path) = (None, None);
    for _ in 0..number(message, 6)? + number(message, 8)? + number(message, 10)? {
        let (of, end) = name(message, at)?;
        let (kind, start, length) = (number(message, end)? as u16, end + 10, number(message, end + 8)?);
        let data = message.get(start..start + length)?;
        at = start + length;
        if !of.to_ascii_lowercase().ends_with(SERVICE) {
            continue;
        }
        if kind == PLACE {
            port = number(data, 4).map(|port| port as u16);
        } else if kind == TEXT {
            let mut rest = data;
            while let Some((length, more)) = rest.split_first() {
                let (line, more) = more.split_at_checked(usize::from(*length))?;
                path = path.or_else(|| Some(String::from_utf8_lossy(line.strip_prefix(b"path=")?).into_owned()));
                rest = more;
            }
        }
    }
    Some((port?, path.filter(|path| path.starts_with('/')).unwrap_or_else(|| "/opds".into())))
}

/// The address of the first one that answers.
pub fn calibre() -> Option<String> {
    let _door = Door::open("udp", PORT);
    // Everyone gets the answers that come to this port. Where something else has it, they may still come directly.
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)).or_else(|_| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))).ok()?;
    let _ = socket.join_multicast_v4(&GROUP, &Ipv4Addr::UNSPECIFIED);
    socket.set_read_timeout(Some(Duration::from_millis(250))).ok()?;
    let began = Instant::now();
    let mut asked: Option<Instant> = None;
    let mut message = [0; 9000];
    while began.elapsed() < Duration::from_secs(4) {
        if asked.is_none_or(|asked| asked.elapsed() > Duration::from_secs(1)) {
            asked = Some(Instant::now());
            socket.send_to(&question(), (GROUP, PORT)).ok()?;
        }
        match socket.recv_from(&mut message) {
            Ok((count, from)) => {
                if let (IpAddr::V4(host), Some((port, path))) = (from.ip(), read(&message[..count])) {
                    return Some(format!("http://{host}:{port}{path}"));
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(_) => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_says_where_calibre_is() {
        let asked = question();
        assert_eq!(read(&asked), None);
        // The question comes back, and the names after it only point to it.
        let mut answer = asked;
        answer[7] = 1;
        answer[11] = 2;
        let record = |out: &mut Vec<u8>, name: &[u8], kind: u16, data: &[u8]| {
            out.extend(name);
            out.extend(kind.to_be_bytes());
            out.extend([0, 1, 0, 0, 0, 60]);
            out.extend((data.len() as u16).to_be_bytes());
            out.extend(data);
        };
        let books = b"\x05Books\xC0\x0C";
        record(&mut answer, b"\xC0\x0C", POINTER, books);
        record(&mut answer, books, TEXT, b"\x03a=b\x0Apath=/opds");
        record(&mut answer, books, PLACE, b"\0\0\0\0\x1F\x90\x04desk\xC0\x1A");
        assert_eq!(read(&answer), Some((8080, "/opds".into())));
        for end in 0..answer.len() {
            assert_eq!(read(&answer[..end]), None);
        }
        // A name that points to itself.
        assert_eq!(name(b"\xC0\x00", 0), None);
    }
}
