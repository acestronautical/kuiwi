//! What Kuiwi asks of the system, on any device.

use std::{
    cell::Cell,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// Something that takes a while to find out, and is asked for all the time.
pub struct Lately<T>(Cell<Option<(Instant, T)>>);

impl<T: Copy> Lately<T> {
    pub fn new() -> Self {
        Self(Cell::new(None))
    }

    pub fn get(&self, look: impl FnOnce() -> T) -> T {
        if let Some((at, value)) = self.0.get()
            && at.elapsed() < Duration::from_secs(1)
        {
            return value;
        }
        let value = look();
        self.0.set(Some((Instant::now(), value)));
        value
    }

    /// It may have changed.
    pub fn forget(&self) {
        self.0.set(None);
    }
}

const SUPPLIES: &str = "/sys/class/power_supply";

/// What a program prints, if it does what it should.
pub fn run(program: &str, args: &[&str], input: Option<&str>) -> Option<String> {
    let stdin = if input.is_some() { Stdio::piped() } else { Stdio::null() };
    let mut child = Command::new(program).args(args).stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(input.as_bytes());
    }
    let output = child.wait_with_output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

/// The address on Wi-Fi.
pub fn address() -> Option<String> {
    let mut first = std::ptr::null_mut();
    // SAFETY: fills in a list, which is freed below.
    if unsafe { libc::getifaddrs(&raw mut first) } != 0 {
        return None;
    }
    let (mut next, mut found) = (first, None);
    while !next.is_null() {
        // SAFETY: from the list, until it is freed. The address is checked for its kind before it is read as one.
        unsafe {
            let about = &*next;
            let name = std::ffi::CStr::from_ptr(about.ifa_name);
            if (name == c"wlan0" || name == c"eth0") && !about.ifa_addr.is_null() && i32::from((*about.ifa_addr).sa_family) == libc::AF_INET {
                let address = (*about.ifa_addr.cast::<libc::sockaddr_in>()).sin_addr.s_addr;
                found = Some(std::net::Ipv4Addr::from(u32::from_be(address)).to_string());
            }
            next = about.ifa_next;
        }
    }
    // SAFETY: from getifaddrs, and nothing points into it any more.
    unsafe { libc::freeifaddrs(first) };
    found
}

pub fn lock<T>(notes: &Mutex<T>) -> MutexGuard<'_, T> {
    notes.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// How warm the battery is, in degrees Celsius.
#[derive(Default)]
pub struct Heat {
    pub degrees: Option<i16>,
    noted: i16,
}

impl Heat {
    pub fn read(&mut self, battery: &Path) {
        // The chip in a Voyage and older Kindles counts in Fahrenheit, and nobody has checked how.
        if battery.to_string_lossy().contains("max77696") {
            return;
        }
        let read = |name: &str| fs::read_to_string(battery.join(name)).ok()?.trim().parse::<i32>().ok();
        // A Kobo has whole degrees, and Kindles tenths. More than this is a mistake.
        let degrees = read("temperature").or_else(|| Some(read("temp")? / 10)).filter(|degrees| (-30..=90).contains(degrees));
        self.degrees = degrees.map(|degrees| degrees as i16);
        // For finding out what is too much.
        if let Some(degrees) = self.degrees.filter(|degrees| degrees.abs_diff(self.noted) >= 5) {
            println!("the battery is at {degrees} degrees");
            self.noted = degrees;
        }
    }
}

/// The folder of a battery or a cable.
pub fn supply(kinds: &[&str], needs: &str) -> Option<PathBuf> {
    let supplies = fs::read_dir(SUPPLIES).ok()?.flatten().map(|entry| entry.path());
    let mut fitting: Vec<PathBuf> = supplies
        .filter(|supply| !supply.ends_with("soda_fg"))
        .filter(|supply| fs::read_to_string(supply.join("type")).is_ok_and(|kind| kinds.contains(&kind.trim())) && supply.join(needs).exists())
        .collect();
    fitting.sort();
    fitting.into_iter().next()
}
