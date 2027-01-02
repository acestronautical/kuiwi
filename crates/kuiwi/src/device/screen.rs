//! The e-ink screen. Kuiwi draws into its memory, and FBInk tells it what to refresh, as that differs from model to model.

use std::{
    ffi::c_int,
    fs::{File, OpenOptions, read_to_string},
    os::fd::AsRawFd,
};

use anyhow::{Context, Result, bail};

use super::frame::{Area, Viewport, changed, dots, fits_grayscale_layer};

/// How to redraw. `fbink.c` has the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum How {
    /// Black and white only, for things that move. Needs tidying afterwards.
    Quick,
    /// All grays, without a flash.
    Quiet,
    /// The same for whole pages, and removes traces of the page before.
    Page,
    /// With a flash, which leaves nothing behind.
    Flash,
}

impl From<kuiwi_ui::Refresh> for How {
    fn from(way: kuiwi_ui::Refresh) -> Self {
        match way {
            kuiwi_ui::Refresh::Quick => Self::Quick,
            kuiwi_ui::Refresh::Quiet => Self::Quiet,
            kuiwi_ui::Refresh::Page => Self::Page,
            kuiwi_ui::Refresh::Flash => Self::Flash,
        }
    }
}

/// What FBInk knows of the device. `fbink.c` has the same.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct About {
    pub(super) name: [u8; 32],
    /// Which way the screen was turned before Kuiwi, in quarters.
    pub turned: u8,
    /// How the touchscreen lies on the screen. The axes are swapped first.
    pub swapped: bool,
    pub mirrored: [bool; 2],
    pub dpi: u16,
    pub align_refresh: bool,
    pub sunxi: bool,
    width: u32,
    height: u32,
    stride: u32,
}

impl About {
    pub fn five_way(&self) -> bool {
        !cfg!(feature = "kobo") && (self.name.starts_with(b"3\0") || self.name.starts_with(b"4\0"))
    }
}

// SAFETY: as in `fbink.c`. FBInk is not made for several threads, and only `Screen` calls it.
unsafe extern "C" {
    fn kuiwi_screen_init(screen: c_int, about: *mut About) -> c_int;
    fn fbink_get_fb_pointer(screen: c_int, length: *mut usize) -> *mut u8;
    fn kuiwi_screen_release();
    fn kuiwi_screen_refresh(screen: c_int, top: u32, left: u32, width: u32, height: u32, how: c_int) -> c_int;
    fn kuiwi_screen_wait(screen: c_int);
    fn kuiwi_screen_plan(screen: c_int, width: u32, height: u32, how: c_int, request: *mut u32, data: *mut u8) -> u32;
}

/// The most that an update takes on any model.
const LARGEST_UPDATE: usize = 256;
const GET_VARIABLE_INFO: u32 = 0x4600;

pub struct Screen {
    file: File,
    memory: *mut u8,
    length: usize,
    /// Bytes for each dot, from one row to the next, and before the first.
    depth: usize,
    stride: usize,
    start: usize,
    /// Whether 0 is white.
    inverted: bool,
    pub view: Viewport,
    pub about: About,
    /// The last update flashes, and may still be doing so.
    flashing: bool,
    /// What is on the screen.
    shown: Vec<u8>,
    /// The same, but without the dots that stand in for gray while something moves.
    meant: Vec<u8>,
}

fn sysfs(name: &str) -> Result<String> {
    let path = format!("/sys/class/graphics/fb0/{name}");
    Ok(read_to_string(&path).with_context(|| format!("cannot read {path}"))?.trim().to_string())
}

/// `struct fb_var_screeninfo`, as numbers.
fn ask(file: &File) -> Result<[u32; 40]> {
    let mut about = [0u32; 40];
    // SAFETY: the kernel writes 160 bytes, which is the size of the array.
    if unsafe { libc::ioctl(file.as_raw_fd(), GET_VARIABLE_INFO as _, about.as_mut_ptr()) } < 0 {
        bail!("cannot ask about the screen: {}", std::io::Error::last_os_error());
    }
    Ok(about)
}

