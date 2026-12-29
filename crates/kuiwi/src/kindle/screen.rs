//! The e-ink screen of Kindles from the Oasis 2 and 3, through its framebuffer.

use std::{
    fs::{File, OpenOptions, read_to_string},
    os::fd::AsRawFd,
};

use anyhow::{Context, Result, bail};

use super::frame::{Area, changed};

/// How to redraw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[repr(C)]
#[derive(Default)]
struct Rect {
    top: u32,
    left: u32,
    width: u32,
    height: u32,
}

/// `mxcfb_update_data`, as the Oasis 2 and 3 have it.
#[repr(C)]
#[derive(Default)]
struct Update {
    region: Rect,
    waveform: u32,
    mode: u32,
    marker: u32,
    temperature: i32,
    flags: u32,
    dither: i32,
    quant_bit: i32,
    other_buffer: [u32; 7],
    black_white_waveform: u32,
    gray_waveform: u32,
    times: [u32; 2],
}

const fn request(way: u32, number: u32, size: usize) -> u32 {
    way << 30 | (size as u32) << 16 | (b'F' as u32) << 8 | number
}

const SEND_UPDATE: u32 = request(1, 0x2E, size_of::<Update>());
const WAIT_FOR_UPDATE: u32 = request(3, 0x2F, 8);
const GET_VARIABLE_INFO: u32 = 0x4600;

const DU: u32 = 1;
const GC16: u32 = 2;
/// Known elsewhere as REAGL.
const GLR16: u32 = 4;
const PARTIAL: u32 = 0;
const FULL: u32 = 1;
const ROOM_TEMPERATURE: i32 = 0x1000;

