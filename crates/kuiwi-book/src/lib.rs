//! Opens books and draws their pages.

mod book;
mod details;
mod fixed;
mod flow;
mod fonts;
mod marks;
mod style;

use std::path::Path;

pub use book::Book;
pub use details::{Details, cover, details, fit_cover, is_book, is_dictionary, is_document, grays, layer, pictures, text_length, unmarked};
pub use fonts::{Family, fallbacks, families, font_files};
pub use marks::{Area, Hit, Link, Search, Span};
pub use style::{BOLD_STEPS, DARK_STEPS, FINE_SIZES, FONT_SIZES, Margins, PageStyle, Spacing, fine_step, from_fine_step};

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
        // Fixed pages may come closer to the edge.
        let is_paper = |x: usize| self.gray[x..].iter().step_by(w * 2).all(|gray| *gray > 200);
        let side = (0..side).find(|x| !is_paper(*x) || !is_paper(w - 1 - x)).unwrap_or(side);
        let gray = (top..h - bottom).flat_map(|y| &self.gray[y * w + side..(y + 1) * w - side]).copied().collect();
        Page { width: (w - 2 * side) as u32, height: (h - top - bottom) as u32, gray, cover: false }
    }
}

impl Page {
    /// A cover as a JPEG, which takes a fraction of the space.
    pub fn packed(&self) -> Option<Vec<u8>> {
        let mut file = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 88);
        image::ImageEncoder::write_image(encoder, &self.gray, self.width, self.height, image::ExtendedColorType::L8).ok()?;
        Some(file)
    }

    /// The cover that `packed` made this from.
    pub fn unpacked(file: &[u8]) -> Option<Page> {
        let picture = image::load_from_memory_with_format(file, image::ImageFormat::Jpeg).ok()?.into_luma8();
        Some(Page { width: picture.width(), height: picture.height(), gray: picture.into_raw(), cover: true })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub title: String,
    pub depth: usize,
    /// Unknown until that part of the book has been laid out.
    pub page: Option<usize>,
}