impl Screen {
    pub fn open() -> Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open("/dev/fb0").context("cannot open the screen")?;
        let mut known = About::default();
        // SAFETY: only fills it in.
        if unsafe { kuiwi_screen_init(file.as_raw_fd(), &raw mut known) } != 0 {
            if known.sunxi {
                // SAFETY: release the accelerometer handle acquired by FBInk.
                unsafe { kuiwi_screen_release() };
                bail!("FBInk could not set up the upright Sunxi grayscale layer");
            }
            bail!("FBInk does not know this screen");
        }
        if known.sunxi {
            let (w, h, stride) = (known.width as usize, known.height as usize, known.stride as usize);
            let mut length = 0;
            // SAFETY: FBInk is initialized and the file stays open. No reinit until Drop.
            let memory = unsafe { fbink_get_fb_pointer(file.as_raw_fd(), &raw mut length) };
            if memory.is_null() || !fits_grayscale_layer(w, h, stride, length) {
                // SAFETY: the layer has no other users.
                unsafe { kuiwi_screen_release() };
                bail!("invalid Sunxi layer: {w}x{h}, stride {stride}, {length} bytes");
            }
            println!("screen: Sunxi {w}x{h}, 8 bits, {stride} bytes a row");
            return Ok(Self { file, memory, length, depth: 1, stride, start: 0, inverted: false, view: Viewport::new("", (w, h)), about: known, flashing: false, shown: vec![128; w * h], meant: vec![128; w * h] });
        }
        let about = ask(&file)?;
        let [w, h, _, all_rows, _, first_row, bits, gray, ..] = about.map(|n| n as usize);
        let packed = bits == 4 && known.name.starts_with(b"3\0") && known.five_way() && w.is_multiple_of(2);
        if !packed && bits != 8 && bits != 32 {
            bail!("this screen has {bits} bits for each dot, which Kuiwi does not know yet");
        }
        let stride: usize = sysfs("stride")?.parse()?;
        let depth = bits / 8;
        let end = first_row.checked_add(h).context("screen row offset overflows")?;
        let fits = if packed { stride >= w / 2 } else { stride / depth >= w };
        if w == 0 || h == 0 || !fits || all_rows < end {
            bail!("the screen says it is {w}x{h}, with {stride} bytes a row and {all_rows} rows");
        }
        // Some Kobo drivers advertise more virtual rows than they let us map.
        let length = stride.checked_mul(end).context("screen memory size overflows")?;
        // SAFETY: a new mapping of the framebuffer, checked below.
        let memory = unsafe {
            libc::mmap(std::ptr::null_mut(), length, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, file.as_raw_fd(), 0)
        };
        if memory == libc::MAP_FAILED {
            bail!("cannot map {length} bytes for {w}x{h} at {bits} bpp, stride {stride}, first row {first_row} of {all_rows}: {}", std::io::Error::last_os_error());
        }
        let model = String::from_utf8_lossy(&known.name);
        let model = model.trim_end_matches('\0');
        let view = Viewport::new(model, (w, h));
        let start = stride * (first_row + view.top);
        println!("screen: {model}, {w}x{h}, visible {:?} from row {}, {bits} bits, {stride} bytes a row, gray {gray}, turned {}", view.size, view.top, about[34]);
        Ok(Self { file, memory: memory.cast(), length, depth, stride, start, inverted: depth == 1 && (gray == 2 || known.five_way()), view, about: known, flashing: false, shown: vec![128; view.size.0 * view.size.1], meant: vec![128; view.size.0 * view.size.1] })
    }

    /// Shows a picture the size of the panel. Returns the part that was redrawn. `foot` is where the page number is.
    pub fn show(&mut self, picture: &[u8], foot: Area, choose: impl FnOnce(Area) -> How) -> Result<Option<Area>> {
        let (w, h) = self.view.size;
        let all = Area { x: 0, y: 0, w, h };
        let Some(area) = changed(&self.shown, picture, w, all) else {
            return Ok(None);
        };
        let how = choose(area);
        if how == How::Quick {
            // The screen leaves grays out of such an update, and would never get them later if this had passed them on.
            let Some(area) = changed(&self.meant, picture, w, all) else { return Ok(None) };
            dots(picture, &mut self.shown, w, area);
            self.meant.copy_from_slice(picture);
            self.write(area);
            self.redraw(area, how)?;
            return Ok(Some(area));
        }
        let area = if how == How::Flash { all } else { area };
        // Turning a page redraws everything in its box, even what stays the same. At the foot of the page that would show.
        let parts = if how == How::Page && !self.about.align_refresh {
            [(changed(&self.shown, picture, w, all.without(foot)), how), (changed(&self.shown, picture, w, foot), How::Quiet)]
        } else {
            [(Some(area), how), (None, how)]
        };
        self.shown.copy_from_slice(picture);
        self.meant.copy_from_slice(picture);
        self.write(area);
        for (part, how) in parts {
            if let Some(part) = part {
                self.redraw(part, how)?;
            }
        }
        Ok(Some(area))
    }

    /// Puts what should be on the screen into its memory.
    fn write(&mut self, area: Area) {
        let w = self.view.size.0;
        let picture = &self.shown;
        for y in area.y..area.y + area.h {
            if self.depth == 0 {
                let at = self.start + y * self.stride;
                // SAFETY: open checked the full row stride and number of mapped rows.
                let to = unsafe { std::slice::from_raw_parts_mut(self.memory.add(at), w / 2) };
                super::frame::einkfb_row(&picture[y * w..][..w], to);
                continue;
            }
            let row = &picture[y * w + area.x..][..area.w];
            let (at, wide) = (self.start + y * self.stride + area.x * self.depth, area.w * self.depth);
            assert!(at + wide <= self.length);
            // SAFETY: inside the mapping, as just checked. Nobody holds a reference into it.
            let to = unsafe { std::slice::from_raw_parts_mut(self.memory.add(at), wide) };
            if self.depth == 4 {
                for (dot, gray) in to.chunks_exact_mut(4).zip(row) {
                    dot.copy_from_slice(&[*gray, *gray, *gray, 255]);
                }
                continue;
            }
            to.copy_from_slice(row);
            if self.inverted {
                to.iter_mut().for_each(|gray| *gray = !*gray);
            }
        }
    }

    /// A picture for Unkindle to show once Kuiwi has closed, with all that it takes. Its `show-picture.c` says how.
    pub fn leave(&self, picture: &[u8]) -> Vec<u8> {
        let (w, h) = self.view.size;
        // The handoff writes from self.start, but its flash always starts at panel row zero.
        let (width, height) = self.view.panel;
        let (mut request, mut update) = (0, [0; LARGEST_UPDATE]);
        // SAFETY: an update takes no more than there is room for.
        let size = unsafe { kuiwi_screen_plan(self.file.as_raw_fd(), width as u32, height as u32, How::Flash as c_int, &raw mut request, update.as_mut_ptr()) };
        let head = [request, size, self.start as u32, (self.stride * h) as u32];
        let mut file: Vec<u8> = head.iter().flat_map(|number| number.to_ne_bytes()).collect();
        file.extend_from_slice(&update[..size as usize]);
        for row in picture.chunks_exact(w) {
            if self.depth == 4 {
                file.extend(row.iter().flat_map(|gray| [*gray, *gray, *gray, 255]));
            } else {
                file.extend(row.iter().map(|gray| if self.inverted { !*gray } else { *gray }));
            }
            file.resize(file.len() + self.stride - w * self.depth, if self.inverted { 0 } else { 255 });
        }
        file
    }

    /// Redraws what is there.
    pub fn redraw(&mut self, area: Area, how: How) -> Result<()> {
        // Updates that come during a flash can get lost.
        if std::mem::replace(&mut self.flashing, how == How::Flash) {
            self.wait();
        }
        let Area { x, y, w, h } = if self.about.align_refresh { area.aligned(self.view.size) } else { area };
        let y = y + self.view.top;
        // SAFETY: only passes numbers on.
        if unsafe { kuiwi_screen_refresh(self.file.as_raw_fd(), y as u32, x as u32, w as u32, h as u32, how as c_int) } != 0 {
            bail!("the screen did not take an update of {area:?}: {}", std::io::Error::last_os_error());
        }
        Ok(())
    }

    /// Waits until the last update can be seen.
    pub fn wait(&self) {
        // SAFETY: if it fails there is nothing to wait for.
        unsafe { kuiwi_screen_wait(self.file.as_raw_fd()) };
    }

    /// Whether whatever is drawn comes out upside down. Amazon's window manager turns the screen by itself when the Kindle
    /// is held the other way up.
    pub fn is_turned_over(&self) -> bool {
        cfg!(not(feature = "kobo")) && ask(&self.file).is_ok_and(|about| about[34] == 2)
    }

    /// Something else has drawn on the screen.
    pub fn forget(&mut self) {
        self.shown.fill(128);
        self.meant.fill(128);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: release through the owner of the mapping created in `open`.
        if self.about.sunxi {
            unsafe { kuiwi_screen_release() };
        } else {
            unsafe { libc::munmap(self.memory.cast(), self.length) };
        }
    }
}
