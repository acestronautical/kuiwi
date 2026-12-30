//! Marks folders as hidden for computers, so that a drive only shows what people have a use for. Names stay as they are, as others
//! rely on them.

use std::{fs::File, io, os::fd::AsRawFd, path::Path};

// From the kernel's `linux/msdos_fs.h`.
const GET: u32 = 0x8004_7210;
const SET: u32 = 0x4004_7211;
const HIDDEN: u32 = 2;

fn mark(folder: &Path) -> io::Result<()> {
    let folder = File::open(folder)?;
    let mut marks: u32 = 0;
    // SAFETY: both only read or write that number.
    unsafe {
        if libc::ioctl(folder.as_raw_fd(), GET as _, &mut marks) != 0 {
            return Err(io::Error::last_os_error());
        }
        let wanted = marks | HIDDEN;
        if wanted != marks && libc::ioctl(folder.as_raw_fd(), SET as _, &wanted) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub fn hide(folder: &Path) {
    // Newer Kindles show the drive through something that knows nothing of such marks. This is where it really is.
    let beneath = folder.strip_prefix("/mnt/us").ok().map(|rest| Path::new("/mnt/base-us").join(rest)).filter(|path| path.exists());
    if folder.exists()
        && let Err(e) = mark(beneath.as_deref().unwrap_or(folder))
    {
        println!("{} stays visible: {e}", folder.display());
    }
}