/// A number that changes with the style sheets and fonts in an EPUB. Nothing for other kinds of book.
pub fn styles(path: &Path) -> Option<u64> {
    let zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path).ok()?)).ok()?;
    let mut sum = 0u64;
    for index in 0..zip.len() {
        // The central directory has everything we need, without seeking to each file.
        let file = zip.by_index_data(index).ok()?;
        let name = file.name_raw();
        let Some(dot) = name.iter().rposition(|byte| *byte == b'.') else { continue };
        if [".css", ".ttf", ".otf", ".woff", ".woff2"].iter().any(|end| name[dot..].eq_ignore_ascii_case(end.as_bytes())) {
            sum = sum.rotate_left(7).wrapping_mul(31) ^ (u64::from(file.crc32()) << 32 | file.size() & 0xFFFF_FFFF);
        }
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use std::{
        io::Write,
        path::Path,
        sync::{Mutex, PoisonError},
    };

    use super::{Book, PageStyle, families};

    /// Opening or restyling any flowing book sets the process-wide hyphenation language.
    static LANGUAGE: Mutex<()> = Mutex::new(());

    #[test]
    fn a_page_is_found_in_another_copy_of_the_book() {
        let _turn = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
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
    fn books_in_other_writing_are_not_blank() {
        let _turn = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let font = families(&[assets.join("fonts")]).into_iter().find(|family| family.name == "Libron").unwrap().files;
        let style = PageStyle { fallbacks: super::fallbacks(&assets.join("symbols")), ..PageStyle::new(600, 800, 300) };
        let path = std::env::temp_dir().join(format!("kuiwi-writing-{}.md", std::process::id()));
        for text in ["此开卷第一回也", "吾輩は猫である", "아내가 채식을", "كان يا ما كان", "พลอยเป็นลูกสาว", "होरीराम ने दोनों"] {
            std::fs::write(&path, text).unwrap();
            let ink = |style: PageStyle| {
                let page = Book::open(&path, style, &font, None).unwrap().draw(1).unwrap();
                page.gray.iter().filter(|gray| **gray < 128).count()
            };
            let (with, without) = (ink(style.clone()), ink(PageStyle::new(600, 800, 300)));
            assert!(with > without + 500, "{text}: {with}, {without}");
        }
        let _ = std::fs::remove_file(&path);
    }

    /// Some books begin each chapter with a heading that is only there for the contents.
    #[test]
    fn an_empty_heading_does_not_take_in_the_chapter() {
        let _turn = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
        let font = families(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")]).into_iter().find(|family| family.name == "Libron").unwrap().files;
        let open = |name: &str, heading: &str| {
            let path = std::env::temp_dir().join(format!("kuiwi-heading-{name}-{}.epub", std::process::id()));
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let mut add = |name: &str, text: &str| {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            };
            add("META-INF/container.xml", r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="b.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#);
            add("b.opf", r#"<package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>S</dc:title></metadata><manifest><item id="n" href="t.ncx" media-type="application/x-dtbncx+xml"/><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/></manifest><spine toc="n"><itemref idref="a"/><itemref idref="b"/></spine></package>"#);
            add("t.ncx", r#"<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap><navPoint id="1"><navLabel><text>One</text></navLabel><content src="a.xhtml#here"/></navPoint><navPoint id="2"><navLabel><text>Two</text></navLabel><content src="b.xhtml#here"/></navPoint></navMap></ncx>"#);
            for (file, word) in [("a.xhtml", "whales"), ("b.xhtml", "ships")] {
                let text: String = (1..=60).map(|n| format!("<p>On day {n} the crew saw {word} and nothing else for as long as the light lasted.</p>")).collect();
                add(file, &format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>S</title></head><body><div>{heading}{text}</div></body></html>"#));
            }
            zip.finish().unwrap();
            Book::open(&path, PageStyle::new(600, 800, 150), &font, None).unwrap()
        };
        let mut empty = open("empty", r#"<h1 id="here" title="One"/>"#);
        let plain = open("plain", r#"<a id="here"></a>"#);
        assert_eq!(empty.text(1).unwrap(), plain.text(1).unwrap(), "as large as without one");
        let chapters: Vec<_> = empty.chapters().into_iter().map(|chapter| chapter.page).collect();
        assert_eq!(chapters, plain.chapters().into_iter().map(|chapter| chapter.page).collect::<Vec<_>>());
        // How versions up to 1.9 wrote down where someone was.
        let page = empty.page_of("/body/DocFragment[2]/body/div[1]/h1[1]/p[40]/text().5").unwrap();
        let text = empty.text(page).unwrap();
        assert!(text.contains("day 40 ") && page > 1, "{page}: {text}");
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
            // Keep two chapters above the 32 KiB packing limit without laying out thousands of lines.
            let padding = "x".repeat(17 * 1024);
            for n in 1..=chapters {
                let length = if n == 1 { 48 } else { 12 + n };
                let days = (0..length).map(|day| format!("<p>On day {day} of week {n} the crew saw <i>whales</i> and nothing else.</p>")).collect::<String>();
                add(&format!("c{n}.xhtml"), &format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{n}</title></head><body><h1 data-note="{padding}">Chapter {n}</h1>{days}</body></html>"#));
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

        write(8);
        let mut imported = open(style.clone(), None, None);
        let near_end = imported.page_left(1.0, None, None).unwrap();
        assert_eq!(near_end, imported.pages() - 1);
        let anchor = imported.place(near_end).unwrap();
        assert_eq!(imported.page_of(&anchor).unwrap(), near_end);
        assert!(!imported.is_laid_out());
        let mut first = open(style.clone(), None, None);
        let counted = all(&mut first);
        let mut page = near_end;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !imported.is_laid_out() {
            assert!(std::time::Instant::now() < deadline);
            let count = imported.pages();
            imported.draw(page).unwrap();
            assert_eq!(imported.pages(), count, "painting must not renumber the book");
            if let Some(moved) = imported.catch_up(page).unwrap() {
                page = moved;
                assert_eq!(imported.page_of(&anchor).unwrap(), page);
            }
        }
        assert!(page < near_end);
        assert_eq!(page, imported.pages() - 1);
        let (parts, kept) = (first.laid_out().0, first.layouts());
        assert!(parts > 4, "{parts}");
        let place = first.place(counted.0 / 2).unwrap();

        let mut again = open(style.clone(), Some(&place), Some(&kept));
        assert_eq!((again.is_laid_out(), again.laid_out()), (true, (parts, 1.0)));
        assert_eq!(again.page_of(&place).unwrap(), counted.0 / 2);
        assert_eq!(all(&mut again), counted);
        assert_eq!(first.search("On day 5 of").unwrap().len(), 8);
        assert_eq!(again.search("On day 5 of").unwrap().len(), 8);

        // Another size, damage, and half a file are of no use, and do no harm.
        let large = PageStyle { size: 9, ..style.clone() };
        let other = all(&mut open(large.clone(), None, None));
        for (style, kept, right) in [(&large, &kept[..], &other), (&style, b"layouts1nonsense", &counted), (&style, &kept[..kept.len() / 2], &counted)] {
            let mut book = open(style.clone(), None, Some(kept));
            assert_eq!(book.laid_out().0, 1);
            assert_eq!(&all(&mut book), right);
        }

        // More chapters, of which only those are counted.
        write(10);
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

        book.set_language("en");
        book.restyle(PageStyle { size: 4, ..style.clone() }, &font, 1, &place).unwrap();
        assert!(broken(&mut book) > 2);
        assert_eq!(book.search("ordinary").unwrap().len(), words, "none is counted twice");
        book.restyle(PageStyle { hyphenate: false, ..style }, &font, 1, &place).unwrap();
        assert_eq!(broken(&mut book), 0);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_share_of_the_text_leads_to_the_same_words_in_any_size() {
        let _turn = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fonts = families(&[folder.join("assets/fonts")]);
        let open = |size: u32| {
            let mut style = PageStyle::new(600, 800, 300);
            style.size += size as usize;
            let mut book = Book::open(&folder.join("demo/books/pg11.epub"), style, &fonts[0].files, None).unwrap();
            book.finish_layout().unwrap();
            book
        };
        let (mut small, mut large) = (open(0), open(4));
        assert!(small.pages() < large.pages());
        for page in 1..=small.pages() {
            let share = small.share(page);
            // Without hyphens, as lines break elsewhere.
            let letters = |text: String| text.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            let here = letters(small.text(page).unwrap());
            // One with nothing but a picture counts as the end of the page before.
            assert!(here.is_empty() || small.page_at(share).unwrap() == page, "page {page}");
            if here.is_ascii() && here.len() > 200 {
                let there = large.page_at(share).unwrap();
                let mut near: String = (there.max(2) - 1..=there).map(|page| letters(large.text(page).unwrap())).collect();
                // They may begin in the last line of that page.
                near.extend(letters(large.text((there + 1).min(large.pages())).unwrap()).chars().take(29));
                assert!(near.contains(&here[..30]), "page {page}: {}", &here[..30]);
            }
        }
    }
}
