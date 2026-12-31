//! What the library shows about a book, read without laying it out.

use std::{fs::File, io::Read, path::Path};

use anyhow::{Result, bail};
use cre_epub::EpubBook;
use cre_pdb::Pdb;
use image::{
    GrayImage,
    imageops::{FilterType, crop_imm, replace, resize},
};

use crate::{Page, fixed};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub title: Option<String>,
    pub author: Option<String>,
    /// As the book gives it, usually starting with the year.
    pub published: Option<String>,
    pub description: Option<String>,
    /// As in "en" or "en-GB".
    pub language: Option<String>,
    pub series: Option<String>,
    /// Its place in the series, as in "3" or "2.5".
    pub number: Option<String>,
    /// Ten or thirteen digits, without hyphens.
    pub isbn: Option<String>,
}

fn kind(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}

/// Whether this is a file Kuiwi can open.
pub fn is_book(path: &Path) -> bool {
    matches!(kind(path).as_str(), "epub" | "mobi" | "azw" | "azw3" | "prc" | "fb2" | "txt" | "md" | "html" | "htm" | "xhtml" | "pdf" | "cbz" | "cbr" | "cbt")
}

/// Plain text or a web page rather than a published book.
pub fn is_document(path: &Path) -> bool {
    matches!(kind(path).as_str(), "txt" | "md") || is_page(path)
}

fn is_page(path: &Path) -> bool {
    matches!(kind(path).as_str(), "html" | "htm" | "xhtml")
}

/// The title of a web page, which comes near its beginning.
fn page_title(path: &Path) -> Result<Option<String>> {
    let mut start = Vec::new();
    File::open(path)?.take(256 * 1024).read_to_end(&mut start)?;
    let start = String::from_utf8_lossy(&start);
    let small = start.to_ascii_lowercase();
    let title = || {
        let from = small.find("<title")?;
        let from = from + small[from..].find('>')? + 1;
        Some(unmarked(&start[from..from + small[from..].find("</title")?]))
    };
    Ok(title())
}

fn is_mobi(path: &Path) -> bool {
    matches!(kind(path).as_str(), "mobi" | "azw" | "azw3" | "prc")
}

/// Whether this is a dictionary for a Kindle, which nobody reads from front to back. Those from Amazon are locked too.
pub fn is_dictionary(path: &Path) -> bool {
    let Some(pdb) = is_mobi(path).then(|| Pdb::open(path).ok()).flatten() else { return false };
    names_languages(pdb.record(0).unwrap_or_default()) || pdb.mobi_header().is_ok_and(|header| header.metadata(531).is_some())
}

/// Whether the first record of a MOBI file says which language it explains, and in which. Having an index of words is not enough, as
/// some books do.
fn names_languages(record: &[u8]) -> bool {
    record.get(16..20) == Some(b"MOBI") && record.get(96..104).is_some_and(|languages| languages.iter().any(|byte| *byte != 0))
}

/// How long the text of a MOBI or AZW3 book is, in which Kindles count where someone is.
pub fn text_length(path: &Path) -> Option<u32> {
    let pdb = is_mobi(path).then(|| Pdb::open(path).ok()).flatten()?;
    let header = pdb.mobi_header().ok()?;
    // Some have the book in both formats, and Kindles show the newer one.
    let newer = header.metadata_uint(121).filter(|record| *record != u32::MAX).and_then(|record| pdb.record(record as usize)?.get(4..8)?.first_chunk().copied());
    Some(newer.map_or(header.text_length, u32::from_be_bytes))
}

/// A few sentences of a MOBI or AZW3 book, from a position in its text as Kindles count it.
pub(crate) fn text_at(path: &Path, position: u32) -> Option<String> {
    const SOME: usize = 4000;
    let pdb = is_mobi(path).then(|| Pdb::open(path).ok()).flatten()?;
    let header = pdb.mobi_header().ok()?;
    let has_newer = header.metadata_uint(121).is_some_and(|record| record != u32::MAX);
    if header.encryption != 0 || has_newer {
        return None;
    }
    let text = pdb.extract_text(&header, 1, header.text_record_count).ok()?;
    let from = position as usize;
    let text = header.encoding.decode(text.get(from..(from + SOME).min(text.len()))?);
    // It may begin inside of a tag.
    let start = text.find('>').filter(|end| text.find('<').is_none_or(|next| *end < next)).map_or(0, |end| end + 1);
    Some(text[start..].to_string())
}

