//! Opens books and draws their pages.

mod style;

use std::path::{Path, PathBuf};

use anyhow::Result;
use cre_lib::{Document, DocumentOptions, PageMargins};

pub use style::{FONT_SIZES, Margins, PageStyle, Spacing};

/// A drawn page: one byte per pixel, 0 is black.
pub struct Page {
    pub width: u32,
    pub height: u32,
    pub gray: Vec<u8>,
}

pub struct Book {
    doc: Document,
    style: PageStyle,
}

fn options(style: &PageStyle, fonts: &[PathBuf]) -> DocumentOptions {
    DocumentOptions {
        width: style.width,
        height: style.height,
        page_margin: style.top_px(),
        font_size: style.font_px(),
        font_path: fonts.first().cloned(),
        font_family: Some(style.family.clone()),
        fallback_font_paths: fonts.to_vec(),
        stylesheet: Some(style.css()),
        ..DocumentOptions::default()
    }
}

impl Book {
    /// `fonts` holds the regular, italic and bold files of the reading font, regular first.
    pub fn open(path: &Path, style: PageStyle, fonts: &[PathBuf]) -> Result<Self> {
        let options = options(&style, fonts);
        let mut doc = Document::with_options_lazy(path, &options)?;
        let side = style.side_px();
        doc.set_page_margins(PageMargins::new(side, style.top_px(), side, style.bottom_px()));
        doc.relayout(&options)?;
        Ok(Self { doc, style })
    }

    pub fn style(&self) -> &PageStyle {
        &self.style
    }

    pub fn title(&self) -> Option<String> {
        self.doc.metadata().title
    }

    /// Grows until the whole book has been laid out.
    pub fn pages(&self) -> usize {
        self.doc.page_count()
    }

    pub fn finish_layout(&mut self) -> Result<()> {
        self.doc.ensure_layout_complete()
    }

    /// Pages count from 1.
    pub fn draw(&mut self, page: usize) -> Result<Page> {
        let bitmap = self.doc.render_page(page)?;
        Ok(Page {
            width: bitmap.width,
            height: bitmap.height,
            gray: bitmap.data.to_vec(),
        })
    }

    pub fn text(&self, page: usize) -> Result<String> {
        self.doc.page_text(page)
    }

    pub fn find(&self, text: &str) -> Result<Vec<usize>> {
        Ok(self.doc.find_text(text)?.into_iter().map(|hit| hit.page).collect())
    }
}
