//! PDFs, drawn by hayro.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use anyhow::{Result, anyhow};
use hayro::{
    RenderCache, RenderSettings,
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, RectExt, SoftMask, TransformExt,
        font::{Glyph, GlyphRun},
        hayro_cmap::BfString,
        interpret_page,
    },
    hayro_syntax::{
        LoadPdfError,
        object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, Rect},
        page::Page,
    },
    kurbo::{Affine, BezPath, Point, Rect as Frame},
    render_into,
    vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit, color::palette::css::WHITE},
};
use image::GrayImage;

use super::text::{Letter, Text, Writer};
use crate::Details;
use crate::marks::Area;

type File = hayro::hayro_syntax::Pdf;

pub(crate) fn is_pdf(path: &Path) -> bool {
    path.extension().is_some_and(|end| end.eq_ignore_ascii_case("pdf"))
}

/// What was worked out for some pages and is of use for others, such as fonts.
struct Known<'a> {
    render: RenderCache<'a>,
    letters: InterpreterCache<'a>,
}

impl Known<'_> {
    fn new() -> Self {
        Self { render: RenderCache::new(), letters: InterpreterCache::new() }
    }
}

self_cell::self_cell!(
    struct Open {
        owner: File,
        #[not_covariant]
        dependent: Known,
    }
);

pub(super) struct Pdf {
    open: RefCell<Option<Open>>,
    /// Pages drawn since `Known` was empty, as it only grows.
    drawn: Cell<usize>,
    sizes: Vec<(f32, f32)>,
    settings: InterpreterSettings,
}

fn read(path: &Path) -> Result<File> {
    let file = File::new(std::fs::read(path)?).map_err(|e| match e {
        LoadPdfError::Decryption(_) => anyhow!("it is locked with a password"),
        LoadPdfError::Invalid => anyhow!("it is damaged, or not a PDF"),
    })?;
    Ok(file)
}

/// Text outside of pages is in one of three ways.
fn words(bytes: &[u8]) -> String {
    match bytes {
        [0xfe, 0xff, rest @ ..] => String::from_utf16_lossy(&rest.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect::<Vec<_>>()),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|byte| char::from(*byte)).collect()),
    }
}

/// Many only have the name of the file they were made from.
fn is_title(title: &str) -> bool {
    let small = title.trim().to_lowercase();
    let is_file = [".doc", ".docx", ".tex", ".dvi", ".pdf", ".indd", ".qxd", ".rtf", ".ps", ".odt", ".pages"].iter().any(|end| small.ends_with(end));
    small.chars().count() > 1 && !is_file && !small.starts_with("microsoft word") && !small.starts_with("untitled")
}

pub(crate) fn details(path: &Path) -> Result<Details> {
    let file = read(path)?;
    let about = file.metadata();
    let field = |field: &Option<Box<[u8]>>| field.as_ref().map(|bytes| words(bytes));
    let root = file.xref().get::<Dict>(file.xref().root_id());
    let language = root.and_then(|root| root.get::<Object>("Lang")?.into_string()).map(|language| words(language.as_bytes()));
    Ok(Details { title: field(&about.title).filter(|title| is_title(title)), author: field(&about.author), description: field(&about.subject), language, ..Details::default() })
}

/// The first page, for a cover of about this size.
pub(crate) fn first_page(path: &Path, width: u32, height: u32) -> Option<GrayImage> {
    let pdf = Pdf::open(path).ok()?;
    let (w, h) = *pdf.sizes.first()?;
    let scale = (width as f32 / w).max(height as f32 / h);
    Some(pdf.draw(0, Area { x: 0.0, y: 0.0, w, h }, scale, (w * scale).ceil() as u32, (h * scale).ceil() as u32))
}

/// Finds out where links and chapters lead.
struct Ways<'a> {
    root: Option<Dict<'a>>,
    pages: HashMap<ObjectIdentifier, usize>,
}

impl<'a> Ways<'a> {
    fn new(file: &'a File) -> Self {
        let pages = file.pages().iter().enumerate().filter_map(|(n, page)| Some((page.raw().obj_id()?, n)));
        Self { root: file.xref().get::<Dict>(file.xref().root_id()), pages: pages.collect() }
    }

    /// From one that names a place itself, or something to do when it is tapped.
    fn of(&self, from: &Dict<'a>) -> Option<usize> {
        let to = from.get::<Object>("Dest").or_else(|| {
            let action = from.get::<Dict>("A")?;
            (action.get::<Name>("S")?.as_str() == "GoTo").then(|| action.get::<Object>("D"))?
        });
        self.page(to?, 0)
    }

