//! Turning a picture to match how the device is held, and finding what changed.

/// Makes what is nearly white or black entirely so. E-ink has 16 grays, so it is the same one, but some ways to redraw treat a white
/// that stays white differently. Around pictures with a background that is not quite white, that showed as a gray box.
pub fn clean(picture: &mut [u8]) {
    for gray in picture {
        *gray = match *gray {
            247.. => 255,
            ..=8 => 0,
            other => other,
        };
    }
}

/// How a picture is turned from how the panel is built, clockwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    Up,
    Right,
    Down,
    Left,
}

impl Turn {
    /// Held sideways, page buttons are at the bottom. `flipped` is upside down from either.
    pub fn new(landscape: bool, flipped: bool) -> Self {
        match (landscape, flipped) {
            (false, false) => Turn::Up,
            (false, true) => Turn::Down,
            (true, false) => Turn::Left,
            (true, true) => Turn::Right,
        }
    }

    /// Upside down from this.
    pub fn opposite(self) -> Self {
        match self {
            Turn::Up => Turn::Down,
            Turn::Right => Turn::Left,
            Turn::Down => Turn::Up,
            Turn::Left => Turn::Right,
        }
    }

    /// Where a place on a panel of this size is in the picture.
    pub fn undo(self, (x, y): (f32, f32), (w, h): (usize, usize)) -> (f32, f32) {
        let (right, bottom) = (w as f32 - 1.0, h as f32 - 1.0);
        match self {
            Turn::Up => (x, y),
            Turn::Right => (y, right - x),
            Turn::Down => (right - x, bottom - y),
            Turn::Left => (bottom - y, x),
        }
    }

    /// Where a part of the picture is on the panel.
    pub fn area(self, Area { x, y, w: wide, h: high }: Area, (w, h): (usize, usize)) -> Area {
        match self {
            Turn::Up => Area { x, y, w: wide, h: high },
            Turn::Down => Area { x: w - x - wide, y: h - y - high, w: wide, h: high },
            Turn::Right => Area { x: w - y - high, y: x, w: high, h: wide },
            Turn::Left => Area { x: y, y: h - x - wide, w: high, h: wide },
        }
    }

