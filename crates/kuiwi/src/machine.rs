//! Everything about books that is the same on every device. A device only has to bring its hardware.

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use anyhow::{Context, Result};
use kuiwi_book::{Book, Family, Page, PageStyle};
use kuiwi_dict::Dictionaries;
use kuiwi_ui::state::{BookState, CloudDrive, Settings};
use kuiwi_ui::burrow::{BORN, Burrow};
use kuiwi_ui::web::{Ask, News};
use kuiwi_ui::{Blocked, BookInfo, Calibre, Clock, Elsewhere, Extra, Fetch, Host, ExtraKind, KeptKiwi, Lights, Offer, Offered, Past, Reader, Receiving, Status, Syncing, Update, Upload, Wireless};

use crate::{backup::{self, Backup}, calibre::Link, catalog::{Catalog, cloud::Uploads}, extras::Extras, fetch::Fetcher, history::History, lookup, receive::Receiver, shelf, shelf::Shelf, store::Store, sync::Sync, update::Updater, web::Web};

pub trait Hardware {
    /// Without the storage.
    fn status(&self) -> Status;
    fn set_lights(&mut self, lights: Lights);
    fn set_airplane(&mut self, on: bool);
    /// Whether someone may want to reach it.
    fn needs_wifi(&self) -> bool {
        false
    }
    fn set_clock(&mut self, clock: Clock) -> Result<()>;
    /// Called with the settings whenever they have been saved.
    fn follow(&mut self, _settings: &Settings) {}

    fn wireless(&mut self) -> Wireless;
    fn scan(&mut self);
    fn join(&mut self, name: &str, password: Option<&str>);
    fn forget_network(&mut self, name: &str);

    // Only for devices that say they have Bluetooth.
    fn set_bluetooth(&mut self, _on: bool) {}
    fn search_devices(&mut self) {}
    fn link_device(&mut self, _id: &str, _on: bool) {}
    fn forget_device(&mut self, _id: &str) {}

    // Only for devices that say they have Unkindle.
    /// Writes what may help with a problem to a file on the drive. Returns its name.
    fn save_report(&mut self) -> Result<String> {
        Ok(String::new())
    }
    fn blocked(&self) -> Blocked {
        Blocked::default()
    }

    // Only for devices that say they have SSH.
    fn start_ssh(&mut self) -> Result<()> {
        Ok(())
    }
    fn stop_ssh(&mut self) {}
    /// Has the next cable make a network.
    fn start_ssh_cable(&mut self) -> Result<()> {
        Ok(())
    }
    /// Where to reach it, and the password.
    fn ssh_login(&self) -> Option<(String, String)> {
        None
    }

    /// Whether files can come and go while Kuiwi runs, other than over Wi-Fi.
    fn shares_files(&self) -> bool {
        true
    }
}

/// What the file with everything someone has read is called.
const LIST: &str = "Reading list.csv";

fn today(clock: &Clock) -> String {
    format!("{:04}-{:02}-{:02}", clock.year, clock.month, clock.day)
}

/// Where things are.
pub struct Places {
    pub books: Vec<PathBuf>,
    /// Settings, highlights and everything else Kuiwi keeps.
    pub data: PathBuf,
    /// Where people put their `fonts` and `dictionaries`.
    pub extras: PathBuf,
    /// Kuiwi's own folder.
    pub home: PathBuf,
    pub fonts: Vec<PathBuf>,
    pub dictionary: PathBuf,
    /// The program that loads web pages, if it is there.
    pub web: PathBuf,
}

pub struct Machine<D> {
    pub device: D,
    pub shelf: Shelf,
    pub extras: Extras,
    style: PageStyle,
    /// Instead of the font in the settings.
    font: Option<String>,
    lookup: Option<lookup::Search>,
    web: Option<Web>,
    pub updater: Option<Updater>,
    calibre: Link,
    receiver: Receiver,
    pub fetcher: Fetcher,
    /// What came of the folder to drop anything into, once that is done.
    sorted: Option<std::sync::mpsc::Receiver<String>>,
    catalog: Catalog,
    pub uploads: Uploads,
    history: History,
    sync: Sync,
    /// A font that was hidden is back.
    shown: bool,
    /// The top of the drive, for files that people take from there.
    drive: PathBuf,
    /// Files could come or go over Wi-Fi the last time anyone asked.
    open: bool,
}

