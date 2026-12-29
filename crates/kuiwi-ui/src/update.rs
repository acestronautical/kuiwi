//! Update Covers and Metadata: finds covers and details for a book and asks which to use, or lets someone type them.

use kuiwi_book::{Page, fit_cover};

use crate::canvas::{Align, BLACK, Canvas, GRAY, LIGHT, Rect, Type, WHITE, bold, plain};
use crate::keyboard::{self, Key};
use crate::textbox::TextBox;
use crate::widgets::{self, List, Scroll};
use crate::{BookInfo, Input, Offer, Way, icons};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Looking,
    Problem,
    Offers,
    /// Choosing what to use from one of them.
    Choose(usize),
    /// Asking before something is replaced.
    Sure(usize),
    /// Asking before going back to what the book itself says.
    SureOwn,
    /// Changing details by hand, and typing one of them.
    Edit,
    Type(Field),
}

const TYPED: Type = plain(38.0);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Nothing,
    Close,
    Online,
    Step(Step),
    Tick(Field),
    Use(usize),
    Own,
    Scroll(Scroll),
    Key(Key),
    /// Taps in the text move where typing goes.
    Text,
    Clear,
    /// Keeps what was typed, and then all that was.
    Done(Field),
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Cover,
    Title,
    Author,
    Published,
    Description,
}

/// Those that can be typed.
const TEXTS: [Field; 4] = [Field::Title, Field::Author, Field::Published, Field::Description];

const FIELDS: [Field; 5] = [Field::Cover, Field::Title, Field::Author, Field::Published, Field::Description];

impl Field {
    fn name(self) -> &'static str {
        match self {
            Field::Cover => "Cover",
            Field::Title => "Title",
            Field::Author => "Author",
            Field::Published => "Year",
            Field::Description => "Description",
        }
    }

    fn of(self, offer: &Offer) -> &str {
        match self {
            Field::Cover => "",
            Field::Title => &offer.title,
            Field::Author => &offer.author,
            Field::Published => &offer.published,
            Field::Description => &offer.description,
        }
    }

    fn set(self, offer: &mut Offer, text: String) {
        match self {
            Field::Cover => {}
            Field::Title => offer.title = text,
            Field::Author => offer.author = text,
            Field::Published => offer.published = text,
            Field::Description => offer.description = text,
        }
    }

    fn now(self, book: &BookInfo) -> &str {
        match self {
            Field::Cover => "",
            Field::Title => &book.title,
            Field::Author => &book.author,
            Field::Published => book.year().unwrap_or(""),
            Field::Description => &book.description,
        }
    }
}

/// What the library should do next.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Nothing,
    Redraw,
    Close,
    Search { online: bool },
    /// Use these details, or the book's own.
    Change(Option<Offer>),
}

pub struct Update {
    pub index: usize,
    step: Step,
    online: bool,
    /// A search is still going on.
    waiting: bool,
    /// What was typed by hand and is new.
    typed: Offer,
    text: TextBox,
    problem: String,
    /// Each with its cover as it will look.
    offers: Vec<(Option<Page>, Offer)>,
    ticked: Vec<Field>,
    list: List,
    touch: Vec<(Rect, Action)>,
    has_cover: bool,
}

impl Update {
    /// Starts with a search inside the book.
    pub fn new(index: usize, has_cover: bool) -> Self {
        Self {
            index,
            step: Step::Looking,
            online: false,
            waiting: true,
            typed: Offer::default(),
            text: TextBox::default(),
            problem: String::new(),
            offers: Vec::new(),
            ticked: Vec::new(),
            list: List::default(),
            touch: Vec::new(),
            has_cover,
        }
    }

    pub fn is_looking(&self) -> bool {
        self.waiting
    }

