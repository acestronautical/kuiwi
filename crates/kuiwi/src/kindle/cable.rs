//! How the Kindle uses its USB cable.

use std::{path::Path, process::Command};

use crate::device::ssh::CABLE;

/// The configured gadget, not the firmware version or the presence of an unused helper.
pub fn uses_mtp() -> bool {
    crate::usb::uses_mtp(Path::new("/sys"))
}

/// Whether a cable makes a network instead of a drive.
pub fn has_cable_network() -> bool {
    Path::new("/sys/module/g_ether").exists()
}

/// What the last line of the kernel's log about it says is at the other end of the cable. The numbers are those of Maxim's chips: 1 is
/// a computer, and 3 only gives power.
fn other_end(log: &str) -> Option<u32> {
    let (_, after) = log.rsplit_once("chgtyp=")?;
    after.split(|letter: char| !letter.is_ascii_digit()).next()?.parse().ok()
}

/// Whether there is surely no computer, as with a charger or a battery pack. Only some Kindles say so, such as the Oasis 3.
pub fn is_only_power() -> bool {
    const READ_ALL: libc::c_int = 3;
    let mut log = vec![0_u8; 1 << 18];
    // SAFETY: it writes no more than there is room for.
    let read = unsafe { libc::klogctl(READ_ALL, log.as_mut_ptr().cast(), log.len() as libc::c_int) };
    log.truncate(read.max(0) as usize);
    other_end(&String::from_utf8_lossy(&log)) == Some(3)
}

/// Lets volumd answer after a sleep. Amazon's service for Wi-Fi asks it about the drive then. While Unkindle has it paused, that takes
/// ten seconds to give up, and on a Voyage the other one that connects has crashed by then. Not with a cable in, which volumd would
/// act on.
pub fn answer_after_sleep() {
    let script = "pid=$(pidof volumd); if grep -q '^State:.*T' /proc/$pid/status; then kill -CONT $pid; sleep 1; kill -STOP $pid; fi";
    std::thread::spawn(move || {
        if let Err(e) = Command::new("/bin/sh").args(["-c", script]).output() {
            println!("volumd: {e}");
        }
    });
}

/// Has the next cable make a network instead of a drive. This must not be done while one is in. Turning it off can crash an
/// Oasis, so that is left to a restart.
pub fn start_cable() {
    // volumd does it when asked, and Unkindle has paused it. After that, it has nothing to do with cables any more. It takes
    // the two events for the cable having gone. The address it picks may be another.
    let script = format!(
        "killall -CONT volumd
        for n in 1 2 3 4 5; do lipc-set-prop -i -- com.lab126.volumd useUsbForNetwork 1 && break; sleep 1; done
        lipc-send-event -r 3 -d 2 com.lab126.hal usbUnconfigured
        lipc-send-event -r 3 -d 2 com.lab126.hal usbPlugOut
        for n in 1 2 3 4 5 6 7 8 9 10 11 12; do [ -e /sys/class/net/usb0 ] && break; sleep 1; done
        ifconfig usb0 {CABLE} && echo ready
        killall -STOP volumd"
    );
    std::thread::spawn(move || {
        let done = Command::new("/bin/sh").args(["-c", &script]).output();
        println!("SSH over the cable: {done:?}, on: {}", has_cable_network());
    });
}

#[cfg(test)]
mod tests {
    use super::other_end;

    #[test]
    fn the_last_thing_plugged_in_counts() {
        let log = "[    4.7] chgtyp=0, USB charger is removed.\n[  923.2] chgtyp=3\n[  930.0] g_mass_storage ready\n";
        assert_eq!(other_end(log), Some(3));
        assert_eq!(other_end(&format!("{log}[  950.1] chgtyp=1\n")), Some(1));
        assert_eq!(other_end("nothing about it"), None);
    }
}