/// Text from a field that may hold HTML.
pub fn unmarked(text: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = [("&nbsp;", " "), ("&quot;", "\""), ("&#39;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")]
        .iter()
        .fold(out, |text, (code, letter)| text.replace(code, letter));
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of the first `name` element in an EPUB's package file.
fn element<'a>(package: &'a roxmltree::Document, name: &str) -> Option<&'a str> {
    package.descendants().find(|node| node.tag_name().name() == name)?.text()
}

/// The series in an EPUB's package file, and the number there: as Calibre writes it, or as EPUB 3 does.
fn series(package: &roxmltree::Document) -> Option<(String, Option<String>)> {
    let metas = || package.descendants().filter(|node| node.tag_name().name() == "meta");
    let named = |name: &str| metas().find(|node| node.attribute("name") == Some(name))?.attribute("content").map(str::to_string);
    if let Some(name) = named("calibre:series").filter(|name| !name.trim().is_empty()) {
        return Some((name, named("calibre:series_index")));
    }
    metas().filter(|node| node.attribute("property") == Some("belongs-to-collection")).find_map(|node| {
        let about = |property: &str| {
            let id = node.attribute("id")?;
            let refines = |other: &roxmltree::Node| other.attribute("refines").and_then(|to| to.strip_prefix('#')) == Some(id);
            metas().find(|other| other.attribute("property") == Some(property) && refines(other))?.text().map(str::trim)
        };
        // The other kind is a set, such as a list of great books.
        let is_series = about("collection-type").is_none_or(|kind| kind == "series");
        let name = node.text().filter(|name| is_series && !name.trim().is_empty())?;
        Some((name.to_string(), about("group-position").map(str::to_string)))
    })
}

/// An ISBN, if that is what it is. Those of ten digits look like many other numbers, so the book has to say so.
fn isbn(text: &str, is_named: bool) -> Option<String> {
    let small = text.trim().to_ascii_lowercase();
    let rest = small.rsplit("isbn").next().unwrap_or_default();
    let is_named = is_named || rest.len() < small.len();
    let digits: String = rest.trim_start_matches([':', ' ', '-']).chars().filter(|c| !matches!(c, '-' | ' ')).collect::<String>().to_ascii_uppercase();
    let value = |c: char| if c == 'X' { Some(10) } else { c.to_digit(10) };
    let values: Vec<u32> = digits.chars().map(value).collect::<Option<_>>()?;
    let is_right = match values.len() {
        10 => is_named && !digits[..9].contains('X') && values.iter().zip((1..=10).rev()).map(|(value, by)| value * by).sum::<u32>() % 11 == 0,
        13 => !digits.contains('X') && (digits.starts_with("978") || digits.starts_with("979")) && values.iter().zip([1, 3].into_iter().cycle()).map(|(value, by)| value * by).sum::<u32>() % 10 == 0,
        _ => false,
    };
    is_right.then_some(digits)
}

fn epub_isbn(package: &roxmltree::Document) -> Option<String> {
    let all = package.descendants().filter(|node| node.tag_name().name() == "identifier");
    let is_named = |node: &roxmltree::Node| node.attributes().any(|about| about.name() == "scheme" && about.value().eq_ignore_ascii_case("isbn"));
    all.filter_map(|node| isbn(node.text()?, is_named(&node))).max_by_key(String::len)
}

