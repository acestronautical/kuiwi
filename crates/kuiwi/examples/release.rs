//! Makes the files that tell older versions about a release, and signs them. Only for those who publish Kuiwi.
//!
//!   cargo run --example release -- key FILE                       makes a key, and shows its public half
//!   cargo run --example release -- sign KEY 1.1.0 NOTES DOWNLOAD…  writes update.json, or update-kobo.json, and a signature beside each
//!
//! KEY is such a file, or `-` for hexadecimal from the standard input. NOTES is a file with one change on each line. Public halves
//! go in src/release-keys.txt. The keys must stay secret, and GitHub does not have them. tools/release/sign.sh uses this.

use std::{
    fs,
    io::Write,
    path::PathBuf,
};

use anyhow::{Context, Result, bail, ensure};
use ring::{
    digest,
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// In hexadecimal from the standard input, which leaves no traces, or else from a file as `key` makes it.
fn key(path: &str) -> Result<Vec<u8>> {
    if path != "-" {
        return fs::read(path).with_context(|| format!("there is no key in {path}"));
    }
    let mut text = String::new();
    std::io::stdin().read_line(&mut text)?;
    let text = text.trim();
    ensure!(!text.is_empty() && text.len() % 2 == 0 && text.is_ascii(), "that is not a key");
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok().context("that is not a key")).collect()
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["key", path] => {
            let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).ok().context("no key could be made")?;
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            options.open(path).with_context(|| format!("cannot make {path}"))?.write_all(key.as_ref())?;
            let pair = Ed25519KeyPair::from_pkcs8(key.as_ref()).ok().context("the key is damaged")?;
            println!("{}", hex(pair.public_key().as_ref()));
        }
        ["sign", path, version, notes, ref downloads @ ..] if !downloads.is_empty() => {
            let pair = Ed25519KeyPair::from_pkcs8(&key(path)?).ok().context("the key is damaged")?;
            ensure!(include_str!("../src/release-keys.txt").contains(&hex(pair.public_key().as_ref())), "this is not a key that Kuiwi knows");
            for download in downloads {
                let (download, file) = (PathBuf::from(download), fs::read(download)?);
                let name = download.file_name().context("the download has no name")?.to_string_lossy().into_owned();
                let about = serde_json::json!({
                    "version": version,
                    "url": format!("https://github.com/acestronautical/kuiwi/releases/download/v{version}/{name}"),
                    "size": file.len(),
                    "sha256": hex(digest::digest(&digest::SHA256, &file).as_ref()),
                    "notes": fs::read_to_string(notes)?.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>(),
                });
                let about = serde_json::to_vec_pretty(&about)?;
                let says = match name.as_str() {
                    "kuiwi-kindle.zip" => "update.json",
                    "kuiwi-kobo.zip" => "update-kobo.json",
                    _ => bail!("{name} is not a download that Kuiwi looks for"),
                };
                fs::write(download.with_file_name(says), &about)?;
                fs::write(download.with_file_name(format!("{says}.sig")), hex(pair.sign(&about).as_ref()))?;
                println!("signed {name} as {version}");
            }
        }
        _ => bail!("use it as: release key FILE, or: release sign KEY VERSION NOTES DOWNLOAD…"),
    }
    Ok(())
}