    fn page(&self, to: Object<'a>, depth: usize) -> Option<usize> {
        if depth > 4 {
            return None;
        }
        match to {
            Object::Array(place) => match place.raw_iter().next()? {
                MaybeRef::Ref(page) => self.pages.get(&page.into()).copied(),
                MaybeRef::NotRef(number) => usize::try_from(number.into_i32()?).ok(),
            },
            Object::Dict(place) => self.page(place.get::<Object>("D")?, depth + 1),
            Object::Name(name) => self.page(self.root.as_ref()?.get::<Dict>("Dests")?.get::<Object>(&*name)?, depth + 1),
            Object::String(name) => {
                let names = self.root.as_ref()?.get::<Dict>("Names").and_then(|names| names.get::<Dict>("Dests"));
                let found = names.and_then(|names| named(&names, name.as_bytes(), 0));
                self.page(found.or_else(|| self.root.as_ref()?.get::<Dict>("Dests")?.get::<Object>(name.as_bytes()))?, depth + 1)
            }
            _ => None,
        }
    }
}

/// Looks a name up in a tree of them.
fn named<'a>(tree: &Dict<'a>, name: &[u8], depth: usize) -> Option<Object<'a>> {
    if depth > 12 {
        return None;
    }
    if let Some(ends) = tree.get::<Array>("Limits") {
        let mut ends = ends.iter::<Object>().filter_map(Object::into_string);
        if let (Some(first), Some(last)) = (ends.next(), ends.next())
            && !(first.as_bytes()..=last.as_bytes()).contains(&name)
        {
            return None;
        }
    }
    if let Some(names) = tree.get::<Array>("Names") {
        let mut names = names.iter::<Object>();
        while let (Some(key), Some(value)) = (names.next(), names.next()) {
            if key.into_string().is_some_and(|key| key.as_bytes() == name) {
                return Some(value);
            }
        }
    }
    tree.get::<Array>("Kids")?.iter::<Dict>().find_map(|kid| named(&kid, name, depth + 1))
}

impl Pdf {
    pub fn open(path: &Path) -> Result<Self> {
        let file = read(path)?;
        let sizes = file.pages().iter().map(Page::render_dimensions).map(|(w, h)| (w.max(1.0), h.max(1.0))).collect();
        Ok(Self { open: RefCell::new(Some(Open::new(file, |_| Known::new()))), drawn: Cell::new(0), sizes, settings: InterpreterSettings::default() })
    }

    pub fn count(&self) -> usize {
        self.sizes.len()
    }

    pub fn size(&self, page: usize) -> (f32, f32) {
        self.sizes[page]
    }

    /// Damaged files can lead to mistakes in the library that reads them, which are no reason to stop.
    fn with<T>(&self, page: usize, work: impl for<'a> FnOnce(&'a File, &Known<'a>) -> T) -> Option<T> {
        let open = self.open.borrow();
        let done = catch_unwind(AssertUnwindSafe(|| open.as_ref().map(|open| open.with_dependent(|file, known| work(file, known)))));
        done.unwrap_or_else(|_| {
            println!("something is wrong on page {} of the PDF", page + 1);
            None
        })
    }

    /// Draws a part of a page. That and the scale are in the units of the page, and the size is in pixels.
    pub fn draw(&self, page: usize, part: Area, scale: f32, w: u32, h: u32) -> GrayImage {
        const MOST: usize = 50;
        if self.drawn.get() >= MOST {
            self.drawn.set(0);
            self.open.replace_with(|open| open.take().map(|open| Open::new(open.into_owner(), |_| Known::new())));
        }
        self.drawn.set(self.drawn.get() + 1);
        let (w, h) = (w.min(u16::MAX.into()) as u16, h.min(u16::MAX.into()) as u16);
        let drawn = self.with(page, |file, known| {
            let page = &file.pages()[page];
            let transform = Affine::scale(scale.into()) * Affine::translate((-f64::from(part.x), -f64::from(part.y))) * page.initial_transform(true).to_kurbo();
            let mut context = RenderContext::new(w, h);
            render_into(page, &known.render, &self.settings, &RenderSettings::default(), &mut context, transform);
            context.flush();
            let mut pixels = Pixmap::new(w, h);
            context.render_with(&mut pixels, &mut Resources::default(), RasterizerSettings { target_init: TargetInit::Clear(WHITE), ..Default::default() });
            let gray = pixels.data().iter().map(|p| ((u32::from(p.r) * 54 + u32::from(p.g) * 183 + u32::from(p.b) * 19) >> 8) as u8);
            GrayImage::from_raw(w.into(), h.into(), gray.collect())
        });
        drawn.flatten().unwrap_or_else(|| GrayImage::from_pixel(w.into(), h.into(), image::Luma([255])))
    }

