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
/// How long two may look for each other.
const LOOKING: Duration = Duration::from_secs(5 * 60);

/// The name and the port in a call, if it is one.
fn heard(call: &[u8]) -> Option<(&str, u16)> {
    let (id, port) = std::str::from_utf8(call).ok()?.strip_prefix(CALL)?.trim().split_once(' ')?;
    Some((id, port.parse().ok()?))
}

/// Another reader.
pub struct Found {
    pub stream: TcpStream,
    /// Its name, if this one has called it.
    pub called: Option<String>,
    /// What it says gets in for as long as this is here.
    pub _doors: [Door; 2],
}

pub fn other(id: &str, stopped: &dyn Fn() -> bool) -> Result<Found> {
    let here = own_address()?;
    let air = PORTS.into_iter().find_map(|port| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).ok()).context("the network is busy, try again")?;
    air.set_broadcast(true)?;
    air.set_read_timeout(Some(Duration::from_millis(200)))?;
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let doors = [Door::open("udp", air.local_addr()?.port()), Door::open("tcp", port)];
    println!("twin: looking for another reader from {here}");
    let call = format!("{CALL} {id} {port}");
    let [a, b, c, _] = here.octets();
    let (began, mut called) = (Instant::now(), None::<Instant>);
    loop {
        ensure!(!stopped(), "stopped");
        ensure!(began.elapsed() < LOOKING, "no other reader was found. Open this page on both, and check that they are on the same Wi-Fi");
        if called.is_none_or(|called| called.elapsed() >= Duration::from_secs(1)) {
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
        let Some((other, port)) = heard(&answer[..length]).filter(|(other, _)| *other != id) else { continue };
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
        assert_eq!(heard(b"kuiwi-twin 1 ab12 4000"), Some(("ab12", 4000)));
        assert_eq!([heard(b"kuiwi-twin 2 ab12 4000"), heard(b"kuiwi-twin 1 ab12"), heard(b"\xff")], [None; 3]);
    }
}
