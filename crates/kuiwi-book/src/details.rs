//! What the library shows about a book, read without laying it out.

use std::path::Path;

use anyhow::{Result, bail};
use cre_epub::EpubBook;
use cre_pdb::Pdb;
use image::{
    GrayImage,
    imageops::{FilterType, crop_imm, replace, resize},
};

use crate::Page;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub title: Option<String>,
    pub author: Option<String>,
    /// As the book gives it, usually starting with the year.
    pub published: Option<String>,
    pub description: Option<String>,
    /// As in "en" or "en-GB".
    pub language: Option<String>,
    /// The series it is part of, and which one it is there.
    pub series: Option<(String, f32)>,
}

fn kind(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}

/// Whether this is a file Kuiwi can open.
pub fn is_book(path: &Path) -> bool {
    matches!(kind(path).as_str(), "epub" | "mobi" | "azw" | "azw3" | "prc" | "fb2" | "txt" | "md")
}

/// Plain text rather than a published book.
pub fn is_document(path: &Path) -> bool {
    matches!(kind(path).as_str(), "txt" | "md")
}

fn is_mobi(path: &Path) -> bool {
    matches!(kind(path).as_str(), "mobi" | "azw" | "azw3" | "prc")
}

/// Text from a field that may hold HTML.
fn unmarked(text: &str) -> String {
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

/// The series in an EPUB's package file, as Calibre writes it or as EPUB 3 does.
fn series(package: &roxmltree::Document) -> Option<(String, f32)> {
    let metas = || package.descendants().filter(|node| node.tag_name().name() == "meta");
    let named = |name: &str| metas().find(|node| node.attribute("name") == Some(name))?.attribute("content");
    let number = |text: Option<&str>| text.and_then(|text| text.trim().parse().ok()).unwrap_or(0.0);
    if let Some(name) = named("calibre:series").map(str::trim).filter(|name| !name.is_empty()) {
        return Some((name.into(), number(named("calibre:series_index"))));
    }
    let property = |node: &roxmltree::Node, name: &str| node.attribute("property") == Some(name);
    metas().filter(|node| property(node, "belongs-to-collection")).find_map(|node| {
        let about = format!("#{}", node.attribute("id").unwrap_or_default());
        let said = |name: &str| metas().find(|node| property(node, name) && node.attribute("refines") == Some(&about))?.text();
        let name = node.text()?.trim();
        // The other kind is a set, such as all of a publisher's classics.
        (said("collection-type").is_none_or(|kind| kind.trim() == "series") && !name.is_empty()).then(|| (name.into(), number(said("group-position"))))
    })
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
            series: None,
        }
    } else if kind(path) == "epub" {
        let book = EpubBook::open(path)?;
        let package = book.resource(&book.opf_path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let package = package.as_deref().and_then(|text| roxmltree::Document::parse(text).ok());
        let published = package.as_ref().and_then(|package| element(package, "date")).map(str::to_string);
        let series = package.as_ref().and_then(series);
        Details { title: book.title, author: book.creator, published, description: book.description, language: book.language, series }
    } else {
        Details::default()
    };
    found.description = found.description.map(|text| unmarked(&text));
    for field in [&mut found.title, &mut found.author, &mut found.published, &mut found.description, &mut found.language] {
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
    let Ok(book) = EpubBook::open(path) else { return Vec::new() };
    let images = book.manifest.iter().filter(|item| item.media_type.starts_with("image/"));
    images.filter_map(|item| book.resource(&item.href)).filter(|file| upright(file)).take(most).collect()
}

#[cfg(test)]
mod tests {
    use image::{GrayImage, Luma};

    use super::{fill, unmarked};

    #[test]
    fn series_are_read_in_both_ways() {
        let read = |inside: &str| super::series(&roxmltree::Document::parse(&format!("<package><metadata>{inside}</metadata></package>")).unwrap());
        assert_eq!(read(r#"<meta name="calibre:series" content="Discworld"/><meta name="calibre:series_index" content="4.5"/>"#), Some(("Discworld".into(), 4.5)));
        let new = r##"<meta property="belongs-to-collection" id="a">Best Of</meta><meta refines="#a" property="collection-type">set</meta>
            <meta property="belongs-to-collection" id="b">Discworld</meta><meta refines="#b" property="collection-type">series</meta>
            <meta refines="#b" property="group-position">7</meta>"##;
        assert_eq!(read(new), Some(("Discworld".into(), 7.0)));
        assert_eq!(read("<title>Emma</title>"), None);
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
    fn descriptions_lose_their_markup() {
        assert_eq!(unmarked("<p>Salt &amp;\n pepper</p><p>x &lt; y</p>"), "Salt & pepper x < y");
    }
}
