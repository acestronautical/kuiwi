//! The reading screen: the page, and the menus over it.

mod card;
mod ending;
mod input;
mod marks;
mod menus;
mod search;
mod trail;

use std::{collections::BTreeMap, rc::Rc, time::{Duration, Instant}};

use anyhow::Result;
use kuiwi_dict::Dictionaries;
use kuiwi_book::{Area, Book, Chapter, Family, Hit, Margins, Page, PageStyle, Search, Spacing};

use crate::canvas::{Canvas, Rect};
use crate::keyboard::{Key, Keyboard};
use crate::state::{BookState, Look, Progress, Settings};
use crate::widgets::{List, Scroll};
use crate::{BookInfo, Elsewhere, Outcome, Status, burrow::News};
use card::Card;
use marks::Selected;

/// Turns to watch before saying how long the rest will take.
const TURNS_TO_LEARN: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Themes,
    Font,
    Layout,
    More,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panel {
    None,
    Menu,
    /// The menu, with more choices from its three dots.
    More,
    About,
    /// A footnote, over the page.
    Note,
    /// Looking at another page without leaving this one.
    Flip { page: usize },
    /// Nine pages at once, from `top`.
    Grid { top: usize },
    /// Where someone has been, latest first.
    Trail { top: usize },
    Contents { top: usize },
    Notes { top: usize },
    Aa(Tab),
    Fonts { top: usize },
    Progress,
    ManageThemes { top: usize },
    Bookmarks,
    /// Words are selected.
    Selected,
    Search { top: usize, typing: bool, only: Only },
    /// Typing something short: a note, a name or a page number.
    Edit,
}

impl Panel {
    /// Page flip may be past the end while pages are still being counted.
    fn within(self, pages: usize) -> Self {
        if let Panel::Flip { page } = self { Panel::Flip { page: page.min(pages) } } else { self }
    }
}

/// Which search results to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Only {
    #[default]
    All,
    Notes,
    Book,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    Note,
    NewTheme,
    RenameTheme(usize),
    Page,
}

#[derive(Clone, Debug)]
struct Edit {
    purpose: Purpose,
    text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    /// Swallows taps on a panel's empty parts.
    Nothing,
    Library,
    Quick,
    Settings,
    Burrow,
    /// Three quick taps are a look at the kiwi before it is there. Nothing says so.
    Tracks,
    TouchOff,
    Export,
    Hyphenate,
    Open(Panel),
    /// The card's own text.
    Card,
    ScrollCard(Scroll),
    /// Opens or closes the list of dictionaries.
    ChooseDictionary,
    UseDictionary(usize),
    ScrollAbout(Scroll),
    GoTo(usize),
    GoToHit(usize),
    GoToHighlight(usize),
    GoToBookmark(usize),
    /// Undoes the last jump.
    GoBack,
    FlipTo(usize),
    /// Along the page slider: where it starts, and its length.
    Slide(f32, f32),
    /// Along a scroll bar.
    Scroll(f32, f32),
    Size(usize),
    Bold(usize),
    Family(usize),
    /// The font that the book brings.
    OwnFont,
    Theme(usize),
    ShowTheme(usize),
    DeleteTheme(usize),
    Margins(Margins),
    Spacing(Spacing),
    Justify(bool),
    Progress(Progress),
    Clock,
    AboutFirst,
    AnnotationMenu,
    Landscape(bool),
    Trim,
    Columns,
    Dark(usize),
    Backwards,
    Recent(usize),
    ForgetSearches,
    Bookmark,
    Highlight,
    Unhighlight,
    SearchSelected,
    Edit(Purpose),
    Save,
    Cancel,
    Key(Key),
}

/// What is drawn on the page being read.
#[derive(Default)]
struct Marks {
    /// Each highlight on this page, by its number.
    highlights: Vec<(usize, Vec<Area>)>,
    /// Whether they were to be shown when this was worked out.
    shown: bool,
    found: Vec<Area>,
    /// The bookmark on this page.
    bookmark: Option<usize>,
}

pub struct Reader {
    /// Why the kiwi comes by, which only the shell knows.
    pub(crate) news: Option<News>,
    /// Whether someone has finished a book. Before that the kiwi and its tracks stay out of the menu.
    pub(crate) has_finished: bool,
    page_day: Option<i64>,
    /// How often its tracks were tapped in a row, and when that was.
    tapped: (u32, Instant),
    book: Book,
    info: BookInfo,
    /// A small one, for About This Book.
    pub(crate) cover: Option<Page>,
    pub(crate) families: Vec<Family>,
    chapters: Vec<Chapter>,
    page: usize,
    shown: Page,
    /// The next page, drawn while nothing else is happening.
    ahead: Option<(usize, Page)>,
    /// The page before, for turning back.
    behind: Option<(usize, Page)>,
    /// What is on the screen is a closer look at the page.
    closer: bool,
    /// Whether the page numbers on the screen are final.
    counted: bool,
    /// How many parts of the book were counted when that was last kept, and when.
    kept: (usize, Instant),
    /// Pages look different now, and may have been counted like this before.
    recount: bool,
    /// The tenths of the book that the menu says are counted.
    told: usize,
    /// What is on the screen is in an old style.
    restyled: bool,
    preview: Option<(usize, Page)>,
    /// A finger is on a slider, so the preview may lag behind.
    sliding: bool,
    /// Small pages for the grid, drawn one at a time so that slow Kindles stay responsive.
    small: BTreeMap<usize, Page>,
    small_size: (usize, usize),
    panel: Panel,
    touch: Vec<(Rect, Action)>,
    pub(crate) settings: Settings,
    state: BookState,
    changed: bool,
    turned: Instant,
    /// Worked out when first needed, and forgotten when anything moves.
    marks: Option<Marks>,
    selected: Option<Selected>,
    card: Option<Card>,
    pub(crate) dictionaries: Rc<Dictionaries>,
    /// How far the description in About This Book has been scrolled.
    about: List,
    /// A finger is choosing words.
    holding: bool,
    /// The search result just opened.
    found: Option<(String, String)>,
    /// Where a jump came from.
    came_from: Option<String>,
    /// The page that was read last. Others may have been turned or looked at since.
    read: Option<String>,
    /// Pages that a view shows as small pictures, in order.
    wanted: Vec<usize>,
    /// Those a screen further on, and then those a screen back.
    nearby: Vec<usize>,
    /// Other parts of the book were looked at in quiet moments.
    strayed: bool,
    edit: Option<Edit>,
    keyboard: Keyboard,
    query: String,
    hits: Vec<Hit>,
    /// Highlights that match the search.
    note_hits: Vec<usize>,
    /// The search that is going on. It stops when nobody looks at it, and goes on when someone comes back.
    search: Option<Search>,
    /// How many rows the open list shows, and how many it has.
    rows: (usize, usize),
}

