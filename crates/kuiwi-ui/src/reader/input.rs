//! Reader gestures, menu actions and text input.

use std::time::{Duration, Instant};

use anyhow::Result;
use kuiwi_book::{BOLD_STEPS, DARK_STEPS, FONT_SIZES};

use super::{Action, Edit, Panel, Purpose, Reader, Tab};
use crate::canvas::Canvas;
use crate::keyboard::{Key, Keyboard};
use crate::state::Theme;
use crate::widgets::{List, Scroll};
use crate::{Input, Outcome, Way};

impl Reader {
    pub fn input(&mut self, canvas: &Canvas, input: Input) -> Result<Outcome> {
        let s = canvas.scale();
        self.sliding = matches!(input, Input::Move { .. });
        match input {
            Input::Move { from, to } => self.slide((from.0 / s, from.1 / s), (to.0 / s, to.1 / s)),
            Input::Forward | Input::Back => self.scroll(input == Input::Forward),
            Input::Scroll(forward) if matches!(self.panel, Panel::Selected | Panel::Note) && self.card.is_some() => {
                Ok(self.scroll_card(Scroll::Page(forward), 0.0))
            }
            Input::Scroll(forward) if self.panel == Panel::About => {
                Ok(if self.about.scroll(Scroll::Page(forward), 0.0) { Outcome::Redraw } else { Outcome::Nothing })
            }
            Input::Scroll(forward) => self.scroll(forward),
            Input::Power => Ok(Outcome::Nothing),
            Input::Tap { x, y } => self.tap(x / s, y / s, canvas),
            Input::Swipe { way, from, to } => self.swipe(way, (from.0 / s, from.1 / s), (to.0 / s, to.1 / s), s),
            Input::Hold { x, y } => self.hold(x, y),
            Input::Drag { x, y } if self.holding => self.stretch(x, y),
            Input::Drag { .. } => Ok(Outcome::Nothing),
            Input::Drop => {
                if std::mem::take(&mut self.holding) && self.settings.marks() && !self.settings.annotation_menu && self.several_selected() {
                    self.highlight();
                    return Ok(Outcome::Redraw);
                }
                if self.panel == Panel::Selected && self.card.is_none() {
                    self.look_up()?;
                    return Ok(Outcome::Redraw);
                }
                Ok(Outcome::Nothing)
            }
            Input::Pinch { from, to, by } => self.pinch(from, to, by),
            Input::Key(key) if self.typing() => self.act(Action::Key(key), 0.0, 0.0),
            Input::Key(_) => Ok(Outcome::Nothing),
        }
    }

    fn typing(&self) -> bool {
        matches!(self.panel, Panel::Edit | Panel::Search { typing: true, .. })
    }

    /// Moves through whatever is open: a list, the grid, or the book.
    fn scroll(&mut self, forward: bool) -> Result<Outcome> {
        let (rows, total) = self.rows;
        // One row stays in sight.
        let step = rows.saturating_sub(1).max(1);
        let along = |top: usize| if forward { (top + step).min(total.saturating_sub(rows)) } else { top.saturating_sub(step) };
        let panel = match self.panel {
            Panel::Contents { top } => Panel::Contents { top: along(top) },
            Panel::Notes { top } => Panel::Notes { top: along(top) },
            Panel::Trail { top } => Panel::Trail { top: along(top) },
            Panel::Fonts { top } => Panel::Fonts { top: along(top) },
            Panel::ManageThemes { top } => Panel::ManageThemes { top: along(top) },
            Panel::Search { top, typing: false, only } => Panel::Search { top: along(top), typing: false, only },
            Panel::Grid { top } if forward => {
                Panel::Grid { top: if top + 9 <= self.book.pages() { top + 9 } else { top } }
            }
            Panel::Grid { top } => Panel::Grid { top: top.saturating_sub(9).max(1) },
            Panel::Flip { page } if forward => Panel::Flip { page: (page + 1).min(self.book.pages()) },
            Panel::Flip { page } => Panel::Flip { page: page.saturating_sub(1).max(1) },
            Panel::Edit | Panel::Search { .. } => return Ok(Outcome::Nothing),
            Panel::None => return self.turn(forward),
            _ => {
                self.panel = Panel::None;
                self.selected = None;
                let turned = self.turn(forward)?;
                return Ok(if turned == Outcome::Library { turned } else { Outcome::Redraw });
            }
        };
        let moved = panel != self.panel;
        self.panel = panel;
        Ok(if moved { Outcome::Redraw } else { Outcome::Nothing })
    }