impl<D: Hardware> Machine<D> {
    fn backup(&self) -> Backup {
        Backup::new(today(&self.device.status().clock), self.shelf.store.settings().burrow, self.history.clone())
    }

    pub fn new(device: D, places: &Places, style: PageStyle, font: Option<String>) -> Result<Self> {
        if places.home != places.extras {
            crate::extras::bring_up(&places.home, &places.extras);
        }
        let extras = Extras::new(places.fonts.clone(), places.dictionary.clone(), &places.extras, &places.data)?;
        let mut shelf = Shelf::new(places.books.clone(), Store::open(&places.data)?);
        let mut history = History::open(&shelf.store);
        let mut settings = shelf.store.settings();
        if settings.burrow.born < BORN {
            history.start_over();
            history.save(&shelf.store);
            settings.burrow = Burrow { born: BORN, ..Burrow::default() };
            shelf.store.save_settings(&settings)?;
        }
        let sync = Sync::open(&places.data, device.status().brand.name());
        let calibre = Link::new(shelf.folder(), &places.data);
        let web = places.fonts.first().and_then(|fonts| Web::find(&places.web, &places.data.join("web"), &shelf.folder().join("Downloads"), fonts));
        let folders = extras.folders(shelf.folder());
        // What comes with them, such as licenses, is not for reading.
        shelf.leave_out = folders.fonts.iter().chain([&folders.dictionaries]).cloned().collect();
        let fetcher = Fetcher::new(folders.fonts, folders.dictionaries, extras.indexes().into());
        let catalog = Catalog::new(shelf.folder().join("Downloads"));
        Ok(Self { catalog, uploads: Uploads::default(), sync, history, shown: false, drive: places.extras.clone(), fetcher, sorted: None, device, shelf, extras, style, font, lookup: None, web, updater: Updater::new(&places.home), calibre, receiver: Receiver::default(), open: false })
    }
}

impl<D> Machine<D> {
    /// Puts away what someone dropped into the folder for that on this drive. `data` is where Kuiwi keeps things.
    pub fn sort(&mut self, drive: &Path, data: &Path) {
        self.sorted = Some(crate::sort::start(drive, self.extras.folders(self.shelf.folder()), data));
    }
}

/// Everything that decides where the pages of a book begin and end, besides its text.
fn measures(book: &Path, style: &PageStyle, fonts: &[PathBuf]) -> String {
    let stamp = |path: &Path| std::fs::metadata(path).map(|file| (file.len(), file.modified().ok())).ok();
    // Another version may lay pages out another way.
    let kuiwi = std::env::current_exe().ok().and_then(|path| stamp(&path));
    let fonts: Vec<_> = fonts.iter().map(|font| (font, std::fs::metadata(font).map_or(0, |file| file.len()))).collect();
    // The text says for itself what has changed. What its styles are is in other files, and for some kinds of book hard to tell.
    let styles = kuiwi_book::styles(book).map_or_else(|| format!("{:?}", stamp(book)), |styles| styles.to_string());
    format!("{kuiwi:?} {fonts:?} {styles} {style:?}")
}

/// Everything that decides what a page of a book looks like on the screen.
fn looks(settings: &Settings, place: &str) -> String {
    let Settings { look, progress, clock, whole_day_clock, landscape, dark, .. } = settings;
    format!("{} {look:?} {progress:?} {clock} {whole_day_clock} {landscape} {dark} {place}", env!("CARGO_PKG_VERSION"))
}

