//! Writes what may help with a problem to a file on the drive.

use std::{fs, path::Path};

use anyhow::Result;
use chrono::Utc;

use super::run;
use crate::report;

/// What differs from device to device.
pub struct Problem<'a> {
    pub drive: &'a str,
    pub books: &'a str,
    pub on: &'a str,
    /// More about the device: a name, and what to say about it.
    pub facts: Vec<(&'a str, String)>,
    /// Titles of logs, their files, and how many lines at the end matter.
    pub logs: Vec<(&'a str, &'a Path, usize)>,
}

/// Returns the name of the file.
pub fn write(problem: &Problem) -> Result<String> {
    const NAME: &str = "kuiwi-report.txt";
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
    let shell = |script: &str| run("/bin/sh", &["-c", script], None).unwrap_or_default();
    let kinds = format!("find {} -type f ! -path '*/.*' | sed -n 's/.*\\.\\([a-zA-Z0-9]\\{{2,5\\}}\\)$/\\1/p' | sort | uniq -c | sort -rn | head -n 12", problem.books);
    let mut text = format!(
        "Look through this before you share it. Titles, web addresses and typed text are taken out, but it says which model this is\nand when it was used, and something may have been missed.\n\nKuiwi {} on a {}\n{}\n",
        env!("CARGO_PKG_VERSION"),
        problem.on,
        Utc::now().format("%Y-%m-%d %H:%M UTC"),
    );
    let common = [
        ("kernel", read("/proc/sys/kernel/osrelease").trim().to_string()),
        ("USB", report::usb(Path::new("/sys"), &read("/proc/filesystems"))),
        ("up for", format!("{} seconds", read("/proc/uptime").split('.').next().unwrap_or_default())),
        ("memory", shell("grep -E 'MemTotal|MemFree|^Cached' /proc/meminfo | tr -s ' ' | tr '\n' ' '")),
        ("drive", shell(&format!("df -k {} | tail -n 1 | tr -s ' '", problem.drive))),
    ];
    for (name, what) in problem.facts.iter().chain(&common) {
        text += &format!("{name}: {what}\n");
    }
    text += &format!("\nBooks and other files, by kind:\n{}\n", shell(&kinds));
    for (title, path, most) in &problem.logs {
        text += &format!("\n== {title}\n{}", report::tail(&String::from_utf8_lossy(&fs::read(path).unwrap_or_default()), *most));
    }
    fs::write(Path::new(problem.drive).join(NAME), text)?;
    Ok(NAME.into())
}
