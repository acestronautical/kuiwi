//! Finds Calibre's Content server on the network, where it says that it is there (mDNS, which Apple calls Bonjour), and else by trying
//! every address. The firewall of Windows often keeps the question from Calibre, although it lets others connect.

use std::{
    fs,
    io::{ErrorKind, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
    ops::RangeInclusive,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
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

/// Where a Content server is unless someone changed that.
const USUAL: u16 = 8080;
/// Where people move it to, after another try where it should be.
const OTHERS: [RangeInclusive<u16>; 8] = [8080..=8100, 8000..=8079, 80..=90, 8180..=8182, 8880..=8890, 9000..=9001, 9080..=9099, 8280..=8283];

/// The address of the first one that is found.
pub fn calibre() -> Option<String> {
    let (tell, found) = mpsc::channel();
    for find in [announced as fn() -> Option<String>, tried] {
        let tell = tell.clone();
        thread::spawn(move || tell.send(find()));
    }
    drop(tell);
    found.into_iter().flatten().next()
}

/// Whether Calibre is what answers there, which it also says to those it does not let in.
fn is_calibre(at: SocketAddr, patience: Duration) -> bool {
    let ask = || -> std::io::Result<String> {
        let mut stream = TcpStream::connect_timeout(&at, patience)?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        // In one piece, as an answer to the first of several would be lost with the connection.
        stream.write_all(format!("GET /ajax/library-info HTTP/1.1\r\nHost: {at}\r\nConnection: close\r\n\r\n").as_bytes())?;
        let mut answer = Vec::new();
        // What has come counts, however it ended.
        let _ = stream.take(2000).read_to_end(&mut answer);
        Ok(String::from_utf8_lossy(&answer).to_ascii_lowercase())
    };
    ask().is_ok_and(|answer| answer.starts_with("http/") && (answer.contains("calibre") || answer.contains("library_map")))
}

/// Tries every address that differs from ours only in the last number, and then other ports of those where something is.
fn tried() -> Option<String> {
    let [a, b, c, _] = crate::receive::own_address().ok().filter(Ipv4Addr::is_private)?.octets();
    let all = (1..u8::MAX).map(move |last| SocketAddr::from(([a, b, c, last], USUAL)));
    // Whatever gets lost is sent again after a second.
    let at = first(all, Duration::from_millis(2500)).or_else(|| {
        let there = neighbors(&fs::read_to_string("/proc/net/arp").ok()?);
        first(OTHERS.into_iter().flatten().flat_map(move |port| there.clone().into_iter().map(move |host| SocketAddr::from((host, port)))), Duration::from_millis(1300))
    })?;
    Some(format!("http://{at}"))
}

/// Who has answered lately, in the kernel's list of who is on the network.
fn neighbors(list: &str) -> Vec<Ipv4Addr> {
    let host = |line: &str| {
        let mut parts = line.split_whitespace();
        let host = parts.next()?.parse().ok()?;
        (parts.nth(1)? != "0x0").then_some(host)
    };
    list.lines().filter_map(host).collect()
}

/// The first of these where Calibre is.
fn first(places: impl Iterator<Item = SocketAddr> + Send + 'static, patience: Duration) -> Option<SocketAddr> {
    const AT_ONCE: usize = 128;
    let places = Arc::new(Mutex::new(places.fuse()));
    let done = Arc::new(AtomicBool::new(false));
    let (tell, found) = mpsc::channel();
    for _ in 0..AT_ONCE {
        let (tell, places, done) = (tell.clone(), places.clone(), done.clone());
        let look = move || {
            while !done.load(Ordering::Relaxed) {
                let Some(at) = places.lock().ok().and_then(|mut places| places.next()) else { return };
                if is_calibre(at, patience) {
                    let _ = tell.send(at);
                }
            }
        };
        // Fewer do as well, only slower.
        if thread::Builder::new().stack_size(128 * 1024).spawn(look).is_err() {
            break;
        }
    }
    drop(tell);
    let at = found.recv().ok();
    done.store(true, Ordering::Relaxed);
    at
}

/// The address of the first one that answers a question to all.
fn announced() -> Option<String> {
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
    fn only_calibre_is_taken_for_calibre() {
        for (answer, expected) in [("HTTP/1.1 200 OK\r\n\r\n{\"library_map\": {}}", true), ("HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"calibre\"\r\n\r\n", true), ("HTTP/1.1 200 OK\r\n\r\nA printer", false)] {
            let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let at = server.local_addr().unwrap();
            let served = thread::spawn(move || {
                let mut stream = server.accept().unwrap().0;
                let _ = stream.read(&mut [0; 500]);
                stream.write_all(answer.as_bytes()).unwrap();
            });
            assert_eq!(is_calibre(at, Duration::from_secs(1)), expected, "{answer}");
            served.join().unwrap();
        }
    }

    #[test]
    fn only_those_that_are_there_are_neighbors() {
        let list = "IP address       HW type     Flags       HW address            Mask     Device\n\
                    192.168.0.7      0x1         0x2         aa:aa:aa:aa:aa:aa     *        wlan0\n\
                    192.168.0.8      0x1         0x0         00:00:00:00:00:00     *        wlan0\n";
        assert_eq!(neighbors(list), [Ipv4Addr::new(192, 168, 0, 7)]);
    }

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
