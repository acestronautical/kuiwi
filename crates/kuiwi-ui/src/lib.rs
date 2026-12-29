//! Kuiwi's screens. Knows nothing about the hardware.

pub mod canvas;
mod icons;
mod reader;

pub use canvas::Canvas;
pub use reader::{Reader, ReaderSettings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// What someone did. Positions are in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Tap { x: f32, y: f32 },
    Swipe { way: Way, from: (f32, f32), to: (f32, f32) },
    /// The page buttons.
    Forward,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Redraw,
    Library,
}

/// What the top of the screen shows.
#[derive(Clone, Debug)]
pub struct Status {
    pub time: String,
    pub battery: u8,
    pub charging: bool,
}