impl<D: Hardware> Host for Machine<D> {
    fn status(&self) -> Status {
        Status { storage: self.shelf.storage(), has_web: self.web.is_some(), ..self.device.status() }
    }

    fn set_lights(&mut self, lights: Lights) {
        self.device.set_lights(lights);
    }

    fn set_airplane(&mut self, on: bool) {
        self.device.set_airplane(on);
    }

    fn needs_wifi(&self) -> bool {
        let updates = matches!(self.update(), Some(Update::Looking | Update::Getting(_) | Update::Unpacking(_)));
        let open = matches!(self.calibre.state(), Calibre::Looking | Calibre::Connected { .. }) || self.receiver.state() != Receiving::Off;
        updates || open || self.lookup.is_some() || self.fetcher.is_busy() || self.uploads.is_busy() || self.sync.is_busy() || self.device.needs_wifi()
    }

    fn set_clock(&mut self, clock: Clock) -> Result<()> {
        self.device.set_clock(clock)
    }

    fn calibre(&self) -> Calibre {
        self.calibre.state()
    }

    fn connect_calibre(&mut self, on: bool) {
        if on {
            self.calibre.connect();
        } else {
            self.calibre.disconnect();
        }
    }

    fn receiving(&self) -> Receiving {
        self.receiver.state()
    }

    fn receive(&mut self, on: bool) {
        if on {
            let past = self.history.file(&self.shelf.known());
            let backup = self.backup();
            let kiwi = if backup.kiwi.earned == 0 { None } else { backup.text().ok() };
            self.receiver.start(self.extras.folders(self.shelf.folder()), self.drive.clone(), past, kiwi);
        } else {
            self.receiver.stop();
        }
    }

    fn update(&self) -> Option<Update> {
        self.updater.as_ref().map(Updater::state)
    }

    fn look_for_update(&mut self) {
        if let Some(updater) = &self.updater {
            updater.look();
        }
    }

    fn get_update(&mut self) {
        if let Some(updater) = &self.updater {
            updater.get();
        }
    }

    fn has_web(&self) -> bool {
        self.web.is_some()
    }

    fn ask_web(&mut self, ask: &Ask) -> Result<()> {
        self.web.as_mut().context("the browser is missing")?.ask(ask)
    }

    fn web_news(&mut self) -> Option<News> {
        self.web.as_mut()?.news()
    }

    fn stop_web(&mut self) {
        if let Some(web) = &mut self.web {
            web.stop();
        }
    }

    fn wireless(&mut self) -> Wireless {
        self.device.wireless()
    }

    fn scan(&mut self) {
        self.device.scan();
    }

    fn join(&mut self, name: &str, password: Option<&str>) {
        self.device.join(name, password);
    }

    fn forget_network(&mut self, name: &str) {
        self.device.forget_network(name);
    }

    fn set_bluetooth(&mut self, on: bool) {
        self.device.set_bluetooth(on);
    }

    fn search_devices(&mut self) {
        self.device.search_devices();
    }

    fn link_device(&mut self, id: &str, on: bool) {
        self.device.link_device(id, on);
    }

    fn forget_device(&mut self, id: &str) {
        self.device.forget_device(id);
    }

    fn families(&self) -> Vec<Family> {
        self.extras.families.clone()
    }

    fn dictionaries(&self) -> Rc<Dictionaries> {
        self.extras.dictionaries.clone()
    }

    fn extras(&self) -> Vec<Extra> {
        self.extras.list()
    }

    fn save_report(&mut self) -> Result<String> {
        self.device.save_report()
    }

    fn blocked(&self) -> Blocked {
        self.device.blocked()
    }

    fn start_ssh(&mut self) -> Result<()> {
        self.device.start_ssh()
    }

    fn stop_ssh(&mut self) {
        self.device.stop_ssh();
    }

    fn start_ssh_cable(&mut self) -> Result<()> {
        self.device.start_ssh_cable()
    }

    fn ssh_login(&self) -> Option<(String, String)> {
        self.device.ssh_login()
    }