impl Reader {
    /// `families` must include the reading font in `settings`, which the book must already use.
    pub fn new(mut book: Book, info: BookInfo, families: Vec<Family>, settings: Settings, state: BookState) -> Result<Self> {
        let mut state = state;
        if let Some(left) = state.left.take()
            && state.place.is_none()
        {
            let page = book.page_left(left.share, left.link.as_deref(), left.position)?;
            state.place = Some(book.place(page)?);
        }
        let page = state.place.as_ref().and_then(|place| book.page_of(place).ok()).unwrap_or(1);
        let shown = book.draw(page)?;
        let (parts, is_counted) = (book.laid_out().0, book.is_laid_out());
        state.read_between(0.0, 0.0);
        // Opening a book starts it.
        state.percent = state.percent.max(1);
        Ok(Self {
            panel: if settings.about && info.opened == 0 { Panel::About } else { Panel::None },
            info,
            cover: None,
            chapters: book.chapters(),
            book,
            families,
            page,
            shown,
            news: None,
            has_finished: false,
            page_day: None,
            tapped: (0, Instant::now()),
            ahead: None,
            behind: None,
            closer: false,
            counted: false,
            // One that comes back counted has nothing to keep.
            kept: (if is_counted { parts } else { 0 }, Instant::now()),
            recount: false,
            told: 0,
            restyled: false,
            preview: None,
            sliding: false,
            small: BTreeMap::new(),
            small_size: (1, 1),
            touch: Vec::new(),
            settings,
            read: state.place.clone(),
            state,
            // When it was opened is new.
            changed: true,
            turned: Instant::now(),
            marks: None,
            selected: None,
            card: None,
            dictionaries: Rc::default(),
            about: List::default(),
            holding: false,
            found: None,
            came_from: None,
            wanted: Vec::new(),
            nearby: Vec::new(),
            strayed: false,
            edit: None,
            keyboard: Keyboard::default(),
            query: String::new(),
            hits: Vec::new(),
            note_hits: Vec::new(),
            search: None,
            rows: (1, 1),
        })
    }

    /// Whether it is laid out as these settings say.
    pub(crate) fn suits(&self, settings: &Settings) -> bool {
        (&self.settings.look, self.settings.landscape) == (&settings.look, settings.landscape)
    }

    /// Starts reading again, some time after it was laid out.
    pub(crate) fn reopen(&mut self, info: BookInfo, settings: Settings) {
        self.panel = if settings.about && info.opened == 0 { Panel::About } else { Panel::None };
        (self.info, self.settings, self.changed) = (info, settings, true);
        self.state.opened = trail::now();
        self.turned = Instant::now();
        (self.card, self.selected, self.came_from) = (None, None, None);
    }

    /// The library puts the book that was read last first, even if another was opened since this one was.
    pub(crate) fn close(&mut self) {
        self.state.opened = trail::now();
        self.changed = true;
    }

    /// Takes in fonts and dictionaries that were added or deleted.
    pub fn set_extras(&mut self, families: Vec<Family>, dictionaries: Rc<Dictionaries>) -> Result<()> {
        self.dictionaries = dictionaries;
        let gone = !families.iter().any(|family| family.name == self.settings.look.family);
        self.families = families;
        if gone {
            self.restyle(Look { family: Look::default().family, ..self.settings.look.clone() })?;
        }
        Ok(())
    }

    pub fn set_size(&mut self, size: usize) -> Result<()> {
        let mut look = self.settings.look.clone();
        look.set_step(size, false);
        self.restyle(look)
    }

    pub fn page(&self) -> usize {
        self.page
    }

    /// Whether there is only a page on the screen.
    pub fn shows_page(&self) -> bool {
        self.panel == Panel::None
    }

    /// Whether the menu is open and has the kiwi in it.
    pub fn has_visitor(&self) -> bool {
        matches!(self.panel, Panel::Menu | Panel::More) && self.shows_kiwi() && self.settings.burrow.is_near()
    }

    fn shows_kiwi(&self) -> bool {
        self.settings.kiwi && self.has_finished
    }

    /// Whether what is there is only a part of the page, larger.
    pub(crate) fn is_closer(&self) -> bool {
        self.closer
    }

    /// Whether the time is on the screen.
    pub fn shows_time(&self) -> bool {
        self.settings.clock || matches!(self.panel, Panel::Menu | Panel::More | Panel::Search { .. })
    }

    /// Which chapter the page is in, where that is known.
    pub fn chapter_here(&self) -> Option<usize> {
        self.chapter(self.page)
    }

    /// Whether it is known how many pages there are.
    pub fn is_counted(&self) -> bool {
        self.book.is_laid_out()
    }

    /// Where the book opens the next time.
    pub fn place(&self) -> Option<String> {
        self.state.place.clone()
    }

    /// Pending until the host confirms the write.
    pub fn changes(&self) -> Option<(&Settings, &BookState)> {
        self.changed.then_some((&self.settings, &self.state))
    }

    pub(crate) fn saved(&mut self) {
        self.changed = false;
    }

    pub fn go_to(&mut self, page: usize) -> Result<()> {
        self.note_read();
        self.state.keep_count();
        self.show(page)?;
        self.state.place = Some(self.book.place(self.page)?);
        self.state.percent = self.percent(self.page);
        self.state.finished |= self.book.is_laid_out() && self.page == self.book.pages();
        self.changed = true;
        self.found = None;
        Ok(())
    }

    pub(crate) fn page_text(&self) -> String {
        self.book.text(self.page).unwrap_or_default()
    }

    /// Goes on from where another copy of this book was left, with the text of its page.
    pub(crate) fn carry_on(&mut self, other: &BookInfo, text: &str) -> Result<()> {
        let page = self.book.page_like(text)?;
        self.go_to(page.unwrap_or(self.book.pages() * other.percent / 100))?;
        self.state.finished |= other.finished;
        self.state.read_between(0.0, other.percent as f32 / 100.0);
        Ok(())
    }