pub fn details(path: &Path) -> Result<Details> {
    let mut found = if is_mobi(path) {
        let header = Pdb::open(path)?.mobi_header()?;
        if header.encryption != 0 {
            bail!("it is locked with DRM");
        }
        Details {
            title: header.metadata(503).or_else(|| Some(header.full_name.clone())),
            author: header.metadata_all(100).map(|names| names.replace(" / ", ", ")),
            published: header.metadata(106),
            description: header.metadata(103),
            language: header.metadata(524),
            isbn: header.metadata(104).and_then(|text| isbn(&text, true)),
            // They have no field for a series.
            ..Details::default()
        }
    } else if kind(path) == "epub" {
        let book = EpubBook::open(path)?;
        let package = book.resource(&book.opf_path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let package = package.as_deref().and_then(|text| roxmltree::Document::parse(text).ok());
        let published = package.as_ref().and_then(|package| element(package, "date")).map(str::to_string);
        let (series, number) = package.as_ref().and_then(series).unzip();
        let number = number.flatten();
        Details { title: book.title, author: book.creator, published, description: book.description, language: book.language, series, number, isbn: package.as_ref().and_then(epub_isbn) }
    } else if fixed::is_comic(path) {
        fixed::comic_details(path)?
    } else if fixed::is_pdf(path) {
        fixed::pdf_details(path)?
    } else if is_page(path) {
        Details { title: page_title(path)?, ..Details::default() }
    } else {
        Details::default()
    };
    found.description = found.description.map(|text| unmarked(&text));
    for field in [&mut found.title, &mut found.author, &mut found.published, &mut found.description, &mut found.language, &mut found.series, &mut found.number] {
        *field = field.take().map(|text| text.trim().to_string()).filter(|text| !text.is_empty());
    }
    Ok(found)
}

fn is_svg(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).contains("<svg")
}

fn cover_file(path: &Path) -> Option<Vec<u8>> {
    if is_mobi(path) {
        let pdb = Pdb::open(path).ok()?;
        let header = pdb.mobi_header().ok()?;
        let record = header.first_image_index.checked_add(header.metadata_uint(201)?)?;
        return pdb.record(record as usize).map(<[u8]>::to_vec);
    }
    if fixed::is_comic(path) {
        return fixed::first_pictures(path, 1).pop();
    }
    if kind(path) != "epub" {
        return None;
    }
    let book = EpubBook::open(path).ok()?;
    // EPUB 2 names the cover in a <meta>, whatever its file is called.
    let named = || {
        let package = book.resource(&book.opf_path)?;
        let text = String::from_utf8_lossy(&package).into_owned();
        let package = roxmltree::Document::parse(&text).ok()?;
        let meta = package.descendants().find(|node| node.tag_name().name() == "meta" && node.attribute("name") == Some("cover"))?;
        let id = meta.attribute("content")?;
        Some(book.manifest.iter().find(|item| item.id == id)?.href.clone())
    };
    let picture = |name: Option<String>| book.resource(&name?).filter(|bytes| is_svg(bytes) || image::guess_format(bytes).is_ok());
    picture(named()).or_else(|| picture(book.cover_image_path()))
}

/// Standard Ebooks and others draw their covers as SVG.
fn drawing(file: &[u8], width: u32, height: u32) -> Option<GrayImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(file, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let size = tree.size();
    let scale = (width as f32 / size.width()).max(height as f32 / size.height());
    let whole = |length: f32| (length * scale).round().clamp(1.0, 4000.0) as u32;
    let mut paper = tiny_skia::Pixmap::new(whole(size.width()), whole(size.height()))?;
    paper.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut paper.as_mut());
    let gray = paper.pixels().iter().map(|p| ((u32::from(p.red()) * 54 + u32::from(p.green()) * 183 + u32::from(p.blue()) * 19) >> 8) as u8);
    GrayImage::from_raw(paper.width(), paper.height(), gray.collect())
}

