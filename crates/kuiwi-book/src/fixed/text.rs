//! The words on a page of a PDF, which only says where each letter goes.

use crate::marks::{Area, tidy};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Word {
    pub text: String,
    pub at: Area,
    line: usize,
}

#[derive(Debug, Default)]
pub(super) struct Text {
    /// In the order the PDF has them, which nearly always is the one to read them in.
    pub words: Vec<Word>,
}

/// A letter, or a few that are drawn as one.
pub(super) struct Letter<'a> {
    pub text: &'a str,
    /// Where it stands on its line.
    pub x: f32,
    pub y: f32,
    pub wide: f32,
    /// Of the font.
    pub size: f32,
}

/// Puts letters together.
#[derive(Default)]
pub(super) struct Writer {
    text: Text,
    word: Option<Word>,
    /// The end of the last letter, and its line and size.
    end: (f32, f32, f32),
    last: (String, f32),
    line: usize,
}

impl Writer {
    pub fn add(&mut self, letter: &Letter) {
        let (end, y, size) = self.end;
        // Some draw everything twice to make it bold.
        if self.last.0 == letter.text && (self.last.1 - letter.x).abs() < letter.size * 0.1 && (y - letter.y).abs() < letter.size * 0.1 {
            return;
        }
        self.last = (letter.text.into(), letter.x);
        let size = size.max(letter.size);
        // Raised numbers belong to their line.
        let new_line = (letter.y - y).abs() > size * 0.6 || letter.x < end - size * 1.5;
        if new_line {
            self.line += 1;
        }
        let gap = letter.x - end;
        if new_line || gap > size * 0.16 || gap < -size * 0.6 {
            self.finish();
        }
        self.end = (letter.x + letter.wide, letter.y, letter.size);
        if letter.text.trim().is_empty() {
            self.finish();
            return;
        }
        let at = Area { x: letter.x, y: letter.y - letter.size * 0.8, w: letter.wide, h: letter.size * 1.05 };
        match &mut self.word {
            Some(word) => {
                word.text.push_str(letter.text);
                word.at = super::joined(word.at, at);
            }
            None => self.word = Some(Word { text: letter.text.into(), at, line: self.line }),
        }
    }

    fn finish(&mut self) {
        self.text.words.extend(self.word.take().filter(|word| !word.text.trim().is_empty()));
    }

    pub fn done(mut self) -> Text {
        self.finish();
        self.text
    }
}

impl Text {
    /// Whether the word before this one goes on in it, on the next line.
    fn is_split(&self, word: usize) -> bool {
        let Some([a, b]) = word.checked_sub(1).and_then(|before| self.words.get(before..=word)) else { return false };
        let ends = a.text.strip_suffix(['-', '\u{ad}', '\u{2010}']).is_some_and(|start| start.ends_with(char::is_alphabetic));
        ends && a.line != b.line && b.text.starts_with(char::is_lowercase)
    }

    /// The first and last part of a word, and one, where it goes on in the next line.
    pub fn whole(&self, word: usize) -> (usize, usize) {
        (if self.is_split(word) { word - 1 } else { word }, if self.is_split(word + 1) { word + 2 } else { word + 1 })
    }

    /// The text from one word up to another, and where each of its words begins in that, in letters.
    fn put_together(&self, from: usize, to: usize) -> (String, Vec<usize>) {
        let (mut text, mut starts, mut length) = (String::new(), Vec::new(), 0);
        for (n, word) in self.words.iter().enumerate().take(to).skip(from) {
            if n > from {
                if self.is_split(n) {
                    text.pop();
                    length -= 1;
                } else {
                    text.push(' ');
                    length += 1;
                }
            }
            starts.push(length);
            text.push_str(&word.text);
            length += word.text.chars().count();
        }
        (text, starts)
    }

    pub fn between(&self, from: usize, to: usize) -> String {
        tidy(&self.put_together(from, to).0)
    }

    /// The word at a point, or the closest one within reach.
    pub fn near(&self, x: f32, y: f32, reach: f32) -> Option<usize> {
        let far = |at: &Area| (at.x - x).max(x - at.x - at.w).max(0.0) + (at.y - y).max(y - at.y - at.h).max(0.0);
        let (word, distance) = self.words.iter().enumerate().map(|(n, word)| (n, far(&word.at))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        (distance <= reach).then_some(word)
    }

    /// One area for each line.
    pub fn lines(&self, from: usize, to: usize) -> Vec<Area> {
        let mut lines: Vec<(usize, Area)> = Vec::new();
        for word in self.words.iter().take(to).skip(from) {
            match lines.last_mut() {
                Some((line, area)) if *line == word.line => *area = super::joined(*area, word.at),
                _ => lines.push((word.line, word.at)),
            }
        }
        lines.into_iter().map(|(_, area)| area).collect()
    }

    /// Everywhere some words are: the first of them there, and the one after the last.
    pub fn find(&self, query: &str) -> Vec<(usize, usize)> {
        let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
        let (text, starts) = self.put_together(0, self.words.len());
        let letters: Vec<char> = text.chars().map(lower).collect();
        let wanted: Vec<char> = query.chars().map(lower).collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        let word = |letter: usize| starts.partition_point(|start| *start <= letter) - 1;
        let found = letters.windows(wanted.len()).enumerate().filter(|(_, window)| **window == wanted[..]);
        found.map(|(at, _)| (word(at), word(at + wanted.len() - 1) + 1)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Letter, Writer};

    #[test]
    fn letters_become_words_and_lines() {
        let mut writer = Writer::default();
        let mut line = |y: f32, text: &str| {
            for (n, c) in text.chars().enumerate() {
                // Many PDFs leave a gap instead of a space.
                if c != ' ' {
                    writer.add(&Letter { text: &c.to_string(), x: n as f32 * 5.0, y, wide: 5.0, size: 10.0 });
                }
            }
        };
        line(20.0, "The ship was ex-");
        line(32.0, "traordinary and well-");
        line(44.0, "Known");
        let text = writer.done();
        assert_eq!(text.between(0, 99), "The ship was extraordinary and well- Known");
        assert_eq!(text.between(3, 5), "extraordinary");
        assert_eq!((text.whole(3), text.whole(4), text.whole(5)), ((3, 5), (3, 5), (5, 6)));
        assert_eq!(text.lines(1, 6).len(), 2);
        assert_eq!(text.find("WAS extra"), [(2, 5)]);
        assert_eq!(text.near(21.0, 18.0, 1.0), Some(1));
        assert_eq!(text.near(300.0, 18.0, 5.0), None);
    }
}