    fn tap(&mut self, x: f32, y: f32, canvas: &Canvas) -> Result<Outcome> {
        let hit = self.touch.iter().rev().find(|(area, _)| area.contains(x, y)).map(|(_, action)| *action);
        if let Some(action) = hit {
            return self.act(action, x, y);
        }
        if self.panel != Panel::None {
            self.panel = Panel::None;
            self.selected = None;
            return Ok(Outcome::Redraw);
        }
        if self.settings.marks() && x > canvas.width() - 170.0 && y < 130.0 {
            return self.act(Action::Open(Panel::Bookmarks), x, y);
        }
        if y < canvas.height() * 0.12 {
            return self.act(Action::Open(Panel::Menu), x, y);
        }
        let s = canvas.scale();
        if self.touch_mark(x * s, y * s)? {
            return Ok(Outcome::Redraw);
        }
        if let Some(link) = self.book.link(self.page, x * s, y * s)? {
            match &link.note {
                Some(note) => self.show_note(&link.text, note, link.page),
                None => self.jump(link.page)?,
            }
            return Ok(Outcome::Redraw);
        }
        // The larger part of the screen goes on, and is where the next page is.
        let w = canvas.width();
        self.turn(if self.is_backwards() { x < w * 0.75 } else { x > w * 0.25 })
    }

    /// Whether the pages go from right to left, as in manga.
    pub(super) fn is_backwards(&self) -> bool {
        self.book.is_fixed() && self.state.backwards.unwrap_or_else(|| self.book.is_backwards())
    }

    fn slide(&mut self, from: (f32, f32), to: (f32, f32)) -> Result<Outcome> {
        let before = self.panel;
        match crate::widgets::hit(&self.touch, from.0, from.1) {
            Some(action @ (Action::Slide(..) | Action::Scroll(..))) => self.act(action, to.0, to.1)?,
            _ => return Ok(Outcome::Nothing),
        };
        Ok(if self.panel == before { Outcome::Nothing } else { Outcome::Redraw })
    }

    fn swipe(&mut self, way: Way, from: (f32, f32), to: (f32, f32), s: f32) -> Result<Outcome> {
        let start = self.touch.iter().rev().find(|(area, _)| area.contains(from.0, from.1)).map(|(_, action)| *action);
        if let Some(action @ (Action::Slide(..) | Action::Scroll(..))) = start {
            return self.act(action, to.0, to.1);
        }
        let up = matches!(way, Way::Up | Way::Left);
        match start {
            Some(Action::Card) => return Ok(self.scroll_card(Scroll::Page(up), 0.0)),
            Some(Action::ScrollCard(scroll)) => return Ok(self.scroll_card(scroll, to.1)),
            Some(Action::ScrollAbout(_)) if self.about.scroll(Scroll::Page(up), 0.0) => return Ok(Outcome::Redraw),
            _ => {}
        }
        if self.panel == Panel::Selected {
            return self.drag_handle((from.0 * s, from.1 * s), (to.0 * s, to.1 * s));
        }
        match (self.panel, way) {
            (Panel::None | Panel::Menu, Way::Down) if from.1 < 200.0 => Ok(Outcome::Quick),
            (Panel::None, _) if self.closer && self.book.pan(self.page, (from.0 - to.0) * s, (from.1 - to.1) * s) => self.show_closer(),
            (Panel::None, Way::Up | Way::Down) => Ok(Outcome::Nothing),
            (Panel::None, Way::Left | Way::Right) => self.scroll((way == Way::Left) != self.is_backwards()),
            (Panel::Flip { .. } | Panel::Grid { .. }, _) => self.scroll(matches!(way, Way::Left | Way::Up)),
            (Panel::Fonts { .. } | Panel::Contents { .. } | Panel::Notes { .. } | Panel::Trail { .. } | Panel::Search { .. } | Panel::ManageThemes { .. }, Way::Up | Way::Down) => {
                self.scroll(way == Way::Up)
            }
            (Panel::Note | Panel::About | Panel::Aa(_) | Panel::Progress | Panel::Menu, Way::Down) => {
                self.panel = Panel::None;
                Ok(Outcome::Redraw)
            }
            _ => Ok(Outcome::Nothing),
        }
    }