    fn ask_catalog(&mut self, ask: kuiwi_ui::catalog::Ask) {
        self.catalog.ask(ask);
    }

    fn catalog_news(&mut self) -> Option<kuiwi_ui::catalog::News> {
        self.catalog.news()
    }

    fn stop_catalog(&mut self) {
        self.catalog.stop();
    }

    fn syncing(&self) -> Syncing {
        self.sync.state()
    }

    fn sync_sign_in(&mut self, name: &str, password: &str, is_new: bool) {
        self.sync.sign_in(name, password, is_new);
    }

    fn sync_sign_out(&mut self) {
        self.sync.sign_out();
    }

    fn set_sync_server(&mut self, address: &str) {
        self.sync.set_server(address);
    }

    fn left_off(&mut self, book: &BookInfo, here: Elsewhere) {
        let online = self.device.status().online;
        self.sync.left_off(book, here, online);
    }

    fn follow_sync(&mut self) {
        let device = &self.device;
        self.sync.follow(|| device.status().online);
    }

    fn ask_elsewhere(&mut self, book: &BookInfo) {
        if self.device.status().online {
            self.sync.ask(book);
        }
    }

    fn elsewhere(&mut self) -> Option<(PathBuf, Elsewhere)> {
        self.sync.found()
    }

    fn upload(&mut self, book: &BookInfo, drive: &CloudDrive) {
        self.uploads.add(&book.path, drive);
    }

    fn uploaded(&self, book: &BookInfo, drive: &CloudDrive) -> Option<Upload> {
        self.uploads.state(&book.path, drive)
    }

    fn offered(&self) -> Vec<Offered> {
        let known: Vec<String> = self.extras.families.iter().map(|family| family.name.clone()).chain(self.extras.dictionaries.names()).collect();
        // What is on the device already comes first.
        let hidden = self.extras.hidden().into_iter().map(|name| Offered {
            kind: ExtraKind::Font,
            title: name.clone(),
            name,
            group: String::new(),
            about: "On this Kindle".into(),
            look: "".into(),
            size: 0,
            state: Fetch::Ready,
        });
        hidden.chain(self.fetcher.offered(&known)).collect()
    }

    fn fetch(&mut self, kind: ExtraKind, name: &str) {
        if kind == ExtraKind::Font && self.extras.show(name) {
            self.shown = true;
        } else {
            self.fetcher.get(kind, name);
        }
    }

    fn sorted(&mut self) -> Option<String> {
        self.sorted.as_ref()?.try_recv().ok()
    }

    fn has_fetched(&mut self) -> bool {
        std::mem::take(&mut self.shown) | self.fetcher.has_come()
    }

    fn delete_extra(&mut self, extra: &Extra) -> Result<()> {
        self.extras.delete(extra)
    }

    fn has_news(&mut self) -> bool {
        let open = self.calibre.state() != Calibre::Off || self.receiver.state() != Receiving::Off;
        // Once more after it has ended, for what came last.
        let look = std::mem::replace(&mut self.open, open) || open || self.device.shares_files();
        look && (self.shelf.has_news() || self.extras.has_news())
    }

    fn export(&mut self, title: &str, text: &str) -> Result<String> {
        let path = self.shelf.store.export(title, text)?;
        Ok(path.display().to_string())
    }

    fn books(&mut self) -> Vec<BookInfo> {
        self.extras.refresh();
        let books = self.shelf.books();
        self.calibre.know(&books);
        books
    }

    fn look_into(&mut self, book: &BookInfo) -> BookInfo {
        self.shelf.look_into(&book.path)
    }

    fn cover(&mut self, book: &BookInfo, width: u32, height: u32) -> Option<Page> {
        self.shelf.cover(&book.path, width, height)
    }

    fn find_details(&mut self, book: &BookInfo, online: bool) {
        self.lookup = Some(if online {
            lookup::Search::online(&book.title, &book.author, &book.language)
        } else {
            lookup::Search::inside(book.path.clone())
        });
    }