/// Makes any picture exactly this size, so covers line up. Most are only a little too wide or too narrow, and are stretched
/// and trimmed by amounts nobody notices. The others get a border in the colour of their edge.
fn fill(picture: &GrayImage, width: u32, height: u32) -> GrayImage {
    const STRETCH: f32 = 1.06;
    const TRIM: f32 = 1.07;
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let (across, down) = (width as f32 / w, height as f32 / h);
    let off = (across / down).max(down / across);
    let resize = |w: f32, h: f32| resize(picture, (w.round() as u32).max(1), (h.round() as u32).max(1), FilterType::Triangle);
    let mut tile = if off <= STRETCH * TRIM {
        let part = off.min(STRETCH);
        // The larger scale fills the tile, and the other direction is stretched towards it.
        let large = across.max(down);
        let (sx, sy) = if across < down { (large / part, large) } else { (large, large / part) };
        let big = resize((w * sx).max(width as f32), (h * sy).max(height as f32));
        return crop_imm(&big, (big.width() - width) / 2, (big.height() - height) / 2, width, height).to_image();
    } else {
        let edge = (0..picture.width()).flat_map(|x| [picture.get_pixel(x, 0)[0], picture.get_pixel(x, picture.height() - 1)[0]]);
        let edge: Vec<u8> = edge.chain((0..picture.height()).flat_map(|y| [picture.get_pixel(0, y)[0], picture.get_pixel(picture.width() - 1, y)[0]])).collect();
        let mean = edge.iter().map(|gray| u64::from(*gray)).sum::<u64>() / edge.len().max(1) as u64;
        GrayImage::from_pixel(width, height, image::Luma([mean as u8]))
    };
    let small = across.min(down);
    let fitted = resize((w * small).min(width as f32), (h * small).min(height as f32));
    let (x, y) = ((width - fitted.width()) / 2, (height - fitted.height()) / 2);
    replace(&mut tile, &fitted, x.into(), y.into());
    tile
}

/// How wide a picture file is, and for each of its pixels the gray and how solid it is.
pub fn layer(file: &[u8]) -> Option<(usize, Vec<u8>)> {
    let picture = image::load_from_memory(file).ok()?.into_luma_alpha8();
    Some((picture.width() as usize, picture.into_raw()))
}

/// The grays of one of our own pictures that has nothing see-through. Without colors in the file, that takes far less time.
pub fn grays(file: &[u8]) -> Option<Vec<u8>> {
    Some(image::load_from_memory(file).ok()?.into_luma8().into_raw())
}

/// A picture file as a cover, in exactly this many pixels.
pub fn fit_cover(file: &[u8], width: u32, height: u32) -> Option<Page> {
    let picture = if is_svg(file) { drawing(file, width, height)? } else { image::load_from_memory(file).ok()?.to_luma8() };
    if picture.width() == 0 || picture.height() == 0 {
        return None;
    }
    Some(Page { width, height, gray: fill(&picture, width, height).into_raw(), cover: true })
}

/// The cover, in exactly this many pixels.
pub fn cover(path: &Path, width: u32, height: u32) -> Option<Page> {
    if fixed::is_pdf(path) {
        let first = fixed::first_page(path, width, height)?;
        return Some(Page { width, height, gray: fill(&first, width, height).into_raw(), cover: true });
    }
    fit_cover(&cover_file(path)?, width, height)
}

/// Pictures in a book that have the shape of a cover, in the order they come.
pub fn pictures(path: &Path, most: usize) -> Vec<Vec<u8>> {
    let upright = |file: &[u8]| {
        let size = image::ImageReader::new(std::io::Cursor::new(file)).with_guessed_format().ok().and_then(|reader| reader.into_dimensions().ok());
        size.is_some_and(|(w, h)| h >= 400 && h * 10 > w * 11 && h < w * 3)
    };
    if is_mobi(path) {
        let Ok(pdb) = Pdb::open(path) else { return Vec::new() };
        let Ok(header) = pdb.mobi_header() else { return Vec::new() };
        let records = (header.first_image_index as usize)..pdb.records();
        return records.filter_map(|n| pdb.record(n)).filter(|file| upright(file)).take(most).map(<[u8]>::to_vec).collect();
    }
    if fixed::is_comic(path) {
        return fixed::first_pictures(path, most).into_iter().filter(|file| upright(file)).collect();
    }
    let Ok(book) = EpubBook::open(path) else { return Vec::new() };
    let images = book.manifest.iter().filter(|item| item.media_type.starts_with("image/"));
    images.filter_map(|item| book.resource(&item.href)).filter(|file| upright(file)).take(most).collect()
}

