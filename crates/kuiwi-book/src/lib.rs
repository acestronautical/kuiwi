//! Opens books and draws their pages.

mod details;
mod fonts;
mod marks;
mod style;

use std::path::{Path, PathBuf};

use anyhow::Result;
use cre_lib::{Document, DocumentOptions, PageMargins};

pub use details::{Details, cover, details, fit_cover, is_book, is_document, pictures, unmarked};
pub use fonts::{Family, families, font_files};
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
    language: Option<String>,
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
    /// Opens a book at a place, or at the beginning. `fonts` holds the files of the reading font, regular first.
    pub fn open(path: &Path, style: PageStyle, fonts: &[PathBuf], place: Option<&str>) -> Result<Self> {
        let options = options(&style, fonts);
        let mut doc = Document::with_options_unstarted(path, &options)?;
        // Nothing has been laid out yet, so this is in time for its text.
        let language = doc.metadata().language.as_deref().map(str::trim).filter(|language| !language.is_empty()).map(str::to_string);
        parley_web::set_hyphenation(language.as_deref().filter(|_| style.hyphenate));
        doc.set_page_margins(margins(&style));
        doc.set_text_weight(style.weight());
        doc.start_at(place)?;
        Ok(Self { path: path.into(), language, doc, style })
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
        parley_web::set_hyphenation(self.language.as_deref().filter(|_| style.hyphenate));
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
            *self = Self::open(&self.path, style, fonts, Some(place))?;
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Book, PageStyle, families};

    #[test]
    fn a_page_is_found_in_another_copy_of_the_book() {
        let open = |name: &str, text: &str| {
            let path = std::env::temp_dir().join(format!("kuiwi-{name}-{}.md", std::process::id()));
            std::fs::write(&path, text).unwrap();
            let fonts = families(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")]);
            Book::open(&path, PageStyle::new(600, 800, 300), &fonts[0].files, None).unwrap()
        };
        let story: String = (0..400).map(|n| format!("On day {n} the ship’s crew saw *{} whales* & nothing else.\n\n", n * 7)).collect();
        let first = open("first", &story);
        let mut second = open("second", &format!("# About this edition\n\n{}\n\n{}", "Thanks to everyone. ".repeat(200), story.replace('’', "'")));
        let text = first.text(9).unwrap();
        let page = second.page_like(&text).unwrap().unwrap();
        assert!(page > 9, "{page}");
        let day = text.split("day ").nth(1).unwrap().split(' ').next().unwrap();
        assert!(second.text(page).unwrap().contains(&format!("day {day} ")), "{day} on {page}");
        assert_eq!(second.page_like("Something that this book does not say anywhere at all, on any of its many pages.").unwrap(), None);
    }

    #[test]
    fn a_word_broken_across_lines_is_still_one_word() {
        let path = std::env::temp_dir().join(format!("kuiwi-hyphens-{}.md", std::process::id()));
        let words = 77;
        // Different amounts between, so that lines end in every part of the long word.
        let text: String = (0..words).map(|n| format!("extraordinary {}", "a ".repeat(n % 7 + 1))).collect();
        std::fs::write(&path, &text).unwrap();
        let fonts = families(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")]);
        let font = fonts.iter().find(|family| family.name == "Literata").unwrap().files.clone();
        let style = PageStyle::new(1264, 1680, 300);
        let mut book = Book::open(&path, style.clone(), &font, None).unwrap();
        let place = book.place(1).unwrap();
        let broken = |book: &mut Book| {
            let hits = book.search("extraordinary").unwrap();
            assert_eq!(hits.len(), words, "search finds broken words too");
            assert!(hits.iter().skip(1).all(|hit| hit.before.contains("a ")), "each is shown where it is");
            let split: Vec<_> = hits.iter().filter(|hit| book.areas(1, &hit.start, &hit.end).unwrap().len() == 2).cloned().collect();
            for hit in &split {
                let areas = book.areas(1, &hit.start, &hit.end).unwrap();
                // Holding either half chooses the whole word.
                for area in [areas[0], areas[1]] {
                    let word = book.word(1, area.x + area.w / 2.0, area.y + area.h / 2.0).unwrap().unwrap();
                    assert_eq!(word.text, "extraordinary");
                    assert_eq!(book.areas(1, &word.start, &word.end).unwrap(), areas);
                }
            }
            split.len()
        };
        assert_eq!(broken(&mut book), 0, "the book does not say its language");
        assert_eq!(book.search("extraordinary a a extraordinary").unwrap().len(), 11, "phrases can wrap");

        book.language = Some("en".into());
        book.restyle(PageStyle { size: 4, ..style.clone() }, &font, 1, &place).unwrap();
        assert!(broken(&mut book) > 2);
        assert_eq!(book.search("ordinary").unwrap().len(), words, "none is counted twice");
        book.restyle(PageStyle { hyphenate: false, ..style }, &font, 1, &place).unwrap();
        assert_eq!(broken(&mut book), 0);
        std::fs::remove_file(&path).unwrap();
    }
}
