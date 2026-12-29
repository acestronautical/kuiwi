//! What the library shows about a book, read without laying it out.

use std::path::Path;

use anyhow::{Result, bail};
use cre_epub::EpubBook;
use cre_pdb::Pdb;

use crate::Page;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub title: Option<String>,
    pub author: Option<String>,
    /// As the book gives it, usually starting with the year.
    pub published: Option<String>,
    pub description: Option<String>,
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
        }
    } else if kind(path) == "epub" {
        let book = EpubBook::open(path)?;
        let package = book.resource(&book.opf_path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let package = package.as_deref().and_then(|text| roxmltree::Document::parse(text).ok());
        let published = package.as_ref().and_then(|package| element(package, "date")).map(str::to_string);
        Details { title: book.title, author: book.creator, published, description: book.description }
    } else {
        Details::default()
    };
    found.description = found.description.map(|text| unmarked(&text));
    for field in [&mut found.title, &mut found.author, &mut found.published, &mut found.description] {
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
fn drawing(file: &[u8], width: u32, height: u32) -> Option<Page> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(file, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let size = tree.size();
    let scale = (width as f32 / size.width()).min(height as f32 / size.height());
    let whole = |length: f32| (length * scale).round().max(1.0) as u32;
    let mut paper = tiny_skia::Pixmap::new(whole(size.width()), whole(size.height()))?;
    paper.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut paper.as_mut());
    let gray = paper.pixels().iter().map(|p| ((u32::from(p.red()) * 54 + u32::from(p.green()) * 183 + u32::from(p.blue()) * 19) >> 8) as u8);
    Some(Page { width: paper.width(), height: paper.height(), gray: gray.collect(), cover: true })
}

/// The cover, as large as fits. The size is in pixels.
pub fn cover(path: &Path, width: u32, height: u32) -> Option<Page> {
    let file = cover_file(path)?;
    if is_svg(&file) {
        return drawing(&file, width, height);
    }
    let picture = image::load_from_memory(&file).ok()?;
    let fitted = picture.resize(width, height, image::imageops::FilterType::Triangle).to_luma8();
    Some(Page { width: fitted.width(), height: fitted.height(), gray: fitted.into_raw(), cover: true })
}

#[cfg(test)]
mod tests {
    use super::unmarked;

    #[test]
    fn descriptions_lose_their_markup() {
        assert_eq!(unmarked("<p>Salt &amp;\n pepper</p><p>x &lt; y</p>"), "Salt & pepper x < y");
    }
}
