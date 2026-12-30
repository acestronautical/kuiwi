//! A cable that makes a network for SSH, instead of a drive.

use std::{path::Path, process::Command};

use crate::device::ssh::CABLE;

/// Whether a cable makes a network instead of a drive.
pub fn has_cable_network() -> bool {
    Path::new("/sys/module/g_ether").exists()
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
