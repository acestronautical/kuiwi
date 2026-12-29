//! The card that comes up over a page, for a word's meaning or a footnote.

use anyhow::Result;
use kuiwi_book::Area;
use kuiwi_dict::Line;

use super::{Action, Panel, Reader};
use crate::Outcome;
use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, Type, WHITE, bold, plain};
use crate::widgets::{List, Scroll};

const ROW: f32 = 50.0;
/// Above and below the text.
const TOP: f32 = 122.0;
const BOTTOM: f32 = 92.0;
/// As tall as a card gets.
const TALLEST: f32 = 686.0;
/// More words than this are a passage, not something to look up.
const WORDS: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Word,
    Part,
    Definition,
    Example,
    Similar,
    /// In the font of the book.
    Reading,
}

struct Row {
    look: Look,
    text: String,
    /// The first of the rows one piece of text takes up.
    first: bool,
}

pub(super) struct Card {
    title: String,
    text: Vec<(Look, String)>,
    /// The text, broken to fit. Made when first drawn.
    rows: Vec<Row>,
    list: List,
    foot: String,
    /// Where a footnote is, for going there.
    page: Option<usize>,
}

impl Card {
    fn new(title: String, text: Vec<(Look, String)>, foot: &str, page: Option<usize>) -> Self {
        Self { title, text, rows: Vec::new(), list: List::default(), foot: foot.into(), page }
    }

    pub(super) fn note(name: &str, note: &str, page: usize) -> Self {
        let name = name.trim_matches(|c: char| !c.is_alphanumeric() && !"*†‡§".contains(c));
        let title = if name.is_empty() { "Footnote".into() } else { format!("Footnote {name}") };
        let text = note.lines().map(|line| (Look::Reading, line.to_string())).collect();
        Self::new(title, text, "Go to Footnote", Some(page))
    }

    fn style<'a>(look: Look, family: &'a str) -> Type<'a> {
        match look {
            Look::Word => bold(38.0),
            Look::Part => bold(33.0),
            Look::Definition => plain(34.0),
            Look::Example => Type { italic: true, gray: 60, ..plain(33.0) },
            Look::Similar => Type { gray: 90, ..plain(31.0) },
            Look::Reading => Type { family: Some(family), ..plain(35.0) },
        }
    }

    fn indent(look: Look) -> f32 {
        match look {
            Look::Word | Look::Part | Look::Reading => 0.0,
            Look::Definition | Look::Example | Look::Similar => 30.0,
        }
    }

    /// How tall it wants to be.
    fn fit(&mut self, c: &mut Canvas, width: f32, family: &str) -> f32 {
        if self.rows.is_empty() {
            for (look, text) in &self.text {
                let lines = c.break_lines(width - 200.0 - Self::indent(*look), text, Self::style(*look, family));
                self.rows.extend(lines.into_iter().enumerate().map(|(n, text)| Row { look: *look, text, first: n == 0 }));
            }
        }
        (TOP + self.rows.len() as f32 * ROW + BOTTOM).min(TALLEST)
    }
}

impl Reader {
    /// Looks up the words chosen, when there are only a few.
    pub(super) fn look_up(&mut self) -> Result<()> {
        self.card = None;
        let (Some(dictionary), Some(text)) = (&self.dictionary, self.selected_words()) else {
            return Ok(());
        };
        let count = text.split_whitespace().count();
        if count == 0 || count > WORDS || !text.chars().any(char::is_alphabetic) {
            return Ok(());
        }
        let entries = dictionary.look_up(&text)?;
        let mut lines = Vec::new();
        for entry in entries {
            lines.push((Look::Word, entry.word));
            for line in entry.lines {
                lines.push(match line {
                    Line::Part { name, said } if said.is_empty() => (Look::Part, name),
                    Line::Part { name, said } => (Look::Part, format!("{name}  /{said}/")),
                    Line::Definition(text) => (Look::Definition, text),
                    Line::Example(text) => (Look::Example, format!("“{text}”")),
                    Line::Similar(text) => (Look::Similar, format!("Similar: {text}")),
                });
            }
        }
        if lines.is_empty() {
            // Phrases are mostly not in a dictionary, and need no apology.
            if count > 1 {
                return Ok(());
            }
            let word = text.trim_matches(|c: char| !c.is_alphanumeric());
            lines.push((Look::Definition, format!("There is no definition for “{word}”.")));
        }
        self.card = Some(Card::new("Dictionary".into(), lines, "WordNet and Wiktionary", None));
        Ok(())
    }

