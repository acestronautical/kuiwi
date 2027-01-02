//! Finds the other reader on the network. Both call out, and the one whose name comes first connects.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};

use crate::{door::Door, receive::own_address};

/// The second is for two on one computer.
const PORTS: [u16; 2] = [8769, 8770];
const CALL: &str = "kuiwi-twin 1";

/// What a reader is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// For someone's own other reader.
    Pair,
    /// To see the books of another, which sees those here.
    Visit,
    /// To be looked at while someone reads on.
    Open,
}

impl Role {
    const ALL: [(Self, &str); 3] = [(Self::Pair, "pair"), (Self::Visit, "visit"), (Self::Open, "open")];

    fn word(self) -> &'static str {
        Self::ALL.iter().find(|(role, _)| *role == self).map_or("", |(_, word)| word)
    }

    /// Whether the two have anything to do with each other.
    fn suits(self, other: Self) -> bool {
        self == other && self != Self::Open || matches!((self, other), (Self::Visit, Self::Open) | (Self::Open, Self::Visit))
    }

    /// How long to look for another, and how often to call. Someone reads meanwhile on one that is open, and the battery has to last.
    fn patience(self) -> (Duration, Duration) {
        if self == Self::Open { (OPEN, Duration::from_secs(3)) } else { (Duration::from_secs(5 * 60), Duration::from_secs(1)) }
    }
}

/// How long a reader stays open after someone has opened it, or after the last visit.
const OPEN: Duration = Duration::from_secs(30 * 60);

/// The name, the port and the role in a call, if it is one.
fn heard(call: &[u8]) -> Option<(&str, u16, Role)> {
    let mut parts = std::str::from_utf8(call).ok()?.strip_prefix(CALL)?.split_whitespace();
    let (id, port, word) = (parts.next()?, parts.next()?.parse().ok()?, parts.next()?);
    Some((id, port, Role::ALL.iter().find(|(_, known)| *known == word)?.0))
}

/// Another reader.
pub struct Found {
    pub stream: TcpStream,
    /// Its name, if this one has called it.
    pub called: Option<String>,
    /// What it says gets in for as long as this is here.
    pub _doors: [Door; 2],
}

pub fn other(id: &str, role: Role, stopped: &dyn Fn() -> bool) -> Result<Found> {
    let here = own_address()?;
    let air = PORTS.into_iter().find_map(|port| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).ok()).context("the network is busy, try again")?;
    air.set_broadcast(true)?;
    let (looking, every) = role.patience();
    air.set_read_timeout(Some(every / 5))?;
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let doors = [Door::open("udp", air.local_addr()?.port()), Door::open("tcp", port)];
    println!("twin: looking for another reader from {here}");
    let call = format!("{CALL} {id} {port} {}", role.word());
    let [a, b, c, _] = here.octets();
    let (began, mut called) = (Instant::now(), None::<Instant>);
    loop {
        ensure!(!stopped(), "stopped");
        ensure!(began.elapsed() < looking, "no other reader was found. Open this page on both, and check that they are on the same Wi-Fi");
        if called.is_none_or(|called| called.elapsed() >= every) {
            called = Some(Instant::now());
            for port in PORTS {
                // Some networks only let one of them through, and a computer's firewall only the last.
                for all in [Ipv4Addr::BROADCAST, Ipv4Addr::new(a, b, c, 255), Ipv4Addr::LOCALHOST] {
                    let _ = air.send_to(call.as_bytes(), (all, port));
                }
            }
        }
        match listener.accept() {
            Ok((stream, _)) => return Ok(Found { stream, called: None, _doors: doors }),
            Err(e) if e.kind() != std::io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(100)),
            Err(_) => {}
        }
        let mut answer = [0; 200];
        let Ok((length, from)) = air.recv_from(&mut answer) else { continue };
        let Some((other, port, _)) = heard(&answer[..length]).filter(|(other, _, theirs)| *other != id && role.suits(*theirs)) else { continue };
        if other > id {
            let at = SocketAddr::new(from.ip(), port);
            match TcpStream::connect_timeout(&at, Duration::from_secs(5)) {
                Ok(stream) => return Ok(Found { stream, called: Some(other.into()), _doors: doors }),
                Err(e) => println!("twin: {at} does not answer: {e}"),
            }
        } else {
            // It may not hear what goes to everyone.
            let _ = air.send_to(call.as_bytes(), from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_calls_of_readers_are_heard() {
        assert_eq!(heard(b"kuiwi-twin 1 ab12 4000 open"), Some(("ab12", 4000, Role::Open)));
        assert_eq!([heard(b"kuiwi-twin 2 ab12 4000 open"), heard(b"kuiwi-twin 1 ab12 4000"), heard(b"\xff")], [None; 3]);
    }

    #[test]
    fn someones_own_readers_and_visitors_do_not_mix() {
        let pairs = [(Role::Pair, Role::Pair), (Role::Visit, Role::Visit), (Role::Visit, Role::Open), (Role::Open, Role::Visit)];
        for (a, _) in Role::ALL {
            for (b, _) in Role::ALL {
                assert_eq!(a.suits(b), pairs.contains(&(a, b)), "{a:?} {b:?}");
            }
        }
    }
}
