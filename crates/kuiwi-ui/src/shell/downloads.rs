//! Coordinate the browser and catalog with the local library.

use anyhow::Result;

use super::{Later, Question, Shell};
use crate::catalog::{self, Catalog};
use crate::web::{self, Browser};
use crate::Host;

impl<H: Host> Shell<H> {
    pub(super) fn open_web(&mut self) {
        self.settings_screen = None;
        self.web.get_or_insert_with(Browser::new);
    }

    /// Does what the web browser wants. Returns whether the screen should be drawn again.
    pub(super) fn do_for_web(&mut self, wish: web::Wish) -> bool {
        match wish {
            web::Wish::Nothing => return false,
            web::Wish::Redraw => {}
            web::Wish::Close => {
                self.web = None;
                self.host.stop_web();
                self.look_again();
            }
            web::Wish::Quick => self.quick = Some(Vec::new()),
            web::Wish::Stop => self.host.stop_web(),
            web::Wish::Saved(name) => {
                self.look_again();
                let found = self.library.books.iter().position(|book| book.path.file_name().is_some_and(|file| file == name.as_str()));
                let Some(index) = found else {
                    self.say("Added to your library", format!("{name} is in your library."));
                    return true;
                };
                let book = self.host.look_into(&self.library.books[index]);
                self.ask("Added to your library", format!("{} is in your library. Do you want to read it now?", book.title), Question::Read(book.path.clone()));
                self.library.books[index] = book;
            }
            web::Wish::Say(title, text) => {
                self.look_again();
                self.say(title, text);
            }
            web::Wish::Ask(ask @ web::Ask::Open { .. }) => self.online(Later::Web(ask)),
            web::Wish::Ask(ask) => return self.ask_web(&ask),
        }
        true
    }

    /// Returns whether the screen should be drawn again.
    pub(super) fn ask_web(&mut self, ask: &web::Ask) -> bool {
        match (self.host.ask_web(ask), &mut self.web) {
            (Err(e), Some(web)) => {
                let wish = web.hear(web::News::Failed { why: format!("{e:#}.") });
                self.do_for_web(wish)
            }
            _ => matches!(ask, web::Ask::Open { .. }),
        }
    }

    /// Leaves the web browser for a book that it downloaded.
    pub(super) fn read_from_web(&mut self, path: &std::path::Path) -> Result<()> {
        self.web = None;
        self.host.stop_web();
        if self.reader.is_some() {
            self.close_book()?;
        }
        self.look_again();
        // It opens once the library has been drawn.
        self.library.opening = self.library.books.iter().position(|book| book.path == path).map(|index| (index, false));
        Ok(())
    }

    /// Opens a book that was downloaded, or is in the library already.
    fn read_from_catalog(&mut self, path: &std::path::Path) -> Result<()> {
        self.settings_screen = None;
        self.close_catalog();
        self.read_from_web(path)
    }

    pub(super) fn close_catalog(&mut self) {
        self.catalog = None;
        self.host.stop_catalog();
    }

    pub(super) fn do_for_catalog(&mut self, wish: catalog::Wish) -> Result<bool> {
        match wish {
            catalog::Wish::Nothing => return Ok(false),
            catalog::Wish::Redraw => {}
            catalog::Wish::Close => self.close_catalog(),
            catalog::Wish::Quick => self.quick = Some(Vec::new()),
            catalog::Wish::Read(path) => self.read_from_catalog(&path)?,
            catalog::Wish::Look => self.look_again(),
        }
        self.ask_for_catalog();
        Ok(true)
    }

    pub(super) fn ask_for_catalog(&mut self) {
        let asks = self.catalog.as_mut().map(Catalog::asks).unwrap_or_default();
        // Covers can be missing.
        if asks.iter().all(|ask| matches!(ask, catalog::Ask::Cover { .. })) || !self.host.status().airplane {
            asks.into_iter().for_each(|ask| self.host.ask_catalog(ask));
        } else {
            self.online(Later::Catalog(asks));
        }
    }

    /// Takes in what the web browser has loaded.
    pub(super) fn follow_web(&mut self) -> bool {
        let mut redraw = false;
        // Only as much as can be shown at once.
        while !redraw && let Some(news) = self.host.web_news() {
            let Some(web) = &mut self.web else { break };
            let wish = web.hear(news);
            redraw = self.do_for_web(wish);
        }
        redraw
    }
}
