//! Opens books and draws their pages.

mod details;
mod fonts;
mod marks;
mod style;

use std::path::{Path, PathBuf};

use anyhow::Result;
use cre_lib::{Document, DocumentOptions, PageMargins};

pub use details::{Details, cover, details, fit_cover, is_book, is_dictionary, is_document, pictures, unmarked};
pub use fonts::{Family, families, font_files};
pub use marks::{Area, Hit, Link, Search, Span};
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
    places: std::cell::RefCell<marks::Places>,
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
        fallback_font_paths: fonts.to_vec(),
        stylesheet: Some(style.css()),
        ..DocumentOptions::default()
    }
}

/// A number that changes with the style sheets and fonts in an EPUB. Nothing for other kinds of book.
pub fn styles(path: &Path) -> Option<u64> {
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path).ok()?)).ok()?;
    let mut sum = 0u64;
    for index in 0..zip.len() {
        let file = zip.by_index_raw(index).ok()?;
        let name = String::from_utf8_lossy(file.name_raw()).to_lowercase();
        if [".css", ".ttf", ".otf", ".woff", ".woff2"].iter().any(|end| name.ends_with(end)) {
            sum = sum.rotate_left(7).wrapping_mul(31) ^ (u64::from(file.crc32()) << 32 | file.size() & 0xFFFF_FFFF);
        }
    }
    Some(sum)
}

fn margins(style: &PageStyle) -> PageMargins {
    let side = style.side_px();
    PageMargins::new(side, style.top_px(), side, style.bottom_px())
}

impl Book {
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

#[cfg(test)]
mod tests {
    use std::{
        io::Write,
        path::Path,
        sync::{Mutex, PoisonError},
    };

    use super::{Book, PageStyle, families};

