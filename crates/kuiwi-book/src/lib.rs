//! Opens books and draws their pages.

mod details;
mod fonts;
mod marks;
mod style;

use std::path::{Path, PathBuf};

use anyhow::Result;
use cre_lib::{Document, DocumentOptions, PageMargins};

pub use details::{Details, cover, details, is_book, is_document};
pub use fonts::{Family, families};
pub use marks::{Area, Hit, Link, Span};
pub use style::{BOLD_STEPS, FONT_SIZES, Margins, PageStyle, Spacing};

/// A drawn page: one byte per pixel, 0 is black.
#[derive(Clone)]
pub struct Page {
    pub width: u32,
    pub height: u32,
    pub gray: Vec<u8>,
    /// A cover fills the screen, with nothing drawn over it.
    pub cover: bool,
}

impl Page {
    /// Cuts away most of the paper around the text, for small copies. Covers stay whole.
    pub fn without_margins(&self) -> Page {
        if self.cover {
            return self.clone();
        }
        let (w, h) = (self.width as usize, self.height as usize);
        // The narrowest margins, less a little.
        let (side, top, bottom) = (w * 4 / 100, h * 2 / 100, h * 4 / 100);
        let gray = (top..h - bottom).flat_map(|y| &self.gray[y * w + side..(y + 1) * w - side]).copied().collect();
        Page { width: (w - 2 * side) as u32, height: (h - top - bottom) as u32, gray, cover: false }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub title: String,
    pub depth: usize,
    /// Unknown until that part of the book has been laid out.
    pub page: Option<usize>,
}

pub struct Book {
    path: PathBuf,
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

fn margins(style: &PageStyle) -> PageMargins {
    let side = style.side_px();
    PageMargins::new(side, style.top_px(), side, style.bottom_px())
}

impl Book {
    /// `fonts` holds the files of the reading font, regular first.
    pub fn open(path: &Path, style: PageStyle, fonts: &[PathBuf]) -> Result<Self> {
        let options = options(&style, fonts);
        let mut doc = Document::with_options_lazy(path, &options)?;
        doc.set_page_margins(margins(&style));
        doc.relayout(&options)?;
        doc.set_text_weight(style.weight());
        Ok(Self { path: path.into(), doc, style })
    }

    /// Changes how pages look. Returns the page that now holds `place`, which is on `page`.
    pub fn restyle(&mut self, style: PageStyle, fonts: &[PathBuf], page: usize, place: &str) -> Result<usize> {
        self.doc.go_to_page(page)?;
        self.doc.set_text_weight(style.weight());
        // Boldness moves nothing, so there is no need to lay out the book again.
        if (PageStyle { bold: style.bold, ..self.style.clone() }) == style {
            self.style = style;
            return self.page_of(place);
        }
        let options = options(&style, fonts);
        if style.family != self.style.family {
            self.doc
                .set_fonts(&cre_lib::load_font_datas(&cre_lib::resolve_font_paths(&options)?));
        }
        self.doc.set_page_margins(margins(&style));
        if self.doc.relayout(&options)? {
            self.style = style;
        } else {
            // The engine cannot change the size of its pages.
            *self = Self::open(&self.path, style, fonts)?;
        }
        self.page_of(place)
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

    pub fn is_laid_out(&self) -> bool {
        !self.doc.has_background_layout()
    }

    /// Takes in pages laid out in the background. If any were, returns where `page` has moved to.
    pub fn catch_up(&mut self, page: usize) -> Result<Option<usize>> {
        self.doc.go_to_page(page)?;
        Ok(self.doc.drain_background_layouts().then(|| self.doc.current_page()))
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
