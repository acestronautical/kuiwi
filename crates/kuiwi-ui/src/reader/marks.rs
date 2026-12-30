//! Selecting words, highlights, notes and bookmarks.

use anyhow::Result;
use kuiwi_book::{Area, Span};

use super::{Action, Marks, Panel, Purpose, Reader};
use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, Type, WHITE, bold, plain};
use crate::state::{Bookmark, Highlight};
use crate::{Outcome, icons, keyboard};

/// The words chosen now.
pub(super) struct Selected {
    /// The word first held, which stays chosen.
    first: Span,
    span: Span,
    /// The highlight this is, if it is one already.
    highlight: Option<usize>,
}

const HIGHLIGHT: u8 = 196;
const NOTE_ROW: f32 = 232.0;

impl Reader {
    pub(super) fn hold(&mut self, x: f32, y: f32) -> Result<Outcome> {
        if !matches!(self.panel, Panel::None | Panel::Selected) || self.shown.cover {
            return Ok(Outcome::Nothing);
        }
        let Some(word) = self.book.word(self.page, x, y)? else {
            return Ok(Outcome::Nothing);
        };
        self.selected = Some(Selected { first: word.clone(), span: word, highlight: None });
        self.panel = Panel::Selected;
        self.holding = true;
        self.look_up()?;
        Ok(Outcome::Redraw)
    }

    /// Chooses everything from the first word to this one.
    pub(super) fn stretch(&mut self, x: f32, y: f32) -> Result<Outcome> {
        let (Some(selected), Some(word)) = (&mut self.selected, self.book.word(self.page, x, y)?) else {
            return Ok(Outcome::Nothing);
        };
        let span = self.book.join(&selected.first, &word)?;
        if span == selected.span {
            return Ok(Outcome::Nothing);
        }
        selected.span = span;
        selected.highlight = None;
        // Looked up when the finger lifts.
        self.card = None;
        Ok(Outcome::Redraw)
    }

    /// Moves one end of the selection. Swiping anywhere else puts it away.
    pub(super) fn drag_handle(&mut self, from: (f32, f32), to: (f32, f32)) -> Result<Outcome> {
        let Some(selected) = &self.selected else {
            return Ok(Outcome::Nothing);
        };
        let span = selected.span.clone();
        let areas = self.book.areas(self.page, &span.start, &span.end)?;
        let near = |x: f32, y: f32| (from.0 - x).abs() < 80.0 && (from.1 - y).abs() < 110.0;
        let (Some(a), Some(b)) = (areas.first(), areas.last()) else {
            return Ok(Outcome::Nothing);
        };
        // The end that is not being dragged is the one to measure from.
        let fixed = if near(b.x + b.w, b.y + b.h) {
            Span { end: span.start.clone(), ..span.clone() }
        } else if near(a.x, a.y + a.h) {
            Span { start: span.end.clone(), ..span.clone() }
        } else {
            self.selected = None;
            self.panel = Panel::None;
            return Ok(Outcome::Redraw);
        };
        let Some(word) = self.book.word(self.page, to.0, to.1)? else {
            return Ok(Outcome::Nothing);
        };
        let highlight = selected.highlight;
        let span = self.book.join(&fixed, &word)?;
        // Dragging the end of a highlight changes the highlight.
        if let Some(highlight) = highlight.and_then(|index| self.state.highlights.get_mut(index)) {
            highlight.start.clone_from(&span.start);
            highlight.end.clone_from(&span.end);
            highlight.text.clone_from(&span.text);
            self.changed = true;
            self.marks = None;
        }
        self.selected = Some(Selected { first: span.clone(), span, highlight });
        self.look_up()?;
        Ok(Outcome::Redraw)
    }

    pub(super) fn selected_words(&self) -> Option<String> {
        self.selected.as_ref().map(|selected| selected.span.text.clone())
    }

    pub(super) fn several_selected(&self) -> bool {
        self.selected.as_ref().is_some_and(|selected| selected.span != selected.first)
    }

