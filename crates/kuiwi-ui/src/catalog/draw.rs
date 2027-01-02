//! Catalog results, filters and download sheets.

use std::collections::HashSet;

use super::{ABOUT_GUTENBERG, ANOTHER, Action, Ask, CALIBRE_SORTS, CLOUD_SORTS, COVERS, Catalog, FREE_SORTS, Getting, Origin, Panel, Removing, Source, Trouble, compare};
use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, WHITE, bold, plain};
use crate::keyboard::Key;
use crate::related::show_number;
use crate::state::{CalibreSort, FreeSort, Settings, View};
use crate::widgets::{self, Scroll, Sign};
use crate::{BookInfo, Status, icons};

impl Catalog {
    pub fn draw(&mut self, c: &mut Canvas, settings: &Settings, books: &[BookInfo], status: &Status) {
        let (w, h) = (c.width(), c.height());
        self.touch.clear();
        c.fill(Rect::new(0.0, 0.0, w, h), WHITE);
        if self.is_typing() {
            return self.draw_typing(c, status);
        }
        let now = (self.entries.len(), books.len(), books.iter().filter(|book| book.known).count());
        if self.compared != now || self.owned.len() != self.entries.len() {
            self.owned = compare(&self.entries, books);
            self.compared = now;
        }

        // Books first, so that whatever overlaps them hides them.
        let area = Rect::new(0.0, 320.0, w, h - 320.0);
        let missing = match self.from {
            Origin::Gutenberg => false,
            Origin::Calibre => settings.own_calibre.missing,
            Origin::Cloud => settings.cloud.missing,
            Origin::Server => settings.server.missing,
            Origin::Reader => settings.nearby.missing,
        };
        let shown: Vec<usize> = (0..self.entries.len()).filter(|index| !missing || self.owned[*index].is_none()).collect();
        if let Some(trouble) = self.failed.clone() {
            self.draw_failed(c, &trouble);
        } else if !self.sentence.is_empty() || !self.loaded && self.title == ANOTHER {
            self.draw_door(c);
        } else if shown.is_empty() {
            let coming = !self.loaded || self.next.is_some() && !self.stuck;
            let looking = self.from == Origin::Calibre && self.libraries.is_empty();
            let empty = matches!(self.from, Origin::Cloud | Origin::Reader) && self.entries.is_empty() && self.query.is_empty();
            let text = if !coming && empty { "No books here yet." } else if !coming { "Nothing found." } else if looking { "Looking for Calibre…" } else { "Loading…" };
            c.text(w / 2.0, area.y + area.h * 0.35, text, plain(38.0), Align::Center);
        }
        self.draw_books(c, settings, &shown, area);
        c.fill(Rect::new(0.0, 0.0, w, area.y), WHITE);
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        self.draw_top(c, settings);

        match self.panel {
            Panel::Sort => self.draw_sort(c, settings),
            Panel::Filters => self.draw_filters(c, settings),
            Panel::About => {
                let (r, places) = widgets::dialog(c, "Project Gutenberg", ABOUT_GUTENBERG, &["CLOSE"]);
                self.cover_all(c, r);
                self.touch.extend(places.into_iter().map(|place| (place, Action::Show(Panel::None))));
            }
            _ => {}
        }
        self.draw_open(c, books);
        if self.panel == Panel::Remove
            && let Some(open) = &self.open
        {
            let text = format!("“{}” will be gone from {}, for all your devices. A copy on this one stays.", open.entry.title, self.title);
            let (r, places) = widgets::dialog(c, &format!("Delete from {}?", self.title), &text, &["CANCEL", "DELETE"]);
            self.cover_all(c, r);
            self.touch.extend(places.into_iter().zip([Action::Show(Panel::None), Action::Remove]));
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

    fn draw_top(&mut self, c: &mut Canvas, settings: &Settings) {
        let w = c.width();
        icons::back(c, 58.0, 158.0);
        self.touch.push((Rect::new(0.0, 97.0, 110.0, 115.0), Action::Close));
        let field = Rect::new(112.0, 109.0, w - 149.0, 99.0);
        c.panel(field, 49.0, 2.0, BLACK, WHITE);
        icons::search(c, field.x + 76.0, 158.0, 40.0);
        self.touch.push((field, Action::Show(Panel::Search)));
        let left = field.x + 125.0;
        if self.query.is_empty() {
            let hint = match self.from {
                Origin::Gutenberg => "Search Project Gutenberg".into(),
                Origin::Calibre => "Search Calibre".into(),
                Origin::Cloud | Origin::Server | Origin::Reader => c.fit(&format!("Search {}", self.title), bold(36.0), field.w - 160.0),
            };
            c.text(left, 171.0, &hint, bold(36.0), Align::Left);
        } else {
            let query = c.fit(&self.query, plain(36.0), field.w - 250.0);
            c.text(left, 171.0, &query, plain(36.0), Align::Left);
            icons::cross(c, w - 95.0, 158.0);
            self.touch.push((Rect::new(w - 155.0, 97.0, 155.0, 115.0), Action::LeaveSearch));
        }
        let on: Vec<String> = self.filters(settings).into_iter().flat_map(|(_, filters)| filters).filter(|(_, on)| *on).map(|(name, _)| name).collect();
        if self.from == Origin::Server {
            return self.draw_heading(c, &on.join(", "));
        }
        let (sorts, descending) = self.sorts(settings);
        let by = sorts.iter().find(|(_, on)| *on).map_or("", |(name, _)| *name);
        // Project Gutenberg has only one way for each.
        let descending = descending.unwrap_or(settings.gutenberg.sort != FreeSort::Title);
        let (filters, sort) = widgets::tools(c, &on.join(", "), by, descending);
        self.tools = Some((filters, sort));
        self.touch.push((filters, Action::Show(Panel::Filters)));
        self.touch.push((sort, Action::Show(Panel::Sort)));
        if self.from == Origin::Gutenberg {
            icons::info(c, sort.x - 40.0, 266.0, BLACK);
            self.touch.push((Rect::new(sort.x - 95.0, 213.0, 95.0, 105.0), Action::Show(Panel::About)));
        }
    }

    /// Lists of a server have no order of their own, so there is room for what they are called.
    fn draw_heading(&mut self, c: &mut Canvas, on: &str) {
        let w = c.width();
        icons::filters(c, 58.0, 266.0);
        let heading = if self.heading.is_empty() { on.to_string() } else if on.is_empty() { self.heading.clone() } else { format!("{}  |  {on}", self.heading) };
        let heading = c.fit(&heading, bold(29.0), w - 300.0);
        c.text(100.0, 277.0, &heading, bold(29.0), Align::Left);
        icons::grid(c, w - 58.0, 266.0, BLACK);
        c.fill(Rect::new(0.0, 317.0, w, 3.0), crate::canvas::LIGHT);
        let (filters, view) = (Rect::new(0.0, 213.0, w - 130.0, 105.0), Rect::new(w - 130.0, 213.0, 130.0, 105.0));
        self.tools = Some((filters, view));
        self.touch.push((filters, Action::Show(Panel::Filters)));
        self.touch.push((view, Action::Show(Panel::Sort)));
    }

    /// What to do until the owner of another reader lets someone in.
    fn draw_door(&self, c: &mut Canvas) {
        let w = c.width();
        let (title, text) = if self.sentence.is_empty() {
            ("Looking for another reader…".to_string(), "On that one, open Settings, Add books, Browse another Kuiwi, and turn on Let others browse this one. Both have to be on the same Wi-Fi. A phone’s hotspot does too.")
        } else {
            (format!("Waiting for the {}", self.title), "It asks whether to let you in, and should say the same as here:")
        };
        let (lines, _) = c.paragraph(65.0, 430.0, w - 130.0, 56.0, 3, &title, bold(44.0), None);
        let below = 430.0 + lines as f32 * 56.0 + 18.0;
        let (lines, _) = c.paragraph(65.0, below, w - 130.0, 50.0, 6, text, plain(33.0), None);
        widgets::sentence(c, below + lines as f32 * 50.0 + 110.0, &self.sentence);
    }

    fn draw_failed(&mut self, c: &mut Canvas, trouble: &Trouble) {
        let (lines, _) = c.paragraph(65.0, 430.0, c.width() - 130.0, 50.0, 5, &trouble.why, plain(36.0), None);
        let (name, action) = if trouble.sign_in { ("Sign In", Action::Show(Panel::Name)) } else { ("Try Again", Action::Again) };
        let again = widgets::pill(c, 65.0, 430.0 + lines as f32 * 50.0, 44.0, name, None, true, true);
        self.touch.push((again, action));
        if !matches!(self.from, Origin::Gutenberg | Origin::Reader) {
            let name = if matches!(self.from, Origin::Cloud | Origin::Server) { "Change Its Address" } else { "Type Its Address" };
            let change = widgets::pill(c, again.x + again.w + 30.0, again.y, 44.0, name, None, false, true);
            self.touch.push((change, Action::Show(Panel::Address)));
        }
    }

    fn draw_books(&mut self, c: &mut Canvas, settings: &Settings, shown: &[usize], area: Rect) {
        // Further lists have no covers.
        let view = if shown.iter().all(|index| self.entries[*index].folder.is_some()) { View::Compact } else { settings.shelf.view };
        let (cover, places) = match view {
            View::Grid => widgets::grid(area, &mut self.list, shown.len()),
            View::List => ((143.0, 215.0), widgets::rows(area, &mut self.list, shown.len(), widgets::ROW)),
            View::Compact => ((0.0, 0.0), widgets::rows(area, &mut self.list, shown.len(), widgets::SLIM)),
        };
        let last = places.last().map_or(0, |(n, _)| n + 1);
        let nearby: Vec<usize> = widgets::nearby(&places, shown.len()).map(|n| shown[n]).collect();
        self.visible = places.iter().filter_map(|(n, _)| self.entries[shown[*n]].cover.clone()).collect();
        if self.covers.len() > COVERS {
            let keep: HashSet<&String> = self.visible.iter().chain(nearby.iter().filter_map(|index| self.entries[*index].cover.as_ref())).collect();
            self.covers.retain(|url, _| keep.contains(url));
        }
        let s = c.scale();
        let by_series = self.from == Origin::Calibre && settings.own_calibre.sort == CalibreSort::Series;
        for (n, place) in &places {
            let index = shown[*n];
            let entry = &self.entries[index];
            let picture = entry.cover.as_ref().and_then(|url| self.covers.get(url)?.as_ref());
            let info = BookInfo { title: entry.title.clone(), author: entry.author.clone(), ..BookInfo::default() };
            let number = if entry.number > 0 { format!("#{}", show_number(entry.number)) } else { String::new() };
            let series = format!("{} {number}", entry.series);
            let series = series.trim();
            let is_here = self.owned[index].is_some();
            match view {
                View::Grid => {
                    let r = widgets::cover(c, &info, picture, *place);
                    // There is no room for both.
                    if is_here {
                        widgets::badge(c, r, "Downloaded", Sign::Tick);
                    } else if by_series && !number.is_empty() {
                        widgets::badge(c, r, &number, Sign::None);
                    }
                }
                View::List => {
                    widgets::book_row(c, &info, picture, *place);
                    let series = c.fit(series, plain(29.0), place.w - 308.0);
                    let below = [series.as_str(), if is_here { "Downloaded" } else { "" }];
                    for (line, text) in below.into_iter().filter(|text| !text.is_empty()).enumerate() {
                        c.text(208.0, place.y + 137.0 + 45.0 * line as f32, text, plain(29.0), Align::Left);
                    }
                }
                View::Compact => {
                    let between = if series.is_empty() || info.author.is_empty() { "" } else { "  |  " };
                    let below = if entry.folder.is_some() { c.fit(&entry.about, plain(25.0), place.w - 250.0) } else { format!("{}{between}{series}", info.author) };
                    if entry.folder.is_some() {
                        icons::chevron(c, place.x + place.w - 60.0, place.y + place.h / 2.0, 18.0);
                    }
                    widgets::slim_row(c, &info.title, &below, Sign::None, if is_here { "Downloaded" } else { "" }, place.w - 20.0, *place);
                }
            }
            self.touch.push((*place, Action::Entry(index)));
            if view != View::Compact
                && let Some(url) = &entry.cover
                && !self.covers.contains_key(url)
                && self.asked.insert(url.clone())
            {
                self.asks.push(Ask::Cover { url: url.clone(), width: (cover.0 * s) as u32, height: (cover.1 * s) as u32 });
            }
        }
        // What is on the screen comes first, and then what is close to it.
        if view != View::Compact && self.visible.iter().all(|url| self.covers.contains_key(url)) {
            for url in nearby.iter().filter_map(|index| self.entries[*index].cover.as_ref()) {
                if !self.covers.contains_key(url) && self.asked.insert(url.clone()) {
                    self.asks.push(Ask::Cover { url: url.clone(), width: (cover.0 * s) as u32, height: (cover.1 * s) as u32 });
                }
            }
        }
        // The rest of the list comes before anyone gets to the end of this.
        if !self.more
            && !self.stuck
            && !self.changed
            && last + 3 * places.len() >= shown.len()
            && let Some(next) = &self.next
        {
            self.asks.push(Ask::List { number: self.number, search: self.wanted(settings, false), next: Some(next.clone()) });
            self.more = true;
        }
        let bar = widgets::book_bar(c, &self.list, area);
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
    }

    /// The ways to sort, with whether each is on, and whether the order goes down, where that can be chosen.
    fn sorts(&self, settings: &Settings) -> (Vec<(&'static str, bool)>, Option<bool>) {
        match self.from {
            Origin::Gutenberg => (FREE_SORTS.iter().map(|(sort, name)| (*name, *sort == settings.gutenberg.sort)).collect(), None),
            Origin::Calibre => (CALIBRE_SORTS.iter().map(|(sort, name)| (*name, *sort == settings.own_calibre.sort)).collect(), Some(settings.own_calibre.descending)),
            Origin::Server => (Vec::new(), None),
            Origin::Reader => (CLOUD_SORTS.iter().map(|(sort, name)| (*name, *sort == settings.nearby.sort)).collect(), Some(settings.nearby.descending)),
            Origin::Cloud => (CLOUD_SORTS.iter().map(|(sort, name)| (*name, *sort == settings.cloud.sort)).collect(), Some(settings.cloud.descending)),
        }
    }

    fn draw_sort(&mut self, c: &mut Canvas, settings: &Settings) {
        let w = c.width();
        let (sorts, descending) = self.sorts(settings);
        let below = if sorts.is_empty() { 146.0 } else if descending.is_some() { 547.0 } else { 416.0 };
        let top = widgets::sheet(c, below + 215.0);
        self.cover_all(c, Rect::new(0.0, top, w, below + 215.0));
        self.keep_tool(top, Panel::Filters);
        self.touch.push((Rect::new(0.0, top, w, 100.0), Action::Show(Panel::None)));
        if !sorts.is_empty() {
            widgets::heading(c, top + 146.0, "Sort by");
        }
        let mut row = |c: &mut Canvas, y: f32, pills: &[(&str, Option<icons::Icon>, bool)], action: &dyn Fn(usize) -> Action| {
            self.touch.extend(widgets::pill_row(c, y, pills).into_iter().enumerate().map(|(n, place)| (place, action(n))));
        };
        let pills: Vec<(&str, Option<icons::Icon>, bool)> = sorts.into_iter().map(|(name, on)| (name, None, on)).collect();
        row(c, top + 216.0, &pills, &Action::Sort);
        if let Some(descending) = descending {
            c.fill(Rect::new(72.0, top + 315.0, w - 144.0, 2.0), GRAY + 20);
            row(c, top + 346.0, &[("Ascending", None, !descending), ("Descending", None, descending)], &|n| Action::Descending(n == 1));
        }
        widgets::heading(c, top + below, "View options");
        let views = widgets::VIEWS.map(|(view, name, icon)| (name, Some(icon), view == settings.shelf.view));
        row(c, top + below + 69.0, &views, &|n| Action::View(widgets::VIEWS[n].0));
    }

    fn draw_filters(&mut self, c: &mut Canvas, settings: &Settings) {
        const PAD: f32 = 35.0;
        let w = c.width();
        let groups = self.filters(settings);
        // Where everything goes comes first, as the sheet is as high as that needs.
        let mut y = 243.0;
        let mut places = Vec::new();
        for (_, filters) in &groups {
            let (start, mut x) = (y, 58.0);
            y += 41.0;
            let mut row = Vec::new();
            for (name, _) in filters {
                let wide = c.text_width(name, plain(33.0)) + 2.0 * PAD;
                if x + wide > w - 40.0 {
                    (x, y) = (58.0, y + 100.0);
                }
                row.push((x, y));
                x += wide + 15.0;
            }
            places.push((start, row));
            y += 158.0;
        }
        let height = y - 17.0;
        let top = widgets::sheet(c, height);
        self.cover_all(c, Rect::new(0.0, top, w, height));
        self.keep_tool(top, Panel::Sort);
        self.touch.push((Rect::new(0.0, top, w, 95.0), Action::Show(Panel::None)));
        c.text(58.0, top + 147.0, "Filters", bold(42.0), Align::Left);
        let wide = c.text(w - 33.0, top + 145.0, "Clear all", plain(32.0), Align::Right);
        c.fill(Rect::new(w - 33.0 - wide, top + 151.0, wide, 3.0), BLACK);
        self.touch.push((Rect::new(w - 90.0 - wide, top + 95.0, wide + 90.0, 85.0), Action::ClearFilters));
        c.fill(Rect::new(0.0, top + 182.0, w, 4.0), BLACK);
        for (group, ((name, filters), (start, row))) in groups.iter().zip(places).enumerate() {
            if group > 0 {
                c.fill(Rect::new(36.0, top + start - 57.0, w - 72.0, 2.0), GRAY + 20);
            }
            c.text(58.0, top + start, name, bold(34.0), Align::Left);
            for (n, ((name, on), (x, y))) in filters.iter().zip(row).enumerate() {
                let r = widgets::pill(c, x, top + y, PAD, name, None, *on, true);
                self.touch.push((r, Action::Filter(group, n)));
            }
        }
    }

    fn draw_typing(&mut self, c: &mut Canvas, status: &Status) {
        let quick = widgets::status_bar(c, status);
        self.touch.push((quick, Action::Quick));
        let hint = match self.panel {
            Panel::Address => "Address",
            Panel::Name => "Name",
            Panel::Password => "Password",
            _ => "Title or author",
        };
        let (_, go, close) = widgets::search_field(c, &self.typed, hint, true);
        self.touch.push((close, Action::Show(Panel::None)));
        self.touch.push((go, Action::Key(Key::Enter)));
        let texts: &[&str] = match (self.from, self.panel) {
            (Origin::Cloud, Panel::Address) => &[
                "Any drive with WebDAV works. For Nextcloud, type the address you open it at. Others show an address for WebDAV in their settings.",
                "Books come from the folder Books, or from the folder at the end of the address.",
            ],
            (Origin::Cloud, Panel::Name) => &["The name or the email address you sign in to the drive with."],
            (Origin::Cloud, Panel::Password) => &["Better than your own password is one just for Kuiwi, which you can take back at any time. Nextcloud makes one under Security."],
            (Origin::Server, Panel::Address) => &[
                "Works with servers that have OPDS, such as Calibre-Web, Kavita, Komga and BookLore. For most, type the address you open them at.",
                "Kavita has a longer OPDS address for each person, under your account settings there.",
            ],
            (_, Panel::Address) => &[
                "At home: in Calibre, choose Connect/share, then Start Content server. That menu then shows an address, such as 192.168.0.5. Leave this empty to find it automatically.",
                "Away from home: set a username and password in Calibre first, under Sharing over the net. Then use a tunnel, such as Tailscale Funnel, on the computer and type the https address it gives you.",
            ],
            _ => &[],
        };
        let mut y = 300.0;
        for text in texts {
            let (lines, _) = c.paragraph(65.0, y, c.width() - 130.0, 46.0, 5, text, plain(31.0), None);
            y += 30.0 + lines as f32 * 46.0;
        }
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(place, key)| (place, Action::Key(key))));
    }

    fn draw_open(&mut self, c: &mut Canvas, books: &[BookInfo]) {
        let Some(open) = &self.open else { return };
        let entry = &open.entry;
        let info = BookInfo { title: entry.title.clone(), author: entry.author.clone(), series: entry.series.clone(), number: entry.number, description: entry.about.clone(), ..BookInfo::default() };
        let is_here = compare(std::slice::from_ref(entry), books).iter().any(Option::is_some);
        let action = match &open.getting {
            Getting::Percent(percent) => format!("Downloading… {percent}%"),
            Getting::Here(_) => "Read Now".into(),
            Getting::No | Getting::Failed(_) if is_here => "Read Now".into(),
            Getting::Failed(why) => format!("Try Again. {why}"),
            Getting::No if open.waiting => "Loading…".into(),
            Getting::No => match entry.files.first() {
                Some(Source { kind, size: Some(bytes), .. }) => format!("Download {}, {}", kind.to_uppercase(), widgets::file_size(*bytes)),
                Some(file) => format!("Download {}", file.kind.to_uppercase()),
                None => "There is no format that Kuiwi opens".into(),
            },
        };
        let action = c.fit(&action, plain(33.0), c.width() - 104.0);
        let cover = entry.cover.as_ref().and_then(|url| self.covers.get(url)?.as_ref());
        let remove = match &open.removing {
            Removing::No => format!("Delete from {}", self.title),
            Removing::Now => "Deleting…".into(),
            Removing::Failed(why) => format!("Not deleted. {why}"),
        };
        let remove = c.fit(&remove, plain(33.0), c.width() - 104.0);
        let (mut names, mut actions) = (vec![action.as_str()], vec![Action::Get]);
        if entry.can_delete {
            names.push(&remove);
            actions.push(if matches!(open.removing, Removing::Now) { Action::Nothing } else { Action::Show(Panel::Remove) });
        }
        let sheet = widgets::about(c, &info, cover, &names, &mut self.about);
        // The compact view has none yet.
        if let Some(url) = &entry.cover
            && !self.covers.contains_key(url)
            && self.asked.insert(url.clone())
        {
            self.asks.push(Ask::Cover { url: url.clone(), width: (143.0 * c.scale()) as u32, height: (215.0 * c.scale()) as u32 });
        }
        self.touch.push((Rect::new(0.0, 0.0, c.width(), sheet.frame.y), Action::CloseBook));
        self.touch.push((sheet.frame, Action::ScrollAbout(Scroll::Page(true))));
        self.touch.push((Rect { h: 100.0, ..sheet.frame }, Action::CloseBook));
        self.touch.extend(sheet.scroll.into_iter().map(|(place, scroll)| (place, Action::ScrollAbout(scroll))));
        // Downloading is only for those who ask for it.
        if is_here {
            self.touch.extend(sheet.book.map(|place| (place, Action::Get)));
        }
        self.touch.extend(sheet.author.map(|place| (place, Action::By)));
        self.touch.extend(sheet.actions.into_iter().zip(actions));
    }
}