    pub(super) fn act(&mut self, action: Action, x: f32, y: f32) -> Result<Outcome> {
        let mut look = self.settings.look.clone();
        match action {
            Action::Nothing => return Ok(Outcome::Nothing),
            Action::Library => return Ok(Outcome::Library),
            Action::Quick => return Ok(Outcome::Quick),
            Action::Settings => {
                self.panel = Panel::None;
                return Ok(Outcome::Settings);
            }
            Action::Tracks => {
                const QUICK: Duration = Duration::from_millis(900);
                let (count, last) = self.tapped;
                self.tapped = (if last.elapsed() < QUICK { count + 1 } else { 1 }, Instant::now());
                if self.tapped.0 < 3 {
                    return Ok(Outcome::Nothing);
                }
                self.tapped.0 = 0;
                self.panel = Panel::None;
                return Ok(Outcome::Peek);
            }
            Action::Burrow => {
                self.changed = true;
                self.panel = Panel::None;
                return Ok(Outcome::Burrow);
            }
            Action::TouchOff => {
                self.panel = Panel::None;
                return Ok(Outcome::TouchOff);
            }
            Action::Export => return Ok(Outcome::Export),
            Action::Hyphenate => look.hyphenate = !look.hyphenate,
            Action::Card => return Ok(Outcome::Nothing),
            Action::ScrollCard(scroll) => return Ok(self.scroll_card(scroll, y)),
            Action::ChooseDictionary => self.choose_dictionary(),
            Action::UseDictionary(index) => self.use_dictionary(index)?,
            Action::ScrollAbout(scroll) => {
                return Ok(if self.about.scroll(scroll, y) { Outcome::Redraw } else { Outcome::Nothing });
            }
            Action::Open(panel) => self.open(panel),
            Action::GoTo(page) => self.jump(page)?,
            Action::GoToHit(index) => {
                if let Some(hit) = self.hits.get(index).cloned() {
                    self.jump(self.book.hit_page(&hit))?;
                    self.found = Some((hit.start, hit.end));
                }
            }
            Action::GoToHighlight(index) => {
                if let Some(highlight) = self.state.highlights.get(index) {
                    let page = self.book.page_of(&highlight.start.clone())?;
                    self.jump(page)?;
                }
            }
            Action::GoToBookmark(index) => {
                if let Some(bookmark) = self.state.bookmarks.get(index) {
                    let page = self.book.page_of(&bookmark.place.clone())?;
                    self.jump(page)?;
                }
            }
            Action::GoBack => {
                if let Some(place) = self.came_from.take() {
                    let page = self.book.page_of(&place)?;
                    self.stop_here(true);
                    self.panel = Panel::None;
                    self.go_to(page)?;
                }
            }
            Action::FlipTo(page) => self.look_at(page),
            Action::Slide(start, length) => {
                let along = ((x - start) / length).clamp(0.0, 1.0);
                let page = 1 + (along * self.book.pages().saturating_sub(1) as f32).round() as usize;
                let mark = matches!(self.panel, Panel::Trail { .. }).then(|| self.mark_near(x, start, length)).flatten();
                self.look_at(mark.unwrap_or(page));
            }
            Action::Scroll(start, length) => self.scroll_to(((y - start) / length).clamp(0.0, 1.0)),
            Action::Size(size) => look.size = size.clamp(1, FONT_SIZES.len()),
            Action::Bold(bold) => look.bold = bold.min(BOLD_STEPS),
            Action::Family(index) => {
                if let Some(family) = self.families.get(index) {
                    look.family.clone_from(&family.name);
                    self.choose_font(true);
                }
            }
            Action::OwnFont => self.choose_font(false),
            Action::Theme(index) => {
                if let Some(theme) = self.settings.themes.get(index) {
                    theme.apply(&mut look);
                }
                if look.family != self.settings.look.family {
                    self.choose_font(true);
                }
            }
            Action::ShowTheme(index) => {
                if let Some(theme) = self.settings.themes.get_mut(index) {
                    theme.shown = !theme.shown;
                    self.changed = true;
                }
            }
            Action::DeleteTheme(index) => {
                if self.settings.themes.get(index).is_some_and(|theme| theme.own) {
                    self.settings.themes.remove(index);
                    self.changed = true;
                }
            }
            Action::Margins(margins) => look.margins = margins,
            Action::Spacing(spacing) => look.spacing = spacing,
            Action::Justify(justify) => look.justify = justify,
            Action::Progress(progress) => {
                self.settings.progress = progress;
                self.changed = true;
            }
            Action::Clock => {
                self.settings.clock = !self.settings.clock;
                self.changed = true;
            }
            Action::AboutFirst => {
                self.settings.about = !self.settings.about;
                self.changed = true;
            }
            Action::AnnotationMenu => {
                self.settings.annotation_menu = !self.settings.annotation_menu;
                self.changed = true;
            }
            Action::Landscape(landscape) => {
                if landscape != self.settings.landscape {
                    self.settings.landscape = landscape;
                    self.restyle(look.clone())?;
                }
            }
            Action::Trim => look.trim = !look.trim,
            Action::Columns => self.state.columns = !self.state.columns,
            Action::Dark(dark) => look.dark = dark.min(DARK_STEPS),
            Action::Backwards => {
                self.state.backwards = Some(!self.is_backwards());
                self.changed = true;
            }
            Action::Recent(index) => {
                if let Some(search) = self.settings.searches.get(index) {
                    self.query.clone_from(search);
                    self.start_search();
                }
            }
            Action::ForgetSearches => {
                self.settings.searches.clear();
                self.changed = true;
            }
            Action::Bookmark => self.toggle_bookmark()?,
            Action::Highlight => self.highlight(),
            Action::Unhighlight => self.unhighlight(),
            Action::SearchSelected => self.search_selected(),
            Action::Edit(purpose) => self.start_edit(purpose),
            Action::Save => self.finish_edit()?,
            Action::Cancel => {
                self.edit = None;
                self.selected = None;
                self.panel = Panel::None;
            }
            Action::Key(key) => self.press(key)?,
        }
        if look != self.settings.look || self.state.replaced_fonts != self.book.style().replaced || self.state.columns != self.book.style().columns {
            self.restyle(look)?;
        }
        Ok(Outcome::Redraw)
    }

