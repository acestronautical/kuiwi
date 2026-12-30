//! SSH, for people who work on Kuiwi or their device. The server is Dropbear, built by `tools/kindle/ssh/build.sh`.
//!
//! It runs from a folder in memory, so it is gone after a restart, does not keep a computer from having the drive, and stays
//! while Kuiwi is replaced by another version.

use std::{
    fs,
    io::ErrorKind,
    net::Ipv4Addr,
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result, ensure};

use crate::receive::{own_address, words};

const PLACE: &str = if cfg!(feature = "kobo") { "/tmp/kuiwi-ssh" } else { "/var/tmp/kuiwi-ssh" };
/// Where a cable that makes a network leads. The same as with USBNetLite.
pub const CABLE: Ipv4Addr = Ipv4Addr::new(192, 168, 15, 244);
/// Only from networks at home, whatever else the device may be on. Where there is no firewall, from anywhere that can reach it.
const NEAR: &str = "10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16";

fn place(name: &str) -> PathBuf {
    Path::new(PLACE).join(name)
}

/// A file only root can read.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let _ = fs::remove_file(path);
    std::io::Write::write_all(&mut fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?, bytes)?;
    Ok(())
}

/// The server and what it started for each connection.
fn processes() -> Vec<libc::pid_t> {
    let server = place("kuiwi-ssh");
    let found = fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|entry| {
        let id = entry.file_name().to_str()?.parse().ok()?;
        (fs::read_link(entry.path().join("exe")).ok()? == server).then_some(id)
    });
    found.collect()
}

fn firewall(what: &str) -> bool {
    let args = [what, "INPUT", "-p", "tcp", "--dport", "22", "-s", NEAR, "-j", "ACCEPT"];
    Command::new("iptables").args(args).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|status| status.success())
}

/// A Kobo has a server too, which a file on its drive turns on. This is its first process, and not one for a connection.
fn stock_server() -> Option<libc::pid_t> {
    if cfg!(not(feature = "kobo")) {
        return None;
    }
    fs::read_dir("/proc").ok()?.flatten().find_map(|entry| {
        let id = entry.file_name().to_str()?.parse().ok()?;
        let about = fs::read_to_string(entry.path().join("stat")).ok()?;
        let mut parts = about.split(' ');
        (parts.nth(1) == Some("(sshd)") && parts.nth(1) == Some("1")).then_some(id)
    })
}

pub fn is_on() -> bool {
    is_ours_on() || stock_server().is_some()
}

fn is_ours_on() -> bool {
    let id = fs::read_to_string(place("pid")).unwrap_or_default();
    let id = id.trim();
    !id.is_empty() && fs::read_link(format!("/proc/{id}/exe")).is_ok_and(|exe| exe == place("kuiwi-ssh"))
}

/// Whether Wi-Fi has to stay on for this: Kuiwi's own was turned on for a reason. Another, such as Kobo's, may always be there.
pub fn needs_wifi() -> bool {
    is_ours_on() || is_used()
}

/// Whether someone is connected now.
pub fn is_used() -> bool {
    is_on() && processes().len() > 1
}

pub fn program(home: &Path) -> PathBuf {
    home.join("assets/ssh/kuiwi-ssh")
}

/// Where it can be reached, and the password.
pub fn login() -> Option<(String, String)> {
    if !is_ours_on() && stock_server().is_some() {
        return Some((own_address().ok()?.to_string(), "the one you chose for it".into()));
    }
    let password = is_ours_on().then(|| fs::read_to_string(place("password")).ok()).flatten()?;
    let address = if super::has_cable_network() { CABLE } else { own_address().unwrap_or(CABLE) };
    Some((address.to_string(), password.trim().into()))
}

pub fn start(home: &Path) -> Result<()> {
    if is_on() {
        return Ok(());
    }
    stop();
    // Terminals, which a Kobo only has with its own server.
    if !Path::new("/dev/pts/ptmx").exists() {
        let _ = fs::create_dir("/dev/pts");
        let _ = Command::new("mount").args(["-t", "devpts", "none", "/dev/pts", "-o", "mode=0622"]).status();
    }
    fs::DirBuilder::new().mode(0o700).create(PLACE).context("there is no room in memory")?;
    fs::DirBuilder::new().mode(0o700).create(place("keys"))?;
    let program = self::program(home);
    fs::copy(&program, place("kuiwi-ssh")).with_context(|| format!("cannot copy {}", program.display()))?;
    fs::set_permissions(place("kuiwi-ssh"), fs::Permissions::from_mode(0o700))?;
    // Easy to type, and still a billion or more. Dropbear only lets someone try a few at a time.
    write(&place("password"), words(3)?.as_bytes())?;

    // Keys someone put here, or gave to USBNetLite or a Kobo's own server earlier. The drive has no permissions, and Dropbear wants them right.
    let mut keys = String::new();
    let before = if cfg!(feature = "kobo") { "/.ssh/authorized_keys" } else { "/mnt/us/usbnetlite/etc/dropbear/authorized_keys" };
    for file in [home.join("ssh/authorized_keys"), before.into()] {
        keys += &fs::read_to_string(file).unwrap_or_default();
        keys.push('\n');
    }
    write(&place("keys/authorized_keys"), keys.as_bytes())?;

    // It stays the same one to computers that have seen it before.
    let kept = home.join("data/ssh-host-key");
    match fs::read(&kept) {
        Ok(key) => write(&place("host"), &key)?,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let args = ["dropbearkey", "-t", "ed25519", "-f", "host"];
            let made = Command::new(place("kuiwi-ssh")).args(args).current_dir(PLACE).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
            ensure!(made.success(), "no key could be made");
            fs::copy(place("host"), &kept)?;
        }
        Err(e) => return Err(e.into()),
    }

    let log = fs::File::create(place("log"))?;
    // Dropbear checks who can write to every folder above a key, and everyone can to this one's. So it is told where they are
    // from inside.
    let mut server = Command::new(place("kuiwi-ssh"))
        .args(["dropbear", "-F", "-p", "22", "-r", "host", "-D", "keys", "-P", "pid", "-K", "30"])
        .current_dir(PLACE)
        .env("KUIWI_SSH_PASSWORD", place("password"))
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        // Kuiwi can end without it.
        .process_group(0)
        .spawn()?;
    std::thread::spawn(move || server.wait());
    for _ in 0..30 {
        if is_ours_on() {
            firewall("-I");
            println!("SSH is on");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let why = fs::read_to_string(place("log")).unwrap_or_default();
    stop();
    anyhow::bail!("the server did not start. {}", why.trim())
}

pub fn stop() {
    while firewall("-D") {}
    for id in processes().into_iter().chain(stock_server()) {
        // SAFETY: only sends a signal.
        unsafe { libc::kill(id, libc::SIGTERM) };
    }
    let _ = fs::remove_dir_all(PLACE);
}
