//! Puts a newer Kuiwi in place of this one, when asked.
//!
//! The newest release has a small file that names its version and the checksum of its download, and a signature of that file.
//! The new version is unpacked into `update` beside this one. `kuiwi-start` then swaps them, and swaps them back if the new
//! one does not stay up for long enough to call `confirm`.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use kuiwi_ui::Update;
use ring::{digest, signature};
use serde::{Deserialize, Serialize};

/// The download for this kind of device, and what says which is the newest.
const DOWNLOAD: &str = if cfg!(feature = "kobo") { "kuiwi-kobo.zip" } else { "kuiwi-kindle.zip" };
const NEWEST: &str = if cfg!(feature = "kobo") {
    "https://github.com/acestronautical/kuiwi/releases/latest/download/update-kobo.json"
} else {
    "https://github.com/acestronautical/kuiwi/releases/latest/download/update.json"
};
/// Each goes with a private key that may sign releases. See `examples/release.rs`.
const KEYS: &str = include_str!("release-keys.txt");
/// What a release may bring. Anything else in it is left out.
const PARTS: [&str; 5] = ["assets", "kuiwi", "kuiwi-web", "kuiwi-start", "LICENSE"];

/// What a release says about itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub notes: Vec<String>,
}

pub struct Updater {
    /// The folder Kuiwi is in.
    home: PathBuf,
    state: Arc<Mutex<Update>>,
    found: Arc<Mutex<Option<Release>>>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Result<Vec<u8>> {
    let text = text.trim();
    ensure!(text.len() % 2 == 0 && text.is_ascii(), "not a key or a signature");
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).context("not a key or a signature")).collect()
}

fn numbers(version: &str) -> Vec<u32> {
    version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

/// Reads what a release says about itself, if one of the right keys signed it. `keys` has one on each line, and notes after `#`.
fn read(about: &[u8], signed: &str, keys: &str) -> Result<Release> {
    let signed = unhex(signed)?;
    let mut keys = keys.lines().map(|line| line.split('#').next().unwrap_or("").trim()).filter(|key| !key.is_empty());
    let is_ours = keys.any(|key| unhex(key).is_ok_and(|key| signature::UnparsedPublicKey::new(&signature::ED25519, key).verify(about, &signed).is_ok()));
    ensure!(is_ours, "the update is not signed by Kuiwi’s makers");
    Ok(serde_json::from_slice(about)?)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(40))
        .user_agent(concat!("Kuiwi/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn small(url: &str) -> Result<Option<Vec<u8>>> {
    match agent().get(url).call() {
        Ok(answer) => {
            let mut bytes = Vec::new();
            answer.into_reader().take(64 * 1024).read_to_end(&mut bytes)?;
            Ok(Some(bytes))
        }
        // Releases before updates existed.
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The newest release, if it is newer than this one.
fn look(url: &str) -> Result<Option<Release>> {
    let Some(about) = small(url)? else { return Ok(None) };
    let signed = small(&format!("{url}.sig"))?.context("the update is not signed")?;
    let release = read(&about, &String::from_utf8_lossy(&signed), KEYS)?;
    // Both are signed, so only this tells them apart.
    ensure!(release.url.ends_with(&format!("/{DOWNLOAD}")), "the update is for another kind of device");
    Ok(Some(release).filter(|release| numbers(&release.version) > numbers(env!("CARGO_PKG_VERSION"))))
}

/// Gets a file, and says how much of it is here about once a second. Fails unless it is exactly what was meant: `wanted` is its
/// SHA-256 or SHA-512.
pub fn fetch(url: &str, size: u64, wanted: &str, to: &Path, mut progress: impl FnMut(u64)) -> Result<()> {
    let mut from = agent().get(url).call()?.into_reader().take(size + 1);
    let mut file = File::create(to)?;
    let mut sum = digest::Context::new(if wanted.len() == 128 { &digest::SHA512 } else { &digest::SHA256 });
    let mut buffer = vec![0; 64 * 1024];
    let (mut copied, mut told) = (0, Instant::now());
    loop {
        let count = from.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])?;
        sum.update(&buffer[..count]);
        copied += count as u64;
        if told.elapsed() > Duration::from_secs(1) {
            told = Instant::now();
            progress(copied);
        }
    }
    ensure!(copied == size && hex(sum.finish().as_ref()) == wanted.to_lowercase(), "the download is not complete");
    Ok(file.sync_all()?)
}

/// Unpacks a release into `to`.
fn unpack(archive: &Path, to: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(File::open(archive)?)?;
    for n in 0..archive.len() {
        let mut entry = archive.by_index(n)?;
        let Some(name) = entry.enclosed_name() else { bail!("the download has a file with a strange name") };
        let Ok(name) = name.strip_prefix("kuiwi") else { continue };
        if entry.is_dir() || !name.components().next().is_some_and(|first| PARTS.iter().any(|part| first.as_os_str() == *part)) {
            continue;
        }
        let path = to.join(name);
        fs::create_dir_all(path.parent().context("a file without a folder")?)?;
        let mut file = File::create(&path)?;
        std::io::copy(&mut entry, &mut file)?;
        file.sync_all()?;
        #[cfg(unix)]
        if name.components().count() == 1 && !name.starts_with("LICENSE") {
            use std::os::unix::fs::PermissionsExt;
            // Drives without permissions do not mind.
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o755));
        }
    }
    ensure!(to.join("kuiwi").is_file() && to.join("assets").is_dir(), "parts of the download are missing");
    Ok(())
}

