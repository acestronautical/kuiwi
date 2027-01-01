//! Compose the burrow from layers, or record just their names when planning a visit.

use super::{Burrow, HIGH, Jacket, WIDE, part, parts};

/// Gray and how solid it is, for each pixel.
pub(super) struct Layer {
    pub(super) wide: usize,
    pub(super) pixels: Vec<u8>,
}

impl Layer {
    pub(super) fn open(name: &str) -> Self {
        let (wide, pixels) = kuiwi_book::layer(part(name).file).expect("our own pictures can be read");
        Self { wide, pixels }
    }
}

/// A picture that is as wide as the burrow, with nothing see-through.
pub(super) fn grays(name: &str) -> Vec<u8> {
    kuiwi_book::grays(part(name).file).expect("our own pictures can be read")
}

/// The pixels, and the names of what is in it. Without pixels it is only a plan.
pub(super) struct Picture {
    pub(super) pixels: Vec<u8>,
    pub(super) names: Vec<String>,
}

impl Picture {
    /// A room, and what is above it.
    pub(super) fn open(room: &str, above: &str, is_plan: bool) -> Self {
        let names = vec![room.into(), above.into()];
        if is_plan {
            return Self { pixels: Vec::new(), names };
        }
        let mut picture = Self { pixels: vec![0; WIDE * HIGH], names };
        for (name, y) in [(room, parts::BURROW), (above, 0)] {
            let grays = grays(name);
            picture.pixels[y * WIDE..][..grays.len()].copy_from_slice(&grays);
        }
        picture
    }

    /// Writes down what comes next. Returns whether it is to be drawn.
    fn draws(&mut self, name: &str) -> bool {
        self.names.push(name.into());
        !self.pixels.is_empty()
    }

    /// The tree it planted, or its top, as it is in this season.
    pub(super) fn grow(&mut self, which: &str, is_dark: bool) {
        let name = format!("g-{which}");
        if !self.draws(&name) {
            return;
        }
        let mut layer = Layer::open(&name);
        if is_dark {
            layer.pixels.as_chunks_mut::<2>().0.iter_mut().for_each(|pixel| pixel[0] = (u32::from(pixel[0]) * 150 / 255) as u8);
        }
        self.put_layer(&name, layer);
    }

    /// The same somewhere else, by so much to the right and down.
    pub(super) fn put_moved(&mut self, name: &str, (right, down): (isize, isize)) {
        if self.draws(name) {
            let (at, layer) = (part(name), Layer::open(name));
            let to = (at.x.saturating_add_signed(right), at.y.saturating_add_signed(down));
            self.copy(&layer, (0, 0, layer.wide, layer.pixels.len() / 2 / layer.wide), to);
        }
    }

    pub(super) fn kiwi(&mut self, burrow: &Burrow, pose: &str, (right, down): (isize, isize), cover: Option<&Jacket>) {
        let variant = burrow.variant(pose);
        let lean = [0, -1, 1][variant % 3];
        // Only self-contained drawings, without fitted covers, ribbons or furniture.
        let mirror = variant % 5 < 2 && matches!(pose,
            "k-idles" | "k-looks" | "k-folds" | "k-folds-boat" | "k-scratches" | "k-stones" | "k-bubbles" | "k-bubbles-sits"
            | "k-coffee" | "k-coffee-sits" | "k-slurps" | "k-slurps-salad" | "k-slurps-worms" | "k-reads-belly"
            | "k-dances" | "k-dances-broom" | "k-dances-leap" | "k-dances-ribbon" | "k-sleeps-standing");
        if !mirror && (lean == 0 || matches!(pose, "k-chairreads" | "k-back" | "k-tome-reads" | "k-paints" | "k-dines")) {
            self.with_book(pose, (right + lean * 3, down), cover);
            return;
        }
        if !self.draws(pose) {
            return;
        }
        let (at, mut layer) = (part(pose), Layer::open(pose));
        if mirror {
            for row in layer.pixels.chunks_exact_mut(2 * layer.wide) {
                row.as_chunks_mut::<2>().0.reverse();
            }
        }
        let high = layer.pixels.len() / (2 * layer.wide);
        // Lean a little either way, tapering to zero above fitted jackets and ribbons.
        let pivot = match pose {
            "k-nest-reads" | "k-grass-reads" | "l-dozes" => 60,
            "l-bookmark" | "l-turns" | "k-nest-dozes" => 90,
            _ => (high * 4 / 5).min(120),
        };
        for row in 0..high {
            let dx = lean * (pivot.saturating_sub(row) as isize / 10);
            self.copy(&layer, (0, row, layer.wide, 1), (at.x.saturating_add_signed(right + dx), at.y.saturating_add_signed(down) + row));
        }
        self.decorate_book(pose, (right, down), cover);
    }

