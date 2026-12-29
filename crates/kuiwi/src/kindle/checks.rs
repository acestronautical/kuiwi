//! What someone can look up or send along when something seems wrong.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use chrono::Utc;
use kuiwi_ui::{Blocked, Six};

use super::{hardware::run, ssh};
use crate::report;

/// Writes what may help with a problem to a file on the drive. Returns its name.
pub fn save_report(home: &Path, buttons: bool) -> Result<String> {
    const NAME: &str = "kuiwi-report.txt";
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
    let shell = |script: &str| run("/bin/sh", &["-c", script], None).unwrap_or_default();
    let log = |path: PathBuf, most: usize| report::tail(&String::from_utf8_lossy(&fs::read(path).unwrap_or_default()), most);
    // As in Unkindle's check: the characters that name the model, and not the serial number they are in.
    let model = "case \"$(cut -c1 /proc/usid)\" in B | 9) cut -c3-4 /proc/usid ;; *) cut -c4-6 /proc/usid ;; esac";
    let books = "find /mnt/us/documents -type f | sed -n 's/.*\\.\\([a-zA-Z0-9]\\{2,5\\}\\)$/\\1/p' | sort | uniq -c | sort -rn | head -n 12";
    let text = format!(
        "Look through this before you share it. Titles, web addresses and typed text are taken out, but it says which Kindle this is\nand when it was used, and something may have been missed.\n\nKuiwi {} on a Kindle\n{}\nmodel: {}\nfirmware: {}\nkernel: {}\nup for: {} seconds\nmemory: {}\ndrive: {}\npage buttons: {}\nfailed starts: {}\nblocked: {:?}\nSSH: {}, over the cable: {}\n\nFiles in documents, by kind:\n{}\n\n== Kuiwi\n{}\n== Unkindle\n{}\n== Starting\n{}",
        env!("CARGO_PKG_VERSION"),
        Utc::now().format("%Y-%m-%d %H:%M UTC"),
        shell(model),
        read("/etc/prettyversion.txt").trim(),
        read("/proc/sys/kernel/osrelease").trim(),
        read("/proc/uptime").split('.').next().unwrap_or_default(),
        shell("grep -E 'MemTotal|MemFree|^Cached' /proc/meminfo | tr -s ' ' | tr '\n' ' '"),
        shell("df -k /mnt/us | tail -n 1 | tr -s ' '"),
        buttons,
        read("/mnt/us/unkindle/failed-starts").trim(),
        blocked(),
        ssh::is_on(),
        ssh::has_cable_network(),
        shell(books),
        log(home.join("kuiwi.log"), 300),
        log("/var/tmp/unkindle/unkindle.log".into(), 100),
        log("/mnt/us/unkindle/autostart.log".into(), 40),
    );
    fs::write(Path::new("/mnt/us").join(NAME), text)?;
    Ok(NAME.into())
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
        offline: counts.is_some(),
        stopped,
        lookups,
        sent,
        closed: list("iptables", "INPUT").contains("(policy DROP"),
        six,
        programs: report::programs(&fs::read_to_string("/var/tmp/unkindle/unkindle.log").unwrap_or_default()),
    }
}
