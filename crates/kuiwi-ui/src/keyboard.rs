//! The on-screen keyboard.

use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, WHITE, bold, plain};
use crate::icons;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Enter,
    Shift,
    /// Swaps letters for numbers and signs.
    Signs,
}

pub const HEIGHT: f32 = 500.0;

const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const SIGNS: [&str; 3] = ["1234567890", "-/:;()&@\"", "?!'%+=#"];
/// With shift. All that a password may need is here or above.
const MORE_SIGNS: [&str; 3] = ["[]{}<>|\\^~", "_$*`€£¥§°", "¿¡«»…–•"];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keyboard {
    pub shift: bool,
    pub signs: bool,
}

impl Keyboard {
    /// Changes `text` as a key says. Returns whether it was Enter.
    pub fn press(&mut self, key: Key, text: &mut String) -> bool {
        match key {
            Key::Char(c) => {
                text.push(c);
                // It chooses the second set of signs, which stays.
                self.shift &= self.signs;
            }
            Key::Backspace => {
                text.pop();
            }
            Key::Shift => self.shift = !self.shift,
            Key::Signs => (self.signs, self.shift) = (!self.signs, false),
            Key::Enter => return true,
        }
        false
    }

    /// Fills the bottom of the screen. Returns where each key is.
    pub fn draw(&self, c: &mut Canvas) -> Vec<(Rect, Key)> {
        let (w, h) = (c.width(), c.height());
        let top = h - HEIGHT;
        c.fill(Rect::new(0.0, top, w, HEIGHT), WHITE);
        c.fill(Rect::new(0.0, top, w, 3.0), BLACK);
        let mut keys = Vec::new();
        let step = (w - 80.0) / 10.0;
        let row_y = |row: usize| top + 78.0 + row as f32 * 115.0;
        let around = |x: f32, y: f32, wide: f32| Rect::new(x - wide / 2.0, y - 57.0, wide, 115.0);
        let rows = if !self.signs { LETTERS } else if self.shift { MORE_SIGNS } else { SIGNS };
        for (row, letters) in rows.iter().enumerate() {
            let left = 40.0 + step * (10 - letters.chars().count()) as f32 / 2.0;
            for (n, letter) in letters.chars().enumerate() {
                let letter = if self.shift { letter.to_ascii_uppercase() } else { letter };
                let (x, y) = (left + step * (n as f32 + 0.5), row_y(row));
                c.text(x, y + 15.0, &letter.to_string(), plain(46.0), Align::Center);
                keys.push((around(x, y, step), Key::Char(letter)));
            }
        }
        let (left, right) = (40.0 + step * 0.75, w - 40.0 - step * 0.75);
        icons::shift(c, left, row_y(2), self.shift);
        keys.push((around(left, row_y(2), step * 1.5), Key::Shift));
        icons::backspace(c, right, row_y(2));
        keys.push((around(right, row_y(2), step * 1.5), Key::Backspace));

        let y = row_y(3);
        c.text(left, y + 14.0, if self.signs { "ABC" } else { "123" }, plain(42.0), Align::Center);
        keys.push((around(left, y, step * 1.5), Key::Signs));
        let comma = 40.0 + step * 2.0;
        c.text(comma, y + 14.0, ",", plain(46.0), Align::Center);
        keys.push((around(comma, y, step), Key::Char(',')));
        let space = Rect::new(comma + step * 0.7, y - 24.0, step * 4.6, 48.0);
        c.fill(space, GRAY);
        c.fill(Rect::new(space.x + 2.0, space.y + 2.0, space.w - 4.0, space.h - 4.0), WHITE);
        c.text(space.x + space.w / 2.0, y + 8.0, "SPACE", bold(24.0), Align::Center);
        keys.push((Rect::new(space.x, y - 57.0, space.w, 115.0), Key::Char(' ')));
        let dot = space.x + space.w + step * 0.6;
        c.text(dot, y + 14.0, ".", plain(46.0), Align::Center);
        keys.push((around(dot, y, step), Key::Char('.')));
        icons::enter(c, right, y);
        keys.push((around(right, y, step * 1.5), Key::Enter));
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, Keyboard};

    #[test]
    fn typing_builds_text() {
        let mut keyboard = Keyboard { shift: true, signs: false };
        let mut text = String::new();
        for key in [Key::Char('A'), Key::Char('é'), Key::Char('x'), Key::Backspace] {
            assert!(!keyboard.press(key, &mut text));
        }
        assert_eq!(text, "Aé");
        assert!(!keyboard.shift, "shift is for one letter");
        assert!(keyboard.press(Key::Enter, &mut text));
    }
}