    pub(super) fn open(&mut self, panel: Panel) {
        if matches!(panel, Panel::Search { typing: true, .. }) {
            self.keyboard = Keyboard::default();
        }
        if panel == Panel::None {
            self.selected = None;
        }
        self.about = List::default();
        self.panel = panel;
    }

    /// Moves page flip or the grid, whichever is open.
    fn look_at(&mut self, page: usize) {
        let page = page.clamp(1, self.book.pages().max(1));
        self.panel = if matches!(self.panel, Panel::Grid { .. }) { Panel::Grid { top: page } } else { Panel::Flip { page } };
    }

    fn scroll_to(&mut self, along: f32) {
        let (rows, total) = self.rows;
        let to = (along * total as f32 - rows as f32 / 2.0).max(0.0) as usize;
        let to = to.min(total.saturating_sub(rows));
        match &mut self.panel {
            Panel::Contents { top } | Panel::Notes { top } | Panel::Trail { top } | Panel::Fonts { top } | Panel::ManageThemes { top } | Panel::Search { top, .. } => *top = to,
            _ => {}
        }
    }

    fn start_edit(&mut self, purpose: Purpose) {
        let text = match purpose {
            Purpose::Note => self.selected_note(),
            Purpose::RenameTheme(index) => self.settings.themes.get(index).map_or(String::new(), |theme| theme.name.clone()),
            Purpose::NewTheme | Purpose::Page => String::new(),
        };
        self.keyboard = Keyboard { shift: text.is_empty() && purpose != Purpose::Page, signs: purpose == Purpose::Page };
        self.edit = Some(Edit { purpose, text });
        self.panel = Panel::Edit;
    }

    fn finish_edit(&mut self) -> Result<()> {
        let Some(Edit { purpose, text }) = self.edit.take() else {
            return Ok(());
        };
        let text = text.trim().to_string();
        self.changed = true;
        match purpose {
            Purpose::Note => self.save_note(text),
            Purpose::NewTheme => {
                let name = if text.is_empty() { "My theme".into() } else { text };
                // The newest first, as on a Kindle.
                self.settings.themes.insert(0, Theme::save(name, &self.settings.look));
                self.panel = Panel::Aa(Tab::Themes);
            }
            Purpose::RenameTheme(index) => {
                if let Some(theme) = self.settings.themes.get_mut(index)
                    && !text.is_empty()
                {
                    theme.name = text;
                }
                self.panel = Panel::ManageThemes { top: 0 };
            }
            Purpose::Page => match text.parse() {
                Ok(page) => self.jump(self.book.numbered(page))?,
                Err(_) => self.panel = Panel::Contents { top: 0 },
            },
        }
        Ok(())
    }

    fn press(&mut self, key: Key) -> Result<()> {
        if let Some(edit) = &mut self.edit {
            if self.keyboard.press(key, &mut edit.text) {
                self.finish_edit()?;
            }
        } else if self.keyboard.press(key, &mut self.query) {
            self.start_search();
        }
        Ok(())
    }
}