    fn show(&mut self, page: usize) -> Result<()> {
        let page = page.clamp(1, self.book.pages().max(1));
        let pages = self.book.pages();
        let ready = [self.ahead.take(), self.behind.take()].into_iter().flatten().find(|(ready, _)| *ready == page);
        let closer = self.book.is_zoomed(page);
        let was_closer = std::mem::replace(&mut self.closer, closer);
        if !closer {
            self.book.zoom_out();
        }
        let drawn = match ready {
            Some((_, drawn)) if !closer => drawn,
            _ => self.book.draw_closer(page)?,
        };
        let before = (self.page, std::mem::replace(&mut self.shown, drawn));
        // The page just left is likely to be the next one too. Drawing may have moved it, if that part was not counted yet.
        if self.book.pages() != pages || self.restyled || was_closer {
            self.restyled = false;
        } else if page == before.0 + 1 {
            self.behind = Some(before);
        } else if page + 1 == before.0 {
            self.ahead = Some(before);
        }
        self.page = page;
        self.turned = Instant::now();
        self.marks = None;
        // Going there may have laid out more of the book, which moves later chapters.
        self.chapters = self.book.chapters();
        Ok(())
    }

    /// How much of the book comes before the end of this page, from 0 to 1.
    pub(crate) fn share(&self) -> f32 {
        self.page as f32 / self.book.pages().max(1) as f32
    }

    /// Where this is, for other devices.
    pub(crate) fn here(&self) -> Elsewhere {
        Elsewhere { device: String::new(), share: self.share(), begin: Some(self.book.share(self.page)), place: self.place(), when: trail::now() }
    }

    /// Goes to where another device left off, leaving a way back.
    pub(crate) fn go_elsewhere(&mut self, there: &Elsewhere) -> Result<()> {
        let near = match there.begin {
            Some(begin) => self.book.page_at(begin)?,
            // Rather a page too early, as nobody misses anything then.
            None => self.book.page_left((there.share - 1.0 / self.book.pages().max(1) as f32).max(0.0), None, None)?,
        };
        // Other software may count in another way, so it has to be about as far.
        let most = self.book.pages() / 20 + 2;
        let exact = there.place.as_deref().and_then(|place| self.book.page_of(place).ok()).filter(|page| page.abs_diff(near) <= most);
        // What comes before that was read there.
        self.state.read_between(0.0, there.begin.unwrap_or(there.share));
        self.jump(exact.unwrap_or(near))
    }

    /// The page on the screen is about to be turned.
    fn count_page(&mut self) {
        let pages = self.book.pages().max(1);
        let is_laid_out = self.book.is_laid_out();
        let begin = |page: usize| if is_laid_out { (page - 1) as f32 / pages as f32 } else { self.book.share(page) };
        let (from, to) = (begin(self.page), if self.page < pages { begin(self.page + 1) } else { 1.0 });
        self.state.read_between(from, to);
        if self.state.turn_page(from, to) {
            if self.settings.burrow.first_page_day.is_none() {
                self.settings.burrow.first_page_day = self.page_day;
            }
            self.settings.burrow.read_pages(1);
        }
    }

    /// Goes somewhere far, leaving a way back.
    fn jump(&mut self, page: usize) -> Result<()> {
        if page.abs_diff(self.page) > self.nearby() {
            self.stop_here(true);
        }
        if page != self.page {
            self.came_from.clone_from(&self.state.place);
        }
        self.panel = Panel::None;
        self.go_to(page)
    }

    /// Keeps counting pages while the book is not open yet.
    pub(crate) fn count(&mut self) -> Result<()> {
        if let Some(page) = self.book.catch_up(self.page)? {
            self.page = page;
            self.chapters = self.book.chapters();
            self.forget_drawn();
        }
        Ok(())
    }

    /// Work for quiet moments. Returns whether the screen should be drawn again.
    pub fn idle(&mut self) -> Result<bool> {
        if self.is_searching() {
            return self.search_on();
        }
        if let Panel::Flip { page } = self.panel.within(self.book.pages())
            && self.preview.as_ref().is_none_or(|(ready, _)| *ready != page)
        {
            self.preview = Some((page, self.book.draw(page)?));
            return Ok(true);
        }
        if let Some(page) = self.book.catch_up(self.page)? {
            self.page = page;
            self.chapters = self.book.chapters();
            self.forget_drawn();
            // Small pages have to be drawn again. Elsewhere, only the final numbers show.
            if matches!(self.panel, Panel::Grid { .. } | Panel::Trail { .. } | Panel::Flip { .. } | Panel::Contents { .. }) {
                return Ok(true);
            }
        }
        if !self.counted && self.book.is_laid_out() {
            self.counted = true;
            return Ok(true);
        }
        if !self.counted && matches!(self.panel, Panel::Menu | Panel::More) {
            let told = self.tenths();
            if std::mem::replace(&mut self.told, told) != told {
                return Ok(true);
            }
        }
        if matches!(self.panel, Panel::Grid { .. } | Panel::Trail { .. }) {
            let still = |page: &usize| !self.small.contains_key(page);
            if let Some(n) = self.wanted.iter().position(still) {
                self.draw_small(self.wanted[n])?;
                // A row at a time, as each redraw makes an e-ink screen flicker.
                return Ok(n % 3 == 2 || !self.wanted.iter().any(|page| !self.small.contains_key(page)));
            }
            // Nobody sees these yet.
            if let Some(page) = self.nearby.iter().copied().find(|page| still(page)) {
                self.draw_small(page)?;
                return Ok(false);
            }
        }
        // Several books in one can each bring another font.
        if self.state.font_chosen && self.book.own_font(self.page).is_some_and(|font| !self.state.replaced_fonts.contains(&font)) {
            self.choose_font(true);
            self.restyle(self.settings.look.clone())?;
            return Ok(true);
        }
        let next = self.page + 1;
        let ready = self.ahead.as_ref().is_some_and(|(page, _)| *page == next);
        if self.panel == Panel::None && next <= self.book.pages() && !ready {
            self.ahead = Some((next, self.book.draw(next)?));
            self.chapters = self.book.chapters();
        } else if self.panel == Panel::None && self.counted && self.page > 1 && self.behind.as_ref().is_none_or(|(page, _)| page + 1 != self.page) {
            // Going forward keeps the page that was left. This is for going back more than once.
            self.behind = Some((self.page - 1, self.book.draw(self.page - 1)?));
        } else if self.find_a_stop() {
            self.strayed = true;
        } else if std::mem::take(&mut self.strayed) {
            // The part of the book that is being read may have been put away for that. This gets it back.
            self.ahead = None;
        } else if self.panel == Panel::None {
            self.book.prepare_after(self.page)?;
        }
        Ok(false)
    }