    /// Takes in the end of a search. The size is a cover's, in pixels.
    pub fn show(&mut self, found: anyhow::Result<Vec<Offer>>, (w, h): (u32, u32)) {
        if !std::mem::take(&mut self.waiting) {
            return;
        }
        // Someone who has started typing is left alone.
        let step = match &found {
            Ok(_) => Step::Offers,
            Err(_) => Step::Problem,
        };
        if self.step == Step::Looking {
            self.step = step;
        }
        match found {
            Ok(offers) => {
                let ready = offers.into_iter().map(|mut offer| {
                    let picture = offer.cover.as_deref().and_then(|file| fit_cover(file, w, h));
                    if picture.is_none() {
                        offer.cover = None;
                    }
                    (picture, offer)
                });
                self.offers = ready.filter(|(_, offer)| *offer != Offer { source: offer.source.clone(), ..Offer::default() }).collect();
                self.list = List::default();
            }
            Err(e) => self.problem = format!("{e:#}."),
        }
    }

    /// What an offer would change.
    fn news(&self, book: &BookInfo, n: usize) -> Vec<Field> {
        let offer = &self.offers[n].1;
        let differs = |field: &Field| match field {
            Field::Cover => offer.cover.is_some(),
            field => !field.of(offer).is_empty() && field.of(offer) != field.now(book),
        };
        FIELDS.into_iter().filter(differs).collect()
    }

    fn is_missing(&self, book: &BookInfo, field: Field) -> bool {
        if field == Field::Cover { !self.has_cover } else { field.now(book).is_empty() }
    }

    /// Only what is ticked.
    fn chosen(&self, n: usize) -> Offer {
        let offer = &self.offers[n].1;
        let text = |field: Field| if self.ticked.contains(&field) { field.of(offer).to_string() } else { String::new() };
        Offer {
            source: offer.source.clone(),
            title: text(Field::Title),
            author: text(Field::Author),
            published: text(Field::Published),
            description: text(Field::Description),
            cover: offer.cover.clone().filter(|_| self.ticked.contains(&Field::Cover)),
        }
    }

    pub fn input(&mut self, c: &Canvas, book: &BookInfo, input: Input) -> Wish {
        let s = c.scale();
        if let (Input::Tap { x, y }, Step::Type(_)) = (input, self.step)
            && widgets::hit(&self.touch, x / s, y / s) == Some(Action::Text)
        {
            self.text.tap(x / s, y / s);
            return Wish::Redraw;
        }
        let (action, y) = match input {
            Input::Tap { x, y } => (widgets::hit(&self.touch, x / s, y / s).unwrap_or(Action::Nothing), y / s),
            Input::Key(key) if matches!(self.step, Step::Type(_)) => (Action::Key(key), 0.0),
            Input::Move { from, to } | Input::Swipe { from, to, .. }
                if matches!(widgets::hit(&self.touch, from.0 / s, from.1 / s), Some(Action::Scroll(Scroll::To(..)))) =>
            {
                (widgets::hit(&self.touch, from.0 / s, from.1 / s).unwrap_or(Action::Nothing), to.1 / s)
            }
            Input::Swipe { way: way @ (Way::Up | Way::Down), .. } => {
                let scroll = Action::Scroll(Scroll::Page(way == Way::Up));
                // At the top there is nowhere to go but away.
                (if way == Way::Down && self.list.top == 0 { self.back() } else { scroll }, 0.0)
            }
            Input::Forward | Input::Scroll(true) => (Action::Scroll(Scroll::Page(true)), 0.0),
            Input::Back | Input::Scroll(false) => (Action::Scroll(Scroll::Page(false)), 0.0),
            _ => return Wish::Nothing,
        };
        match action {
            Action::Nothing => return Wish::Nothing,
            Action::Text => return Wish::Nothing,
            Action::Clear => self.text.clear(),
            Action::Key(key) => {
                if let (true, Step::Type(field)) = (self.text.press(key), self.step) {
                    self.done(book, field);
                }
            }
            Action::Done(field) => self.done(book, field),
            Action::Save => return Wish::Change(Some(self.typed.clone())),
            Action::Close => return Wish::Close,
            Action::Online => {
                (self.step, self.online, self.waiting) = (Step::Looking, true, true);
                return Wish::Search { online: true };
            }
            Action::Step(step) => {
                if let (Step::Choose(n), Step::Offers) = (step, self.step) {
                    let one = self.news(book, n) == [Field::Cover] && !self.online;
                    // Tapping a cover from inside the book already says what is wanted.
                    self.ticked = self.news(book, n).into_iter().filter(|field| one || self.is_missing(book, *field)).collect();
                }
                if let Step::Type(field) = step {
                    self.text = TextBox::new(self.value(book, field));
                    self.text.keyboard.signs = field == Field::Published;
                }
                self.step = step;
            }
            Action::Tick(field) => {
                if self.ticked.contains(&field) {
                    self.ticked.retain(|ticked| *ticked != field);
                } else {
                    self.ticked.push(field);
                }
            }
            Action::Use(n) => {
                let replaces = self.ticked.iter().any(|field| !self.is_missing(book, *field));
                if replaces && self.step != Step::Sure(n) {
                    self.step = Step::Sure(n);
                } else {
                    return Wish::Change(Some(self.chosen(n)));
                }
            }
            Action::Own => return Wish::Change(None),
            Action::Scroll(scroll) => {
                let moved = self.step == Step::Offers && self.list.scroll(scroll, y);
                return if moved { Wish::Redraw } else { Wish::Nothing };
            }
        }
        Wish::Redraw
    }

