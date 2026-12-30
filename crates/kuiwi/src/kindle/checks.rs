//! What someone can look up or send along when something seems wrong.

use std::{fs, path::Path};

use anyhow::Result;
use kuiwi_ui::{Blocked, Six};

use super::cable;
use crate::{
    device::{
        problem::{self, Problem},
        run, ssh,
    },
    report,
};

/// Writes what may help with a problem to a file on the drive. Returns its name.
pub fn save_report(home: &Path, buttons: bool) -> Result<String> {
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default().trim().to_string();
    // As in Unkindle's check: the characters that name the model, and not the serial number they are in.
    let model = "case \"$(cut -c1 /proc/usid)\" in B | 9) cut -c3-4 /proc/usid ;; *) cut -c4-6 /proc/usid ;; esac";
    problem::write(&Problem {
        drive: "/mnt/us",
        books: "/mnt/us/documents",
        on: "Kindle",
        facts: vec![
            ("model", run("/bin/sh", &["-c", model], None).unwrap_or_default()),
            ("firmware", read("/etc/prettyversion.txt")),
            ("page buttons", buttons.to_string()),
            ("failed starts", read("/mnt/us/unkindle/failed-starts")),
            ("blocked", format!("{:?}", blocked())),
            ("only power from the cable", cable::is_only_power().to_string()),
            ("SSH", format!("{}, over the cable: {}", ssh::is_on(), cable::has_cable_network())),
        ],
        logs: vec![
            ("Kuiwi", &home.join("kuiwi.log"), 300),
            ("Unkindle", Path::new("/var/tmp/unkindle/unkindle.log"), 100),
            ("Starting", Path::new("/mnt/us/unkindle/autostart.log"), 40),
        ],
    })
}

/// What the firewall says.
pub fn blocked() -> Blocked {
    let list = |program: &str, chain: &str| run(program, &["-L", chain, "-n", "-v", "-x"], None).unwrap_or_default();
    let shut = |program: &str| {
        let text = list(program, "OUTPUT");
        text.contains("(policy DROP") && text.contains("UNKINDLE_OUT")
    };
    let counts = report::counts(&list("iptables", "UNKINDLE_OUT")).filter(|_| shut("iptables"));
    let (stopped, lookups, sent) = counts.unwrap_or_default();
    // Unkindle turns it off where nothing can filter it.
    let has_six = fs::read_to_string("/proc/net/if_inet6").is_ok_and(|text| text.lines().any(|line| !line.trim_end().ends_with(" lo")));
    let six = match has_six {
        false => Six::Off,
        true if shut("ip6tables") => Six::Blocked,
        true => Six::Open,
    };
    Blocked {
        running: None,
        offline: counts.is_some(),
        stopped,
        lookups,
        sent,
        closed: list("iptables", "INPUT").contains("(policy DROP"),
        six,
        programs: report::programs(&fs::read_to_string("/var/tmp/unkindle/unkindle.log").unwrap_or_default()),
    }
}
