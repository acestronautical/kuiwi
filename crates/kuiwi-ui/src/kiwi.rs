//! The kiwi, in each of the things it does. The files are traced from larger pictures.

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
pub const HOT: Kiwi = kiwi!("hot", 310.0, 340.0);
/// For when a new version takes over.
pub const HATCHING: Kiwi = kiwi!("hatch", 422.0, 274.0);
pub const ASLEEP: Kiwi = kiwi!("asleep", 351.0, 298.0);
/// After something went wrong.
pub const DIZZY: Kiwi = kiwi!("dizzy", 275.0, 326.0);
/// For while a computer has the drive.
pub const PULLING: Kiwi = kiwi!("cable", 458.0, 246.0);
/// The one in the burrow, with what is new.
const fn news(file: &'static [u8], wide: f32, high: f32) -> Kiwi {
    Kiwi { file, size: (wide, high) }
}
pub const PARCEL: Kiwi = news(include_bytes!("../../../assets/kiwi-parcel.png"), 325.0, 195.0);
pub const JAR: Kiwi = news(include_bytes!("../../../assets/kiwi-jar.png"), 293.0, 214.0);
pub const MADE: Kiwi = news(include_bytes!("../../../assets/kiwi-made.png"), 310.0, 205.0);
pub const LETTER: Kiwi = news(include_bytes!("../../../assets/kiwi-letter.png"), 286.0, 205.0);
pub const HELLO: Kiwi = news(include_bytes!("../../../assets/kiwi-hello.png"), 243.0, 211.0);
/// One of its tracks.
pub const TRACK: Kiwi = news(include_bytes!("../../../assets/track.png"), 181.0, 135.0);
/// At an empty nest.
pub const LOOKING: Kiwi = kiwi!("nest", 1258.0, 658.0);

impl Kiwi {
    /// How wide it is when it is this high.
    pub fn wide(&self, high: f32) -> f32 {
        high * self.size.0 / self.size.1
    }

    /// Draws it this wide around `middle`, with its feet at `foot`.
    pub fn draw(&self, c: &mut Canvas, middle: f32, foot: f32, wide: f32) {
        self.draw_in(c, middle, foot, wide, 0);
    }

    /// The same with this gray instead of black.
    pub fn draw_in(&self, c: &mut Canvas, middle: f32, foot: f32, wide: f32, black: u8) {
        let high = wide * self.size.1 / self.size.0;
        let dots = |length: f32| (length * c.scale()) as u32;
        if let Some(mut picture) = kuiwi_book::fit_cover(self.file, dots(wide), dots(high)) {
            picture.gray.iter_mut().for_each(|gray| *gray = black + (u16::from(*gray) * u16::from(255 - black) / 255) as u8);
            c.place(&picture, middle - wide / 2.0, foot - high);
        }
    }
}