    /// Opens a highlight that was tapped.
    pub(super) fn touch_mark(&mut self, x: f32, y: f32) -> Result<bool> {
        let hit = self.page_marks()?.highlights.iter().find(|(_, areas)| {
            areas.iter().any(|a| x >= a.x - 6.0 && x <= a.x + a.w + 6.0 && y >= a.y && y <= a.y + a.h)
        });
        let Some(index) = hit.map(|(index, _)| *index) else {
            return Ok(false);
        };
        let highlight = &self.state.highlights[index];
        let span = Span { start: highlight.start.clone(), end: highlight.end.clone(), text: highlight.text.clone() };
        self.selected = Some(Selected { first: span.clone(), span, highlight: Some(index) });
        self.card = None;
        self.panel = Panel::Selected;
        Ok(true)
    }

    fn page_marks(&mut self) -> Result<&Marks> {
        let shown = self.settings.marks();
        if self.marks.as_ref().is_none_or(|marks| marks.shown != shown) {
            let mut marks = Marks { shown, ..Marks::default() };
            for (index, highlight) in self.state.highlights.iter().enumerate().filter(|_| shown) {
                // One that no longer fits the book, after the file was replaced, is left out.
                let areas = self.book.areas(self.page, &highlight.start, &highlight.end).unwrap_or_default();
                if !areas.is_empty() {
                    marks.highlights.push((index, areas));
                }
            }
            if let Some((start, end)) = &self.found {
                marks.found = self.book.areas(self.page, start, end).unwrap_or_default();
            }
            marks.bookmark = self.state.bookmarks.iter().position(|mark| shown && self.book.is_on(self.page, &mark.place));
            self.marks = Some(marks);
        }
        Ok(self.marks.get_or_insert_default())
    }