impl Updater {
    /// Nothing where Kuiwi was not installed from a release.
    pub fn new(home: &Path) -> Option<Self> {
        if !home.join("kuiwi-start").is_file() {
            return None;
        }
        let failed = home.join("update-failed");
        let state = if failed.exists() {
            let _ = fs::remove_file(failed);
            Update::Failed("The new version did not start, so Kuiwi went back to this one.".into())
        } else {
            Update::Unknown
        };
        Some(Self { home: home.into(), state: Arc::new(Mutex::new(state)), found: Arc::default() })
    }

    pub fn state(&self) -> Update {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set(state: &Mutex<Update>, to: Update) {
        *state.lock().unwrap_or_else(PoisonError::into_inner) = to;
    }

    pub fn look(&self) {
        if matches!(self.state(), Update::Looking | Update::Getting(_) | Update::Restart) {
            return;
        }
        Self::set(&self.state, Update::Looking);
        let (state, found) = (self.state.clone(), self.found.clone());
        let url = std::env::var("KUIWI_UPDATE_URL").unwrap_or_else(|_| NEWEST.into());
        thread::spawn(move || {
            let answer = look(&url);
            let shown = match &answer {
                Ok(Some(release)) => Update::Newer { version: release.version.clone(), size: release.size, notes: release.notes.clone() },
                Ok(None) => Update::Latest,
                Err(e) => {
                    eprintln!("update: {e:#}");
                    Update::Failed("Kuiwi could not look for updates. Check your Wi-Fi and try again.".into())
                }
            };
            *found.lock().unwrap_or_else(PoisonError::into_inner) = answer.ok().flatten();
            Self::set(&state, shown);
        });
    }

    pub fn get(&self) {
        let Some(release) = self.found.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
        Self::set(&self.state, Update::Getting(0));
        let (state, folder) = (self.state.clone(), self.home.join("update"));
        thread::spawn(move || {
            let ready = || -> Result<()> {
                let _ = fs::remove_dir_all(&folder);
                fs::create_dir_all(&folder)?;
                let archive = folder.join("kuiwi.zip");
                let size = release.size.max(1);
                fetch(&release.url, release.size, &release.sha256, &archive, |here| Self::set(&state, Update::Getting((here * 100 / size).min(99) as u8)))?;
                Self::set(&state, Update::Getting(100));
                unpack(&archive, &folder.join("new"))?;
                fs::remove_file(&archive)?;
                // Last, as it says that all the rest is there.
                File::create(folder.join("ready"))?.sync_all()?;
                Ok(())
            };
            match ready() {
                Ok(()) => Self::set(&state, Update::Restart),
                Err(e) => {
                    let _ = fs::remove_dir_all(&folder);
                    Self::set(&state, Update::Failed(format!("The update could not be installed: {e:#}. Nothing has changed.")));
                }
            }
        });
    }

    /// Keeps the version that is running, once it has shown that it works.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn confirm(&self) {
        let folder = self.home.join("update");
        if !folder.join("trying").exists() {
            return;
        }
        let start = folder.join("new/kuiwi-start");
        if start.is_file()
            && let Err(e) = fs::rename(start, self.home.join("kuiwi-start"))
        {
            eprintln!("update: {e}");
        }
        // First, so that half of an old version is never brought back.
        let _ = fs::remove_file(folder.join("trying"));
        let _ = fs::remove_dir_all(folder);
        println!("updated to {}", env!("CARGO_PKG_VERSION"));
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use ring::{rand::SystemRandom, signature::{Ed25519KeyPair, KeyPair}};

    use super::*;

    #[test]
    fn only_signed_releases_are_believed() {
        let pair = Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap().as_ref()).unwrap();
        let key = hex(pair.public_key().as_ref());
        let about = br#"{"version":"1.10.0","url":"u","size":3,"sha256":"00"}"#;
        let signed = hex(pair.sign(about).as_ref());
        assert_eq!(read(about, &signed, &key).unwrap().version, "1.10.0");
        assert!(read(br#"{"version":"1.10.1","url":"u","size":3,"sha256":"00"}"#, &signed, &key).is_err());
        assert!(read(about, &signed, KEYS).is_err());
        assert!(read(about, &signed, &format!("# notes\n{} # the first\n\n{key} # a spare\n", "0".repeat(64))).is_ok());
        assert!(read(about, &signed, "").is_err());
        assert!(numbers("1.10.0") > numbers("1.9.3") && numbers("1.0.0") == numbers("1.0.0"));
    }

    /// A folder with version 1, and version 2 waiting in `update`. The programs only write their names.
    fn waiting(name: &str, new: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("kuiwi-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("assets")).unwrap();
        fs::write(home.join("assets/font"), "one").unwrap();
        fs::write(home.join("kuiwi"), "#!/bin/sh\necho one\n").unwrap();
        fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/kindle/kuiwi-start"), home.join("kuiwi-start")).unwrap();
        let archive = home.join("new.zip");
        let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (path, text) in [("kuiwi/assets/font", "two"), ("kuiwi/kuiwi", new), ("kuiwi/kuiwi-start", "newer"), ("kuiwi/data/settings.json", "no"), ("other", "no")] {
            zip.start_file(path, options).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        unpack(&archive, &home.join("update/new")).unwrap();
        assert!(!home.join("update/new/data").exists());
        fs::write(home.join("update/ready"), "").unwrap();
        for name in ["kuiwi", "kuiwi-start"] {
            Command::new("chmod").arg("+x").arg(home.join(name)).status().unwrap();
        }
        home
    }

    fn start(home: &Path) -> String {
        String::from_utf8(Command::new(home.join("kuiwi-start")).output().unwrap().stdout).unwrap()
    }

    #[test]
    fn a_new_version_that_works_stays() {
        let home = waiting("good", "#!/bin/sh\necho two\n");
        let updater = Updater::new(&home).unwrap();
        assert!(start(&home).ends_with("two\n"));
        updater.confirm();
        assert_eq!(fs::read_to_string(home.join("assets/font")).unwrap(), "two");
        assert_eq!(fs::read_to_string(home.join("kuiwi-start")).unwrap(), "newer");
        assert!(!home.join("update").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_new_version_that_does_not_start_goes_away_again() {
        let home = waiting("bad", "#!/bin/sh\nexit 1\n");
        assert_eq!(start(&home), "putting a new version in place\n");
        assert!(start(&home).ends_with("one\n"));
        assert_eq!(fs::read_to_string(home.join("assets/font")).unwrap(), "one");
        assert!(!home.join("update").exists());
        assert!(matches!(Updater::new(&home).unwrap().state(), Update::Failed(_)));
        assert_eq!(Updater::new(&home).unwrap().state(), Update::Unknown, "it says so once");
        assert_eq!(start(&home), "one\n");
        fs::remove_dir_all(home).unwrap();
    }
}
