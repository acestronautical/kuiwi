//! Turning a picture to match how the device is held, and finding what changed.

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
    pub fn both(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let (right, bottom) = ((self.x + self.w).max(other.x + other.w), (self.y + self.h).max(other.y + other.h));
        Self { x, y, w: right - x, h: bottom - y }
    }

    pub fn size(self) -> usize {
        self.w * self.h
    }
}

/// The smallest box around everything that differs.
pub fn changed(old: &[u8], new: &[u8], w: usize) -> Option<Area> {
    let mut found: Option<Area> = None;
    for (y, (old, new)) in old.chunks_exact(w).zip(new.chunks_exact(w)).enumerate() {
        if old == new {
            continue;
        }
        let first = old.iter().zip(new).position(|(a, b)| a != b).unwrap_or(0);
        let last = old.iter().zip(new).rposition(|(a, b)| a != b).unwrap_or(w - 1);
        let row = Area { x: first, y, w: last - first + 1, h: 1 };
        found = Some(found.map_or(row, |found| found.both(row)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Area, Turn, changed};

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
        assert_eq!(changed(&old, &new, 5), None);
        (new[6], new[13]) = (1, 1);
        assert_eq!(changed(&old, &new, 5), Some(Area { x: 1, y: 1, w: 3, h: 2 }));
    }
}
