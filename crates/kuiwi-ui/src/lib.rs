//! Kuiwi's screens. Knows nothing about the hardware.

pub mod canvas;
mod icons;
mod keyboard;
mod reader;
pub mod state;

pub use canvas::Canvas;
pub use keyboard::Key;
pub use reader::Reader;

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
    /// A finger that has stayed still for half a second, then where it moves to, and when it lifts.
    Hold { x: f32, y: f32 },
    Drag { x: f32, y: f32 },
    Drop,
    /// The page buttons.
    Forward,
    Back,
    /// A mouse wheel, down or up.
    Scroll(bool),
    /// A key on the screen, or on a real keyboard.
    Key(Key),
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
