//! The kiwi as a file, with what was read, as its books and its savings come from that.

use std::{fs, path::{Path, PathBuf}};

use anyhow::{Context, Result};
use kuiwi_ui::{KeptKiwi, burrow::Burrow};
use serde::{Deserialize, Serialize};

use crate::history::{History, date};

/// On the drive, where people find it.
pub const NAME: &str = "Kiwi.json";

#[derive(Serialize, Deserialize)]
pub struct Backup {
    /// As in "2026-12-30".
    saved: String,
    pub kiwi: Burrow,
    pub read: History,
}

/// Browsers put a number behind names they have seen before, as in "Kiwi (1).json".
pub fn is_backup(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("kiwi") && name.ends_with(".json")
}

impl Backup {
    pub fn new(saved: String, kiwi: Burrow, read: History) -> Self {
        Self { saved, kiwi, read }
    }

    pub fn text(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }

    /// Never leaves half a file in place of a good one.
    pub fn save(&self, drive: &Path) -> Result<()> {
        let part: PathBuf = drive.join(format!("{NAME}.part"));
        fs::write(&part, self.text()?)?;
        Ok(fs::rename(part, drive.join(NAME))?)
    }

    pub fn open(drive: &Path) -> Result<Self> {
        let text = fs::read(drive.join(NAME)).with_context(|| format!("{NAME} could not be read"))?;
        serde_json::from_slice(&text).with_context(|| format!("{NAME} is not a backup of a kiwi, or it is damaged"))
    }

    pub fn about(&self) -> KeptKiwi {
        KeptKiwi { day: date(&self.saved).unwrap_or_else(|| "some time ago".into()), books: self.read.tally(&self.saved).finished }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kiwi_comes_back_as_it_was() {
        let drive = std::env::temp_dir().join(format!("kuiwi-backup-{}", std::process::id()));
        fs::create_dir_all(&drive).unwrap();
        assert!(Backup::open(&drive).is_err());
        let kiwi = Burrow { owned: vec!["rug".into()], spent: 20, earned: 7, planted: Some((5, 5)), ..Burrow::default() };
        Backup::new("2026-12-30".into(), kiwi.clone(), History::default()).save(&drive).unwrap();
        let back = Backup::open(&drive).unwrap();
        assert_eq!((back.kiwi.clone(), back.about()), (kiwi, KeptKiwi { day: "Dec 30, 2026".into(), books: 0 }));
        fs::write(drive.join(NAME), "{\"saved\":").unwrap();
        assert!(Backup::open(&drive).is_err());
        fs::remove_dir_all(drive).unwrap();
        assert!(is_backup("Kiwi (1).json") && is_backup("kiwi.json") && !is_backup("Kiwi.epub"));
    }
}
