//! Joining a Wi-Fi network: whether it worked, and what to say if it did not.

use std::time::{Duration, Instant};

use kuiwi_ui::Link;

/// How long joining may take.
const PATIENCE: Duration = Duration::from_secs(35);

/// A network being joined.
pub struct Joining {
    pub name: String,
    since: Instant,
    /// A password came with it, or it was not saved before.
    new: bool,
}

impl Joining {
    pub fn new(name: String, new: bool) -> Self {
        Self { name, since: Instant::now(), new }
    }
}

/// What to show, from what is there now and what was shown before. Also a network to forget, as its password would be tried for ever.
pub fn settle(joining: &mut Option<Joining>, now: Option<Link>, before: &Link, airplane: bool) -> (Link, Option<String>) {
    if let Some(wanted) = joining {
        if matches!(&now, Some(Link::Connected { name, .. }) if *name == wanted.name) {
            *joining = None;
        } else if wanted.since.elapsed() > PATIENCE || airplane {
            let why = if wanted.new { "The password may be wrong, or the signal too weak." } else { "It may be out of reach." };
            let failed = Link::Failed { name: wanted.name.clone(), why: why.into() };
            let forget = wanted.new.then(|| wanted.name.clone());
            *joining = None;
            return (failed, forget);
        } else {
            return (Link::Connecting(wanted.name.clone()), None);
        }
    }
    // A failure stays until something else happens.
    let quiet = || if matches!(before, Link::Failed { .. }) { before.clone() } else { Link::None };
    (now.unwrap_or_else(quiet), None)
}

/// What a network keeps instead of the password.
pub fn key(name: &str, password: &str) -> String {
    let mut key = [0; 32];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(password.as_bytes(), name.as_bytes(), 4096, &mut key);
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}
