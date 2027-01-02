//! Kuiwi's screens. Knows nothing about the hardware.

/// A kiwi tapping an e-reader, as an SVG file.
pub const ICON: &[u8] = include_bytes!("../../../assets/icon.svg");

pub mod burrow;
pub mod canvas;
pub mod catalog;
mod device;
mod help;
mod icons;
mod keyboard;
mod kiwi;
mod library;
mod quick;
mod reader;
pub mod related;
mod settings;
mod shell;
pub mod state;
mod textbox;
mod update;
pub mod web;
mod widgets;

pub use canvas::Canvas;
pub use device::{Arrival, BRIGHTEST, Blocked, Bluetooth, BookInfo, Brand, Calibre, Clock, Device, Elsewhere, Extra, ExtraKind, Fetch, Host, KeptKiwi, Lights, Link, Network, Offer, Offered, OnOffer, Past, Radio, Receiving, Refresh, Share, Six, Stays, Status, Syncing, Twin, Update, Upload, Wireless};
pub use keyboard::Key;
pub use reader::Reader;
pub use shell::{Place, OWN_PASSWORD, PowerChoice, Shell, developer};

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
    /// A finger on its way, for sliders to follow. A swipe or a tap comes once it lifts.
    Move { from: (f32, f32), to: (f32, f32) },
    Swipe { way: Way, from: (f32, f32), to: (f32, f32) },
    /// A finger that has stayed still for half a second, then where it moves to, and when it lifts.
    Hold { x: f32, y: f32 },
    Drag { x: f32, y: f32 },
    Drop,
    /// Two fingers, once they have lifted: where the middle between them was and went, and how many times further apart they are.
    Pinch { from: (f32, f32), to: (f32, f32), by: f32 },
    /// The upper page button and the lower one. The settings say which of them goes back.
    Forward,
    Back,
    Power,
    /// A mouse wheel, down or up.
    Scroll(bool),
    /// A key on the screen, or on a real keyboard.
    Key(Key),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Redraw,
    /// Go to one of the other screens.
    Library,
    Quick,
    Settings,
    Burrow,
    /// The same, but only to look: nothing new happens there.
    Peek,
    /// Ignore the screen until the power button is pressed.
    TouchOff,
    /// Save the notes as a file.
    Export,
}