    fn draw_small(&mut self, page: usize) -> Result<()> {
        // Each takes about 100 KB.
        const MOST: usize = 60;
        if self.small.len() >= MOST {
            let (wanted, nearby) = (&self.wanted, &self.nearby);
            self.small.retain(|page, _| wanted.contains(page) || nearby.contains(page));
        }
        let drawn = self.book.draw(page)?;
        let (w, h) = self.small_size;
        self.small.insert(page, Canvas::shrink(&drawn.without_margins(), w, h));
        Ok(())
    }

    /// How much of the book is counted.
    fn tenths(&self) -> usize {
        (self.book.laid_out().1 * 10.0) as usize
    }

    /// The count so far, when it is worth keeping: at the end, now and then before, or at once if it is about to be lost.
    pub(crate) fn take_count(&mut self, at_once: bool) -> Option<(PageStyle, Vec<u8>)> {
        const EVERY: Duration = Duration::from_secs(60);
        let (parts, since) = self.kept;
        if !(at_once || self.book.is_laid_out() || since.elapsed() >= EVERY) {
            return None;
        }
        let now = self.book.laid_out().0;
        // Not for a page or two, which come quickly.
        if now == parts || !self.book.is_laid_out() && now < parts + 8 {
            return None;
        }
        self.kept = (now, Instant::now());
        Some((self.book.style().clone(), self.book.layouts()))
    }

    /// The style whose count may be there from before, once after it was changed.
    pub(crate) fn wants_count(&mut self) -> Option<PageStyle> {
        std::mem::take(&mut self.recount).then(|| self.book.style().clone())
    }

    pub(crate) fn use_count(&mut self, count: &[u8]) {
        let place = self.book.place(self.page);
        if self.book.use_layouts(count) {
            self.kept.0 = if self.book.is_laid_out() { self.book.laid_out().0 } else { 0 };
            if let Some(page) = place.ok().and_then(|place| self.book.page_of(&place).ok()) {
                self.page = page;
            }
            self.chapters = self.book.chapters();
            self.forget_drawn();
        }
    }

    /// Whether page numbers are final and nothing on the screen is still to be drawn.
    pub fn settled(&self) -> bool {
        let drawn = match self.panel.within(self.book.pages()) {
            Panel::Grid { .. } | Panel::Trail { .. } => self.wanted.iter().all(|page| self.small.contains_key(page)),
            Panel::Flip { page } => self.preview.as_ref().is_some_and(|(ready, _)| *ready == page),
            _ => true,
        };
        drawn && !self.is_searching() && self.book.is_laid_out()
    }

    fn forget_drawn(&mut self) {
        self.ahead = None;
        self.behind = None;
        self.preview = None;
        self.small.clear();
        self.marks = None;
    }

    /// Draws the page again after someone has looked closer, or moved along it.
    fn show_closer(&mut self) -> Result<Outcome> {
        self.closer = self.book.is_zoomed(self.page);
        self.shown = self.book.draw_closer(self.page)?;
        self.marks = None;
        Ok(Outcome::Redraw)
    }

    /// Two fingers look closer at a fixed page, and change the size of other text.
    fn pinch(&mut self, from: (f32, f32), to: (f32, f32), by: f32) -> Result<Outcome> {
        if self.panel != Panel::None {
            return Ok(Outcome::Nothing);
        }
        if self.book.is_fixed() {
            return if self.book.zoom(self.page, by, from, to) { self.show_closer() } else { Ok(Outcome::Nothing) };
        }
        let fine = self.settings.fine_sizes;
        let steps = (by.ln() / 1.25f32.ln() * if fine { 2.0 } else { 1.0 }).round() as isize;
        let (size, sizes) = self.settings.look.step(fine);
        let wanted = size.saturating_add_signed(steps).clamp(1, sizes);
        if wanted == size {
            return Ok(Outcome::Nothing);
        }
        let mut look = self.settings.look.clone();
        look.set_step(wanted, fine);
        self.restyle(look)?;
        Ok(Outcome::Redraw)
    }

    /// Goes on along a page that is shown closer, and then to the next one, which is as close.
    fn turn_closer(&mut self, forward: bool) -> Result<Outcome> {
        if self.book.pan_on(self.page, forward) {
            return self.show_closer();
        }
        self.count_page();
        let number = self.book.number(self.page);
        let number = if forward { number + 1 } else { number - 1 };
        if number == 0 {
            return Ok(Outcome::Nothing);
        }
        if number > self.book.numbers() {
            self.state.finished = true;
            self.changed = true;
            return Ok(Outcome::Library);
        }
        let to = self.book.numbered(number);
        self.book.zoom_on(self.page, to, !forward);
        self.go_to(to)?;
        Ok(Outcome::Redraw)
    }

    fn turn(&mut self, forward: bool) -> Result<Outcome> {
        if self.closer {
            return self.turn_closer(forward);
        }
        let to = if forward { self.page + 1 } else { self.page.saturating_sub(1) };
        if to < 1 {
            return Ok(Outcome::Nothing);
        }
        self.count_page();
        // Even while pages are being counted, as the part on the screen always is already.
        if to > self.book.pages() {
            self.state.finished = true;
            self.changed = true;
            return Ok(Outcome::Library);
        }
        let took = self.turned.elapsed().as_secs_f32();
        // Shorter is skimming, and longer is a break.
        if forward && self.settings.times() && (5.0..300.0).contains(&took) {
            let seen = self.state.turns_seen;
            let share = if seen < TURNS_TO_LEARN { 1.0 / (seen + 1) as f32 } else { 0.1 };
            self.state.seconds_per_page += (took - self.state.seconds_per_page) * share;
            self.state.turns_seen += 1;
        }
        self.go_to(to)?;
        Ok(Outcome::Redraw)
    }

    /// Has the reader's font take the place of the one that most of the book is in, or not.
    fn choose_font(&mut self, chosen: bool) {
        self.state.font_chosen = chosen;
        self.changed = true;
        if !chosen {
            self.state.replaced_fonts.clear();
            return;
        }
        let font = self.book.own_font(self.page).or_else(|| self.book.main_font());
        self.state.replaced_fonts.extend(font.filter(|font| !self.state.replaced_fonts.contains(font)));
    }

