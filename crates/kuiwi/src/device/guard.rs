//! Notices when Kuiwi stands still, and ends it so that Unkindle starts it again. After that, or after a crash, Kuiwi says what
//! happened.
//!
//! A note in memory says which book is open. Whoever ends Kuiwi on purpose takes it away, so one that is still there when Kuiwi
//! starts was left by accident. After a restart of the device there is none.

use std::{
    ffi::{CStr, CString, OsStr},
    fs,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// Longer than anything takes, even a very large book on an old device, or waiting for a restart.
const TOO_LONG: Duration = Duration::from_secs(90);

/// Since when it has been working without a break, in milliseconds after `START`. 0 while it waits for something to do.
static SINCE: AtomicU64 = AtomicU64::new(0);
/// Its clock stands still while the device sleeps.
static START: OnceLock<Instant> = OnceLock::new();
static NOTE: OnceLock<CString> = OnceLock::new();

fn now() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn note() -> Option<&'static Path> {
    NOTE.get().map(|path| Path::new(OsStr::from_bytes(path.to_bytes())))
}

/// Asked to end, as when a new version is put in its place. Only does what is allowed in here.
extern "C" fn asked_to_end(_: libc::c_int) {
    // SAFETY: both may be called at any time, and the text stays for good.
    unsafe {
        if let Some(path) = NOTE.get() {
            libc::unlink(CStr::as_ptr(path));
        }
        libc::_exit(143);
    }
}

/// How Kuiwi ended the last time.
pub struct Accident {
    /// The book that was open or about to be.
    pub book: Option<PathBuf>,
}

/// `folder` is in memory. Returns what went wrong before, if anything did.
pub fn start(folder: &Path) -> Option<Accident> {
    let _ = NOTE.set(CString::new(folder.join("kuiwi-open").into_os_string().into_vec()).ok()?);
    let before = fs::read(note()?).ok();
    now();
    reading(None);
    // SAFETY: the handler only does what is allowed in one.
    unsafe { libc::signal(libc::SIGTERM, asked_to_end as *const () as libc::sighandler_t) };
    thread::spawn(|| {
        loop {
            thread::sleep(Duration::from_secs(5));
            let since = SINCE.load(Ordering::Relaxed);
            if since != 0 && now().saturating_sub(since) > TOO_LONG.as_millis() as u64 {
                let text = b"stood still for too long, so this ends it\n";
                // SAFETY: plain calls. Anything that waits for the rest of Kuiwi might wait forever.
                unsafe {
                    libc::write(2, text.as_ptr().cast(), text.len());
                    libc::_exit(1);
                }
            }
        }
    });
    let before = before?;
    Some(Accident { book: (!before.is_empty()).then(|| PathBuf::from(OsStr::from_bytes(&before))) })
}

/// Which book is open, or about to be.
pub fn reading(book: Option<&Path>) {
    if let Some(note) = note() {
        let _ = fs::write(note, book.map_or(&[][..], |book| book.as_os_str().as_bytes()));
    }
}

pub fn working() {
    SINCE.store(now(), Ordering::Relaxed);
}

pub fn waiting() {
    SINCE.store(0, Ordering::Relaxed);
}

/// It ends on purpose.
pub fn done() {
    if let Some(note) = note() {
        let _ = fs::remove_file(note);
    }
}