    fn found_details(&mut self) -> Option<Result<Vec<Offer>>> {
        let answer = self.lookup.as_ref()?.answer();
        if answer.is_some() {
            self.lookup = None;
        }
        answer
    }

    fn change_details(&mut self, book: &BookInfo, new: Option<&Offer>) -> Result<()> {
        self.shelf.change_details(&book.path, new)
    }

    fn open(&mut self, book: &BookInfo, settings: &Settings) -> Result<Reader> {
        let began = std::time::Instant::now();
        let mut settings = settings.clone();
        if let Some(font) = &self.font {
            settings.look.family.clone_from(font);
        }
        // A font that has been taken away should not stop the book opening.
        if self.font.is_none() && !self.extras.families.iter().any(|family| family.name == settings.look.family) {
            settings.look.family = "Libron".into();
        }
        let mut style = self.style.clone();
        settings.look.apply(&mut style);
        if settings.landscape {
            (style.width, style.height) = (style.height, style.width);
        }
        let font = self
            .extras
            .families
            .iter()
            .find(|family| family.name == style.family)
            .with_context(|| format!("there is no font called {}", style.family))?;
        let mut state = self.shelf.state(&book.path)?;
        state.opened = shelf::now();
        style.replaced.clone_from(&state.replaced_fonts);
        style.columns = state.columns;
        let count = self.shelf.store.count(&book.path, &measures(&book.path, &style, &font.files));
        let pages = Book::open_with(&book.path, style, &font.files, state.place.as_deref(), count.as_deref())?;
        let laid_out = began.elapsed();
        state.slow = laid_out > std::time::Duration::from_secs(3);
        let reader = Reader::new(pages, book.clone(), self.families(), settings, state)?;
        println!("opened a book in {} + {} ms", laid_out.as_millis(), (began.elapsed() - laid_out).as_millis());
        Ok(reader)
    }

    fn keep_count(&mut self, book: &BookInfo, style: &PageStyle, count: &[u8]) -> Result<()> {
        let began = std::time::Instant::now();
        let Some(font) = self.extras.families.iter().find(|family| family.name == style.family) else { return Ok(()) };
        self.shelf.store.keep_count(&book.path, &measures(&book.path, style, &font.files), count)?;
        println!("kept a count of {} KB in {} ms", count.len() / 1000, began.elapsed().as_millis());
        Ok(())
    }

    fn count(&mut self, book: &BookInfo, style: &PageStyle) -> Option<Vec<u8>> {
        let font = self.extras.families.iter().find(|family| family.name == style.family)?;
        self.shelf.store.count(&book.path, &measures(&book.path, style, &font.files))
    }

    fn kept_page(&mut self, book: &BookInfo, settings: &Settings) -> Option<Page> {
        let began = std::time::Instant::now();
        let place = self.shelf.state(&book.path).ok()?.place?;
        let page = self.shelf.page(&book.path, &looks(settings, &place))?;
        println!("found the kept page in {} ms", began.elapsed().as_millis());
        Some(page)
    }

    fn keep_page(&mut self, book: &BookInfo, settings: &Settings, place: Option<&str>, page: &Page) -> Result<()> {
        place.map_or(Ok(()), |place| self.shelf.keep_page(&book.path, &looks(settings, place), page))
    }

    fn delete(&mut self, book: &BookInfo) -> Result<()> {
        if self.history.keep(book) {
            self.history.save(&self.shelf.store);
        }
        self.shelf.delete(&book.path)
    }

    fn set_finished(&mut self, book: &BookInfo, finished: bool) -> Result<()> {
        let mut state = BookState { finished, ..self.shelf.state(&book.path)? };
        // It starts over, and is no longer the book being read. Highlights and notes stay.
        if !finished {
            (state.percent, state.place, state.opened, state.parts) = (0, None, 0, Some(0));
        }
        self.history.mark(book, finished, state.is_mostly_read(), &today(&self.device.status().clock));
        self.history.save(&self.shelf.store);
        self.shelf.save(&book.path, &state)
    }