    /// Whether the text here is in the book's own font.
    pub(super) fn shows_own_font(&self) -> bool {
        !self.state.font_chosen && self.has_own_font()
    }

    pub(super) fn has_own_font(&self) -> bool {
        self.book.own_font(self.page).is_some() || self.book.main_font().is_some()
    }

    fn restyle(&mut self, look: Look) -> Result<()> {
        let Some(family) = self.families.iter().find(|family| family.name == look.family) else {
            return Ok(());
        };
        let files = family.files.clone();
        let mut style = self.book.style().clone();
        look.apply(&mut style);
        style.replaced.clone_from(&self.state.replaced_fonts);
        style.columns = self.state.columns;
        if self.settings.landscape != (style.width > style.height) {
            (style.width, style.height) = (style.height, style.width);
        }
        // The place stays as it was, so trying sizes back and forth ends on the same page.
        let place = match &self.state.place {
            Some(place) => place.clone(),
            None => self.book.place(self.page)?,
        };
        let page = self.book.restyle(style, &files, self.page, &place)?;
        (self.recount, self.kept) = (true, (0, Instant::now()));
        self.settings.look = look;
        self.changed = true;
        self.forget_drawn();
        self.restyled = true;
        self.show(page)
    }

    fn chapter(&self, page: usize) -> Option<usize> {
        // Not every book lists its chapters in the order they come.
        let starts = self.chapters.iter().enumerate().filter_map(|(index, chapter)| Some((chapter.page?, index)));
        starts.filter(|(start, _)| *start <= page).max().map(|(_, index)| index)
    }

    pub(crate) fn finish(&mut self) {
        (self.state.finished, self.changed) = (true, true);
    }

    /// Whether someone who leaves now may have finished the book without seeing its very last page, as many have pages of other things
    /// after the end. Only says so once.
    pub(crate) fn may_be_finished(&mut self) -> bool {
        let pages = self.book.pages();
        if self.state.finished || self.state.asked || !self.book.is_laid_out() || !self.state.is_mostly_read() {
            return false;
        }
        let end = ending::ending(&self.chapters, pages).unwrap_or((pages * 98).div_ceil(100));
        if self.page < end {
            return false;
        }
        (self.state.asked, self.changed) = (true, true);
        true
    }

    /// The last page before the next chapter.
    fn chapter_end(&self, page: usize) -> usize {
        self.chapters
            .iter()
            .filter_map(|chapter| chapter.page)
            .filter(|start| *start > page)
            .min()
            .map_or(self.book.pages(), |start| start - 1)
    }

    fn percent(&self, page: usize) -> usize {
        (page * 100).div_ceil(self.book.pages().max(1)).min(100)
    }

