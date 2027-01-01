//! What someone can look up or send along when something seems wrong.

use std::{fs, path::Path};

use anyhow::Result;
use kuiwi_ui::{Blocked, Six};

use super::{DRIVE, RUN, UNKINDLE, is_in_use};
use crate::device::{
    problem::{self, Problem},
    run, ssh,
};

/// Everything of Kobo's that can go online, or starts what can.
const PROGRAMS: [&str; 9] = ["nickel", "hindenburg", "sickel", "fickel", "strickel", "fontickel", "adobehost", "QtWebEngineProcess", "ntpd"];

fn is_running(program: &str) -> bool {
    run("pidof", &[program], None).is_some()
}

/// Writes what may help with a problem to a file on the drive. Returns its name.
pub fn save_report(home: &Path, buttons: bool) -> Result<String> {
    let read = |path: &Path| fs::read_to_string(path).unwrap_or_default().trim().to_string();
    // A serial number, versions, and the model. The first is nobody's business.
    let version = read(&Path::new(DRIVE).join(".kobo/version"));
    let parts: Vec<&str> = version.split(',').collect();
    let model = parts.last().map_or("", |last| last.trim_start_matches(['0', '-']));
    problem::write(&Problem {
        drive: DRIVE,
        books: DRIVE,
        on: "Kobo",
        facts: vec![
            ("model", model.into()),
            ("firmware", parts.get(2).copied().unwrap_or_default().into()),
            ("page buttons", buttons.to_string()),
            ("failed starts", read(&Path::new(UNKINDLE).join("failed-starts"))),
            ("blocked", format!("{:?}", blocked())),
            ("SSH", format!("{}, someone is connected: {}", ssh::is_on(), is_in_use())),
        ],
        logs: vec![
            ("Kuiwi", &home.join("kuiwi.log"), 300),
            ("Unkindle", &Path::new(RUN).join("unkindle.log"), 100),
            ("Starting", &Path::new(UNKINDLE).join("start.log"), 40),
        ],
    })
}

pub fn blocked() -> Blocked {
    // Bytes sent are the ninth number after the name.
    let traffic = fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let interface = super::wifi::interface();
    let wifi = traffic.lines().find_map(|line| line.trim_start().strip_prefix(interface)?.strip_prefix(':'));
    let sent = wifi.and_then(|numbers| numbers.split_whitespace().nth(8)?.parse().ok()).unwrap_or(0);
    let has_six = fs::read_to_string("/proc/net/if_inet6").is_ok_and(|text| text.lines().any(|line| !line.trim_end().ends_with(" lo")));
    Blocked {
        running: Some(PROGRAMS.into_iter().filter(|program| is_running(program)).map(str::to_string).collect()),
        sent,
        closed: !ssh::is_on(),
        six: if has_six { Six::Open } else { Six::Off },
        ..Blocked::default()
    }
}