    /// As it would be after saving.
    fn value<'a>(&'a self, book: &'a BookInfo, field: Field) -> &'a str {
        let typed = field.of(&self.typed);
        if typed.is_empty() { field.now(book) } else { typed }
    }

    /// Takes in what was typed. Nothing at all leaves it as it was.
    fn done(&mut self, book: &BookInfo, field: Field) {
        let text = self.text.text.trim();
        if !text.is_empty() {
            let text = if text == field.now(book) { String::new() } else { text.to_string() };
            field.set(&mut self.typed, text);
        }
        self.step = Step::Edit;
    }

    fn back(&self) -> Action {
        match self.step {
            Step::Type(_) => Action::Step(Step::Edit),
            Step::Edit if self.waiting => Action::Step(Step::Looking),
            Step::Choose(_) | Step::SureOwn | Step::Edit => Action::Step(Step::Offers),
            Step::Sure(n) => Action::Step(Step::Choose(n)),
            _ => Action::Close,
        }
    }

    pub fn draw(&mut self, c: &mut Canvas, book: &BookInfo, cover: Option<&Page>) {
        let (w, h) = (c.width(), c.height());
        self.touch.clear();
        // What was typed is not lost by a tap beside it.
        let outside = if matches!(self.step, Step::Edit | Step::Type(_)) { Action::Nothing } else { Action::Close };
        self.touch.push((Rect::new(0.0, 0.0, w, h), outside));
        let height = h * 0.8;
        let top = widgets::sheet(c, height);
        self.touch.push((Rect::new(0.0, top, w, height), Action::Nothing));
        self.touch.push((Rect::new(0.0, top, w, 95.0), self.back()));
        let heading = match self.step {
            Step::Choose(_) | Step::Sure(_) => "Choose What to Use",
            Step::Edit | Step::Type(_) => "Edit by Hand",
            _ => "Update Covers and Metadata",
        };
        c.text(58.0, top + 147.0, heading, bold(42.0), Align::Left);
        c.fill(Rect::new(0.0, top + 182.0, w, 4.0), BLACK);
        let area = Rect::new(0.0, top + 186.0, w, height - 186.0 - 200.0);
        c.fill(Rect::new(0.0, h - 200.0, w, 3.0), BLACK);

        let says = match self.step {
            Step::Looking if self.online => "Asking Open Library, Inventaire and Wikipedia…",
            Step::Looking => "Looking for covers inside the book…",
            Step::Problem => &self.problem,
            Step::Offers | Step::SureOwn if self.offers.is_empty() && self.online => "Nothing was found for this title and author.",
            Step::Offers | Step::SureOwn if self.offers.is_empty() => "There are no covers inside the book.",
            _ => "",
        };
        c.paragraph(58.0, area.y + 84.0, w - 116.0, 50.0, 4, says, plain(36.0), None);

        match self.step {
            Step::Choose(n) | Step::Sure(n) => self.draw_choice(c, book, cover, n, area),
            Step::Edit => self.draw_edit(c, book, area),
            Step::Type(field) => {
                self.draw_edit(c, book, area);
                self.draw_typing(c, field);
            }
            _ => {
                if self.step == Step::Offers || self.step == Step::SureOwn {
                    if self.online { self.draw_offers(c, book, area) } else { self.draw_pictures(c, book, area) }
                }
                self.draw_buttons(c, book);
            }
        }

        let (title, text, yes, no, go) = match self.step {
            Step::Sure(n) => {
                let replaced: Vec<&str> = FIELDS
                    .into_iter()
                    .filter(|field| self.ticked.contains(field) && !self.is_missing(book, *field))
                    .map(Field::name)
                    .collect();
                let names = replaced.join(", ").to_lowercase();
                let text = format!("This replaces the {names} you have now. The book file stays as it is, and you can go back to its own details later.");
                ("Replace these details?", text, "REPLACE", Step::Choose(n), Action::Use(n))
            }
            Step::SureOwn => {
                let text = "The cover and details you chose for this book are forgotten.".to_string();
                ("Use the book’s own details?", text, "USE", Step::Offers, Action::Own)
            }
            _ => return,
        };
        let (r, places) = widgets::dialog(c, title, &text, &["CANCEL", yes]);
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Step(no)));
        self.touch.push((r, Action::Nothing));
        self.touch.extend(places.into_iter().zip([Action::Step(no), go]));
    }

    fn draw_buttons(&mut self, c: &mut Canvas, book: &BookInfo) {
        let h = c.height();
        let mut x = 58.0;
        if self.step != Step::Looking && (!self.online || self.step == Step::Problem) {
            let r = widgets::pill(c, x, h - 174.0, 35.0, "Search Online", None, false, true);
            self.touch.push((r, Action::Online));
            x += r.w + 15.0;
        }
        let r = widgets::pill(c, x, h - 174.0, 35.0, "Edit by Hand", None, false, true);
        self.touch.push((r, Action::Step(Step::Edit)));
        x += r.w + 15.0;
        if book.updated && matches!(self.step, Step::Offers | Step::SureOwn) {
            let r = widgets::pill(c, x, h - 174.0, 35.0, "Use the Book’s Own", None, false, true);
            self.touch.push((r, Action::Step(Step::SureOwn)));
        }
        let hint = if self.online && self.step == Step::Offers && !self.offers.is_empty() {
            "Tap the one that is your book."
        } else {
            "Searching sends the title and author to Open Library, Inventaire and Wikipedia."
        };
        let hint = c.fit(hint, plain(27.0), c.width() - 116.0);
        c.text(58.0, h - 38.0, &hint, Type { gray: 90, ..plain(27.0) }, Align::Left);
    }

    /// Each detail as it is now. Tapping one opens it for typing.
    fn draw_edit(&mut self, c: &mut Canvas, book: &BookInfo, area: Rect) {
        let (w, h) = (area.w, c.height());
        let mut y = area.y;
        for field in TEXTS {
            let most = if field == Field::Description { 9 } else { 2 };
            let (x, wide) = (300.0, w - 300.0 - 130.0);
            let value = self.value(book, field).to_string();
            let (text, gray) = if value.is_empty() { ("None", 90) } else { (value.as_str(), BLACK) };
            let (lines, _) = c.paragraph(x, y + 64.0, wide, 44.0, most, text, Type { gray, ..plain(32.0) }, None);
            c.text(58.0, y + 64.0, field.name(), bold(32.0), Align::Left);
            icons::pencil(c, w - 80.0, y + 53.0);
            let tall = 62.0 + lines.max(1) as f32 * 44.0;
            c.fill(Rect::new(0.0, y + tall - 2.0, w, 2.0), LIGHT);
            self.touch.push((Rect::new(0.0, y, w, tall), Action::Step(Step::Type(field))));
            y += tall;
        }
        let back = widgets::pill(c, 58.0, h - 174.0, 45.0, "Back", None, false, true);
        self.touch.push((back, self.back()));
        let any = self.typed != Offer::default();
        let save = widgets::pill(c, back.x + back.w + 15.0, h - 174.0, 45.0, "Save", None, any, any);
        self.touch.push((save, if any { Action::Save } else { Action::Nothing }));
        c.text(58.0, h - 38.0, "The book file is not changed.", Type { gray: GRAY - 38, ..plain(27.0) }, Align::Left);
    }

    fn draw_typing(&mut self, c: &mut Canvas, field: Field) {
        let (w, h) = (c.width(), c.height());
        self.touch.push((Rect::new(0.0, 0.0, w, h), Action::Nothing));
        let rows = if field == Field::Description { 10.0 } else { 3.0 };
        let tall = 290.0 + rows * 52.0;
        let r = Rect::new(58.0, h - keyboard::HEIGHT - 40.0 - tall, w - 116.0, tall);
        c.panel(r, 10.0, 5.0, BLACK, WHITE);
        c.text(r.x + 40.0, r.y + 78.0, field.name(), bold(42.0), Align::Left);
        c.fill(Rect::new(r.x, r.y + 112.0, r.w, 3.0), BLACK);
        let area = Rect::new(r.x + 40.0, r.y + 140.0, r.w - 80.0, rows * 52.0);
        self.text.draw(c, area, 52.0, TYPED);
        self.touch.push((Rect::new(r.x, r.y + 115.0, r.w, area.h + 40.0), Action::Text));

        let y = r.y + r.h - 44.0;
        let mut right = r.x + r.w - 50.0;
        for (name, action) in [("DONE", Action::Done(field)), ("CANCEL", Action::Step(Step::Edit))] {
            let wide = c.text(right, y, name, bold(36.0), Align::Right);
            self.touch.push((Rect::new(right - wide - 40.0, y - 70.0, wide + 80.0, 114.0), action));
            right -= wide + 90.0;
        }
        let wide = c.text(r.x + 40.0, y, "CLEAR", bold(36.0), Align::Left);
        self.touch.push((Rect::new(r.x, y - 70.0, wide + 80.0, 114.0), Action::Clear));
        let keys = self.text.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(area, key)| (area, Action::Key(key))));
    }

    /// Covers from inside the book.
    fn draw_pictures(&mut self, c: &mut Canvas, book: &BookInfo, area: Rect) {
        let (gap, columns) = (29.0, 3);
        let tall = ((area.h - 3.0 * gap) / 2.0).min(((area.w - 235.0) / columns as f32) * 1.542);
        let wide = tall / 1.542;
        let left = (area.w - columns as f32 * wide - (columns - 1) as f32 * gap) / 2.0;
        for (n, (picture, _)) in self.offers.iter().take(2 * columns).enumerate() {
            let (x, y) = (left + (n % columns) as f32 * (wide + gap), area.y + gap + (n / columns) as f32 * (tall + gap));
            let r = Rect::new(x, y, wide, tall);
            widgets::cover(c, book, picture.as_ref(), r);
            self.touch.push((r, Action::Step(Step::Choose(n))));
        }
    }

    fn draw_offers(&mut self, c: &mut Canvas, book: &BookInfo, area: Rect) {
        const ROW: f32 = 226.0;
        let rows = (area.h / ROW).max(1.0) as usize;
        self.list.begin(rows, self.offers.len());
        let bar = self.list.bar(c, area.w - 58.0, area.y + 24.0, area.h - 48.0);
        let right = area.w - if bar.is_empty() { 58.0 } else { 120.0 };
        for (row, n) in (self.list.top..self.offers.len()).take(rows).enumerate() {
            let (picture, offer) = &self.offers[n];
            let y = area.y + row as f32 * ROW;
            let place = Rect::new(58.0, y + 16.0, 126.0, 194.0);
            if picture.is_some() {
                widgets::cover(c, book, picture.as_ref(), place);
            } else {
                widgets::outline(c, place, LIGHT);
                c.text(place.x + place.w / 2.0, place.y + 105.0, "No cover", Type { gray: 90, ..plain(23.0) }, Align::Center);
            }
            let (x, wide) = (214.0, right - 214.0);
            let title = c.fit(&offer.title, bold(33.0), wide);
            c.text(x, y + 50.0, &title, bold(33.0), Align::Left);
            let about = [&offer.author, &offer.published, &offer.source].into_iter().filter(|text| !text.is_empty());
            let about = c.fit(&about.map(String::as_str).collect::<Vec<_>>().join("  |  "), plain(27.0), wide);
            c.text(x, y + 90.0, &about, plain(27.0), Align::Left);
            let (text, gray) = if offer.description.is_empty() { ("No description", 90) } else { (offer.description.as_str(), BLACK) };
            c.paragraph(x, y + 132.0, wide, 36.0, 2, text, Type { gray, ..plain(26.0) }, None);
            c.fill(Rect::new(0.0, y + ROW - 2.0, right + 20.0, 2.0), LIGHT);
            self.touch.push((Rect::new(0.0, y, right, ROW), Action::Step(Step::Choose(n))));
        }
        self.touch.extend(bar.into_iter().map(|(place, scroll)| (place, Action::Scroll(scroll))));
    }

    /// What is new beside what there is now, each with a box to tick.
    fn draw_choice(&mut self, c: &mut Canvas, book: &BookInfo, cover: Option<&Page>, n: usize, area: Rect) {
        let (w, h) = (area.w, c.height());
        let gray = |size: f32| Type { gray: 90, ..plain(size) };
        let news = self.news(book, n);
        if news.is_empty() {
            c.paragraph(58.0, area.y + 84.0, w - 116.0, 50.0, 3, "These are the details the book already has.", plain(36.0), None);
        }
        let (picture, offer) = &self.offers[n];
        let mut y = area.y;
        let mut touch = Vec::new();
        for field in &news {
            let on = self.ticked.contains(field);
            let now = field.now(book);
            let top = y;
            let (x, wide) = (360.0, w - 360.0 - 58.0);
            if *field == Field::Cover {
                let new = Rect::new(x, y + 16.0, 126.0, 194.0);
                widgets::cover(c, book, picture.as_ref(), new);
                if self.has_cover {
                    c.text(x + 156.0, y + 120.0, "replaces", gray(27.0), Align::Left);
                    widgets::cover(c, book, cover, Rect::new(x + 290.0, y + 16.0, 126.0, 194.0));
                }
                y += 226.0;
            } else {
                let most = if *field == Field::Description { 4 } else { 1 };
                let (lines, _) = c.paragraph(x, y + 54.0, wide, 42.0, most, field.of(offer), plain(31.0), None);
                y += 30.0 + lines.max(1) as f32 * 42.0;
                let now = if now.is_empty() { "None now".to_string() } else { format!("Now: {now}") };
                let now = c.fit(&now, gray(26.0), wide);
                c.text(x, y + 26.0, &now, gray(26.0), Align::Left);
                y += 52.0;
            }
            let middle = top + 44.0;
            c.panel(Rect::new(58.0, middle - 21.0, 42.0, 42.0), 6.0, 3.0, BLACK, if on { BLACK } else { WHITE });
            if on {
                c.lines(&[(67.0, middle), (76.0, middle + 10.0), (91.0, middle - 11.0)], 5.0, WHITE);
            }
            c.text(124.0, top + 55.0, field.name(), bold(33.0), Align::Left);
            c.fill(Rect::new(0.0, y - 2.0, w, 2.0), LIGHT);
            touch.push((Rect::new(0.0, top, w, y - top), Action::Tick(*field)));
        }
        self.touch.extend(touch);

        let back = widgets::pill(c, 58.0, h - 174.0, 45.0, "Back", None, false, true);
        self.touch.push((back, Action::Step(Step::Offers)));
        let any = !self.ticked.is_empty();
        let go = widgets::pill(c, back.x + back.w + 15.0, h - 174.0, 45.0, "Update", None, any, any);
        self.touch.push((go, if any { Action::Use(n) } else { Action::Nothing }));
        let from = if self.online { format!("From {}. The book file is not changed.", offer.source) } else { "The book file is not changed.".into() };
        c.text(58.0, h - 38.0, &from, Type { gray: GRAY - 38, ..plain(27.0) }, Align::Left);
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Field, Step, Update, Wish};
    use crate::canvas::Canvas;
    use crate::{BookInfo, Input, Offer};

    fn offer() -> Offer {
        Offer { source: "A library".into(), title: "Emma".into(), author: "Jane Austen".into(), published: "1815".into(), description: "Handsome, clever, and rich.".into(), cover: None }
    }

    fn tap(update: &mut Update, c: &mut Canvas, book: &BookInfo, action: Action) -> Wish {
        update.draw(c, book, None);
        let (r, _) = *update.touch.iter().rev().find(|(_, there)| *there == action).unwrap_or_else(|| panic!("no {action:?}"));
        update.input(c, book, Input::Tap { x: (r.x + 5.0) * c.scale(), y: (r.y + r.h / 2.0) * c.scale() })
    }

    #[test]
    fn only_what_is_missing_changes_without_asking() {
        let mut c = Canvas::new(1264, 1680, 300);
        let book = BookInfo { title: "Emma (scan)".into(), author: "Jane Austen".into(), ..BookInfo::default() };
        let mut update = Update::new(0, true);
        assert_eq!(tap(&mut update, &mut c, &book, Action::Nothing), Wish::Nothing);
        update.show(Ok(Vec::new()), (60, 90));
        assert_eq!(tap(&mut update, &mut c, &book, Action::Online), Wish::Search { online: true });
        update.show(Ok(vec![Offer { source: "Empty".into(), ..Offer::default() }, offer()]), (60, 90));
        assert_eq!(update.offers.len(), 1);

        tap(&mut update, &mut c, &book, Action::Step(Step::Choose(0)));
        assert_eq!(update.ticked, [Field::Published, Field::Description], "the author is the same, and there is a title");
        let filled = Offer { title: String::new(), author: String::new(), ..offer() };
        assert_eq!(tap(&mut update, &mut c, &book, Action::Use(0)), Wish::Change(Some(filled)));

        tap(&mut update, &mut c, &book, Action::Tick(Field::Title));
        assert_eq!(tap(&mut update, &mut c, &book, Action::Use(0)), Wish::Redraw);
        assert_eq!(update.step, Step::Sure(0), "a title would be replaced");
        let Wish::Change(Some(chosen)) = tap(&mut update, &mut c, &book, Action::Use(0)) else { panic!("nothing chosen") };
        assert_eq!((chosen.title.as_str(), chosen.author.as_str()), ("Emma", ""));
    }

    #[test]
    fn details_can_be_typed_while_a_search_goes_on() {
        let mut c = Canvas::new(1264, 1680, 300);
        let book = BookInfo { title: "Emma".into(), author: "Jane".into(), ..BookInfo::default() };
        let mut update = Update::new(0, true);
        tap(&mut update, &mut c, &book, Action::Step(Step::Edit));
        tap(&mut update, &mut c, &book, Action::Step(Step::Type(Field::Author)));
        update.show(Ok(vec![offer()]), (60, 90));
        assert_eq!(update.step, Step::Type(Field::Author), "typing goes on");
        for letter in " A".chars() {
            update.input(&c, &book, Input::Key(super::Key::Char(letter)));
        }
        tap(&mut update, &mut c, &book, Action::Done(Field::Author));
        // Emptied, which leaves it as it was.
        tap(&mut update, &mut c, &book, Action::Step(Step::Type(Field::Title)));
        tap(&mut update, &mut c, &book, Action::Clear);
        tap(&mut update, &mut c, &book, Action::Done(Field::Title));
        let new = Offer { author: "Jane A".into(), ..Offer::default() };
        assert_eq!(tap(&mut update, &mut c, &book, Action::Save), Wish::Change(Some(new)));
    }

    #[test]
    fn going_back_to_the_books_own_details_asks_first() {
        let mut c = Canvas::new(758, 1024, 212);
        let book = BookInfo { title: "Emma".into(), updated: true, ..BookInfo::default() };
        let mut update = Update::new(0, false);
        update.show(Ok(Vec::new()), (60, 90));
        assert_eq!(tap(&mut update, &mut c, &book, Action::Step(Step::SureOwn)), Wish::Redraw);
        assert_eq!(tap(&mut update, &mut c, &book, Action::Own), Wish::Change(None));
    }
}