    /// Writes a picture as the panel shows it. `w` and `h` are the panel's.
    pub fn apply(self, picture: &[u8], (w, h): (usize, usize), panel: &mut Vec<u8>) {
        panel.resize(w * h, 255);
        match self {
            Turn::Up => panel.copy_from_slice(picture),
            Turn::Down => {
                for (to, from) in panel.iter_mut().zip(picture.iter().rev()) {
                    *to = *from;
                }
            }
            // The picture is `h` wide and `w` high.
            Turn::Right => {
                for (y, row) in panel.chunks_exact_mut(w).enumerate() {
                    for (x, to) in row.iter_mut().enumerate() {
                        *to = picture[(w - 1 - x) * h + y];
                    }
                }
            }
            Turn::Left => {
                for (y, row) in panel.chunks_exact_mut(w).enumerate() {
                    for (x, to) in row.iter_mut().enumerate() {
                        *to = picture[x * h + (h - 1 - y)];
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Area {
    /// MediaTek Kobo controllers can miss the last pixel of an unaligned update.
    pub fn aligned(self, (width, height): (usize, usize)) -> Self {
        let (x, y) = (self.x & !15, self.y & !15);
        let right = (self.x + self.w).next_multiple_of(16).min(width);
        let bottom = (self.y + self.h).next_multiple_of(16).min(height);
        Self { x, y, w: right - x, h: bottom - y }
    }

    pub fn both(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let (right, bottom) = ((self.x + self.w).max(other.x + other.w), (self.y + self.h).max(other.y + other.h));
        Self { x, y, w: right - x, h: bottom - y }
    }

    /// What is left of this without a strip along one of its edges.
    pub fn without(self, strip: Self) -> Self {
        if strip.w == self.w {
            let y = if strip.y == self.y { self.y + strip.h } else { self.y };
            Self { y, h: self.h - strip.h, ..self }
        } else {
            let x = if strip.x == self.x { self.x + strip.w } else { self.x };
            Self { x, w: self.w - strip.w, ..self }
        }
    }

    pub fn size(self) -> usize {
        self.w * self.h
    }
}

/// The smallest box around everything that differs inside another. Rows are `w` long.
pub fn changed(old: &[u8], new: &[u8], w: usize, within: Area) -> Option<Area> {
    let mut found: Option<Area> = None;
    for y in within.y..within.y + within.h {
        let row = y * w + within.x..y * w + within.x + within.w;
        let (old, new) = (&old[row.clone()], &new[row]);
        if old == new {
            continue;
        }
        let first = old.iter().zip(new).position(|(a, b)| a != b).unwrap_or(0);
        let last = old.iter().zip(new).rposition(|(a, b)| a != b).unwrap_or(within.w - 1);
        let row = Area { x: within.x + first, y, w: last - first + 1, h: 1 };
        found = Some(found.map_or(row, |found| found.both(row)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Area, Turn, changed};

    #[test]
    fn aligned_refresh_covers_changes_without_crossing_the_panel_edge() {
        let panel = (1404, 1872);
        let area = Area { x: 15, y: 31, w: 2, h: 3 };
        assert_eq!(area.aligned(panel), Area { x: 0, y: 16, w: 32, h: 32 });
        let corner = Area { x: 1403, y: 1871, w: 1, h: 1 };
        assert_eq!(corner.aligned(panel), Area { x: 1392, y: 1856, w: 12, h: 16 });
    }

    #[test]
    fn a_touch_lands_on_what_is_drawn_there() {
        let (w, h) = (3, 5);
        for turn in [Turn::Up, Turn::Right, Turn::Down, Turn::Left] {
            let wide = if matches!(turn, Turn::Left | Turn::Right) { h } else { w };
            let picture: Vec<u8> = (0..15).collect();
            let mut panel = Vec::new();
            turn.apply(&picture, (w, h), &mut panel);
            for y in 0..h {
                for x in 0..w {
                    let (px, py) = turn.undo((x as f32, y as f32), (w, h));
                    assert_eq!(panel[y * w + x], picture[py as usize * wide + px as usize], "{turn:?} {x},{y}");
                }
            }
        }
        // Held with its right side down, the picture's top left is at the panel's bottom left.
        assert_eq!(Turn::Left.undo((0.0, 4.0), (w, h)), (0.0, 0.0));
    }

    #[test]
    fn only_what_changed_is_drawn_again() {
        let old = vec![0; 20];
        let mut new = old.clone();
        let all = Area { x: 0, y: 0, w: 5, h: 4 };
        assert_eq!(changed(&old, &new, 5, all), None);
        (new[6], new[13]) = (1, 1);
        assert_eq!(changed(&old, &new, 5, all), Some(Area { x: 1, y: 1, w: 3, h: 2 }));
        assert_eq!(changed(&old, &new, 5, Area { x: 2, y: 2, w: 3, h: 2 }), Some(Area { x: 3, y: 2, w: 1, h: 1 }));
    }

    #[test]
    fn the_foot_of_the_page_is_found_however_it_is_held() {
        let (w, h) = (3, 5);
        for turn in [Turn::Up, Turn::Right, Turn::Down, Turn::Left] {
            let (wide, high) = if matches!(turn, Turn::Left | Turn::Right) { (h, w) } else { (w, h) };
            let foot = Area { x: 0, y: high - 1, w: wide, h: 1 };
            let picture: Vec<u8> = (0..15).map(|n| u8::from(n / wide == high - 1)).collect();
            let mut panel = Vec::new();
            turn.apply(&picture, (w, h), &mut panel);
            let (all, strip) = (Area { x: 0, y: 0, w, h }, turn.area(foot, (w, h)));
            assert_eq!(changed(&[0; 15], &panel, w, all), Some(strip), "{turn:?}");
            assert_eq!(changed(&[0; 15], &panel, w, all.without(strip)), None, "{turn:?}");
        }
    }
}
