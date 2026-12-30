//! The kiwi, in each of the things it does. All but one are drawn from the one in `icon.svg`.

use crate::canvas::Canvas;

pub struct Kiwi {
    file: &'static [u8],
    /// Of the drawing.
    size: (f32, f32),
}

macro_rules! kiwi {
    ($file:literal, $wide:literal, $high:literal) => {
        Kiwi { file: include_bytes!(concat!("../../../assets/", $file, ".svg")), size: ($wide, $high) }
    };
}

/// Tapping an e-reader.
pub const READING: Kiwi = kiwi!("icon", 512.0, 512.0);
/// For when the battery is too warm.
pub const HOT: Kiwi = kiwi!("hot", 540.0, 420.0);
/// For when a new version takes over.
pub const HATCHING: Kiwi = kiwi!("hatch", 610.0, 380.0);
pub const ASLEEP: Kiwi = kiwi!("asleep", 480.0, 330.0);
/// After something went wrong.
pub const DIZZY: Kiwi = kiwi!("dizzy", 460.0, 430.0);
/// For while a computer has the drive.
pub const PULLING: Kiwi = kiwi!("cable", 640.0, 430.0);
/// The one in the burrow, reading.
pub const READER: Kiwi = Kiwi { file: include_bytes!("../../../assets/kiwi.png"), size: (370.0, 215.0) };
/// At an empty nest.
pub const LOOKING: Kiwi = kiwi!("nest", 560.0, 430.0);

impl Kiwi {
    /// How wide it is when it is this high.
    pub fn wide(&self, high: f32) -> f32 {
        high * self.size.0 / self.size.1
    }

    /// Draws it this wide around `middle`, with its feet at `foot`.
    pub fn draw(&self, c: &mut Canvas, middle: f32, foot: f32, wide: f32) {
        let high = wide * self.size.1 / self.size.0;
        let dots = |length: f32| (length * c.scale()) as u32;
        if let Some(picture) = kuiwi_book::fit_cover(self.file, dots(wide), dots(high)) {
            c.place(&picture, middle - wide / 2.0, foot - high);
        }
    }
}