    /// Where there is anything on a page.
    pub fn printed(&self, page: usize) -> Option<Area> {
        const SMALL: f32 = 360.0;
        let (w, h) = self.sizes[page];
        let scale = SMALL / w.max(h);
        let small = self.draw(page, Area { x: 0.0, y: 0.0, w, h }, scale, (w * scale).ceil() as u32, (h * scale).ceil() as u32);
        let found = super::printed(&small)?;
        // A pixel more on each side, as thin lines are pale there.
        let (left, top) = ((found.x - 1.0).max(0.0) / scale, (found.y - 1.0).max(0.0) / scale);
        let (right, bottom) = (((found.x + found.w + 1.0) / scale).min(w), ((found.y + found.h + 1.0) / scale).min(h));
        Some(Area { x: left, y: top, w: right - left, h: bottom - top })
    }

    pub fn text(&self, page: usize) -> Text {
        let (w, h) = self.sizes[page];
        let text = self.with(page, |file, known| {
            let page = &file.pages()[page];
            let mut context =
                Context::new(page.initial_transform(true).to_kurbo(), Frame::new(0.0, 0.0, w.into(), h.into()), &known.letters, page.xref(), self.settings.clone());
            let mut reader = Letters::default();
            interpret_page(page, &mut context, &mut reader);
            reader.0.done()
        });
        text.unwrap_or_default()
    }

    /// Their names, how deep they are, and where they start.
    pub fn chapters(&self) -> Vec<(String, usize, Option<usize>)> {
        const MOST: usize = 3000;
        let found = self.with(0, |file, _| {
            let ways = Ways::new(file);
            let mut chapters = Vec::new();
            let first = ways.root.as_ref().and_then(|root| root.get::<Dict>("Outlines")?.get::<Dict>("First"));
            let mut open: Vec<Dict> = first.into_iter().collect();
            while let Some(item) = open.pop() {
                let title = item.get::<Object>("Title").and_then(Object::into_string).map(|title| crate::marks::tidy(&words(title.as_bytes())));
                if let Some(title) = title.filter(|title| !title.is_empty()) {
                    chapters.push((title, open.len(), ways.of(&item)));
                }
                if chapters.len() >= MOST {
                    break;
                }
                // A place is kept for each level, even after its last one.
                let next = item.get::<Dict>("Next");
                let below = item.get::<Dict>("First").filter(|_| open.len() < 8);
                match (next, below) {
                    (next, Some(below)) => {
                        open.push(next.unwrap_or_else(Dict::empty));
                        open.push(below);
                    }
                    (Some(next), None) => open.push(next),
                    (None, None) => {}
                }
            }
            chapters
        });
        found.unwrap_or_default()
    }

    /// Links to other pages, and where those are.
    pub fn links(&self, page: usize) -> Vec<(Area, usize)> {
        let found = self.with(page, |file, _| {
            let page = &file.pages()[page];
            let Some(notes) = page.raw().get::<Array>("Annots") else { return Vec::new() };
            let ways = Ways::new(file);
            let transform = page.initial_transform(true).to_kurbo();
            let links = notes.iter::<Dict>().filter(|note| note.get::<Name>("Subtype").is_some_and(|kind| kind.as_str() == "Link"));
            let links = links.filter_map(|link| {
                let area = transform.transform_rect_bbox(link.get::<Rect>("Rect")?.to_kurbo());
                Some((Area { x: area.x0 as f32, y: area.y0 as f32, w: area.width() as f32, h: area.height() as f32 }, ways.of(&link)?))
            });
            links.collect()
        });
        found.unwrap_or_default()
    }
}

/// Listens for the letters while a page is drawn, and draws nothing.
#[derive(Default)]
struct Letters(Writer);

impl<'a> Device<'a> for Letters {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let wide = match &**glyph {
                Glyph::Outline(glyph) => glyph.advance_width(),
                Glyph::Type3(glyph) => glyph.advance_width(),
            };
            let transform = props.transform * glyph.transform();
            let at = |x: f64, y: f64| transform * Point::new(x, y);
            let (start, end, up) = (at(0.0, 0.0), at(wide.unwrap_or(500.0).into(), 0.0), at(0.0, 1000.0));
            // Such as a note along the edge of the paper.
            if (end.y - start.y).abs() > (end.x - start.x).abs() {
                continue;
            }
            let mut letter = [0; 4];
            let text = glyph.as_unicode();
            let text = match &text {
                Some(BfString::Char(c)) => &*c.encode_utf8(&mut letter),
                Some(BfString::String(text)) => text,
                None => continue,
            };
            let size = (up - start).hypot() as f32;
            self.0.add(&Letter { text, x: start.x.min(end.x) as f32, y: start.y as f32, wide: (end.x - start.x).abs() as f32, size });
        }
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::{is_title, words};

    #[test]
    fn titles_come_in_several_ways() {
        assert_eq!(words(b"\xfe\xff\0H\0\xe9"), "Hé");
        assert_eq!((words(b"Caf\xe9"), words("Café".as_bytes())), ("Café".into(), "Café".into()));
        assert!(is_title("Attention Is All You Need") && is_title("V."));
        assert!(!["", "Microsoft Word - thesis", "thesis_final.DOC", "untitled"].into_iter().any(is_title));
    }
}