pub struct Screen {
    file: File,
    memory: *mut u8,
    length: usize,
    /// Bytes from one row to the next, and before the first.
    stride: usize,
    start: usize,
    /// Whether 0 is white.
    inverted: bool,
    pub size: (usize, usize),
    marker: u32,
    /// The last update flashes, and may still be doing so.
    flashing: bool,
    /// What is on the screen.
    shown: Vec<u8>,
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
        let about = ask(&file)?;
        let [w, h, _, all_rows, _, first_row, bits, gray, ..] = about.map(|n| n as usize);
        if bits != 8 {
            bail!("this Kindle's screen has {bits} bits for each dot, which Kuiwi does not know yet");
        }
        let stride: usize = sysfs("stride")?.parse()?;
        if stride < w || all_rows < first_row + h {
            bail!("the screen says it is {w}x{h}, with {stride} bytes a row and {all_rows} rows");
        }
        let length = stride * all_rows;
        // SAFETY: a new mapping of the framebuffer, checked below.
        let memory = unsafe {
            libc::mmap(std::ptr::null_mut(), length, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, file.as_raw_fd(), 0)
        };
        if memory == libc::MAP_FAILED {
            bail!("cannot reach the screen's memory: {}", std::io::Error::last_os_error());
        }
        let start = stride * first_row;
        println!("screen: {w}x{h}, {stride} bytes a row, gray {gray}, turned {}", about[34]);
        Ok(Self { file, memory: memory.cast(), length, stride, start, inverted: gray == 2, size: (w, h), marker: 0, flashing: false, shown: vec![128; w * h] })
    }

    /// Shows a picture the size of the panel. Returns the part that was redrawn. `foot` is where the page number is.
    pub fn show(&mut self, picture: &[u8], foot: Area, choose: impl FnOnce(Area) -> How) -> Result<Option<Area>> {
        let (w, h) = self.size;
        let all = Area { x: 0, y: 0, w, h };
        let Some(area) = changed(&self.shown, picture, w, all) else {
            return Ok(None);
        };
        let how = choose(area);
        let area = if how == How::Flash { all } else { area };
        // Turning a page redraws everything in its box, even what stays the same. At the foot of the page that would show.
        let parts = if how == How::Page {
            [(changed(&self.shown, picture, w, all.without(foot)), how), (changed(&self.shown, picture, w, foot), How::Quiet)]
        } else {
            [(Some(area), how), (None, how)]
        };
        for y in area.y..area.y + area.h {
            let row = &picture[y * w + area.x..][..area.w];
            let at = self.start + y * self.stride + area.x;
            assert!(at + area.w <= self.length);
            // SAFETY: inside the mapping, as just checked. Nobody holds a reference into it.
            let to = unsafe { std::slice::from_raw_parts_mut(self.memory.add(at), area.w) };
            to.copy_from_slice(row);
            if self.inverted {
                to.iter_mut().for_each(|gray| *gray = !*gray);
            }
        }
        self.shown.copy_from_slice(picture);
        for (part, how) in parts {
            if let Some(part) = part {
                self.redraw(part, how)?;
            }
        }
        Ok(Some(area))
    }

    /// A picture for Unkindle to show once Kuiwi has closed, with all that it takes. Its `show-picture.c` says how.
    pub fn leave(&self, picture: &[u8]) -> Vec<u8> {
        let (w, h) = self.size;
        let update = self.update(Area { x: 0, y: 0, w, h }, How::Flash, self.marker + 1);
        let head = [SEND_UPDATE, size_of::<Update>() as u32, self.start as u32, (self.stride * h) as u32];
        let mut file: Vec<u8> = head.iter().flat_map(|number| number.to_ne_bytes()).collect();
        // SAFETY: made of nothing but 32-bit numbers, so all of its bytes are set.
        file.extend_from_slice(unsafe { std::slice::from_raw_parts((&raw const update).cast(), size_of::<Update>()) });
        for row in picture.chunks_exact(w) {
            file.extend(row.iter().map(|gray| if self.inverted { !*gray } else { *gray }));
            file.resize(file.len() + self.stride - w, if self.inverted { 0 } else { 255 });
        }
        file
    }

    fn update(&self, area: Area, how: How, marker: u32) -> Update {
        let (waveform, mode) = match how {
            How::Quick => (DU, PARTIAL),
            How::Quiet => (GC16, PARTIAL),
            // This one does not flash, and works only like this.
            How::Page => (GLR16, FULL),
            How::Flash => (GC16, FULL),
        };
        let page = how == How::Page;
        Update {
            region: Rect { top: area.y as u32, left: area.x as u32, width: area.w as u32, height: area.h as u32 },
            waveform,
            mode,
            marker,
            temperature: ROOM_TEMPERATURE,
            black_white_waveform: if page { GLR16 } else { DU },
            gray_waveform: if page { GLR16 } else { GC16 },
            ..Update::default()
        }
    }

    /// Redraws what is there.
    pub fn redraw(&mut self, area: Area, how: How) -> Result<()> {
        // Updates that come during a flash can get lost.
        if std::mem::replace(&mut self.flashing, how == How::Flash) {
            self.wait();
        }
        self.marker = self.marker % 1_000_000 + 1;
        let update = self.update(area, how, self.marker);
        // SAFETY: the request's size is that of the structure, which outlives the call.
        if unsafe { libc::ioctl(self.file.as_raw_fd(), SEND_UPDATE as _, &raw const update) } < 0 {
            bail!("the screen did not take an update of {area:?}: {}", std::io::Error::last_os_error());
        }
        Ok(())
    }

    /// Waits until the last update can be seen.
    pub fn wait(&self) {
        let mut data = [self.marker, 0];
        // SAFETY: the kernel reads and writes 8 bytes. If it fails there is nothing to wait for.
        unsafe { libc::ioctl(self.file.as_raw_fd(), WAIT_FOR_UPDATE as _, data.as_mut_ptr()) };
    }

    /// Whether whatever is drawn comes out upside down. Amazon's window manager turns the screen by itself when the Kindle
    /// is held the other way up.
    pub fn is_turned_over(&self) -> bool {
        ask(&self.file).is_ok_and(|about| about[34] == 2)
    }

    /// Something else has drawn on the screen.
    pub fn forget(&mut self) {
        self.shown.fill(128);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: mapped in `open`, and not used again.
        unsafe { libc::munmap(self.memory.cast(), self.length) };
    }
}
