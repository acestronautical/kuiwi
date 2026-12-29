//! Makes the files that tell older versions about a release, and signs them. Only for those who publish Kuiwi.
//!
//!   cargo run --example release -- key                         makes a key, once, and shows its public half
//!   cargo run --example release -- sign 1.1.0 DOWNLOAD NOTES   writes update.json and update.json.sig beside the download
//!
//! NOTES is a file with one change on each line. The key is in ~/.config/kuiwi/release-key, and must stay secret. Without it,
//! versions that people have will not accept another release, so keep a copy somewhere safe.

use std::{fs, io::Write, path::PathBuf};

use anyhow::{Context, Result, bail, ensure};
use ring::{
    digest,
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let path = PathBuf::from(std::env::var_os("HOME").context("there is no home folder")?).join(".config/kuiwi/release-key");
    match args[..] {
        ["key"] => {
            ensure!(!path.exists(), "there is a key already, in {}", path.display());
            fs::create_dir_all(path.parent().context("no folder")?)?;
            let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).ok().context("no key could be made")?;
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            options.open(&path)?.write_all(key.as_ref())?;
            let pair = Ed25519KeyPair::from_pkcs8(key.as_ref()).ok().context("the key is damaged")?;
            println!("{}", hex(pair.public_key().as_ref()));
        }
        ["sign", version, download, notes] => {
            let pair = Ed25519KeyPair::from_pkcs8(&fs::read(&path)?).ok().context("the key is damaged")?;
            let known = include_str!("../src/release-key.txt").trim();
            ensure!(hex(pair.public_key().as_ref()) == known, "this key is not the one Kuiwi knows");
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
            fs::write(download.with_file_name("update.json"), &about)?;
            fs::write(download.with_file_name("update.json.sig"), hex(pair.sign(&about).as_ref()))?;
            println!("signed {name} as {version}");
        }
        _ => bail!("use it as: release key, or: release sign VERSION DOWNLOAD NOTES"),
    }
    Ok(())
}