    /// How words are broken is the same for every open book, so tests with different languages take turns.
    static LANGUAGE: Mutex<()> = Mutex::new(());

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
    fn a_chosen_font_takes_the_place_of_the_main_one_of_a_book() {
        let _turn = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
        let fonts = families(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")]);
        let file = |name: &str| fonts.iter().find(|family| family.name == name).unwrap().files.clone();
        let path = std::env::temp_dir().join(format!("kuiwi-own-font-{}.epub", std::process::id()));
        // `main` and `letter` are what the text and a letter in it are in, both with a font of the book's.
        let write = |faces: &[(&str, &str)]| {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let mut add = |name: &str, bytes: &[u8]| {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(bytes).unwrap();
            };
            add("META-INF/container.xml", br#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="b.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#);
            add("b.opf", br#"<package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>S</dc:title><dc:language>en</dc:language></metadata><manifest><item id="c" href="c.xhtml" media-type="application/xhtml+xml"/><item id="s" href="s.css" media-type="text/css"/><item id="m" href="main.ttf" media-type="font/ttf"/><item id="l" href="letter.ttf" media-type="font/ttf"/></manifest><spine><itemref idref="c"/></spine></package>"#);
            let rules: String = faces.iter().map(|(name, file)| format!("@font-face {{ font-family: \"{name}\"; src: url({file}); }}\n")).collect();
            add("s.css", format!("{rules}p {{ font-family: \"Main One\", serif; }} p.letter {{ font-family: Letter, serif; }}").as_bytes());
            add("main.ttf", &std::fs::read(&file("OpenDyslexic")[0]).unwrap());
            add("letter.ttf", &std::fs::read(&file("Lexend")[0]).unwrap());
            let text = "<p>The crew saw whales and nothing else.</p>".repeat(9);
            add("c.xhtml", format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>S</title><link rel="stylesheet" type="text/css" href="s.css"/></head><body>{text}<p class="letter">Dear Anna</p></body></html>"#).as_bytes());
            zip.finish().unwrap();
        };
        let own = PageStyle::new(600, 800, 300);
        let chosen = PageStyle { replaced: vec!["Main One".into()], ..own.clone() };
        let open = |style: &PageStyle| Book::open(&path, style.clone(), &file("Libron"), None).unwrap();

        write(&[("Letter", "letter.ttf")]);
        let mut without = open(&own);
        assert_eq!(without.own_font(1), None, "a font for something special is not the book's own");
        let without = without.draw(1).unwrap().gray;

        write(&[("Main One", "main.ttf"), ("Letter", "letter.ttf")]);
        let mut book = open(&own);
        let original = book.draw(1).unwrap().gray;
        assert_eq!(book.own_font(1).as_deref(), Some("Main One"));
        assert!(original != without);
        let place = book.place(1).unwrap();
        book.restyle(chosen.clone(), &file("Libron"), 1, &place).unwrap();
        assert!(book.draw(1).unwrap().gray == without, "the letter keeps its font");
        assert_eq!(book.own_font(1).as_deref(), Some("Main One"), "it is still known, to go back to");
        assert!(open(&chosen).draw(1).unwrap().gray == without, "and after opening it again");
        book.restyle(own, &file("Libron"), 1, &place).unwrap();
        assert!(book.draw(1).unwrap().gray == original);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn pages_are_counted_once() {
        let _turn = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
        let path = std::env::temp_dir().join(format!("kuiwi-count-{}.epub", std::process::id()));
        // As a web serial that is downloaded again when there is more of it.
        let write = |chapters: usize| {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let mut add = |name: &str, text: &str| {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            };
            let list = |line: &dyn Fn(usize) -> String| (1..=chapters).map(line).collect::<String>();
            add("META-INF/container.xml", r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="b.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#);
            add("b.opf", &format!(
                r#"<package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>S</dc:title><dc:language>en</dc:language></metadata><manifest><item id="ncx" href="t.ncx" media-type="application/x-dtbncx+xml"/>{}</manifest><spine toc="ncx">{}</spine></package>"#,
                list(&|n| format!(r#"<item id="c{n}" href="c{n}.xhtml" media-type="application/xhtml+xml"/>"#)),
                list(&|n| format!(r#"<itemref idref="c{n}"/>"#)),
            ));
            add("t.ncx", &format!(r#"<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap>{}</navMap></ncx>"#, list(&|n| format!(r#"<navPoint id="p{n}"><navLabel><text>Chapter {n}</text></navLabel><content src="c{n}.xhtml"/></navPoint>"#))));
            for n in 1..=chapters {
                let days = (0..150 + n * 7).map(|day| format!("<p>On day {day} of week {n} the crew saw <i>whales</i> and nothing else.</p>")).collect::<String>();
                add(&format!("c{n}.xhtml"), &format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{n}</title></head><body><h1>Chapter {n}</h1>{days}</body></html>"#));
            }
            zip.finish().unwrap();
        };
        let fonts = families(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")]);
        let open = |style: PageStyle, place: Option<&str>, kept: Option<&[u8]>| Book::open_with(&path, style, &fonts[0].files, place, kept).unwrap();
        let style = PageStyle::new(600, 800, 300);
        let all = |book: &mut Book| {
            book.finish_layout().unwrap();
            let chapters: Vec<_> = book.chapters().into_iter().map(|chapter| (chapter.title, chapter.page)).collect();
            (book.pages(), chapters, (1..=book.pages()).step_by(17).map(|page| book.text(page).unwrap()).collect::<Vec<_>>())
        };

        write(20);
        let mut first = open(style.clone(), None, None);
        let counted = all(&mut first);
        let (parts, kept) = (first.laid_out().0, first.layouts());
        assert!(parts > 4, "{parts}");
        let place = first.place(counted.0 / 2).unwrap();

        let mut again = open(style.clone(), Some(&place), Some(&kept));
        assert_eq!((again.is_laid_out(), again.laid_out()), (true, (parts, 1.0)));
        assert_eq!(again.page_of(&place).unwrap(), counted.0 / 2);
        assert_eq!(all(&mut again), counted);
        assert_eq!(again.search("On day 5 of").unwrap().len(), first.search("On day 5 of").unwrap().len());

        // Another size, damage, and half a file are of no use, and do no harm.
        let large = PageStyle { size: 9, ..style.clone() };
        let other = all(&mut open(large.clone(), None, None));
        for (style, kept, right) in [(&large, &kept[..], &other), (&style, b"layouts1nonsense", &counted), (&style, &kept[..kept.len() / 2], &counted)] {
            let mut book = open(style.clone(), None, Some(kept));
            assert_eq!(book.laid_out().0, 1);
            assert_eq!(&all(&mut book), right);
        }

        // More chapters, of which only those are counted.
        write(24);
        let mut longer = open(style.clone(), None, Some(&kept));
        assert!((parts - 1..=parts).contains(&longer.laid_out().0) && !longer.is_laid_out(), "{:?} of {parts}", longer.laid_out());
        assert_eq!(all(&mut longer), all(&mut open(style.clone(), None, None)));

        // Back to a size from before, while the book is open.
        let page = longer.pages() / 3;
        let (place, kept, before) = (longer.place(page).unwrap(), longer.layouts(), all(&mut longer));
        longer.restyle(large, &fonts[0].files, page, &place).unwrap();
        longer.restyle(style, &fonts[0].files, 1, &place).unwrap();
        assert!(longer.use_layouts(&kept) && longer.is_laid_out());
        assert_eq!((longer.page_of(&place).unwrap(), all(&mut longer)), (page, before));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_word_broken_across_lines_is_still_one_word() {
        let _turn = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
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