    pub(super) fn scroll_card(&mut self, scroll: Scroll, y: f32) -> Outcome {
        let moved = self.card.as_mut().is_some_and(|card| card.list.scroll(scroll, y));
        if moved { Outcome::Redraw } else { Outcome::Nothing }
    }

    /// Below the words chosen or above them, wherever there is more room. `menu` is what the choices cover.
    pub(super) fn draw_card_by(&mut self, c: &mut Canvas, first: &Area, last: &Area, menu: Rect) {
        let s = c.scale();
        let (top, bottom) = ((first.y / s).min(menu.y) - 30.0, ((last.y + last.h) / s + 78.0).max(menu.y + menu.h + 20.0));
        let (above, below) = (Rect::new(82.0, 40.0, 0.0, top - 40.0), Rect::new(82.0, bottom, 0.0, c.height() - 121.0 - bottom));
        let at_bottom = below.h >= above.h || below.h >= TALLEST;
        let room = if at_bottom { below } else { above };
        self.draw_card(c, room, at_bottom);
    }

    pub(super) fn draw_note(&mut self, c: &mut Canvas) {
        let room = Rect::new(82.0, 60.0, 0.0, c.height() - 121.0 - 60.0);
        self.draw_card(c, room, true);
    }

    fn draw_card(&mut self, c: &mut Canvas, room: Rect, at_bottom: bool) {
        let family = self.settings.look.family.clone();
        let Some(card) = &mut self.card else {
            return;
        };
        let width = c.width() - 157.0;
        let height = card.fit(c, width, &family).min(room.h.max(TOP + ROW + BOTTOM));
        let y = if at_bottom { room.y + room.h - height } else { room.y };
        let r = Rect::new(room.x, y, width, height);
        c.panel(r, 0.0, 6.0, BLACK, WHITE);
        c.text(r.x + 22.0, y + 62.0, &card.title, bold(42.0), Align::Left);
        c.fill(Rect::new(r.x + 22.0, y + 88.0, r.w - 44.0, 2.0), BLACK);

        let rows = ((height - TOP - BOTTOM) / ROW).max(1.0) as usize;
        card.list.begin(rows, card.rows.len());
        for (n, row) in card.rows.iter().skip(card.list.top).take(rows).enumerate() {
            let y = y + TOP + 34.0 + n as f32 * ROW;
            let x = r.x + 66.0;
            if row.look == Look::Definition && row.first {
                c.fill(Rect::new(x + 1.0, y - 18.0, 12.0, 12.0), GRAY - 60);
            }
            c.text(x + Card::indent(row.look), y, &row.text, Card::style(row.look, &family), Align::Left);
        }
        self.touch.push((r, Action::Card));
        let bar = card.list.bar(c, r.x + r.w - 56.0, y + TOP - 10.0, height - TOP - BOTTOM + 20.0);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::ScrollCard(scroll))));
        let foot = r.y + r.h - 34.0;
        match card.page {
            Some(page) => {
                let wide = c.text(r.x + r.w - 66.0, foot, &card.foot, bold(33.0), Align::Right);
                c.shape(&[(r.x + r.w - 54.0, foot - 21.0), (r.x + r.w - 38.0, foot - 12.0), (r.x + r.w - 54.0, foot - 3.0)], BLACK);
                self.touch.push((Rect::new(r.x + r.w - wide - 110.0, foot - 56.0, wide + 110.0, 90.0), Action::GoTo(page)));
            }
            None => {
                c.text(r.x + r.w - 50.0, foot, &card.foot, Type { gray: 90, ..plain(27.0) }, Align::Right);
            }
        }
    }

    /// Shows a footnote without leaving the page.
    pub(super) fn show_note(&mut self, name: &str, note: &str, page: usize) {
        self.card = Some(Card::note(name, note, page));
        self.panel = Panel::Note;
    }
}
