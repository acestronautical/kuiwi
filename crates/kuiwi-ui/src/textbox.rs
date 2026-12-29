//! Text that can be changed anywhere in it, with the on-screen keyboard.

use std::ops::Range;

use crate::canvas::{Align, BLACK, Canvas, Rect, Type};
use crate::keyboard::{Key, Keyboard};

#[derive(Clone, Debug, Default)]
pub struct TextBox {
    pub text: String,
    pub keyboard: Keyboard,
    /// Where typing goes, in bytes.
    at: usize,
    /// The first line shown.
    top: usize,
    /// The lines shown, and how far down each is.
    shown: Vec<(Range<usize>, f32)>,
    /// A tap to answer when it is next drawn, as only then can letters be measured.
    tapped: Option<(f32, f32)>,
}

/// With the spaces at the end, which otherwise do not count.
fn width(c: &mut Canvas, text: &str, t: Type) -> f32 {
    let spaces = text.len() - text.trim_end_matches(' ').len();
    let space = if spaces > 0 { c.text_width("a a", t) - 2.0 * c.text_width("a", t) } else { 0.0 };
    c.text_width(text, t) + spaces as f32 * space
}

impl TextBox {
    /// Typing starts at the end.
    pub fn new(text: &str) -> Self {
        let keyboard = Keyboard { shift: text.is_empty(), signs: false };
        Self { text: text.into(), at: text.len(), keyboard, ..Self::default() }
    }

    pub fn clear(&mut self) {
        *self = Self::new("");
    }

    /// Returns whether it was Enter.
    pub fn press(&mut self, key: Key) -> bool {
        let rest = self.text.split_off(self.at);
        let done = self.keyboard.press(key, &mut self.text);
        self.at = self.text.len();
        self.text.push_str(&rest);
        done
    }

    fn lines(&self, c: &mut Canvas, wide: f32, t: Type) -> Vec<Range<usize>> {
        let mut lines = Vec::new();
        let mut start = 0;
        for paragraph in self.text.split('\n') {
            let (mut from, mut at, mut used) = (start, start, 0.0);
            for word in paragraph.split_inclusive(' ') {
                let needs = c.text_width(word.trim_end(), t);
                if used + needs > wide && at > from {
                    lines.push(from..at);
                    (from, used) = (at, 0.0);
                }
                if needs > wide {
                    // Longer than a line, so it breaks anywhere.
                    for letter in word.chars() {
                        let size = width(c, letter.encode_utf8(&mut [0; 4]), t);
                        if used + size > wide && at > from {
                            lines.push(from..at);
                            (from, used) = (at, 0.0);
                        }
                        (at, used) = (at + letter.len_utf8(), used + size);
                    }
                } else {
                    (at, used) = (at + word.len(), used + width(c, word, t));
                }
            }
            lines.push(from..at);
            start = at + 1;
        }
        lines
    }

    /// As many lines as fit, always with the one being typed in.
    pub fn draw(&mut self, c: &mut Canvas, area: Rect, step: f32, t: Type) {
        if let Some((x, y)) = self.tapped.take() {
            self.go_to(c, x - area.x, y, t);
        }
        let lines = self.lines(c, area.w, t);
        let rows = ((area.h / step) as usize).max(1);
        let line = lines.iter().rposition(|line| line.start <= self.at).unwrap_or(0);
        self.top = self.top.min(lines.len().saturating_sub(rows)).clamp((line + 1).saturating_sub(rows), line);
        self.shown.clear();
        for (row, range) in lines.into_iter().skip(self.top).take(rows).enumerate() {
            let y = area.y + row as f32 * step;
            c.text(area.x, y + step * 0.72, &self.text[range.clone()], t, Align::Left);
            if self.top + row == line {
                let x = area.x + width(c, &self.text[range.start..self.at.min(range.end)], t);
                c.fill(Rect::new(x, y + step * 0.1, 3.0, step * 0.8), BLACK);
            }
            self.shown.push((range, y));
        }
    }

    /// Moves typing to where a finger was.
    pub fn tap(&mut self, x: f32, y: f32) {
        self.tapped = Some((x, y));
    }

    /// The nearest place between two letters.
    fn go_to(&mut self, c: &mut Canvas, x: f32, y: f32, t: Type) {
        let Some((range, _)) = self.shown.iter().rev().find(|(_, top)| *top <= y).or(self.shown.first()) else { return };
        let line = &self.text[range.clone()];
        let ends = line.char_indices().map(|(at, _)| at).chain([line.len()]);
        let mut best = (f32::MAX, 0);
        for at in ends {
            let far = (width(c, &line[..at], t) - x).abs();
            if far < best.0 {
                best = (far, at);
            }
        }
        self.at = range.start + best.1;
    }
}

#[cfg(test)]
mod tests {
    use super::TextBox;
    use crate::canvas::{Canvas, Rect, plain};
    use crate::keyboard::Key;

    #[test]
    fn a_tap_moves_where_typing_goes() {
        let mut c = Canvas::new(1264, 1680, 300);
        let area = Rect::new(50.0, 100.0, 600.0, 120.0);
        let mut text = TextBox::new("Émma, or a very long title that needs more than two lines of this box to be read in full");
        text.draw(&mut c, area, 52.0, plain(38.0));
        assert!(text.top > 0, "the end is shown");
        let all = text.shown.iter().map(|(range, _)| &text.text[range.clone()]).collect::<String>();
        assert!(text.text.ends_with(&all));

        let mut text = TextBox::new("Émma\nSecond");
        text.draw(&mut c, area, 52.0, plain(38.0));
        text.tap(0.0, 110.0);
        text.draw(&mut c, area, 52.0, plain(38.0));
        text.press(Key::Char('x'));
        text.draw(&mut c, area, 52.0, plain(38.0));
        text.tap(2000.0, 110.0);
        text.draw(&mut c, area, 52.0, plain(38.0));
        text.press(Key::Backspace);
        assert_eq!(text.text, "xÉmm\nSecond");
        text.draw(&mut c, area, 52.0, plain(38.0));
        text.tap(2000.0, 160.0);
        text.draw(&mut c, area, 52.0, plain(38.0));
        text.press(Key::Char('!'));
        assert!(text.text.ends_with("Second!"));
    }
}