    pub fn draw(&mut self, c: &mut Canvas, status: &Status) -> Result<()> {
        self.page_day = (status.clock.year >= 2026).then(|| crate::burrow::day(&status.clock));
        self.touch.clear();
        if let Some(family) = self.families.iter().find(|family| family.name == self.settings.look.family) {
            c.add_font(&family.name, &family.files[0]);
        }
        c.page(&self.shown);
        self.draw_marks(c)?;
        if !self.shown.cover {
            self.draw_footer(c, status);
        }
        match self.panel {
            Panel::None => {}
            Panel::Menu => self.draw_menu(c, status),
            Panel::More => {
                self.draw_menu(c, status);
                self.draw_more_menu(c, status);
            }
            Panel::About => self.draw_about(c),
            Panel::Note => self.draw_note(c),
            Panel::Flip { page } => self.draw_flip(c, page)?,
            Panel::Grid { top } => self.draw_grid(c, top),
            Panel::Trail { top } => self.draw_trail(c, status, top),
            Panel::Contents { top } => self.draw_contents(c, top),
            Panel::Notes { top } => self.draw_notes(c, top),
            Panel::Aa(tab) => self.draw_aa(c, tab),
            Panel::Fonts { top } => self.draw_fonts(c, top),
            Panel::Progress => self.draw_progress(c),
            Panel::ManageThemes { top } => self.draw_manage_themes(c, top),
            Panel::Bookmarks => self.draw_bookmarks(c),
            Panel::Selected => self.draw_selected(c)?,
            Panel::Search { top, typing, only } => self.draw_search(c, status, top, typing, only),
            Panel::Edit => self.draw_edit(c),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use kuiwi_book::{Book, PageStyle, families};

    use super::{Action, BookState, Duration, Instant, Panel, Purpose, Reader, Settings};
    use crate::canvas::Canvas;
    use crate::keyboard::Key;
    use crate::{BookInfo, Input, Status};

    fn reader(state: BookState) -> Reader {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        let families = families(&[folder.join("../../assets/fonts")]);
        let font = families.iter().find(|family| family.name == "Libron").unwrap().files.clone();
        let book = Book::open(&folder.join("tests/chapters.md"), PageStyle::new(1264, 1680, 300), &font, None).unwrap();
        Reader::new(book, BookInfo::default(), families, Settings { marks: Some(true), ..Settings::default() }, state).unwrap()
    }

    fn find(reader: &mut Reader, text: &str) -> usize {
        reader.query = text.into();
        reader.start_search();
        while reader.is_searching() {
            reader.idle().unwrap();
        }
        reader.hits[0].page
    }

    #[test]
    fn layout_choices_fit_small_screens() {
        let mut r = reader(BookState::default());
        for (w, h, dpi) in [(600, 800, 200), (800, 600, 200), (758, 1024, 212), (1264, 1680, 300)] {
            let mut c = Canvas::new(w, h, dpi);
            r.touch.clear();
            r.draw_aa(&mut c, super::Tab::Layout);
            let choices: Vec<_> = r.touch.iter().filter(|(_, a)| matches!(a, Action::Margins(_) | Action::Spacing(_) | Action::Landscape(_) | Action::Justify(_))).collect();
            assert_eq!(choices.len(), 10);
            for (rect, action) in &choices {
                assert!(rect.x >= 0.0 && rect.x + rect.w <= c.width() && rect.y >= 0.0 && rect.y + rect.h <= c.height(), "{w}: {rect:?}");
                let hit = r.touch.iter().rev().find(|(area, _)| area.contains(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0));
                assert!(hit.is_some_and(|(_, found)| found == action));
            }
        }
    }

    #[test]
    fn the_kiwi_stays_out_of_the_menu_until_a_book_is_finished() {
        let mut r = reader(BookState::default());
        r.settings.kiwi = true;
        r.settings.burrow.come_by();
        r.open(Panel::Menu);
        let mut c = Canvas::new(1264, 1680, 300);
        for finished in [false, true] {
            r.has_finished = finished;
            assert_eq!(r.has_visitor(), finished);
            r.draw(&mut c, &Status::default()).unwrap();
            assert_eq!(r.touch.iter().any(|(_, action)| matches!(action, Action::Burrow | Action::Tracks)), finished);
        }
    }

    #[test]
    fn ordinary_and_full_jar_visitors_are_distinct_and_fit_the_menu_button() {
        let mut r = reader(BookState::default());
        r.settings.kiwi = true;
        r.has_finished = true;
        r.info.title.clear();
        for (w, h, dpi) in [(1264, 1680, 300), (758, 1024, 212)] {
            let mut c = Canvas::new(w, h, dpi);
            let mut icons = std::collections::HashSet::new();
            use crate::burrow::News;
            for (news, visit) in (0..11).map(|i| (News::Hello, i)).chain((0..4).map(|i| (News::Jar, i))) {
                r.news = Some(news);
                r.settings.burrow.earned = visit as i64;
                r.settings.burrow.treats = visit;
                r.draw_menu(&mut c, &Status::default());
                let left = w as usize - (170. * c.scale()) as usize;
                let top = (219. * c.scale()) as usize;
                let rows = c.gray.chunks_exact(w as usize).skip(top).take((115. * c.scale()) as usize);
                assert!(rows.clone().all(|row| row[..left].iter().all(|&gray| gray == 255)));
                let icon: Vec<_> = rows.flat_map(|row| &row[left..]).copied().collect();
                assert!(icon.iter().any(|&gray| gray < 64));
                assert!(icons.insert(icon));
            }
        }
    }

    #[test]
    fn stops_are_found_before_anyone_looks_at_them() {
        let mut first = reader(BookState::default());
        let page = find(&mut first, "The last chapter starts here");
        let place = first.book.place(page).unwrap();
        let mut reader = reader(BookState { stops: vec![crate::state::Stop { place: place.clone(), at: 1, jumped: false }], ..BookState::default() });
        while !reader.settled() || !reader.book.knows(&place) {
            reader.idle().unwrap();
        }
        assert_eq!(reader.trail()[0].page, page);
    }

    #[test]
    fn jumping_ahead_at_once_finds_the_right_chapter() {
        let mut reader = reader(BookState::default());
        let page = find(&mut reader, "The last chapter starts here");
        reader.go_to(page).unwrap();
        let chapter = reader.chapter(reader.page()).unwrap();
        assert_eq!(reader.chapters[chapter].title, "Three");
        assert!(reader.chapters[0].page < reader.chapters[1].page, "{:?}", reader.chapters);
    }

    #[test]
    fn disabling_touch_requires_page_buttons() {
        let mut reader = reader(BookState::default());
        let mut canvas = Canvas::new(1264, 1680, 300);
        reader.open(Panel::More);
        for buttons in [true, false] {
            reader.draw(&mut canvas, &Status { buttons, ..Status::default() }).unwrap();
            assert_eq!(reader.touch.iter().any(|(_, action)| matches!(action, Action::TouchOff)), buttons);
            assert!(reader.touch.iter().any(|(_, action)| matches!(action, Action::Settings)));
        }
    }

    #[test]
    fn a_book_reopens_where_it_was_left() {
        let mut first = reader(BookState::default());
        let page = find(&mut first, "The last chapter starts here");
        first.go_to(page).unwrap();
        let state = first.changes().unwrap().1.clone();
        assert_eq!(reader(state).page(), page);
    }

    #[test]
    fn turning_back_over_read_pages_does_not_refill_the_jar() {
        let mut r = reader(BookState::default());
        r.page_day = Some(100);
        r.settings.burrow.read_pages(23);
        r.turn(true).unwrap();
        r.page_day = Some(101);
        assert_eq!(r.settings.burrow.balance(), 0);
        r.turn(false).unwrap();
        assert_eq!(r.settings.burrow.balance(), 1);
        r.turn(true).unwrap();
        r.turn(false).unwrap();
        assert_eq!((r.settings.burrow.balance(), r.settings.burrow.coin_pages), (1, 0));
        assert_eq!((r.settings.burrow.pages_read, r.settings.burrow.first_page_day), (25, Some(100)));
    }

    #[test]
    fn the_way_through_a_book_can_be_followed_back() {
        let mut reader = reader(BookState::default());
        assert!(reader.book.pages() >= 9, "{}", reader.book.pages());
        let pages = |reader: &Reader| reader.trail().iter().map(|entry| entry.page).collect::<Vec<_>>();
        let stay = |reader: &mut Reader| reader.turned = Instant::now().checked_sub(Duration::from_secs(10)).unwrap();
        // Reading to page 3, and from there to a map.
        for _ in 0..2 {
            stay(&mut reader);
            reader.turn(true).unwrap();
        }
        stay(&mut reader);
        reader.jump(9).unwrap();
        assert_eq!(pages(&reader), [3]);
        // Search results that nobody stays at.
        reader.jump(6).unwrap();
        reader.jump(1).unwrap();
        assert_eq!(reader.state.stops.len(), 1);
        // Back to page 3, and to the map again, for longer.
        reader.jump(3).unwrap();
        reader.jump(9).unwrap();
        stay(&mut reader);
        reader.jump(3).unwrap();
        assert_eq!((pages(&reader), reader.state.stops.len()), (vec![9], 2), "page 3 is on the screen");
        // The pages turn by themselves in a bag, and then it goes to sleep.
        stay(&mut reader);
        for _ in 0..3 {
            reader.turn(true).unwrap();
        }
        reader.stop_here(false);
        assert_eq!((reader.page(), pages(&reader)), (6, vec![3, 9]), "the page that was read is the latest");
        assert!(!reader.state.stops.last().unwrap().jumped);

        let canvas = &mut Canvas::new(1264, 1680, 300);
        reader.act(Action::Open(Panel::Trail { top: 0 }), 0.0, 0.0).unwrap();
        reader.draw(canvas, &Status::default()).unwrap();
        while !reader.settled() {
            reader.idle().unwrap();
        }
        assert!(reader.small.contains_key(&3) && reader.small.contains_key(&9));
        // A finger beside a mark on the slider means that mark.
        let (start, length) = (130.0, 1004.0);
        let at = |page: usize| start + (page - 1) as f32 / (reader.book.pages() - 1) as f32 * length;
        assert_eq!([at(9) + 30.0, at(3) - 30.0, at(9) + 50.0].map(|x| reader.mark_near(x, start, length)), [Some(9), Some(3), None]);
        reader.input(canvas, Input::Tap { x: 500.0, y: 150.0 }).unwrap();
        assert_eq!((reader.page(), reader.panel), (3, Panel::None));
        let again = self::reader(reader.changes().unwrap().1.clone());
        assert_eq!(pages(&again), [9], "it is kept with the book");
    }

    #[test]
    fn a_stop_travels_along_with_a_few_pages_a_night() {
        let mut reader = reader(BookState::default());
        assert_eq!(reader.nearby(), 2);
        for night in 1..=3 {
            for _ in 0..2 {
                reader.turned = Instant::now().checked_sub(Duration::from_secs(10)).unwrap();
                reader.turn(true).unwrap();
            }
            reader.turned = Instant::now().checked_sub(Duration::from_secs(10)).unwrap();
            reader.stop_here(false);
            let stops: Vec<_> = reader.state.stops.iter().map(|stop| reader.book.page_now(&stop.place).unwrap()).collect();
            assert_eq!(stops, [1 + night * 2]);
        }
    }

    #[test]
    fn trying_sizes_comes_back_to_the_same_page() {
        let mut reader = reader(BookState::default());
        reader.go_to(4).unwrap();
        for size in [9, 1, 12, 3] {
            reader.act(Action::Size(size), 0.0, 0.0).unwrap();
        }
        assert_eq!(reader.page(), 4);
    }

    #[test]
    fn bolder_text_darkens_the_page_and_keeps_the_place() {
        let mut reader = reader(BookState::default());
        reader.go_to(2).unwrap();
        let ink = |reader: &Reader| reader.shown.gray.iter().map(|gray| 255 - u64::from(*gray)).sum::<u64>();
        let (text, thin, pages) = (reader.book.text(2).unwrap(), ink(&reader), reader.book.pages());
        reader.act(Action::Bold(2), 0.0, 0.0).unwrap();
        let middle = ink(&reader);
        reader.act(Action::Bold(9), 0.0, 0.0).unwrap();
        assert_eq!(reader.settings.look.bold, 5);
        assert!(thin < middle && middle < ink(&reader));
        // Letters are further apart, so that they stay apart.
        assert!(reader.book.pages() > pages);
        reader.act(Action::Bold(0), 0.0, 0.0).unwrap();
        assert_eq!((reader.page(), reader.book.text(2).unwrap(), ink(&reader)), (2, text, thin));
    }

    #[test]
    fn the_chapter_is_the_nearest_one_before_whatever_order_they_are_listed_in() {
        let mut reader = reader(BookState::default());
        reader.chapters = [("One", 2), ("Two", 5), ("Copyright", 1)]
            .map(|(title, page)| kuiwi_book::Chapter { title: title.into(), page: Some(page), ..reader.chapters[0].clone() })
            .into();
        let name = |page: usize| reader.chapter(page).map(|index| reader.chapters[index].title.as_str());
        assert_eq!([name(1), name(4), name(5)], [Some("Copyright"), Some("One"), Some("Two")]);
        assert_eq!((reader.chapter_end(1), reader.chapter_end(3)), (1, 4));
    }

    #[test]
    fn whoever_leaves_after_the_end_is_asked_once() {
        let mut reader = reader(BookState::default());
        // Large, as that makes more pages.
        reader.set_size(14).unwrap();
        reader.book.finish_layout().unwrap();
        let pages = reader.book.pages();
        assert!(pages > 10, "{pages}");
        let end = pages - 1;
        // Going somewhere reads the chapters again.
        let go = |reader: &mut Reader, page: usize| {
            reader.go_to(page).unwrap();
            reader.chapters = [("One", 1), ("About the Author", end)].map(|(title, page)| kuiwi_book::Chapter { title: title.into(), depth: 0, page: Some(page) }).into();
        };
        go(&mut reader, end);
        assert!(!reader.may_be_finished(), "they only looked there");
        reader.state.read_between(0.0, 0.9);
        go(&mut reader, end - 1);
        assert!(!reader.may_be_finished(), "the story goes on");
        go(&mut reader, end);
        assert!(reader.may_be_finished() && !reader.may_be_finished());
        reader.state.read_again();
        reader.state.read_between(0.0, 0.9);
        assert!(reader.may_be_finished(), "another time through");
        (reader.state.asked, reader.state.finished) = (false, true);
        assert!(!reader.may_be_finished());
    }

    #[test]
    fn page_flip_follows_a_finger_along_the_slider() {
        let mut reader = reader(BookState::default());
        let mut canvas = Canvas::new(1264, 1680, 300);
        let status = Status::default();
        reader.open(Panel::Flip { page: 1 });
        reader.draw(&mut canvas, &status).unwrap();
        let (bar, _) = reader.touch.iter().rev().find(|(_, action)| matches!(action, Action::Slide(..))).unwrap();
        let (y, last) = (bar.y + bar.h / 2.0, reader.book.pages());
        let from = (130.0, y);

        assert_eq!(reader.input(&canvas, Input::Move { from, to: (1200.0, y) }).unwrap(), crate::Outcome::Redraw);
        assert_eq!(reader.panel, Panel::Flip { page: last });
        reader.draw(&mut canvas, &status).unwrap();
        assert_eq!(reader.preview.as_ref().unwrap().0, 1);
        assert_eq!(reader.input(&canvas, Input::Move { from, to: (1210.0, y) }).unwrap(), crate::Outcome::Nothing);
        assert!(reader.idle().unwrap());
        assert_eq!(reader.preview.as_ref().unwrap().0, last);

        // Anywhere else, nothing happens until the finger lifts.
        assert_eq!(reader.input(&canvas, Input::Move { from: (600.0, 600.0), to: (300.0, 600.0) }).unwrap(), crate::Outcome::Nothing);
    }

    #[test]
    fn a_held_word_can_be_highlighted_with_a_note() {
        let mut reader = reader(BookState::default());
        let mut canvas = Canvas::new(1264, 1680, 300);
        let status = Status::default();
        reader.go_to(2).unwrap();
        reader.input(&canvas, Input::Hold { x: 400.0, y: 400.0 }).unwrap();
        reader.input(&canvas, Input::Drag { x: 700.0, y: 500.0 }).unwrap();
        reader.input(&canvas, Input::Drop).unwrap();
        assert_eq!(reader.panel, Panel::Selected);
        reader.draw(&mut canvas, &status).unwrap();
        reader.act(Action::Edit(Purpose::Note), 0.0, 0.0).unwrap();
        for key in [Key::Char('H'), Key::Char('i'), Key::Enter] {
            reader.input(&canvas, Input::Key(key)).unwrap();
        }
        let highlight = &reader.state.highlights[0];
        assert_eq!(highlight.note, "Hi");
        assert!(highlight.text.split(' ').count() > 5, "{:?}", highlight.text);
        reader.draw(&mut canvas, &status).unwrap();
        assert_eq!(reader.marks.as_ref().unwrap().highlights.len(), 1);
    }

    #[test]
    fn highlighting_the_same_words_again_does_not_repeat_them() {
        let mut reader = reader(BookState::default());
        let canvas = Canvas::new(1264, 1680, 300);
        reader.go_to(2).unwrap();
        for (from, to) in [((400.0, 400.0), (700.0, 400.0)), ((600.0, 400.0), (300.0, 500.0)), ((400.0, 900.0), (700.0, 900.0))] {
            reader.input(&canvas, Input::Hold { x: from.0, y: from.1 }).unwrap();
            reader.input(&canvas, Input::Drag { x: to.0, y: to.1 }).unwrap();
            reader.input(&canvas, Input::Drop).unwrap();
            reader.act(Action::Highlight, 0.0, 0.0).unwrap();
        }
        let words: Vec<usize> = reader.state.highlights.iter().map(|h| h.text.split(' ').count()).collect();
        assert_eq!(words.len(), 2, "the first two overlap: {:?}", reader.state.highlights);
        assert!(words[0] > words[1]);
    }

    #[test]
    fn without_the_annotation_menu_several_words_are_highlighted_at_once() {
        let mut reader = reader(BookState::default());
        let canvas = Canvas::new(1264, 1680, 300);
        reader.settings.annotation_menu = false;
        reader.go_to(2).unwrap();
        reader.input(&canvas, Input::Hold { x: 400.0, y: 400.0 }).unwrap();
        reader.input(&canvas, Input::Drop).unwrap();
        assert_eq!((reader.panel, reader.state.highlights.len()), (Panel::Selected, 0), "one word still asks");
        reader.input(&canvas, Input::Drag { x: 700.0, y: 500.0 }).unwrap();
        reader.input(&canvas, Input::Hold { x: 400.0, y: 400.0 }).unwrap();
        reader.input(&canvas, Input::Drag { x: 700.0, y: 500.0 }).unwrap();
        reader.input(&canvas, Input::Drop).unwrap();
        assert_eq!((reader.panel, reader.state.highlights.len()), (Panel::None, 1));
    }

    #[test]
    fn turning_the_screen_keeps_the_place() {
        let mut reader = reader(BookState::default());
        reader.go_to(4).unwrap();
        let first = |reader: &Reader| reader.book.text(reader.page()).unwrap().split_whitespace().take(3).collect::<Vec<_>>().join(" ");
        let start = first(&reader);
        reader.act(Action::Landscape(true), 0.0, 0.0).unwrap();
        assert_eq!((reader.shown.width, reader.shown.height), (1680, 1264));
        assert!(reader.book.text(reader.page()).unwrap().contains(start.split(' ').next().unwrap()));
        reader.act(Action::Landscape(false), 0.0, 0.0).unwrap();
        assert_eq!((reader.page(), first(&reader)), (4, start));
    }

    #[test]
    fn notes_export_in_the_order_of_the_book() {
        let mut reader = reader(BookState::default());
        let canvas = Canvas::new(1264, 1680, 300);
        for (page, note) in [(4, "Later"), (2, "Sooner")] {
            reader.go_to(page).unwrap();
            reader.input(&canvas, Input::Hold { x: 400.0, y: 400.0 }).unwrap();
            reader.input(&canvas, Input::Drop).unwrap();
            reader.save_note(note.into());
        }
        let text = reader.notes_as_markdown();
        let (sooner, later) = (text.find("Sooner").unwrap(), text.find("Later").unwrap());
        assert!(sooner < later, "{text}");
        assert!(text.starts_with("# ") && text.contains("\n> ") && text.contains("Page 2"), "{text}");
    }

    #[test]
    fn turning_the_last_page_finishes_the_book_and_keeps_its_marks() {
        let mut reader = reader(BookState::default());
        let canvas = Canvas::new(1264, 1680, 300);
        reader.go_to(3).unwrap();
        reader.act(Action::Bookmark, 0.0, 0.0).unwrap();
        reader.go_to(reader.book.pages() - 1).unwrap();
        assert_eq!(reader.input(&canvas, Input::Forward).unwrap(), crate::Outcome::Redraw);
        let place = reader.place();
        assert_eq!(reader.input(&canvas, Input::Forward).unwrap(), crate::Outcome::Library);
        assert!(reader.state.finished);
        assert_eq!((reader.state.bookmarks.len(), reader.place()), (1, place));
    }

    #[test]
    fn a_bookmark_goes_on_and_off() {
        let mut reader = reader(BookState::default());
        reader.go_to(3).unwrap();
        reader.act(Action::Bookmark, 0.0, 0.0).unwrap();
        assert_eq!(reader.state.bookmarks.len(), 1);
        reader.act(Action::Size(8), 0.0, 0.0).unwrap();
        reader.act(Action::Bookmark, 0.0, 0.0).unwrap();
        assert_eq!(reader.state.bookmarks.len(), 0, "it should still be on this page at another size");
    }

    #[test]
    fn without_marks_nothing_is_marked_by_accident_and_nothing_is_lost() {
        let mut reader = reader(BookState::default());
        let canvas = Canvas::new(1264, 1680, 300);
        reader.go_to(3).unwrap();
        reader.act(Action::Bookmark, 0.0, 0.0).unwrap();
        assert_eq!(reader.trail().len(), 1);
        reader.settings.marks = Some(false);
        reader.input(&canvas, Input::Tap { x: 1240.0, y: 20.0 }).unwrap();
        assert_ne!(reader.panel, Panel::Bookmarks);
        assert_eq!(reader.state.bookmarks.len(), 1);
        assert!(reader.trail().is_empty());
    }
}
