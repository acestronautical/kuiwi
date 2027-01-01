//! The time: which zone it is for, and keeping it right.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, FixedOffset, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use kuiwi_ui::{Clock, state::Settings};

use super::run;
use crate::{backoff::Backoff, time};

/// When a time server was last asked, and when to ask again.
struct Asked {
    last: Option<(DateTime<Utc>, Duration)>,
    again: Backoff,
}

pub struct Time {
    /// How far the device's own time is from UTC, and when that was asked. It changes twice a year in many places.
    zone: FixedOffset,
    zone_asked: Instant,
    /// The zone someone chose instead.
    chosen: Option<Tz>,
    auto: bool,
    asked: Arc<Mutex<Asked>>,
}

/// From the device's own clock, as its time zone file is not one Kuiwi can read.
fn zone() -> FixedOffset {
    let offset = run("date", &["+%z"], None).and_then(|text| text.trim().parse().ok());
    offset.unwrap_or_else(|| {
        println!("the time zone is not known");
        Utc.fix()
    })
}

/// Since the device was turned on, with the time it was asleep.
pub fn since_start() -> Duration {
    // SAFETY: only zeroes what is then filled in.
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    // SAFETY: writes to `time`.
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &raw mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

fn set_time(to: DateTime<Utc>) -> Result<()> {
    // SAFETY: only zeroes what is then filled in.
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    (time.tv_sec, time.tv_nsec) = (to.timestamp() as _, to.timestamp_subsec_nanos() as _);
    // SAFETY: reads from `time`.
    if unsafe { libc::clock_settime(libc::CLOCK_REALTIME, &raw const time) } != 0 {
        bail!("the clock did not take the new time");
    }
    // The clock that runs while the device is off.
    run("hwclock", &["-w", "-u"], None);
    Ok(())
}

fn at(zone: &impl TimeZone, clock: Clock) -> Option<DateTime<Utc>> {
    Some(zone.with_ymd_and_hms(clock.year, clock.month, clock.day, clock.hour, clock.minute, 0).earliest()?.with_timezone(&Utc))
}

impl Default for Time {
    fn default() -> Self {
        Self { zone: zone(), zone_asked: Instant::now(), chosen: None, auto: false, asked: Arc::new(Mutex::new(Asked { last: None, again: Backoff::new(Duration::from_secs(15 * 60), Duration::from_secs(4 * 60 * 60)) })) }
    }
}

impl Time {
    pub fn now(&self) -> Clock {
        let now = Utc::now();
        self.chosen.map_or_else(|| crate::clock(now.with_timezone(&self.zone)), |zone| crate::clock(now.with_timezone(&zone)))
    }

    pub fn set(&self, clock: Clock) -> Result<()> {
        set_time(self.chosen.map_or_else(|| at(&self.zone, clock), |zone| at(&zone, clock)).context("there is no such time")?)
    }

    pub fn follow(&mut self, settings: &Settings) {
        self.chosen = settings.zone.as_deref().and_then(|zone| zone.parse().ok());
        self.auto = settings.auto_time;
    }

    pub fn refresh(&mut self, online: bool) {
        if self.zone_asked.elapsed() > Duration::from_secs(15 * 60) {
            (self.zone, self.zone_asked) = (zone(), Instant::now());
        }
        if self.auto && online {
            self.keep_right();
        }
    }

    /// Asks a time server about once a day.
    fn keep_right(&self) {
        let now = Utc::now();
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        // By the clock itself, as others stand still while it sleeps.
        let due = asked.last.is_none_or(|(when, wait)| (now - when).to_std().map_or(true, |since| since > wait));
        if !due {
            return;
        }
        asked.last = Some((now, asked.again.again()));
        let asked = self.asked.clone();
        std::thread::spawn(move || match time::ask() {
            Ok(behind) => {
                if behind.num_milliseconds().abs() > 500 {
                    println!("the clock was off by {} seconds", behind.num_seconds());
                    if let Err(e) = set_time(Utc::now() + behind) {
                        eprintln!("time: {e:#}");
                    }
                }
                let mut asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
                asked.again.reset();
                asked.last = Some((Utc::now(), Duration::from_secs(24 * 60 * 60)));
            }
            Err(e) => eprintln!("time: {e:#}"),
        });
    }
}
