//! Searching inside a book, and its notes.

use anyhow::Result;
use kuiwi_book::Search;

use super::{Action, Only, Panel, Reader};
use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::{Status, widgets};

const ROW: f32 = 265.0;

/// Where `query` is in `text`, whatever its capitals.
fn find(text: &str, query: &str) -> Option<std::ops::Range<usize>> {
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
    let length = query.chars().count();
    let query = query.to_lowercase();
    (0..ends.len().saturating_sub(length)).map(|n| ends[n]..ends[n + length]).find(|part| text[part.clone()].to_lowercase() == query)
}

impl Reader {
    pub(super) fn start_search(&mut self) {
        self.hits.clear();
        self.note_hits.clear();
        let query = self.query.trim();
        self.search = (!query.is_empty()).then(|| Search::new(query));
        self.panel = Panel::Search { top: 0, typing: self.search.is_none(), only: Only::All };
        if self.search.is_some() {
            self.note_hits = (0..self.state.highlights.len())
                .filter(|index| {
                    let highlight = &self.state.highlights[*index];
                    find(&highlight.text, query).is_some() || find(&highlight.note, query).is_some()
                })
                .collect();
            self.settings.remember_search(&self.query);
            self.changed = true;
        }
    }

    /// Whether a search is going on, which it only does while its results are on the screen.
    pub(super) fn is_searching(&self) -> bool {
        self.search.is_some() && matches!(self.panel, Panel::Search { typing: false, .. })
    }

    /// Searches a little further. Returns whether there is something new to show.
    pub(super) fn search_on(&mut self) -> Result<bool> {
        let Some(mut search) = self.search.take() else { return Ok(false) };
        let (before, tenths) = (self.hits.len(), (search.progress() * 10.0) as usize);
        let Some(hits) = self.book.search_on(&mut search)? else {
            self.forget_drawn();
            return Ok(true);
        };
        self.hits.extend(hits);
        let news = before == 0 && !self.hits.is_empty() || tenths != (search.progress() * 10.0) as usize;
        self.search = Some(search);
        Ok(news)
    }

    pub(super) fn draw_search(&mut self, c: &mut Canvas, status: &Status, top: usize, typing: bool, only: Only) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Nothing));
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        let (field, go, close) = widgets::search_field(c, &self.query, "Search this book and your notes", typing);
        self.touch.push((field, Action::Open(Panel::Search { top: 0, typing: true, only })));
        self.touch.push((close, Action::Open(Panel::None)));
        if typing {
            if !self.query.trim().is_empty() {
                self.touch.push((go, Action::Key(crate::Key::Enter)));
            } else if !self.settings.searches.is_empty() {
                let (forget, places) = widgets::recent_searches(c, &self.settings.searches);
                self.touch.push((forget, Action::ForgetSearches));
                self.touch.extend(places.into_iter().enumerate().map(|(n, place)| (place, Action::Recent(n))));
            }
            self.draw_keyboard(c);
            return;
        }
        let (notes, hits) = (self.note_hits.len(), self.hits.len());
        c.fill(Rect::new(0.0, 230.0, w, 2.0), GRAY);
        let mut x = 60.0;
        for (this, name) in [(Only::All, "ALL".to_string()), (Only::Notes, format!("NOTES ({notes})")), (Only::Book, format!("BOOK ({hits}{})", if hits >= Search::MOST { "+" } else { "" }))] {
            let on = this == only;
            let wide = c.text(x, 292.0, &name, if on { bold(33.0) } else { plain(33.0) }, Align::Left);
            if on {
                c.fill(Rect::new(x - 19.0, 325.0, wide + 38.0, 9.0), BLACK);
            }
            self.touch.push((Rect::new(x - 35.0, 232.0, wide + 70.0, 102.0), Action::Open(Panel::Search { top: 0, typing: false, only: this })));
            x += wide + 84.0;
        }
        c.fill(Rect::new(0.0, 334.0, w, 2.0), GRAY);

        // Notes first, as there are few of them.
        let mut found: Vec<Action> = Vec::new();
        if only != Only::Book {
            found.extend(self.note_hits.iter().map(|index| Action::GoToHighlight(*index)));
        }
        if only != Only::Notes {
            found.extend((0..hits).map(Action::GoToHit));
        }
        // All pages are counted first, as results say which page they are on.
        let counted = self.book.is_laid_out();
        let done = self.search.as_ref().map(|search| if counted { search.progress() } else { 0.0 });
        let done = done.map(|done| format!("Searching… {}%", (done * 10.0) as usize * 10));
        if found.is_empty() {
            let says = match done {
                Some(_) if !counted => format!("Counting pages first… {}%", self.tenths() * 10),
                Some(done) => done,
                None => format!("Nothing found for “{}”.", self.query),
            };
            c.text(w / 2.0, 520.0, &says, plain(38.0), Align::Center);
            return;
        }
        let list = Rect::new(0.0, 336.0, w, h - 336.0 - 90.0);
        let rows = (list.h / ROW).max(1.0) as usize;
        let top = self.begin_list(top, rows, found.len());
        self.panel = Panel::Search { top, typing: false, only };
        let family = self.settings.look.family.clone();
        let last = (top + rows).min(found.len());
        for (row, action) in found[top..last].iter().enumerate() {
            let y = list.y + row as f32 * ROW;
            let (page, kind, text, mark) = match action {
                Action::GoToHighlight(index) => {
                    let highlight = self.state.highlights[*index].clone();
                    let page = self.book.page_now(&highlight.start);
                    let in_text = find(&highlight.text, self.query.trim());
                    // The note, when that is where the words are.
                    if in_text.is_none() {
                        let mark = find(&highlight.note, self.query.trim());
                        (page, "Note", highlight.note, mark)
                    } else {
                        (page, "Highlight", highlight.text, in_text)
                    }
                }
                Action::GoToHit(index) => {
                    let hit = self.hits[*index].clone();
                    let mark = hit.before.len()..hit.before.len() + hit.found.len();
                    (Some(hit.page), "", format!("{}{}{}", hit.before, hit.found, hit.after), Some(mark))
                }
                _ => continue,
            };
            let place = page.map_or(String::new(), |page| format!("Page {page}"));
            let label = if kind.is_empty() { place } else { format!("{place}  |  {kind}") };
            c.text(56.0, y + 52.0, &label, Type { gray: 90, ..plain(29.0) }, Align::Left);
            c.paragraph(56.0, y + 104.0, w - 170.0, 49.0, 3, &text, Type { family: Some(&family), ..plain(35.0) }, mark);
            c.fill(Rect::new(56.0, y + ROW - 2.0, w - 170.0, 2.0), LIGHT);
            self.touch.push((Rect::new(0.0, y, w - 90.0, ROW), *action));
        }
        let says = format!("Results {}–{last} of {}", top + 1, found.len());
        c.text(56.0, h - 34.0, &says, bold(29.0), Align::Left);
        if let Some(done) = done {
            c.text(w - 90.0, h - 34.0, &done, plain(29.0), Align::Right);
        }
        self.scroll_bar(c, w - 50.0, list.y + 20.0, list.h - 30.0, top);
    }
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn finding_ignores_capitals() {
        assert_eq!(find("Où est Élise ?", "élise"), Some(8..14));
        assert_eq!(find("short", "much longer"), None);
    }
}
