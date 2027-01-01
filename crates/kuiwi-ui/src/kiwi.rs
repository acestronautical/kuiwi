//! The kiwi, in each of the things it does.

use crate::canvas::Canvas;

#[derive(Clone, Copy)]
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

/// Reading an ebook.
pub const READING: Kiwi = kiwi!("icon", 512.0, 512.0);
/// For when the battery is too warm.
pub const HOT: Kiwi = kiwi!("hot", 540.0, 420.0);
/// For when a new version takes over.
pub const HATCHING: Kiwi = kiwi!("hatch", 610.0, 396.0);
pub const ASLEEP: Kiwi = kiwi!("asleep", 480.0, 330.0);
/// After something went wrong.
pub const DIZZY: Kiwi = kiwi!("dizzy", 460.0, 430.0);
/// For while a computer has the drive.
pub const PULLING: Kiwi = kiwi!("cable", 640.0, 430.0);
pub const STOCK: Kiwi = news(include_bytes!("../../../assets/kiwi-leaves.png"), 373.0, 252.0);
/// The one in the burrow, with what is new.
const fn news(file: &'static [u8], wide: f32, high: f32) -> Kiwi {
    Kiwi { file, size: (wide, high) }
}
pub const PARCEL: Kiwi = news(include_bytes!("../../../assets/kiwi-parcel.png"), 325.0, 195.0);
pub fn full_jar(purchases: usize) -> (Kiwi, f32) {
    const POSES: [Kiwi; 4] = [
        news(include_bytes!("../../../assets/kiwi-count.png"), 280.0, 185.0),
        news(include_bytes!("../../../assets/kiwi-drop.png"), 316.0, 231.0),
        news(include_bytes!("../../../assets/kiwi-catalogue.png"), 292.0, 199.0),
        news(include_bytes!("../../../assets/kiwi-jar.png"), 293.0, 214.0),
    ];
    let kiwi = POSES[purchases % POSES.len()];
    (kiwi, kiwi.wide(92.0))
}
pub const MADE: Kiwi = news(include_bytes!("../../../assets/kiwi-made.png"), 310.0, 205.0);
pub const LETTER: Kiwi = news(include_bytes!("../../../assets/kiwi-letter.png"), 286.0, 205.0);
/// The same visitor until the next trip to the burrow, even across redraws.
pub fn visitor(visit: i64) -> (Kiwi, f32) {
    const VISITORS: [Kiwi; 11] = [
        news(include_bytes!("../../../assets/kiwi-hello.png"), 243.0, 211.0),
        news(include_bytes!("../../../assets/kiwi-coffee.png"), 228.0, 152.0),
        news(include_bytes!("../../../assets/kiwi-dances-leap.png"), 201.0, 240.0),
        news(include_bytes!("../../../assets/kiwi-stretch.png"), 292.0, 158.0),
        news(include_bytes!("../../../assets/kiwi-home.png"), 240.0, 188.0),
        news(include_bytes!("../../../assets/kiwi-listen.png"), 144.0, 188.0),
        news(include_bytes!("../../../assets/kiwi-dances.png"), 166.0, 243.0),
        news(include_bytes!("../../../assets/kiwi-paper.png"), 190.0, 137.0),
        news(include_bytes!("../../../assets/kiwi-scratch.png"), 198.0, 186.0),
        news(include_bytes!("../../../assets/kiwi-dances-broom.png"), 209.0, 223.0),
        news(include_bytes!("../../../assets/kiwi-pause.png"), 204.0, 186.0),
    ];
    let kiwi = VISITORS[visit.rem_euclid(VISITORS.len() as i64) as usize];
    let wide = kiwi.wide(92.0).min(146.0);
    (kiwi, wide)
}
/// One of its tracks.
pub const TRACK: Kiwi = news(include_bytes!("../../../assets/track.png"), 181.0, 135.0);
/// At an empty nest.
pub const LOOKING: Kiwi = kiwi!("nest", 560.0, 430.0);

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
