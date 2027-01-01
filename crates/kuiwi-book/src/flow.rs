//! Books whose text flows into pages of any size, laid out by the engine.

use std::path::{Path, PathBuf};

use anyhow::Result;
use cre_lib::{Document, DocumentOptions, PageMargins};

use crate::{Chapter, Page, PageStyle, marks};

pub struct Flow {
    pub(crate) path: PathBuf,
    pub(crate) language: Option<String>,
    pub(crate) doc: Document,
    pub(crate) style: PageStyle,
    pub(crate) places: std::cell::RefCell<marks::Places>,
    /// The book's own main font, in each part that was looked at.
    own_fonts: std::cell::RefCell<std::collections::HashMap<usize, Option<String>>>,
}

fn options(style: &PageStyle, fonts: &[PathBuf]) -> DocumentOptions {
    DocumentOptions {
        width: style.width,
        height: style.height,
        page_margin: style.top_px(),
        font_size: style.font_px(),
        font_path: fonts.first().cloned(),
        font_family: Some(style.family.clone()),
        fallback_font_paths: [fonts, &style.fallbacks].concat(),
        stylesheet: Some(style.css()),
        ..DocumentOptions::default()
    }
}

fn margins(style: &PageStyle) -> PageMargins {
    let side = style.side_px();
    PageMargins::new(side, style.top_px(), side, style.bottom_px())
}

impl Flow {
    /// Opens a book at a place, or at the beginning. `fonts` holds the files of the reading font, regular first.
    pub fn open(path: &Path, style: PageStyle, fonts: &[PathBuf], place: Option<&str>) -> Result<Self> {
        Self::open_with(path, style, fonts, place, None)
    }

    /// The same, with what `layouts` gave for this style before, so that not all pages have to be counted again.
    pub fn open_with(path: &Path, style: PageStyle, fonts: &[PathBuf], place: Option<&str>, kept: Option<&[u8]>) -> Result<Self> {
        let options = options(&style, fonts);
        let mut doc = Document::with_options_unstarted(path, &options)?;
        // Nothing has been laid out yet, so this is in time for its text.
        let language = doc.metadata().language.as_deref().map(str::trim).filter(|language| !language.is_empty()).map(str::to_string);
        parley_web::set_hyphenation(language.as_deref().filter(|_| style.hyphenate));
        doc.set_page_margins(margins(&style));
        doc.set_text_weight(style.weight());
        doc.replace_fonts(&style.replaced);
        doc.start_at_with(place, kept)?;
        Ok(Self { path: path.into(), language, doc, style, places: Default::default(), own_fonts: Default::default() })
    }

    /// Changes how pages look. Returns the page that now holds `place`, which is on `page`.
    pub fn restyle(&mut self, style: PageStyle, fonts: &[PathBuf], page: usize, place: &str) -> Result<usize> {
        self.doc.go_to_page(page)?;
        self.doc.set_text_weight(style.weight());
        if self.style == style {
            return self.page_of(place);
        }
        parley_web::set_hyphenation(self.language.as_deref().filter(|_| style.hyphenate));
        let options = options(&style, fonts);
        if style.family != self.style.family {
            self.doc
                .set_fonts(&cre_lib::load_font_datas(&cre_lib::resolve_font_paths(&options)?));
        }
        self.doc.replace_fonts(&style.replaced);
        self.places = Default::default();
        self.doc.set_page_margins(margins(&style));
        if self.doc.relayout(&options)? {
            self.style = style;
        } else {
            // The engine cannot change the size of its pages.
            *self = Self::open(&self.path, style, fonts, Some(place))?;
        }
        self.page_of(place)
    }

    /// The book's own font that the text around a page is in, whether or not it is replaced now. Nothing if most of that is in the
    /// reader's font anyway.
    pub fn own_font(&self, page: usize) -> Option<String> {
        if self.doc.embedded_font_list().is_empty() {
            return None;
        }
        let part = self.doc.chunk_of_page(page)?;
        self.own_fonts.borrow_mut().entry(part).or_insert_with(|| self.doc.main_font(part)).clone()
    }

    /// The same for the book as a whole, going by its middle, as it may begin with a cover and a few titles.
    pub fn main_font(&self) -> Option<String> {
        self.own_font(self.pages() / 2)
    }

    /// The file of one of the book's own fonts, for showing what it looks like with some words. Nothing if it cannot write those, as
    /// books often leave out letters they do not use.
    pub fn font_file(&self, family: &str, words: &str) -> Option<Vec<u8>> {
        // It is copied, and some for Chinese or Japanese are huge.
        const MOST: usize = 4 << 20;
        let file = self.doc.font_file(family)?;
        (file.len() <= MOST && cre_lib::fonts::has_letters(&file, words)).then(|| file.to_vec())
    }

    pub fn style(&self) -> &PageStyle {
        &self.style
    }


    /// An estimate until the whole book has been laid out.
    pub fn pages(&self) -> usize {
        self.doc.page_count()
    }

    pub fn finish_layout(&mut self) -> Result<()> {
        self.doc.ensure_layout_complete()
    }

    /// Where every page counted so far begins and ends.
    pub fn layouts(&self) -> Vec<u8> {
        self.doc.layouts()
    }

    /// Takes in what `layouts` gave for this style before. Returns whether that was of any use.
    pub fn use_layouts(&mut self, kept: &[u8]) -> bool {
        self.places = Default::default();
        self.doc.use_layouts(kept)
    }

    /// How many parts of the book are counted, and how much of its text that is, from 0 to 1.
    pub fn laid_out(&self) -> (usize, f32) {
        self.doc.laid_out()
    }

    pub fn is_laid_out(&self) -> bool {
        !self.doc.has_background_layout()
    }

    /// Takes in pages laid out in the background. If any were, returns where `page` has moved to.
    pub fn catch_up(&mut self, page: usize) -> Result<Option<usize>> {
        self.doc.go_to_page(page)?;
        Ok(self.doc.drain_background_layouts().then(|| self.doc.current_page()))
    }

    /// Gets the part of the book after this page ready. Returns whether there was anything to do.
    pub fn prepare_after(&self, page: usize) -> Result<bool> {
        self.doc.prepare_after(page)
    }

    pub fn chapters(&self) -> Vec<Chapter> {
        self.doc
            .toc()
            .into_iter()
            .map(|entry| Chapter {
                title: entry.title,
                depth: entry.depth,
                page: entry.page,
            })
            .collect()
    }

    fn cover(&self) -> Option<Page> {
        let (width, height) = (self.style.width, self.style.height);
        let picture = image::load_from_memory(&self.doc.cover_image()?).ok()?;
        let fitted = picture.resize(width, height, image::imageops::FilterType::Triangle).to_luma8();
        let mut screen = image::GrayImage::from_pixel(width, height, image::Luma([255]));
        let (x, y) = ((width - fitted.width()) / 2, (height - fitted.height()) / 2);
        image::imageops::replace(&mut screen, &fitted, x.into(), y.into());
        Some(Page { width, height, gray: screen.into_raw(), cover: true })
    }

    /// Pages count from 1.
    pub fn draw(&mut self, page: usize) -> Result<Page> {
        if page == 1
            && self.text(1)?.trim().is_empty()
            && let Some(cover) = self.cover()
        {
            return Ok(cover);
        }
        let bitmap = self.doc.render_page(page)?;
        Ok(Page {
            width: bitmap.width,
            height: bitmap.height,
            gray: bitmap.data,
            cover: false,
        })
    }

    pub fn text(&self, page: usize) -> Result<String> {
        self.doc.page_text(page)
    }
}