    pub(super) fn draw_marks(&mut self, c: &mut Canvas) -> Result<()> {
        let s = c.scale();
        let on_page = |a: &Area, pad: f32| Rect::new(a.x / s - pad, a.y / s, a.w / s + 2.0 * pad, a.h / s);
        let right = c.width() - 40.0;
        let highlights: Vec<(bool, Vec<Area>)> = self
            .page_marks()?
            .highlights
            .iter()
            .map(|(index, areas)| (*index, areas.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(index, areas)| (!self.state.highlights[index].note.is_empty(), areas))
            .collect();
        for (noted, areas) in highlights {
            for area in &areas {
                let r = on_page(area, 2.0);
                c.shade(Rect::new(r.x, r.y + r.h * 0.1, r.w, r.h * 0.84), HIGHLIGHT);
            }
            if let (true, Some(last)) = (noted, areas.last()) {
                // In the margin, level with the end of the highlight.
                let y = (last.y + last.h / 2.0) / s;
                c.panel(Rect::new(right - 16.0, y - 16.0, 32.0, 28.0), 5.0, 3.0, BLACK, WHITE);
                for line in [-8.0, 0.0] {
                    c.fill(Rect::new(right - 9.0, y + line, 18.0, 3.0), BLACK);
                }
            }
        }
        let marks = self.page_marks()?;
        for area in &marks.found {
            c.invert(on_page(area, 3.0));
        }
        if marks.bookmark.is_some() && self.panel != Panel::Bookmarks && (!self.shown.cover || self.book.is_comic()) {
            icons::ribbon(c, c.width() - 77.0, 0.0, 44.0, 62.0, true);
        }
        Ok(())
    }

    pub(super) fn draw_selected(&mut self, c: &mut Canvas) -> Result<()> {
        let Some(selected) = &self.selected else {
            return Ok(());
        };
        let s = c.scale();
        let areas = self.book.areas(self.page, &selected.span.start, &selected.span.end)?;
        for a in &areas {
            c.fill(Rect::new(a.x / s, (a.y + a.h) / s - 7.0, a.w / s, 7.0), BLACK);
        }
        let (Some(first), Some(last)) = (areas.first(), areas.last()) else {
            return Ok(());
        };
        for (x, top, bottom, side) in [
            (first.x / s, first.y / s, (first.y + first.h) / s, -1.0),
            ((last.x + last.w) / s, last.y / s, (last.y + last.h) / s, 1.0),
        ] {
            c.fill(Rect::new(x - 3.0, top, 6.0, bottom - top + 20.0), BLACK);
            c.panel(Rect::new(if side < 0.0 { x - 35.0 } else { x - 3.0 }, bottom + 14.0, 38.0, 46.0), 8.0, 6.0, BLACK, WHITE);
        }

        let is_highlight = selected.highlight.is_some();
        let buttons = [
            if is_highlight { ("Delete", Action::Unhighlight) } else { ("Highlight", Action::Highlight) },
            ("Note", Action::Edit(Purpose::Note)),
            ("", Action::SearchSelected),
        ];
        let buttons = if self.settings.marks() { &buttons[..] } else { &buttons[2..] };
        let t = bold(42.0);
        let widths: Vec<f32> =
            buttons.iter().map(|(name, _)| if name.is_empty() { 150.0 } else { c.text_width(name, t) + 104.0 }).collect();
        let (width, height) = (widths.iter().sum::<f32>(), 136.0);
        let middle = (first.x + first.w / 2.0) / s;
        let x = (middle - 80.0).min(c.width() - 83.0 - width).max(83.0);
        // Above the words when it fits, and otherwise below the handles.
        let above = first.y / s - height - 22.0;
        let fits = above > 10.0;
        let y = if fits { above } else { (last.y + last.h) / s + 84.0 };
        c.fill(Rect::new(x, y, width, height), BLACK);
        c.fill(Rect::new(x + 3.0, y + 3.0, width - 6.0, height - 6.0), WHITE);
        let tip = middle.clamp(x + 40.0, x + width - 40.0);
        if fits {
            c.shape(&[(tip - 24.0, y + height - 3.0), (tip + 24.0, y + height - 3.0), (tip, y + height + 20.0)], WHITE);
            c.lines(&[(tip - 24.0, y + height - 2.0), (tip, y + height + 20.0), (tip + 24.0, y + height - 2.0)], 3.0, BLACK);
        }
        self.touch.push((Rect::new(x, y, width, height), Action::Nothing));
        let mut left = x;
        for ((name, action), wide) in buttons.iter().copied().zip(widths) {
            if left > x {
                c.fill(Rect::new(left, y + 4.0, 2.0, height - 8.0), GRAY);
            }
            if name.is_empty() {
                icons::search(c, left + wide / 2.0, y + height / 2.0, 60.0);
            } else {
                c.text(left + wide / 2.0, y + 83.0, name, t, Align::Center);
            }
            self.touch.push((Rect::new(left, y, wide, height), action));
            left += wide;
        }
        self.draw_card_by(c, first, last, Rect::new(x, y, width, height));
        Ok(())
    }

    /// Keeps the selection as a highlight. Returns its number.
    fn keep_highlight(&mut self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        if selected.highlight.is_some() {
            return selected.highlight;
        }
        // Highlights that share words become one, with all their notes.
        let mut span = selected.span.clone();
        let mut notes = Vec::new();
        for old in std::mem::take(&mut self.state.highlights) {
            let shares = self.book.overlap((&span.start, &span.end), (&old.start, &old.end)).unwrap_or(false);
            let other = Span { start: old.start.clone(), end: old.end.clone(), text: String::new() };
            match self.book.join(&span, &other) {
                Ok(both) if shares => {
                    span = both;
                    notes.extend((!old.note.is_empty()).then_some(old.note));
                }
                _ => self.state.highlights.push(old),
            }
        }
        let Span { start, end, text } = span;
        self.state.highlights.push(Highlight { start, end, text, note: notes.join(" "), at: super::trail::now() });
        self.changed = true;
        self.marks = None;
        Some(self.state.highlights.len() - 1)
    }

    pub(super) fn highlight(&mut self) {
        self.keep_highlight();
        self.selected = None;
        self.panel = Panel::None;
    }

    pub(super) fn unhighlight(&mut self) {
        if let Some(index) = self.selected.take().and_then(|selected| selected.highlight) {
            self.state.highlights.remove(index);
            self.changed = true;
            self.marks = None;
        }
        self.panel = Panel::None;
    }

    pub(super) fn selected_note(&self) -> String {
        let index = self.selected.as_ref().and_then(|selected| selected.highlight);
        index.and_then(|index| self.state.highlights.get(index)).map_or(String::new(), |highlight| highlight.note.clone())
    }

    pub(super) fn save_note(&mut self, text: String) {
        if let Some(index) = self.keep_highlight() {
            let note = &mut self.state.highlights[index].note;
            // A new note on words that already had one is added to it.
            let is_new = self.selected.as_ref().is_some_and(|selected| selected.highlight.is_none());
            *note = if is_new && !note.is_empty() { format!("{note} {text}") } else { text };
        }
        self.selected = None;
        self.panel = Panel::None;
    }

    pub(super) fn search_selected(&mut self) {
        if let Some(selected) = self.selected.take() {
            self.query = selected.span.text.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            self.start_search();
        }
    }

    pub(super) fn toggle_bookmark(&mut self) -> Result<()> {
        if let Some(index) = self.page_marks()?.bookmark {
            self.state.bookmarks.remove(index);
        } else {
            let text: String = self.book.text(self.page)?.split_whitespace().take(12).collect::<Vec<_>>().join(" ");
            self.state.bookmarks.push(Bookmark { place: self.book.place(self.page)?, text, at: super::trail::now() });
        }
        self.changed = true;
        self.marks = None;
        Ok(())
    }

    /// The pop-up under the ribbon: this page, then the other bookmarks.
    pub(super) fn draw_bookmarks(&mut self, c: &mut Canvas) {
        let w = c.width();
        let on_this_page = self.page_marks().ok().and_then(|marks| marks.bookmark);
        icons::ribbon(c, w - 77.0, 0.0, 62.0, 72.0, on_this_page.is_some());
        let mut others: Vec<(usize, usize)> = self
            .state
            .bookmarks
            .iter()
            .enumerate()
            .filter(|(index, _)| Some(*index) != on_this_page)
            .filter_map(|(index, mark)| Some((self.book.page_now(&mark.place)?, index)))
            .collect();
        others.sort_unstable();
        let (row, most) = (136.0, 8);
        // Those nearest to this page, when there are more than fit.
        let near = others.partition_point(|(page, _)| *page < self.page).saturating_sub(most / 2);
        let first = near.min(others.len().saturating_sub(most));
        let shown = &others[first..others.len().min(first + most)];

        let r = Rect::new(w - 441.0, 126.0, 423.0, row * (1 + shown.len()) as f32);
        c.panel(r, 6.0, 5.0, BLACK, WHITE);
        let tip = w - 77.0;
        c.shape(&[(tip - 26.0, r.y + 5.0), (tip, r.y - 22.0), (tip + 26.0, r.y + 5.0)], WHITE);
        c.lines(&[(tip - 26.0, r.y + 3.0), (tip, r.y - 22.0), (tip + 26.0, r.y + 3.0)], 5.0, BLACK);
        self.touch.push((r, Action::Nothing));
        let pages: Vec<(usize, Action)> = std::iter::once((self.page, Action::Bookmark))
            .chain(shown.iter().map(|(page, index)| (*page, Action::GoToBookmark(*index))))
            .collect();
        for (n, (page, action)) in pages.into_iter().enumerate() {
            let y = r.y + n as f32 * row;
            if n > 0 {
                c.fill(Rect::new(r.x + 5.0, y, r.w - 10.0, 2.0), GRAY);
            }
            c.text(r.x + 52.0, y + 63.0, &format!("Page {}", self.book.number(page)), plain(38.0), Align::Left);
            let chapter = self.chapter(page).map_or("", |index| self.chapters[index].title.as_str()).to_string();
            let chapter = c.fit(&chapter, plain(25.0), if n == 0 { 250.0 } else { 340.0 });
            c.text(r.x + 52.0, y + 98.0, &chapter, plain(25.0), Align::Left);
            if n == 0 {
                icons::add(c, r.x + r.w - 79.0, y + row / 2.0, on_this_page.is_none());
            }
            self.touch.push((Rect::new(r.x, y, r.w, row), action));
        }
        self.touch.push((Rect::new(w - 170.0, 0.0, 170.0, 104.0), Action::Bookmark));
    }

    pub(super) fn draw_notes(&mut self, c: &mut Canvas, top: usize) {
        let frame = self.draw_go_to(c, false);
        let mut order: Vec<(usize, usize)> = (0..self.state.highlights.len())
            .filter_map(|index| Some((self.book.page_now(&self.state.highlights[index].start)?, index)))
            .collect();
        order.sort_unstable();
        let foot = if order.is_empty() { 0.0 } else { 100.0 };
        let list = Rect::new(frame.x, 285.0, frame.w, frame.y + frame.h - 5.0 - 285.0 - foot);
        if order.is_empty() {
            let t = Type { italic: true, ..plain(36.0) };
            c.text(c.width() / 2.0, list.y + 190.0, "You do not have any notes or highlights.", t, Align::Center);
            return;
        }
        let y = list.y + list.h;
        c.fill(Rect::new(frame.x + 5.0, y, frame.w - 10.0, 3.0), BLACK);
        let wide = c.text(frame.x + frame.w - 54.0, y + 64.0, "EXPORT", bold(34.0), Align::Right);
        self.touch.push((Rect::new(frame.x + frame.w - wide - 110.0, y, wide + 110.0, foot), Action::Export));
        let rows = (list.h / NOTE_ROW) as usize;
        let top = self.begin_list(top, rows, order.len());
        self.panel = Panel::Notes { top };
        let family = self.settings.look.family.clone();
        let (left, width) = (frame.x + 54.0, frame.w - 160.0);
        for (row, (page, index)) in order.iter().skip(top).take(rows).enumerate() {
            let y = list.y + row as f32 * NOTE_ROW;
            let highlight = self.state.highlights[*index].clone();
            c.text(left, y + 48.0, &format!("Page {}", self.book.number(*page)), Type { gray: 90, ..plain(29.0) }, Align::Left);
            let lines = if highlight.note.is_empty() { 3 } else { 2 };
            let t = Type { family: Some(&family), ..plain(34.0) };
            let (used, _) = c.paragraph(left, y + 94.0, width, 46.0, lines, &highlight.text, t, None);
            if !highlight.note.is_empty() {
                let note = c.fit(&format!("Note: {}", highlight.note), bold(31.0), width);
                c.text(left, y + 98.0 + used as f32 * 46.0, &note, bold(31.0), Align::Left);
            }
            c.fill(Rect::new(frame.x + 37.0, y + NOTE_ROW - 2.0, frame.w - 100.0, 2.0), GRAY);
            self.touch.push((Rect::new(frame.x, y, frame.w - 70.0, NOTE_ROW), Action::GoToHighlight(*index)));
        }
        self.scroll_bar(c, frame.x + frame.w - 34.0, list.y, list.h, top);
    }

    /// Highlights, notes and bookmarks, for keeping elsewhere.
    pub fn notes_as_markdown(&self) -> String {
        let title = if self.info.title.is_empty() { "Untitled" } else { &self.info.title };
        let mut out = format!("# {title}\n");
        if !self.info.author.is_empty() {
            out += &format!("\n{}\n", self.info.author);
        }
        let mut marks: Vec<(usize, String)> = Vec::new();
        for highlight in &self.state.highlights {
            let page = self.book.page_now(&highlight.start).unwrap_or(0);
            let mut text = format!("> {}\n", highlight.text);
            if !highlight.note.is_empty() {
                text += &format!("\n{}\n", highlight.note);
            }
            marks.push((page, text));
        }
        for bookmark in &self.state.bookmarks {
            marks.push((self.book.page_now(&bookmark.place).unwrap_or(0), format!("Bookmark: {}…\n", bookmark.text)));
        }
        marks.sort_by_key(|(page, _)| *page);
        let mut chapter = None;
        for (page, text) in marks {
            let now = self.chapter(page);
            if now != chapter {
                chapter = now;
                if let Some(chapter) = now {
                    out += &format!("\n## {}\n", self.chapters[chapter].title);
                }
            }
            out += &format!("\n**Page {}**\n\n{text}", self.book.number(page));
        }
        out
    }

    pub(super) fn draw_edit(&mut self, c: &mut Canvas) {
        let Some(edit) = self.edit.clone() else {
            return;
        };
        let (w, h) = (c.width(), c.height());
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Nothing));
        let title = match edit.purpose {
            Purpose::Note => "Note",
            Purpose::NewTheme => "Save Current Settings",
            Purpose::RenameTheme(_) => "Rename Theme",
            Purpose::Page => "Jump To Page",
        };
        let is_note = edit.purpose == Purpose::Note;
        let bottom = h - keyboard::HEIGHT - 40.0;
        let r = Rect::new(83.0, if is_note { 80.0 } else { bottom - 400.0 }, w - 166.0, if is_note { bottom - 80.0 } else { 400.0 });
        c.panel(r, 10.0, 5.0, BLACK, WHITE);
        c.text(r.x + 40.0, r.y + 78.0, title, bold(42.0), Align::Left);
        c.fill(Rect::new(r.x, r.y + 112.0, r.w, 3.0), BLACK);
        let family = self.settings.look.family.clone();
        let mut y = r.y + 180.0;
        if let (true, Some(selected)) = (is_note, &self.selected) {
            let t = Type { family: Some(&family), gray: 90, ..plain(33.0) };
            let (used, _) = c.paragraph(r.x + 40.0, y, r.w - 80.0, 45.0, 2, &selected.span.text, t, None);
            y += used as f32 * 45.0 + 30.0;
        }
        let hint = match edit.purpose {
            Purpose::Page => format!("1 to {}", self.book.numbers()),
            Purpose::NewTheme => "Name".into(),
            _ => String::new(),
        };
        let (lines, end) = if edit.text.is_empty() {
            c.text(r.x + 48.0, y, &hint, Type { gray: GRAY, ..plain(38.0) }, Align::Left);
            (1, 0.0)
        } else {
            // Shows the end of a long note, where the typing is.
            c.paragraph(r.x + 40.0, y, r.w - 80.0, 52.0, if is_note { 12 } else { 1 }, &edit.text, plain(38.0), None)
        };
        // Spaces at the end are not measured.
        let spaces = edit.text.len() - edit.text.trim_end_matches(' ').len();
        let x = r.x + 42.0 + end + spaces as f32 * 9.0;
        c.fill(Rect::new(x, y - 34.0 + (lines.max(1) - 1) as f32 * 52.0, 3.0, 44.0), BLACK);

        let y = r.y + r.h - 44.0;
        let mut right = r.x + r.w - 50.0;
        for (name, action) in [("SAVE", Action::Save), ("CANCEL", Action::Cancel)] {
            let name = if edit.purpose == Purpose::Page && name == "SAVE" { "GO" } else { name };
            let wide = c.text(right, y, name, bold(36.0), Align::Right);
            self.touch.push((Rect::new(right - wide - 40.0, y - 70.0, wide + 80.0, 114.0), action));
            right -= wide + 90.0;
        }
        self.draw_keyboard(c);
    }

    pub(super) fn draw_keyboard(&mut self, c: &mut Canvas) {
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(area, key)| (area, Action::Key(key))));
    }
}
