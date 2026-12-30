//! The card that comes up over a page, for a word's meaning or a footnote.

use anyhow::Result;
use kuiwi_book::Area;
use kuiwi_dict::{Entry, Line};

use super::{Action, Panel, Reader};
use crate::Outcome;
use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, Type, WHITE, bold, plain};
use crate::widgets::{List, Scroll};

const ROW: f32 = 50.0;
/// Above and below the text.
const TOP: f32 = 122.0;
const BOTTOM: f32 = 92.0;
/// As tall as a card gets.
const TALLEST: f32 = 886.0;
/// More words than this are a passage, not something to look up.
const WORDS: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Word,
    Part,
    Definition,
    Example,
    Similar,
    Origin,
    Text,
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
    /// The dictionary this came from, when there are others.
    others: bool,
    /// The list of them is open.
    choosing: bool,
}

impl Card {
    fn new(title: String, text: Vec<(Look, String)>, foot: &str, page: Option<usize>) -> Self {
        Self { title, text, rows: Vec::new(), list: List::default(), foot: foot.into(), page, others: false, choosing: false }
    }

    pub(super) fn note(name: &str, note: &str, page: usize) -> Self {
        let name = name.trim_matches(|c: char| !c.is_alphanumeric() && !"*†‡§".contains(c));
        let title = if name.is_empty() { "Footnote".into() } else { format!("Footnote {name}") };
        let text = note.lines().map(|line| (Look::Reading, line.to_string())).collect();
        Self::new(title, text, "Jump to Footnote", Some(page))
    }

    fn style<'a>(look: Look, family: &'a str) -> Type<'a> {
        match look {
            Look::Word => bold(38.0),
            Look::Part => bold(33.0),
            Look::Definition | Look::Text => plain(34.0),
            Look::Example => Type { italic: true, gray: 60, ..plain(33.0) },
            Look::Similar => Type { gray: 90, ..plain(31.0) },
            Look::Origin => plain(32.0),
            Look::Reading => Type { family: Some(family), ..plain(35.0) },
        }
    }

    fn indent(look: Look) -> f32 {
        match look {
            Look::Word | Look::Part | Look::Origin | Look::Text | Look::Reading => 0.0,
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
        let Some(text) = self.selected_words() else {
            return Ok(());
        };
        let count = text.split_whitespace().count();
        if count == 0 || count > WORDS || !text.chars().any(char::is_alphabetic) {
            return Ok(());
        }
        let language = Some(self.info.language.as_str()).filter(|language| !language.is_empty());
        let preferred = self.settings.dictionaries.get(&self.info.language).map(String::as_str);
        match self.dictionaries.look_up(preferred, language, &text)? {
            Some((name, entries)) => self.show_entries(&name, entries, &text),
            // Phrases are mostly not in a dictionary, and need no apology.
            None if count > 1 => {}
            None => {
                if let Some(name) = self.dictionaries.order(preferred, language).into_iter().next() {
                    self.show_entries(&name, Vec::new(), &text);
                }
            }
        }
        Ok(())
    }

    fn show_entries(&mut self, name: &str, entries: Vec<Entry>, text: &str) {
        let mut lines = Vec::new();
        for entry in entries {
            // Some dictionaries have several entries for one word.
            if lines.iter().rev().find(|(look, _)| *look == Look::Word).is_none_or(|(_, word)| *word != entry.word) {
                lines.push((Look::Word, entry.word));
            }
            for line in entry.lines {
                let piece = match line {
                    Line::Part { name, said } if said.is_empty() => (Look::Part, name),
                    Line::Part { name, said } => (Look::Part, format!("{name}  /{said}/")),
                    Line::Definition(text) => (Look::Definition, text),
                    Line::Example(text) => (Look::Example, format!("“{text}”")),
                    Line::Similar(text) => (Look::Similar, format!("Similar: {text}")),
                    Line::Origin(text) => {
                        // One heading for all of them.
                        if lines.last().is_none_or(|(look, _)| *look != Look::Origin) {
                            lines.push((Look::Part, "origin".into()));
                        }
                        (Look::Origin, text)
                    }
                    Line::Text(text) => (Look::Text, text),
                };
                lines.push(piece);
            }
        }
        if lines.is_empty() {
            let word = text.trim_matches(|c: char| !c.is_alphanumeric());
            lines.push((Look::Text, format!("There is no definition for “{word}”.")));
        }
        let mut card = Card::new("Dictionary".into(), lines, name, None);
        card.others = self.dictionaries.names().len() > 1;
        self.card = Some(card);
    }

    pub(super) fn choose_dictionary(&mut self) {
        if let Some(card) = &mut self.card {
            card.choosing = !card.choosing;
        }
    }

    /// Looks in one dictionary only, and asks it first from now on, for books in this language.
    pub(super) fn use_dictionary(&mut self, index: usize) -> Result<()> {
        if let (Some(name), Some(text)) = (self.dictionaries.names().get(index), self.selected_words()) {
            self.settings.dictionaries.insert(self.info.language.clone(), name.clone());
            self.changed = true;
            let entries = self.dictionaries.look_in(name, &text)?;
            self.show_entries(name, entries, &text);
        }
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
        let wide = c.text(r.x + 22.0, y + 62.0, &card.title, bold(42.0), Align::Left);
        let title = Rect::new(r.x, y, wide + 110.0, 100.0);
        if card.others {
            let x = r.x + wide + 58.0;
            c.shape(&[(x - 11.0, y + 38.0), (x + 11.0, y + 38.0), (x, y + 57.0)], BLACK);
        }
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
        if card.others {
            self.touch.push((title, Action::ChooseDictionary));
        }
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
                let t = Type { gray: 90, ..plain(27.0) };
                let name = c.fit(&card.foot, t, r.w - 110.0);
                c.text(r.x + r.w - 50.0, foot, &name, t, Align::Right);
            }
        }
        if card.choosing {
            let current = card.foot.clone();
            self.draw_dictionaries(c, r, &current);
        }
    }

    /// The list under the card's title, or over it where there is more room.
    fn draw_dictionaries(&mut self, c: &mut Canvas, card: Rect, current: &str) {
        const ROW: f32 = 96.0;
        let names = self.dictionaries.names();
        let (below, above) = (c.height() - card.y - 88.0 - 30.0, card.y + 6.0 - 30.0);
        let shown = names.len().min((below.max(above) / ROW) as usize);
        let height = shown as f32 * ROW + 12.0;
        let y = if height <= below { card.y + 88.0 } else { card.y + 6.0 - height };
        let r = Rect::new(card.x, y, card.w - 90.0, height);
        c.panel(r, 0.0, 6.0, BLACK, WHITE);
        for (index, name) in names.iter().take(shown).enumerate() {
            let y = r.y + 6.0 + index as f32 * ROW;
            if index > 0 {
                c.fill(Rect::new(r.x + 22.0, y, r.w - 44.0, 2.0), GRAY + 60);
            }
            let t = if name == current { bold(33.0) } else { plain(33.0) };
            let name = c.fit(name, t, r.w - 60.0);
            c.text(r.x + 28.0, y + 60.0, &name, t, Align::Left);
            self.touch.push((Rect::new(r.x, y, r.w, ROW), Action::UseDictionary(index)));
        }
    }

    /// Shows a footnote without leaving the page.
    pub(super) fn show_note(&mut self, name: &str, note: &str, page: usize) {
        self.card = Some(Card::note(name, note, page));
        self.panel = Panel::Note;
    }
}