#[cfg(test)]
mod tests {
    use image::{GrayImage, Luma};

    use super::{epub_isbn, fill, isbn, names_languages, series, unmarked};

    #[test]
    fn isbns_are_told_from_other_numbers() {
        let is = |text: &str, named: bool, found: Option<&str>| assert_eq!(isbn(text, named).as_deref(), found, "{text}");
        is("urn:isbn:978-0-14-143951-8", false, Some("9780141439518"));
        is("9780141439519", true, None);
        is("0-8044-2957-X", true, Some("080442957X"));
        is("080442957X", false, None);
        is("ISBN 0-8044-2957-x", false, Some("080442957X"));
        is("B00ABCDEFG", true, None);
        let text = r#"<package xmlns:opf="o"><identifier>urn:uuid:1234</identifier><identifier opf:scheme="ISBN">080442957X</identifier></package>"#;
        assert_eq!(epub_isbn(&roxmltree::Document::parse(text).unwrap()).as_deref(), Some("080442957X"));
    }

    #[test]
    fn a_dictionary_says_which_languages_it_is_for() {
        let mut record = vec![0; 120];
        record[16..20].copy_from_slice(b"MOBI");
        // An index of words, as in some books.
        record[42] = 1;
        assert!(!names_languages(&record));
        record[98..100].copy_from_slice(&2057u16.to_be_bytes());
        assert!(names_languages(&record));
        assert!(!names_languages(&record[..60]));
    }

    #[test]
    fn books_name_their_series_in_two_ways() {
        let found = |inside: &str| {
            let text = format!("<package><metadata>{inside}</metadata></package>");
            series(&roxmltree::Document::parse(&text).unwrap())
        };
        let cradle = Some(("Cradle".to_string(), Some("3.0".to_string())));
        assert_eq!(found(r#"<meta name="calibre:series_index" content="3.0"/><meta name="calibre:series" content="Cradle"/>"#), cradle);
        let new = r##"<meta property="belongs-to-collection" id="a">Great Books</meta><meta refines="#a" property="collection-type">set</meta>
            <meta property="belongs-to-collection" id="b">Cradle</meta><meta refines="#b" property="collection-type">series</meta>
            <meta refines="#b" property="group-position">3.0</meta>"##;
        assert_eq!(found(new), cradle);
        assert_eq!(found("<title>Emma</title>"), None);
    }

    #[test]
    fn covers_of_any_shape_fill_the_same_space() {
        for (w, h) in [(300, 450), (300, 500), (400, 540), (500, 500), (900, 300), (1, 1000)] {
            let picture = GrayImage::from_pixel(w, h, Luma([80]));
            let tile = fill(&picture, 343, 529);
            assert_eq!((tile.width(), tile.height()), (343, 529), "{w}x{h}");
            assert!(tile.pixels().all(|pixel| pixel[0] == 80), "the border matches the edge");
        }
        // A square picture is not cut.
        let mut picture = GrayImage::from_pixel(500, 500, Luma([255]));
        picture.put_pixel(0, 250, Luma([0]));
        assert!(fill(&picture, 343, 529).pixels().any(|pixel| pixel[0] < 200));
    }

    #[test]
    fn a_web_page_has_a_title() {
        let file = std::env::temp_dir().join(format!("kuiwi-page-{}.html", std::process::id()));
        let title = |text: &str| {
            std::fs::write(&file, text).unwrap();
            super::details(&file).unwrap().title
        };
        assert_eq!(title("<HTML><head><TITLE lang=en>\u{130} Tea &amp;\n cake</TITLE>").unwrap(), "\u{130} Tea & cake");
        assert_eq!((title("<title>"), title("<p>None</p>"), title("<title> </title>")), (None, None, None));
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn descriptions_lose_their_markup() {
        assert_eq!(unmarked("<p>Salt &amp;\n pepper</p><p>x &lt; y</p>"), "Salt & pepper x < y");
    }
}