    pub(super) fn put_around(&mut self, name: &str, (x, y): (usize, usize)) {
        if !self.draws(name) {
            return;
        }
        let layer = Layer::open(name);
        let high = layer.pixels.len() / 2 / layer.wide;
        self.copy(&layer, (0, 0, layer.wide, high), (x - layer.wide / 2, y - high / 2));
    }

    pub(super) fn put(&mut self, name: &str) {
        if self.draws(name) {
            self.put_layer(name, Layer::open(name));
        }
    }

    /// The same with walls that are gray at night.
    pub(super) fn put_wall(&mut self, name: &str, is_dark: bool) {
        if !self.draws(name) {
            return;
        }
        let mut layer = Layer::open(name);
        if is_dark {
            layer.pixels.as_chunks_mut::<2>().0.iter_mut().filter(|pixel| pixel[0] > 235).for_each(|pixel| pixel[0] = 187);
        }
        self.put_layer(name, layer);
    }

    fn put_layer(&mut self, name: &str, layer: Layer) {
        let at = part(name);
        let high = layer.pixels.len() / 2 / layer.wide;
        self.copy(&layer, (0, 0, layer.wide, high), (at.x, at.y));
    }

    /// Puts a piece of a layer somewhere.
    pub(super) fn copy(&mut self, layer: &Layer, (left, top, wide, high): (usize, usize, usize, usize), (x, y): (usize, usize)) {
        for row in 0..high.min((self.pixels.len() / WIDE).saturating_sub(y)) {
            for column in 0..wide.min(WIDE.saturating_sub(x)) {
                let from = 2 * ((top + row) * layer.wide + left + column);
                let (gray, cover) = (u32::from(layer.pixels[from]), u32::from(layer.pixels[from + 1]));
                let under = &mut self.pixels[(y + row) * WIDE + x + column];
                *under = ((gray * cover + u32::from(*under) * (255 - cover) + 127) / 255) as u8;
            }
        }
    }

    /// A slip tucked behind the wish. The second row of the drawing holds the ten digits.
    pub(super) fn price(&mut self, price: usize) {
        if price > 999 || !self.draws("n-price") {
            return;
        }
        let at = part("n-price");
        let layer = Layer::open(at.name);
        self.copy(&layer, (0, 0, 57, 43), (at.x, at.y));
        let digits = price.to_string();
        let left = at.x + 35 - 6 * digits.len();
        for (i, digit) in digits.bytes().enumerate() {
            self.copy(&layer, (usize::from(digit - b'0') * 12, 43, 12, 20), (left + i * 12, at.y + 20));
        }
    }

    /// Books on shelves, whose layer has the number of each instead of how solid it is.
    pub(super) fn shelve(&mut self, name: &str, books: usize) {
        if self.pixels.is_empty() {
            return;
        }
        let layer = Layer::open(name);
        let at = part(name);
        for (n, pixel) in layer.pixels.as_chunks::<2>().0.iter().enumerate() {
            if pixel[1] > 0 && usize::from(pixel[1]) <= books {
                self.pixels[(at.y + n / layer.wide) * WIDE + at.x + n % layer.wide] = pixel[0];
            }
        }
    }

    /// Books in piles, behind the kiwi or before it.
    pub(super) fn pile(&mut self, books: usize, before: bool, plant_corner: bool) {
        if books == 0 || self.pixels.is_empty() {
            return;
        }
        let layer = Layer::open("piles");
        for (n, (heights, _)) in parts::PILES.iter().enumerate().filter(|(_, (_, is_before))| *is_before == before) {
            let high = parts::GROWS.iter().take(books).filter(|pile| **pile == n).count();
            if let Some((left, top, wide, tall, x, y)) = high.checked_sub(1).map(|high| heights[high]) {
                // The vine stays rooted. Stack those books in front of the bookcase instead.
                let x = if n == 2 && plant_corner { 237 } else { x };
                self.copy(&layer, (left, top, wide, tall), (x, y));
            }
        }
    }

    /// A lamp shines down a wall, brighter in the middle.
    pub(super) fn shine(&mut self) {
        const TOP: usize = 334;
        const MIDDLE: usize = 643;
        if !self.draws("light") {
            return;
        }
        let wall = grays("wall");
        for y in TOP..HIGH - parts::BURROW {
            for x in 0..WIDE {
                let (n, at, away) = (y * WIDE + x, (parts::BURROW + y) * WIDE + x, x.abs_diff(MIDDLE));
                let reach = |hundredths: usize| 46 + (y - TOP) * hundredths / 100;
                if wall[n] > 127 && self.pixels[at] > 150 && away < reach(62) {
                    self.pixels[at] = if away < reach(42) { 0xff } else { 0xdd };
                }
            }
        }
        self.put("bulb");
    }
}