    fn history(&mut self) -> Vec<Past> {
        self.history.shown(&self.shelf.known())
    }

    fn tally(&mut self) -> kuiwi_ui::burrow::Tally {
        self.history.tally(&today(&self.device.status().clock))
    }

    fn forget_past(&mut self, n: usize) {
        self.history.forget(&self.shelf.known(), n);
        self.history.save(&self.shelf.store);
    }

    fn export_history(&mut self) -> Result<String> {
        let text = self.history.file(&self.shelf.known()).context("there is nothing on the list yet")?;
        std::fs::write(self.drive.join(LIST), text)?;
        Ok(LIST.into())
    }

    fn kept_kiwi(&mut self) -> Option<KeptKiwi> {
        Backup::open(&self.drive).ok().map(|backup| backup.about())
    }

    fn keep_kiwi(&mut self) -> Result<String> {
        self.backup().save(&self.drive)?;
        Ok(backup::NAME.into())
    }

    fn bring_kiwi(&mut self) -> Result<Burrow> {
        let backup = Backup::open(&self.drive)?;
        self.history.join(backup.read);
        self.history.save(&self.shelf.store);
        Ok(backup.kiwi)
    }

    fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        self.device.follow(settings);
        self.shelf.store.save_settings(settings)
    }

    fn save_book(&mut self, book: &BookInfo, state: &BookState) -> Result<()> {
        let device = &self.device;
        if self.history.follow(book, state.percent, state.finished, state.is_mostly_read(), || today(&device.status().clock)) {
            self.history.save(&self.shelf.store);
        }
        self.shelf.save(&book.path, state)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, fs, rc::Rc, time::Duration};

    use kuiwi_book::PageStyle;
    use kuiwi_ui::{
        Clock, Host, Lights, Shell, Status, Update, Wireless,
        state::{Settings, Updates},
    };

    use kuiwi_ui::burrow::{Room, Tally};
    use kuiwi_ui::{Canvas, Input, Place};

    use super::{Hardware, Machine, Places};

    /// Like a Kindle, where Kuiwi is closed before a computer gets at its files.
    #[derive(Default)]
    struct Alone {
        airplane: Rc<Cell<bool>>,
    }

    impl Hardware for Alone {
        fn status(&self) -> Status {
            Status::default()
        }
        fn set_lights(&mut self, _: Lights) {}
        fn set_airplane(&mut self, on: bool) {
            self.airplane.set(on);
        }
        fn set_clock(&mut self, _: Clock) -> anyhow::Result<()> {
            Ok(())
        }
        fn wireless(&mut self) -> Wireless {
            Wireless::default()
        }
        fn scan(&mut self) {}
        fn join(&mut self, _: &str, _: Option<&str>) {}
        fn forget_network(&mut self, _: &str) {}
        fn shares_files(&self) -> bool {
            false
        }
    }

    #[test]
    fn books_that_come_over_wifi_are_noticed() {
        let folder = std::env::temp_dir().join(format!("kuiwi-machine-{}", std::process::id()));
        let books = folder.join("documents");
        fs::create_dir_all(&books).unwrap();
        let none = folder.join("none");
        let places = Places { books: vec![books.clone()], data: folder.join("data"), extras: folder.clone(), home: folder.clone(), fonts: vec![], dictionary: none.clone(), web: none };
        let mut machine = Machine::new(Alone::default(), &places, PageStyle::new(600, 800, 150), None).unwrap();
        machine.books();

        fs::write(books.join("One.txt"), "One").unwrap();
        assert!(!machine.has_news(), "nothing could have come");
        machine.receive(true);
        assert!(machine.has_news());
        machine.books();
        fs::write(books.join("Two.txt"), "Two").unwrap();
        machine.receive(false);
        assert!(machine.has_news(), "it came just before the end");
        machine.books();
        assert!(!machine.has_news());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_first_kiwi_moves_out_once_and_what_was_read_stays() {
        let folder = std::env::temp_dir().join(format!("kuiwi-born-{}", std::process::id()));
        let (data, none) = (folder.join("data"), folder.join("none"));
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("settings.json"), r#"{"serif":true,"flash_every":3,"burrow":{"owned":["rug"],"spent":20,"earned":9,"seen":4}}"#).unwrap();
        fs::write(data.join("read.json"), r#"[{"title":"Emma","author":"Jane Austen","started":"2026-12-01","finished":"2026-12-30"},{"title":"Persuasion","author":"Jane Austen","started":"2026-12-30"}]"#).unwrap();
        let places = Places { books: vec![folder.join("documents")], data: data.clone(), extras: folder.clone(), home: folder.clone(), fonts: vec![], dictionary: none.clone(), web: none };
        let start = || Machine::new(Alone::default(), &places, PageStyle::new(600, 800, 150), None).unwrap();
        let mut machine = start();
        let mut settings = machine.shelf.store.settings();
        assert_eq!((settings.burrow.owned.len(), settings.burrow.earned, settings.flash_every, machine.tally().finished), (0, 0, 3, 0));
        let past: Vec<_> = machine.history().into_iter().map(|past| (past.title, past.when)).collect();
        assert_eq!(past, [("Persuasion".into(), "Reading since Dec 30, 2026".into()), ("Emma".to_string(), "Dec 1, 2026 to Dec 30, 2026".to_string())]);

        settings.burrow.owned.push("fern".into());
        machine.shelf.store.save_settings(&settings).unwrap();
        assert_eq!(start().shelf.store.settings().burrow.owned, ["fern"], "this one stays");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_kiwi_from_1_9_0_stays_and_keeps_all_it_has() {
        let folder = std::env::temp_dir().join(format!("kuiwi-stays-{}", std::process::id()));
        let (data, none) = (folder.join("data"), folder.join("none"));
        fs::create_dir_all(&data).unwrap();
        let saved = r#"{"born":1,"owned":["rug","fern","paints","armchair","table"],"wish":["cushion",40],"spent":230,"walked":17,"earned":61,"ordered":null,"unpacked":52,"treats":3,"since":1,
            "treated":49,"seen":26,"brought":58,"moved":null,"met":[2026,12,30],"planted":[12,5],"did":{"k-dances":40,"k-looks":60,"k-paints":55,"k-snail":31},"painted":4}"#;
        fs::write(data.join("settings.json"), format!(r#"{{"burrow":{saved}}}"#)).unwrap();
        let places = Places { books: vec![folder.join("documents")], data, extras: folder.clone(), home: folder.clone(), fonts: vec![], dictionary: none.clone(), web: none };
        let start = || Machine::new(Alone::default(), &places, PageStyle::new(600, 800, 150), None).unwrap();
        let machine = start();
        let mut settings = machine.shelf.store.settings();
        let before = settings.burrow.clone();
        let tally = Tally { finished: 26, ..Tally::default() };
        assert_eq!((before.owned.len(), before.earned, before.paintings(), before.tree(&tally), before.points(&tally)), (5, 61, 4, Some(5), 30));

        let clock = Clock { year: 2026, month: 12, day: 31, hour: 14, minute: 0 };
        for _ in 0..20 {
            settings.burrow.come_by();
            settings.burrow.visit(&tally);
            settings.burrow.remember(&tally, &clock, false);
        }
        machine.shelf.store.save_settings(&settings).unwrap();
        let after = start().shelf.store.settings().burrow;
        assert_eq!(after, settings.burrow, "what is new is kept too");
        assert_eq!((&after.owned, &after.wish, after.spent, after.met, after.planted), (&before.owned, &before.wish, before.spent, before.met, before.planted));
        assert!(after.earned == before.earned + 20 && after.paintings() >= 4);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_burrow_is_a_place_of_its_own() {
        let folder = std::env::temp_dir().join(format!("kuiwi-place-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let none = folder.join("none");
        let places = Places { books: vec![folder.join("documents")], data: folder.join("data"), extras: folder.clone(), home: folder.clone(), fonts: vec![], dictionary: none.clone(), web: none };
        let machine = Machine::new(Alone::default(), &places, PageStyle::new(1264, 1680, 300), None).unwrap();
        let mut c = Canvas::new(1264, 1680, 300);
        let mut shell = Shell::new(machine, Settings::default());
        let mut seen = Vec::new();
        // The menu, settings, extras, the kiwi, and back.
        for (x, y) in [(1205.0, 158.0), (900.0, 297.0), (600.0, 742.0), (600.0, 859.0), (58.0, 158.0)] {
            shell.draw(&mut c).unwrap();
            shell.input(&c, Input::Tap { x, y }).unwrap();
            shell.draw(&mut c).unwrap();
            seen.push(shell.place());
        }
        assert_eq!(seen, [Place::Library, Place::Library, Place::Library, Place::Burrow(Some(Room::First)), Place::Library]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn airplane_mode_waits_for_what_needs_wifi() {
        let folder = std::env::temp_dir().join(format!("kuiwi-airplane-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let none = folder.join("none");
        let places = Places { books: vec![folder.join("documents")], data: folder.join("data"), extras: folder.clone(), home: folder.clone(), fonts: vec![], dictionary: none.clone(), web: none };
        let turns_on = |after: Option<u32>, receiving: bool, asleep: &[u64]| {
            let airplane = Rc::new(Cell::new(false));
            let mut machine = Machine::new(Alone { airplane: airplane.clone() }, &places, PageStyle::new(600, 800, 150), None).unwrap();
            machine.receive(receiving);
            let mut shell = Shell::new(machine, Settings { airplane_after: after, ..Settings::default() });
            asleep.iter().for_each(|minutes| shell.slept(Duration::from_secs(60 * minutes)));
            airplane.get()
        };
        assert!(turns_on(Some(30), false, &[20, 10]), "asleep or not, that is half an hour");
        assert!(!turns_on(Some(30), false, &[20]));
        assert!(!turns_on(Some(30), true, &[20, 10]), "a phone may be sending books");
        assert!(!turns_on(None, false, &[600]));
        assert!(turns_on(Some(0), true, &[]), "always, whatever happens");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_newer_version_is_offered_once_a_day_and_not_after_no() {
        let folder = std::env::temp_dir().join(format!("kuiwi-newer-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("kuiwi-start"), "").unwrap();
        let none = folder.join("none");
        let places = Places { books: vec![folder.join("documents")], data: folder.join("data"), extras: folder.clone(), home: folder.clone(), fonts: vec![], dictionary: none.clone(), web: none };
        // Returns the settings after a quiet moment with version 9 around.
        let after = |updates: Updates| {
            let machine = Machine::new(Alone::default(), &places, PageStyle::new(600, 800, 150), None).unwrap();
            machine.updater.as_ref().unwrap().pretend(Update::Newer { version: "9".into(), size: 1, notes: vec![] });
            let mut shell = Shell::new(machine, Settings { updates, ..Settings::default() });
            shell.idle().unwrap();
            shell.settings().updates.clone()
        };
        let told = after(Updates::default());
        assert!(told.quiet_until > 0, "it said so");
        assert_eq!(after(told.clone()), told, "that is enough for today");
        for quiet in [Updates { skip: "9".into(), ..Updates::default() }, Updates { check: false, ..Updates::default() }] {
            assert_eq!(after(quiet.clone()), quiet);
        }
        assert!(after(Updates { skip: "8".into(), ..Updates::default() }).quiet_until > 0, "only that one was not wanted");
        assert!(after(Updates { quiet_until: u64::MAX / 2, ..Updates::default() }).quiet_until < u64::MAX / 2, "the clock was wrong then");
        fs::remove_dir_all(&folder).unwrap();
    }
}
