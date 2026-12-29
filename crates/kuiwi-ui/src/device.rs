//! What the screens need from the machine they run on.

use std::path::PathBuf;

use anyhow::Result;
use kuiwi_book::Page;

use crate::Reader;
use crate::state::{BookState, Settings};

/// One book in the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BookInfo {
    pub path: PathBuf,
    /// Only the file's name is known until the book has been looked into.
    pub known: bool,
    pub title: String,
    pub author: String,
    pub published: String,
    pub description: String,
    /// Plain text rather than a published book.
    pub document: bool,
    /// Seconds since 1970, or 0 for never.
    pub added: u64,
    pub opened: u64,
    pub percent: usize,
    pub finished: bool,
}

impl BookInfo {
    pub fn year(&self) -> Option<&str> {
        self.published.get(..4).filter(|year| year.bytes().all(|b| b.is_ascii_digit()) && *year != "0101")
    }
}

/// Steps of each light, or nothing on a Kindle without it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lights {
    pub brightness: Option<u8>,
    pub warmth: Option<u8>,
}

/// The top step of either light.
pub const BRIGHTEST: u8 = 24;

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub time: String,
    pub date: String,
    pub battery: u8,
    pub charging: bool,
    pub airplane: bool,
    pub lights: Lights,
    /// Whether there are page buttons.
    pub buttons: bool,
}

pub trait Host {
    fn status(&self) -> Status;
    fn set_lights(&mut self, lights: Lights);
    fn set_airplane(&mut self, on: bool);

    /// Every book there is now. Quick, so books that are new are not looked into yet.
    fn books(&mut self) -> Vec<BookInfo>;
    /// Looks into a book for its title and author.
    fn look_into(&mut self, book: &BookInfo) -> BookInfo;
    /// The size is in pixels.
    fn cover(&mut self, book: &BookInfo, width: u32, height: u32) -> Option<Page>;
    fn open(&mut self, book: &BookInfo, settings: &Settings) -> Result<Reader>;
    fn delete(&mut self, book: &BookInfo) -> Result<()>;
    fn set_finished(&mut self, book: &BookInfo, finished: bool) -> Result<()>;

    fn save_settings(&mut self, settings: &Settings) -> Result<()>;
    fn save_book(&mut self, book: &BookInfo, state: &BookState) -> Result<()>;
}
