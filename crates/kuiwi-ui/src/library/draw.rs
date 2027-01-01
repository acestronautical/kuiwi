//! Library layouts, sheets and touch targets.

use super::{Action, Library, Panel, SORTS, STAGES, folder, matches, stage};
use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::keyboard::Key;
use crate::state::{Settings, Shelf, Stage, View};
use crate::widgets::{self, List, Scroll, Sign};
use crate::{BookInfo, Status, Upload, icons};

impl Library {
    pub fn draw(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        self.touch.clear();
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        if self.panel == Panel::Search {
            self.draw_search(c, settings, status);
            return;
        }

        // Books first, so that whatever overlaps them hides them.
        self.arrange(&settings.shelf);
        let order = self.order(&settings.shelf);
        let area = Rect::new(0.0, if self.found { 247.0 } else { 320.0 }, w, 0.0);
        let area = Rect { h: h - 111.0 - area.y, ..area };
        self.tools = None;
        self.visible.clear();
        self.nearby.clear();
        if order.is_empty() {
            self.draw_empty(c, area);
        } else {
            match settings.shelf.view {
                View::Grid => self.draw_grid(c, &settings.shelf, &order, area),
                View::List if !self.found => self.draw_list(c, &settings.shelf, &order, area),
                View::List => self.draw_grid(c, &settings.shelf, &order, area),
                View::Compact => self.draw_compact(c, &settings.shelf, &order, area),
            }
        }
        self.draw_bottom(c);
        c.fill(Rect::new(0.0, 0.0, w, area.y), WHITE);

        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        if self.found {
            let (field, _, close) = widgets::search_field(c, &self.query, "Search", false);
            self.touch.push((field, Action::Show(Panel::Search)));
            self.touch.push((close, Action::LeaveSearch));
            c.fill(Rect::new(0.0, area.y - 4.0, w, 4.0), LIGHT);
        } else {
            self.draw_tools(c, &settings.shelf);
        }

        match self.panel {
            Panel::None | Panel::Search => {}
            Panel::Menu => {
                let mut items = vec![("Settings", Action::Settings), ("Web browser", Action::Web), ("Help", Action::Help)];
                items.retain(|(_, action)| *action != Action::Web || status.has_web || status.demo);
                let gray = items.iter().position(|(_, action)| *action == Action::Web && !status.has_web);
                if let Some(gray) = gray {
                    items[gray].1 = Action::Nothing;
                }
                let names: Vec<&str> = items.iter().map(|(name, _)| *name).collect();
                let (r, places) = widgets::menu_with_gray(c, w - 37.0, 222.0, &names, gray);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip(items.into_iter().map(|(_, action)| action)));
            }
            Panel::Sort => self.draw_sort(c, &settings.shelf),
            Panel::Filters => self.draw_filters(c, &settings.shelf),
            Panel::Book(index) => self.draw_book(c, settings, index),
            Panel::Formats(index) => self.draw_formats(c, index),
            Panel::DeleteFormat(index) => {
                let format = self.books[index].format();
                let text = "The book stays in the library in its other format, and so does your place. Highlights and notes made in \
                            this one are kept, but only show if you add it again.";
                let (r, places) = widgets::dialog(c, &format!("Delete the {format}?"), text, &["CANCEL", "DELETE"]);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip([Action::Show(Panel::None), Action::DeleteFormat(index)]));
            }
            Panel::Update => {
                if let Some(mut update) = self.update.take() {
                    update.draw(c, &self.books[update.index], self.cover(&self.books[update.index]));
                    self.update = Some(update);
                }
            }
            Panel::Delete(index) => {
                let title = self.books[index].title.clone();
                let files = match self.with_copies(index).len() {
                    1 => "the file".into(),
                    count => format!("all {count} files of this book"),
                };
                let text = format!("This deletes {files}. Your highlights and notes are kept.");
                let (r, places) = widgets::dialog(c, &format!("Delete {title}?"), &text, &["CANCEL", "DELETE"]);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().zip([Action::Show(Panel::None), Action::Delete(index)]));
            }
        }
    }

    /// Touches outside a window close it, and touches on its empty parts do nothing.
    fn cover_all(&mut self, c: &Canvas, window: Rect) {
        self.touch.push((Rect::new(0.0, 0.0, c.width(), c.height()), Action::Show(Panel::None)));
        self.touch.push((window, Action::Nothing));
    }

    /// With a sheet open, what opens the other one still does, unless the sheet is over it.
    fn keep_tool(&mut self, top: f32, other: Panel) {
        let Some((filters, sort)) = self.tools else { return };
        let place = if other == Panel::Filters { filters } else { sort };
        if place.y + place.h <= top {
            self.touch.push((place, Action::Show(other)));
        }
    }

    fn draw_tools(&mut self, c: &mut Canvas, shelf: &Shelf) {
        let w = c.width();
        let field = Rect::new(37.0, 109.0, w - 160.0, 99.0);
        c.panel(field, 49.0, 2.0, BLACK, WHITE);
        icons::search(c, 113.0, 158.0, 40.0);
        c.text(162.0, 171.0, "Search", bold(36.0), Align::Left);
        self.touch.push((field, Action::Show(Panel::Search)));
        icons::dots(c, w - 58.0, 158.0);
        self.touch.push((Rect::new(w - 120.0, 95.0, 120.0, 118.0), Action::Show(Panel::Menu)));

        let stages = STAGES.iter().filter(|(stage, _)| shelf.stages.contains(stage)).map(|(_, name)| *name);
        let only: Vec<&str> = stages.chain(shelf.types.iter().map(String::as_str)).collect();
        let by = SORTS.iter().find(|(sort, _)| *sort == shelf.sort).map_or("", |(_, name)| name);
        let (up, middle) = (self.list.top > 0 && self.list.top >= self.list.rows, w / 2.0);
        let bold = bold(29.0);
        let only = if up { c.fit(&only.join(", "), bold, middle - 260.0) } else { only.join(", ") };
        let (filters, sort) = match self.related {
            // The whole library, whatever the filters are.
            Some(_) => widgets::tools(c, "", "Related", true),
            None => widgets::tools(c, &only, by, shelf.descending),
        };
        self.tools = Some((filters, sort));
        self.touch.push((filters, Action::Show(Panel::Filters)));
        self.touch.push((sort, Action::Show(Panel::Sort)));
        if up {
            let wide = c.text(middle + 22.0, 277.0, "Back to top", bold, Align::Center);
            let x = middle - wide / 2.0 - 18.0;
            c.shape(&[(x - 16.0, 276.0), (x, 257.0), (x + 16.0, 276.0)], BLACK);
            self.touch.push((Rect::new(middle - wide / 2.0 - 60.0, 213.0, wide + 110.0, 105.0), Action::Top));
        }
    }

    fn draw_empty(&self, c: &mut Canvas, area: Rect) {
        let (first, second) = if self.found {
            (format!("Nothing found for “{}”.", self.query), "")
        } else if self.books.is_empty() {
            ("There are no books yet.".into(), "Connect to a computer to add some.")
        } else {
            ("No books match these filters.".into(), "")
        };
        let mut y = area.y + area.h * 0.35;
        if self.books.is_empty() && !self.found {
            y += 180.0;
            crate::kiwi::LOOKING.draw(c, area.w / 2.0, y - 110.0, 500.0);
        }
        c.text(area.w / 2.0, y, &first, plain(38.0), Align::Center);
        c.text(area.w / 2.0, y + 60.0, second, plain(29.0), Align::Center);
    }

    /// Covers are loaded as large as the grid shows them, wherever they are.
    fn fit_covers(&mut self, c: &Canvas, (wide, tall): (f32, f32)) {
        let size = ((wide * c.scale()) as u32, (tall * c.scale()) as u32);
        if size != self.cover_size {
            self.covers.clear();
            self.cover_size = size;
        }
    }

    fn draw_grid(&mut self, c: &mut Canvas, shelf: &Shelf, order: &[usize], area: Rect) {
        let (size, places) = widgets::grid(area, &mut self.list, order.len());
        self.fit_covers(c, size);
        self.nearby = widgets::nearby(&places, order.len()).map(|n| order[n]).collect();
        for (n, place) in places {
            let index = order[n];
            self.visible.push(index);
            let r = self.draw_cover(c, index, place);
            // There is no room for both.
            let badge = match self.room(shelf, index) {
                Some(room) => widgets::badge(c, r, &room, Sign::None),
                None => self.draw_badge(c, &self.books[index], r),
            };
            if let Some(number) = self.number(shelf, index) {
                widgets::badge(c, Rect { x: badge.x + badge.w - 4.0, ..r }, &number, Sign::None);
            }
            icons::dots_on_cover(c, r.x + r.w - 35.0, r.y + r.h - 35.0);
            self.touch.push((place, Action::Read(index)));
            self.touch.push((Rect::new(r.x + r.w - 80.0, r.y + r.h - 110.0, 95.0, 125.0), Action::Show(Panel::Book(index))));
            if self.is_opening(index) {
                c.fill(Rect::new(r.x, r.y + r.h - 66.0, r.w, 66.0), BLACK);
                c.text(r.x + r.w / 2.0, r.y + r.h - 23.0, "Opening", Type { gray: WHITE, ..plain(29.0) }, Align::Center);
            }
        }
        self.bar(c, area);
    }

    fn bar(&mut self, c: &mut Canvas, area: Rect) {
        let bar = self.list.bar(c, c.width() - 58.0, area.y + 40.0, area.h - 80.0);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
    }

    fn draw_cover(&self, c: &mut Canvas, index: usize, r: Rect) -> Rect {
        let book = &self.books[index];
        widgets::cover(c, book, self.cover(book), r)
    }

    /// How far a book has been read.
    fn draw_badge(&self, c: &mut Canvas, book: &BookInfo, r: Rect) -> Rect {
        if book.finished {
            widgets::badge(c, r, "Read", Sign::Tick)
        } else if book.is_new() {
            widgets::badge(c, r, "Unread", Sign::None)
        } else {
            widgets::badge(c, r, &format!("{}%", book.percent), Sign::Part(book.percent as f32 / 100.0))
        }
    }

    fn draw_list(&mut self, c: &mut Canvas, shelf: &Shelf, order: &[usize], area: Rect) {
        self.fit_covers(c, widgets::grid(area, &mut List::default(), 0).0);
        let places = widgets::rows(area, &mut self.list, order.len(), widgets::ROW);
        self.nearby = widgets::nearby(&places, order.len()).map(|n| order[n]).collect();
        for (n, r) in places {
            let index = order[n];
            self.visible.push(index);
            let book = self.books[index].clone();
            let cover = widgets::book_row(c, &book, self.cover(&book), r);
            if let Some(number) = self.number(shelf, index) {
                widgets::badge(c, cover, &number, Sign::None);
            }
            if self.is_opening(index) {
                c.text(208.0, r.y + 142.0, "Opening…", plain(29.0), Align::Left);
            } else {
                widgets::progress(c, 208.0, r.y + 108.0, &book);
            }
            if let Some(room) = self.room(shelf, index) {
                c.text(208.0, r.y + 200.0, &room, plain(29.0), Align::Left);
            }
            icons::dots(c, r.w - 51.0, r.y + 58.0);
            self.touch.push((r, Action::Read(index)));
            self.touch.push((Rect::new(r.w - 120.0, r.y, 140.0, 130.0), Action::Show(Panel::Book(index))));
        }
        self.bar(c, area);
    }

    fn draw_compact(&mut self, c: &mut Canvas, shelf: &Shelf, order: &[usize], area: Rect) {
        // For the one at the bottom.
        self.fit_covers(c, widgets::grid(area, &mut List::default(), 0).0);
        for (n, r) in widgets::rows(area, &mut self.list, order.len(), widgets::SLIM) {
            let index = order[n];
            let book = &self.books[index];
            let sign = if book.finished { Sign::Tick } else { Sign::Part(book.percent as f32 / 100.0) };
            let more = self.room(shelf, index).or_else(|| self.number(shelf, index)).unwrap_or_default();
            // A number says little without its series.
            let series = self.number(shelf, index).map_or("", |_| book.series.as_str());
            let below = match (self.is_opening(index), book.author.as_str()) {
                (true, _) => "Opening…".into(),
                (_, author) if author.is_empty() || series.is_empty() => format!("{author}{series}"),
                (_, author) => format!("{author}  |  {series}"),
            };
            widgets::slim_row(c, &book.title, &below, sign, &more, r.w - 95.0, r);
            icons::dots(c, r.w - 51.0, r.y + r.h / 2.0);
            self.touch.push((r, Action::Read(index)));
            self.touch.push((Rect::new(r.w - 90.0, r.y, 110.0, r.h), Action::Show(Panel::Book(index))));
        }
        self.bar(c, area);
    }

    /// Where a Kindle has Home and Library: the way back into the book being read.
    fn draw_bottom(&mut self, c: &mut Canvas) {
        let (w, h) = (c.width(), c.height());
        c.fill(Rect::new(0.0, h - 111.0, w, 111.0), WHITE);
        c.fill(Rect::new(0.0, h - 111.0, w, 5.0), BLACK);
        let Some(index) = self.current() else {
            let count = self.books.len() - self.hidden().len();
            let says = format!("{count} book{}", if count == 1 { "" } else { "s" });
            c.text(w / 2.0, h - 42.0, &says, plain(34.0), Align::Center);
            return;
        };
        self.visible.push(index);
        // The cover stands out over the line.
        c.fill(Rect::new(36.0, h - 158.0, 106.0, 158.0), WHITE);
        let r = self.draw_cover(c, index, Rect::new(42.0, h - 157.0, 94.0, 130.0));
        widgets::outline(c, r, BLACK);
        let book = self.books[index].clone();
        let more = if self.is_opening(index) {
            "Opening…".into()
        } else if book.finished {
            "Read".into()
        } else {
            format!("{}% read", book.percent)
        };
        let title = c.fit(&book.title, bold(34.0), w - 163.0 - 110.0);
        c.text(163.0, h - 60.0, &title, bold(34.0), Align::Left);
        c.text(163.0, h - 22.0, &more, plain(27.0), Align::Left);
        icons::chevron(c, w - 58.0, h - 54.0, 20.0);
        self.touch.push((Rect::new(0.0, h - 111.0, w, 111.0), Action::Read(index)));
        self.touch.push((Rect::new(30.0, h - 160.0, 118.0, 160.0), Action::Read(index)));
    }

    fn draw_sort(&mut self, c: &mut Canvas, shelf: &Shelf) {
        let w = c.width();
        let top = widgets::sheet(c, 762.0);
        self.cover_all(c, Rect::new(0.0, top, w, 762.0));
        self.keep_tool(top, Panel::Filters);
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        widgets::heading(c, top + 146.0, "Sort by");
        let sorted = self.related.is_none();
        let mut row = |c: &mut Canvas, y: f32, pills: &[(&str, Option<icons::Icon>, bool)], actions: &[Action]| {
            self.touch.extend(widgets::pill_row(c, y, pills).into_iter().zip(actions.iter().copied()));
        };
        row(c, top + 216.0, &SORTS.map(|(sort, name)| (name, None, sorted && sort == shelf.sort)), &SORTS.map(|(sort, _)| Action::Sort(sort)));
        c.fill(Rect::new(72.0, top + 315.0, w - 144.0, 2.0), GRAY + 20);
        let ways = [("Ascending", None, sorted && !shelf.descending), ("Descending", None, sorted && shelf.descending)];
        row(c, top + 346.0, &ways, &[false, true].map(Action::Descending));
        widgets::heading(c, top + 547.0, "View options");
        row(c, top + 616.0, &widgets::VIEWS.map(|(view, name, icon)| (name, Some(icon), view == shelf.view)), &widgets::VIEWS.map(|(view, ..)| Action::View(view)));
    }

    fn draw_filters(&mut self, c: &mut Canvas, shelf: &Shelf) {
        const LEFT: f32 = 58.0;
        const LINE: f32 = 100.0;
        let w = c.width();
        let hidden = self.hidden();
        let count = |wanted: Stage| (0..self.books.len()).filter(|index| !hidden.contains(index) && stage(&self.books[*index]) == wanted).count();
        let stages = STAGES.map(|(stage, name)| (name.to_string(), count(stage), shelf.stages.contains(&stage), Action::Stage(stage)));
        let types = self.found_types(shelf);
        let types: Vec<_> = types.into_iter().enumerate().map(|(n, (name, count))| (shelf.types.contains(&name), name, count, Action::Type(n))).collect();
        let mut rows = vec![("Status", stages.to_vec())];
        // One type of file is nothing to choose from.
        if types.len() > 1 || types.iter().any(|(on, ..)| *on) {
            rows.push(("File type", types.into_iter().map(|(on, name, count, action)| (name, count, on, action)).collect()));
        }

        // Where each pill goes, as they may need more than one line.
        let mut y = 243.0;
        let mut pills = Vec::new();
        let mut names = Vec::new();
        for (name, row) in rows {
            names.push((name, y));
            let (mut x, mut line) = (LEFT, y + 41.0);
            for (name, count, on, action) in row {
                let text = format!("{name} ({count})");
                let wide = c.text_width(&text, plain(33.0)) + 70.0;
                if x > LEFT && x + wide > w - LEFT {
                    (x, line) = (LEFT, line + LINE);
                }
                pills.push((x, line, text, count > 0, on, action));
                x += wide + 15.0;
            }
            y = line + 158.0;
        }

        let height = y - 16.0;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.keep_tool(top, Panel::Sort);
        self.touch.push((Rect::new(0.0, top, w, 95.0), Action::Show(Panel::None)));
        c.text(LEFT, top + 147.0, "Filters", bold(42.0), Align::Left);
        let wide = c.text(w - 33.0, top + 145.0, "Clear all", plain(32.0), Align::Right);
        c.fill(Rect::new(w - 33.0 - wide, top + 151.0, wide, 3.0), BLACK);
        self.touch.push((Rect::new(w - 90.0 - wide, top + 95.0, wide + 90.0, 85.0), Action::ClearFilters));
        c.fill(Rect::new(0.0, top + 182.0, w, 4.0), BLACK);
        for (n, (name, y)) in names.into_iter().enumerate() {
            c.text(LEFT, top + y, name, bold(34.0), Align::Left);
            if n > 0 {
                c.fill(Rect::new(36.0, top + y - 57.0, w - 72.0, 2.0), GRAY + 20);
            }
        }
        for (x, y, text, any, on, action) in pills {
            let r = widgets::pill(c, x, top + y, 35.0, &text, None, on, any);
            // One that is on can always be turned off.
            self.touch.push((r, if any || on { action } else { Action::Nothing }));
        }
    }

    fn draw_book(&mut self, c: &mut Canvas, settings: &Settings, index: usize) {
        let book = self.books[index].clone();
        let mut actions = Vec::new();
        // One that is being read can go either way.
        if book.finished {
            actions.push(("Read Again", Action::ReadAgain(index)));
        } else {
            actions.push(("Mark as Read", Action::Finish(index, true)));
        }
        if book.finished || !book.is_new() {
            actions.push(("Mark as Unread", Action::Finish(index, false)));
        }
        actions.push(("Find Related", Action::Related(index)));
        actions.push(("Update Covers and Metadata", Action::Update(index)));
        let drive = &settings.cloud.drive;
        let to = drive.title();
        let (upload, action) = match &self.upload {
            None => (format!("Upload to {to}"), Action::Upload(index)),
            Some(Upload::Waiting) => (format!("Uploading to {to}…"), Action::Nothing),
            Some(Upload::Percent(percent)) => (format!("Uploading to {to}… {percent}%"), Action::Nothing),
            Some(Upload::Done) => (format!("Uploaded to {to}"), Action::Nothing),
            Some(Upload::There) => (format!("Already in {to}"), Action::Nothing),
            Some(Upload::Failed(why)) => (format!("Upload Again. {why}"), Action::Upload(index)),
        };
        let upload = c.fit(&upload, plain(33.0), c.width() - 104.0);
        if drive.is_known() {
            actions.push((&upload, action));
        }
        let formats = self.formats(index);
        let mut names: Vec<String> = formats.iter().map(|index| self.books[*index].format()).collect();
        names.dedup();
        let names = names.join(", ");
        let several = format!("Formats: {names}");
        if formats.len() > 1 {
            actions.push((&several, Action::Show(Panel::Formats(index))));
        }
        actions.push(("Delete", Action::Show(Panel::Delete(index))));
        let names: Vec<&str> = actions.iter().map(|(name, _)| *name).collect();
        let mut list = self.about;
        let about = widgets::about(c, &book, self.cover(&book), &names, &mut list);
        self.about = list;
        self.cover_all(c, about.frame);
        self.touch.push((about.frame, Action::ScrollAbout(Scroll::Page(true))));
        self.touch.push((Rect { h: 100.0, ..about.frame }, Action::Show(Panel::None)));
        self.touch.extend(about.scroll.into_iter().map(|(place, scroll)| (place, Action::ScrollAbout(scroll))));
        self.touch.extend(about.book.map(|place| (place, Action::Read(index))));
        self.touch.extend(about.author.map(|place| (place, Action::By(index))));
        self.touch.extend(about.actions.into_iter().zip(actions.into_iter().map(|(_, action)| action)));
    }

    fn draw_formats(&mut self, c: &mut Canvas, index: usize) {
        const HEAD: f32 = 262.0;
        const ROW: f32 = 136.0;
        let w = c.width();
        let formats = self.formats(index);
        let height = HEAD + ROW * formats.len() as f32;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        c.text(52.0, top + 126.0, "Formats", bold(38.0), Align::Left);
        let hint = "Tap one to read it. Highlights and notes stay with their own format.";
        c.paragraph(52.0, top + 178.0, w - 104.0, 40.0, 2, hint, plain(27.0), None);
        for (row, copy) in formats.into_iter().enumerate() {
            let (y, book) = (top + HEAD + ROW * row as f32, &self.books[copy]);
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), BLACK);
            icons::radio(c, 75.0, y + ROW / 2.0, copy == index);
            c.text(130.0, y + 58.0, &book.format(), bold(33.0), Align::Left);
            let about = c.fit(&format!("{} in {}", widgets::file_size(book.size), folder(book)), plain(27.0), w - 330.0);
            c.text(130.0, y + 102.0, &about, plain(27.0), Align::Left);
            icons::bin(c, w - 85.0, y + ROW / 2.0);
            self.touch.push((Rect::new(0.0, y, w - 170.0, ROW), Action::Read(copy)));
            self.touch.push((Rect::new(w - 170.0, y, 170.0, ROW), Action::Show(Panel::DeleteFormat(copy))));
        }
    }

    fn draw_search(&mut self, c: &mut Canvas, settings: &Settings, status: &Status) {
        let (w, h) = (c.width(), c.height());
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        let (_, go, close) = widgets::search_field(c, &self.query, "Search", true);
        self.touch.push((close, Action::LeaveSearch));
        if self.query.trim().is_empty() {
            if !settings.searches.is_empty() {
                let (forget, places) = widgets::recent_searches(c, &settings.searches);
                self.touch.push((forget, Action::ForgetSearches));
                self.touch.extend(places.into_iter().enumerate().map(|(n, place)| (place, Action::Recent(n))));
            }
        } else {
            self.touch.push((go, Action::Key(Key::Enter)));
            let hidden = self.hidden();
            let mut found: Vec<usize> = (0..self.books.len()).filter(|index| !hidden.contains(index) && matches(&self.books[*index], &self.query)).collect();
            found.sort_by_key(|index| std::cmp::Reverse(self.books[*index].opened.max(self.books[*index].added)));
            let most = ((h - crate::keyboard::HEIGHT - 260.0) / 117.0) as usize;
            for (row, index) in found.iter().take(most).enumerate() {
                let y = 256.0 + row as f32 * 117.0;
                let book = self.books[*index].clone();
                icons::open_book(c, 88.0, y + 57.0, BLACK);
                let title = c.fit(&book.title, bold(36.0), w - 330.0);
                c.text(139.0, y + 54.0, &title, bold(36.0), Align::Left);
                let author = c.fit(&book.author, plain(25.0), w - 330.0);
                c.text(139.0, y + 90.0, &author, plain(25.0), Align::Left);
                icons::chevron(c, w - 145.0, y + 57.0, 20.0);
                c.fill(Rect::new(38.0, y + 116.0, w - 133.0, 2.0), LIGHT);
                self.touch.push((Rect::new(0.0, y, w, 117.0), Action::Read(*index)));
            }
            if found.is_empty() {
                c.text(w / 2.0, 420.0, &format!("Nothing found for “{}”.", self.query), plain(38.0), Align::Center);
            }
        }
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(place, key)| (place, Action::Key(key))));
    }
}
