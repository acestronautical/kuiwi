//! Searching inside a book.

use anyhow::Result;

use super::{Action, Panel, Reader};
use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::icons;

const ROW: f32 = 265.0;

impl Reader {
    pub(super) fn start_search(&mut self) {
        self.hits.clear();
        self.searching = !self.query.trim().is_empty();
        self.panel = Panel::Search { top: 0, typing: !self.searching };
    }

    pub(super) fn run_search(&mut self) -> Result<()> {
        self.hits = self.book.search(&self.query)?;
        // Searching lays out the whole book, so page numbers may have moved.
        if let Some(page) = self.state.place.as_ref().and_then(|place| self.book.page_now(place)) {
            self.page = page;
        }
        self.chapters = self.book.chapters();
        self.forget_drawn();
        Ok(())
    }

    pub(super) fn draw_search(&mut self, c: &mut Canvas, top: usize, typing: bool) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Nothing));
        let field = Rect::new(37.0, 109.0, w - 160.0, 98.0);
        c.panel(field, 49.0, if typing { 5.0 } else { 2.0 }, BLACK, WHITE);
        icons::search(c, 113.0, 158.0, 40.0);
        let empty = self.query.is_empty();
        let shown = if empty { "Search this book".to_string() } else { c.fit(&self.query.clone(), plain(36.0), field.w - 190.0) };
        let t = if empty { Type { gray: GRAY, ..plain(36.0) } } else { plain(36.0) };
        let width = c.text(162.0, 171.0, &shown, t, Align::Left);
        if typing {
            c.fill(Rect::new(162.0 + if empty { -3.0 } else { width + 3.0 }, 136.0, 3.0, 44.0), BLACK);
        }
        self.touch.push((field, Action::Open(Panel::Search { top: 0, typing: true })));
        icons::close(c, w - 58.0, 158.0);
        self.touch.push((Rect::new(w - 120.0, 90.0, 120.0, 130.0), Action::Open(Panel::None)));
        c.fill(Rect::new(0.0, 230.0, w, 2.0), GRAY);
        if typing {
            self.draw_keyboard(c);
            return;
        }
        if self.searching || self.hits.is_empty() {
            let says = if self.searching { "Searching…".to_string() } else { format!("Nothing found for “{}”.", self.query) };
            c.text(w / 2.0, 420.0, &says, plain(38.0), Align::Center);
            return;
        }

        let list = Rect::new(0.0, 232.0, w, h - 232.0 - 90.0);
        let rows = (list.h / ROW) as usize;
        let top = self.begin_list(top, rows, self.hits.len());
        self.panel = Panel::Search { top, typing: false };
        let family = self.settings.look.family.clone();
        let last = (top + rows).min(self.hits.len());
        for (row, index) in (top..last).enumerate() {
            let y = list.y + row as f32 * ROW;
            let hit = self.hits[index].clone();
            c.text(56.0, y + 52.0, &format!("Page {}", hit.page), Type { gray: 90, ..plain(29.0) }, Align::Left);
            let mark = hit.before.len()..hit.before.len() + hit.found.len();
            let text = format!("{}{}{}", hit.before, hit.found, hit.after);
            let t = Type { family: Some(&family), ..plain(35.0) };
            c.paragraph(56.0, y + 104.0, w - 170.0, 49.0, 3, &text, t, Some(mark));
            c.fill(Rect::new(56.0, y + ROW - 2.0, w - 170.0, 2.0), LIGHT);
            self.touch.push((Rect::new(0.0, y, w - 90.0, ROW), Action::GoToHit(index)));
        }
        let says = format!("Results {}–{last} of {}", top + 1, self.hits.len());
        c.text(56.0, h - 34.0, &says, bold(29.0), Align::Left);
        self.scroll_bar(c, w - 50.0, list.y + 20.0, list.h - 30.0, top);
    }
}
