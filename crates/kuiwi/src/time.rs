//! Asks a time server what time it is, so that the clock stays right.

use std::{
    net::{ToSocketAddrs, UdpSocket},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use chrono::{DateTime, TimeDelta, Utc};

/// Many people's servers, of which one answers. It learns nothing but the address that asks.
const SERVER: (&str, u16) = ("pool.ntp.org", 123);
/// Seconds from 1900, where time servers start, to 1970.
const TO_1970: i64 = 2_208_988_800;

fn stamp(time: DateTime<Utc>) -> [u8; 8] {
    let seconds = (time.timestamp() + TO_1970) as u32;
    let part = (u64::from(time.timestamp_subsec_nanos()) << 32) / 1_000_000_000;
    let mut bytes = [0; 8];
    bytes[..4].copy_from_slice(&seconds.to_be_bytes());
    bytes[4..].copy_from_slice(&(part as u32).to_be_bytes());
    bytes
}

fn moment(bytes: &[u8]) -> Option<DateTime<Utc>> {
    let number = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let seconds = i64::from(number(0)?);
    // The count starts again in 2036.
    let seconds = if seconds < TO_1970 { seconds + (1 << 32) } else { seconds };
    DateTime::from_timestamp(seconds - TO_1970, ((u64::from(number(4)?) * 1_000_000_000) >> 32) as u32)
}

/// How far this clock is behind, from an answer to a question asked at `asked` that came at `came`.
fn behind(answer: &[u8], asked: DateTime<Utc>, came: DateTime<Utc>) -> Result<TimeDelta> {
    ensure!(answer.len() >= 48 && answer[0] & 7 == 4 && (1..16).contains(&answer[1]), "that is not the time");
    ensure!(answer[0] >> 6 != 3, "the server does not know the time either");
    ensure!(answer[24..32] == stamp(asked), "that is an answer to something else");
    let there = moment(&answer[32..40]).context("no time")?;
    let left = moment(&answer[40..48]).context("no time")?;
    ensure!((2025..2100).contains(&chrono::Datelike::year(&left)), "the server is wrong");
    Ok(((there - asked) + (left - came)) / 2)
}

pub fn ask() -> Result<TimeDelta> {
    let to = SERVER.to_socket_addrs()?.find(|address| address.is_ipv4()).context("no time server was found")?;
    let socket = UdpSocket::bind(("0.0.0.0", 0))?;
    socket.connect(to)?;
    socket.set_read_timeout(Some(Duration::from_secs(8)))?;
    let mut question = [0; 48];
    // Version 4, from a client.
    question[0] = 0x23;
    let asked = Utc::now();
    question[40..].copy_from_slice(&stamp(asked));
    socket.send(&question)?;
    let mut answer = [0; 128];
    let count = socket.recv(&mut answer)?;
    behind(&answer[..count], asked, Utc::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_city_has_a_zone() {
        for (city, zone) in kuiwi_ui::state::ZONES {
            assert!(zone.parse::<chrono_tz::Tz>().is_ok(), "{city}");
        }
    }

    #[test]
    fn the_time_comes_from_the_right_answer_only() {
        let asked = DateTime::from_timestamp(1_798_584_580, 250_000_000).unwrap();
        let came = asked + TimeDelta::milliseconds(100);
        let there = asked + TimeDelta::seconds(90) + TimeDelta::milliseconds(50);
        let mut answer = [0; 48];
        (answer[0], answer[1]) = (0x24, 2);
        answer[24..32].copy_from_slice(&stamp(asked));
        answer[32..40].copy_from_slice(&stamp(there));
        answer[40..48].copy_from_slice(&stamp(there));
        let found = behind(&answer, asked, came).unwrap();
        assert!((found - TimeDelta::seconds(90)).num_milliseconds().abs() <= 1, "{found}");
        assert!(behind(&answer, came, came).is_err(), "asked at another moment");
        assert!(behind(&answer[..40], asked, came).is_err());
        answer[0] = 0xe4;
        assert!(behind(&answer, asked, came).is_err(), "a server that is not in step");
        // After 2036.
        assert_eq!(moment(&[0, 0, 0, 10, 0, 0, 0, 0]).unwrap().timestamp(), (1 << 32) - TO_1970 + 10);
    }
}
