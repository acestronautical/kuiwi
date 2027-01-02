//! Drawing. Positions are in units of 1/300 inch, which are pixels on newer Kindles, so everything keeps its physical
//! size on older screens.

use std::{
    collections::HashSet,
    ops::Range,
    path::{Path as FilePath, PathBuf},
    sync::Arc,
};

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight, Wrap, fontdb};
use kuiwi_book::Page;
use tiny_skia::{FillRule, LineCap, LineJoin, Mask, Path, PathBuilder, Stroke, Transform};

pub const BLACK: u8 = 0;
pub const GRAY: u8 = 128;
pub const LIGHT: u8 = 208;
pub const WHITE: u8 = 255;

const UI_FONTS: [&[u8]; 3] = [
    include_bytes!("../../../assets/fonts/Noto Sans/Regular.ttf"),
    include_bytes!("../../../assets/fonts/Noto Sans/Bold.ttf"),
    include_bytes!("../../../assets/fonts/Noto Sans/Italic.ttf"),
];
/// Noto Sans has taller letters than the Kindle's menu font at the same size.
const UI_FONT_SCALE: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub struct Type<'a> {
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub gray: u8,
    /// A reading font, or the menu font.
    pub family: Option<&'a str>,
}

pub const fn plain(size: f32) -> Type<'static> {
    Type { size, bold: false, italic: false, gray: BLACK, family: None }
}

pub const fn bold(size: f32) -> Type<'static> {
    Type { bold: true, ..plain(size) }
}

/// A font that comes with a book.
struct OwnFont {
    name: String,
    ids: Vec<fontdb::ID>,
    /// What the file calls itself. Nothing if it cannot be read.
    family: Option<String>,
}

pub struct Canvas {
    width: usize,
    height: usize,
    scale: f32,
    pub gray: Vec<u8>,
    /// The finished screen will be inverted, so pictures are inverted first.
    pub dark: bool,
    fonts: FontSystem,
    /// Reading fonts that are loaded.
    added: HashSet<PathBuf>,
    own_font: Option<OwnFont>,
    glyphs: SwashCache,
    /// Every line of text on the screen that is not part of a book, and its middle in pixels. For whoever cannot see it.
    pub said: Vec<(String, (f32, f32))>,
}

fn blend(under: &mut u8, gray: u8, cover: u8) {
    let cover = u32::from(cover);
    *under = ((u32::from(gray) * cover + u32::from(*under) * (255 - cover) + 127) / 255) as u8;
}

/// Reads the `d` of an SVG path, as far as our icons use it: moves, lines, curves and closing.
fn read_outline(d: &str) -> Option<Path> {
    let mut path = PathBuilder::new();
    let (mut at, mut start) = ((0.0, 0.0), (0.0, 0.0));
    // A command before each group of numbers, which may touch when the second is negative.
    let mut rest = d;
    while let Some(command) = rest.chars().next() {
        let end = rest[1..].find(|c: char| c.is_ascii_alphabetic()).map_or(rest.len(), |end| end + 1);
        let spaced = rest[1..end].replace('-', " -");
        let numbers: Vec<f32> = spaced.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
        rest = &rest[end..];
        let from = |at: (f32, f32), pair: &[f32]| if command.is_ascii_lowercase() { (at.0 + pair[0], at.1 + pair[1]) } else { (pair[0], pair[1]) };
        match command.to_ascii_uppercase() {
            'M' => {
                at = from(at, numbers.get(..2)?);
                start = at;
                path.move_to(at.0, at.1);
            }
            'L' => {
                for pair in numbers.as_chunks::<2>().0 {
                    at = from(at, pair);
                    path.line_to(at.0, at.1);
                }
            }
            'C' => {
                for curve in numbers.as_chunks::<6>().0 {
                    let (a, b, end) = (from(at, &curve[..2]), from(at, &curve[2..4]), from(at, &curve[4..]));
                    path.cubic_to(a.0, a.1, b.0, b.1, end.0, end.1);
                    at = end;
                }
            }
            'Z' => {
                path.close();
                at = start;
            }
            _ => return None,
        }
    }
    path.finish()
}

impl Canvas {
    pub fn new(width: u32, height: u32, dpi: u32) -> Self {
        let mut db = fontdb::Database::new();
        for font in UI_FONTS {
            db.load_font_source(fontdb::Source::Binary(Arc::new(font)));
        }
        Self {
            width: width as usize,
            height: height as usize,
            scale: dpi as f32 / 300.0,
            gray: vec![WHITE; (width * height) as usize],
            dark: false,
            fonts: FontSystem::new_with_locale_and_db("en-US".into(), db),
            added: HashSet::new(),
            own_font: None,
            glyphs: SwashCache::new(), said: Vec::new(),
        }
    }

    /// Turns the screen on its side, or back.
    pub fn set_landscape(&mut self, landscape: bool) {
        if landscape != (self.width > self.height) {
            (self.width, self.height) = (self.height, self.width);
        }
    }

    /// The size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width as u32, self.height as u32)
    }

    /// Makes a reading font available to `Type::family` by its name. Does nothing the second time.
    pub fn add_font(&mut self, name: &str, file: &FilePath) {
        if !self.added.insert(file.into()) {
            return;
        }
        let db = self.fonts.db_mut();
        // A font that cannot be read is drawn in the menu font instead.
        for id in db.load_font_source(fontdb::Source::File(file.into())) {
            // Some files go by another name than the family they are part of.
            if let Some(face) = db.face(id).filter(|face| face.families.iter().all(|(family, _)| family != name)) {
                let mut face = face.clone();
                face.families = vec![(name.into(), fontdb::Language::English_UnitedStates)];
                db.remove_face(id);
                db.push_face_info(face);
            }
        }
    }

    /// Has these fonts stand in for letters that the others do not have.
    pub fn add_fallbacks(&mut self, files: &[PathBuf]) {
        let db = self.fonts.db_mut();
        for file in files {
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            // Only fonts of the same style are looked through. Not every file says what it is called, so they all go by their own name here.
            for style in [Style::Normal, Style::Italic] {
                db.push_face_info(fontdb::FaceInfo {
                    id: fontdb::ID::dummy(),
                    source: fontdb::Source::File(file.clone()),
                    index: 0,
                    families: vec![(name.to_string(), fontdb::Language::English_UnitedStates)],
                    post_script_name: name.to_string(),
                    style,
                    weight: Weight::NORMAL,
                    stretch: fontdb::Stretch::Normal,
                    monospaced: false,
                });
            }
        }
    }

    /// The same with a font that comes with a book, which goes by `name` here. Returns what to ask for it by, if it can be read. Only the last
    /// one is kept.
    pub fn add_own_font(&mut self, name: &str, file: impl FnOnce() -> Option<Vec<u8>>) -> Option<String> {
        if self.own_font.as_ref().is_none_or(|own| own.name != name) {
            let db = self.fonts.db_mut();
            if let Some(before) = self.own_font.take() {
                before.ids.into_iter().for_each(|id| db.remove_face(id));
            }
            let ids: Vec<_> = file().map(|file| db.load_font_source(fontdb::Source::Binary(std::sync::Arc::new(file))).into_iter().collect()).unwrap_or_default();
            let family = ids.first().and_then(|id| Some(db.face(*id)?.families.first()?.0.clone()));
            self.own_font = Some(OwnFont { name: name.into(), ids, family });
        }
        self.own_font.as_ref()?.family.clone()
    }

    pub fn width(&self) -> f32 {
        self.width as f32 / self.scale
    }

    pub fn height(&self) -> f32 {
        self.height as f32 / self.scale
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Fills whole pixels, and at least one, so thin lines are crisp and never vanish.
    pub fn fill(&mut self, r: Rect, gray: u8) {
        let edge = |v: f32, max: usize| ((v * self.scale).round().max(0.0) as usize).min(max);
        let (x0, y0) = (edge(r.x, self.width), edge(r.y, self.height));
        let x1 = edge(r.x + r.w, self.width).max(x0 + 1).min(self.width);
        let y1 = edge(r.y + r.h, self.height).max(y0 + 1).min(self.height);
        for y in y0..y1 {
            self.gray[y * self.width + x0..y * self.width + x1].fill(gray);
        }
    }

    fn fill_path(&mut self, path: &Path, gray: u8) {
        let Some(path) = path.clone().transform(Transform::from_scale(self.scale, self.scale)) else {
            return;
        };
        let b = path.bounds();
        let (x0, y0) = (b.left().floor().max(0.0), b.top().floor().max(0.0));
        let x1 = b.right().ceil().min(self.width as f32);
        let y1 = b.bottom().ceil().min(self.height as f32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let Some(mut mask) = Mask::new((x1 - x0) as u32, (y1 - y0) as u32) else {
            return;
        };
        mask.fill_path(&path, FillRule::Winding, true, Transform::from_translate(-x0, -y0));
        let w = mask.width() as usize;
        for (row, line) in mask.data().chunks_exact(w).enumerate() {
            let at = (y0 as usize + row) * self.width + x0 as usize;
            for (under, cover) in self.gray[at..at + w].iter_mut().zip(line) {
                if *cover > 0 {
                    blend(under, gray, *cover);
                }
            }
        }
    }

    fn stroke_path(&mut self, path: &Path, width: f32, gray: u8) {
        let stroke = Stroke { width, line_cap: LineCap::Butt, line_join: LineJoin::Miter, ..Stroke::default() };
        if let Some(outline) = path.stroke(&stroke, self.scale) {
            self.fill_path(&outline, gray);
        }
    }

    pub fn lines(&mut self, points: &[(f32, f32)], width: f32, gray: u8) {
        let mut path = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 { path.move_to(*x, *y) } else { path.line_to(*x, *y) }
        }
        if let Some(path) = path.finish() {
            self.stroke_path(&path, width, gray);
        }
    }

    pub fn shape(&mut self, points: &[(f32, f32)], gray: u8) {
        let mut path = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 { path.move_to(*x, *y) } else { path.line_to(*x, *y) }
        }
        path.close();
        if let Some(path) = path.finish() {
            self.fill_path(&path, gray);
        }
    }

    /// Fills an outline written as in SVG, drawn on a square of `side`. The square is put around a point, at the size asked for.
    pub fn outline(&mut self, d: &str, side: f32, x: f32, y: f32, size: f32, gray: u8) {
        let k = size / side;
        let place = Transform::from_row(k, 0.0, 0.0, k, x - size / 2.0, y - size / 2.0);
        if let Some(path) = read_outline(d).and_then(|path| path.transform(place)) {
            self.fill_path(&path, gray);
        }
    }

    /// The same for lines with round ends, this thick on that square.
    #[allow(clippy::too_many_arguments)]
    pub fn drawn(&mut self, d: &str, side: f32, thick: f32, x: f32, y: f32, size: f32, gray: u8) {
        let stroke = Stroke { width: thick, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        let k = size / side;
        let place = Transform::from_row(k, 0.0, 0.0, k, x - size / 2.0, y - size / 2.0);
        let lines = read_outline(d).and_then(|path| path.stroke(&stroke, self.scale * k)?.transform(place));
        if let Some(path) = lines {
            self.fill_path(&path, gray);
        }
    }

    /// Draws words that are an outline, 1000 units to the em, with their baseline at `y`.
    pub fn written(&mut self, d: &str, x: f32, y: f32, size: f32, gray: u8) {
        let k = size / 1000.0;
        if let Some(path) = read_outline(d).and_then(|path| path.transform(Transform::from_row(k, 0.0, 0.0, k, x, y))) {
            self.fill_path(&path, gray);
        }
    }

    pub fn dot(&mut self, x: f32, y: f32, radius: f32, gray: u8) {
        if let Some(path) = PathBuilder::from_circle(x, y, radius) {
            self.fill_path(&path, gray);
        }
    }

    /// `radius` is to the outside of the line.
    pub fn ring(&mut self, x: f32, y: f32, radius: f32, width: f32, gray: u8) {
        if let Some(path) = PathBuilder::from_circle(x, y, radius - width / 2.0) {
            self.stroke_path(&path, width, gray);
        }
    }

    fn rounded(r: Rect, radius: f32) -> Option<Path> {
        let k = radius * 0.447_715; // How far a curve's handles stay from the corner, for a quarter circle.
        let (l, t, r, b) = (r.x, r.y, r.x + r.w, r.y + r.h);
        let mut p = PathBuilder::new();
        p.move_to(l + radius, t);
        p.line_to(r - radius, t);
        p.cubic_to(r - k, t, r, t + k, r, t + radius);
        p.line_to(r, b - radius);
        p.cubic_to(r, b - k, r - k, b, r - radius, b);
        p.line_to(l + radius, b);
        p.cubic_to(l + k, b, l, b - k, l, b - radius);
        p.line_to(l, t + radius);
        p.cubic_to(l, t + k, l + k, t, l + radius, t);
        p.close();
        p.finish()
    }

    /// A box with round corners: white inside, or `fill`.
    pub fn panel(&mut self, r: Rect, radius: f32, width: f32, line: u8, fill: u8) {
        if let Some(path) = Self::rounded(r, radius) {
            self.fill_path(&path, line);
        }
        let inner = Rect::new(r.x + width, r.y + width, r.w - 2.0 * width, r.h - 2.0 * width);
        if let Some(path) = Self::rounded(inner, (radius - width).max(0.0)) {
            self.fill_path(&path, fill);
        }
    }

    fn typeset(&mut self, text: &str, t: Type) -> Buffer {
        let size = t.size * self.scale * if t.family.is_none() { UI_FONT_SCALE } else { 1.0 };
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.4));
        buffer.set_size(&mut self.fonts, None, None);
        let attrs = Attrs::new()
            .family(Family::Name(t.family.unwrap_or("Noto Sans")))
            .weight(if t.bold { Weight::BOLD } else { Weight::NORMAL })
            .style(if t.italic { Style::Italic } else { Style::Normal });
        // One line, whatever a book's title holds.
        buffer.set_text(&mut self.fonts, &text.replace(['\n', '\r'], " "), attrs, Shaping::Advanced);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    pub fn text_width(&mut self, text: &str, t: Type) -> f32 {
        let line = self.typeset(text, t).layout_runs().next().map_or(0.0, |run| run.line_w);
        line / self.scale
    }

    /// Draws one line with its baseline at `y`. Returns its width.
    pub fn text(&mut self, x: f32, y: f32, text: &str, t: Type, align: Align) -> f32 {
        let buffer = self.typeset(text, t);
        let Some((width, line_y)) = buffer.layout_runs().next().map(|run| (run.line_w, run.line_y)) else {
            return 0.0;
        };
        let left = x * self.scale
            - match align {
                Align::Left => 0.0,
                Align::Center => width / 2.0,
                Align::Right => width,
            };
        self.said.push((text.into(), (left + width / 2.0, (y - t.size / 3.0) * self.scale)));
        let (left, top) = (left.round() as i32, (y * self.scale - line_y).round() as i32);
        let (w, h, pixels) = (self.width as i32, self.height as i32, &mut self.gray);
        buffer.draw(&mut self.fonts, &mut self.glyphs, Color::rgb(0, 0, 0), |gx, gy, gw, gh, color| {
            for y in (top + gy).max(0)..(top + gy + gh as i32).min(h) {
                for x in (left + gx).max(0)..(left + gx + gw as i32).min(w) {
                    blend(&mut pixels[(y * w + x) as usize], t.gray, color.a());
                }
            }
        });
        width / self.scale
    }

    /// Where to tap for something that says this, or begins with it. What is on top was drawn last.
    pub fn find_said(&self, words: &str) -> Option<(f32, f32)> {
        let words = words.to_lowercase();
        let find = |is: &dyn Fn(&str) -> bool| self.said.iter().rev().find(|(text, _)| is(&text.to_lowercase())).map(|(_, at)| *at);
        find(&|text| text == words).or_else(|| find(&|text| text.starts_with(&words))).or_else(|| find(&|text| text.contains(&words)))
    }

    fn wrap(&mut self, width: f32, gap: f32, most: usize, text: &str, t: Type) -> Buffer {
        let s = self.scale;
        let mut text = text.replace(['\n', '\r'], " ");
        loop {
            let mut buffer = self.typeset(&text, t);
            let metrics = Metrics::new(buffer.metrics().font_size, gap * s);
            buffer.set_metrics(&mut self.fonts, metrics);
            buffer.set_wrap(&mut self.fonts, Wrap::WordOrGlyph);
            buffer.set_size(&mut self.fonts, Some(width * s), None);
            buffer.shape_until_scroll(&mut self.fonts, false);
            let ends: Vec<usize> =
                buffer.layout_runs().map(|run| run.glyphs.last().map_or(0, |glyph| glyph.end)).collect();
            if ends.len() <= most {
                return buffer;
            }
            // Leave room for the ellipsis, and try again if that was not enough.
            let mut end = ends[most - 1].min(text.trim_end_matches('…').len()).saturating_sub(2);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            text.truncate(text.trim_end().len());
            text.push('…');
        }
    }

    /// Text broken into lines that fit.
    pub fn break_lines(&mut self, width: f32, text: &str, t: Type) -> Vec<String> {
        let buffer = self.wrap(width, t.size, usize::MAX, text, t);
        let lines = buffer.layout_runs().map(|run| {
            let (start, end) = (run.glyphs.first().map_or(0, |glyph| glyph.start), run.glyphs.last().map_or(0, |glyph| glyph.end));
            run.text[start..end].trim_end().to_string()
        });
        lines.collect()
    }

    /// How many lines `paragraph` would draw.
    pub fn count_lines(&mut self, width: f32, most: usize, text: &str, t: Type) -> usize {
        self.wrap(width, t.size, most, text, t).layout_runs().count()
    }

    /// Several lines, the first with its baseline at `y`, cut short with an ellipsis after `most`. Letters in `mark` are
    /// white on black. Returns how many lines there were, and where the last one ends.
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        gap: f32,
        most: usize,
        text: &str,
        t: Type,
        mark: Option<Range<usize>>,
    ) -> (usize, f32) {
        let s = self.scale;
        let buffer = self.wrap(width, gap, most, text, t);
        let first = buffer.layout_runs().next().map_or(0.0, |run| run.line_y);
        self.said.push((text.into(), (x * s + width * s / 4.0, y * s)));
        let (left, top) = ((x * s).round() as i32, (y * s - first).round() as i32);
        let (w, h, pixels) = (self.width as i32, self.height as i32, &mut self.gray);
        buffer.draw(&mut self.fonts, &mut self.glyphs, Color::rgb(0, 0, 0), |gx, gy, gw, gh, color| {
            for y in (top + gy).max(0)..(top + gy + gh as i32).min(h) {
                for x in (left + gx).max(0)..(left + gx + gw as i32).min(w) {
                    blend(&mut pixels[(y * w + x) as usize], t.gray, color.a());
                }
            }
        });
        let (mut lines, mut end) = (0, 0.0);
        let mut marks = Vec::new();
        for run in buffer.layout_runs() {
            lines += 1;
            end = run.line_w / s;
            let mut marked =
                run.glyphs.iter().filter(|glyph| mark.as_ref().is_some_and(|mark| mark.contains(&glyph.start)));
            if let Some(a) = marked.next() {
                let b = marked.next_back().unwrap_or(a);
                let top = y + (run.line_top - first) / s;
                marks.push(Rect::new(x + a.x / s - 2.0, top + gap * 0.08, (b.x + b.w - a.x) / s + 4.0, gap * 0.88));
            }
        }
        for r in marks {
            self.invert(r);
        }
        (lines, end)
    }

    fn each_pixel(&mut self, r: Rect, change: impl Fn(u8) -> u8) {
        let edge = |v: f32, max: usize| ((v * self.scale).round().max(0.0) as usize).min(max);
        let (x0, x1) = (edge(r.x, self.width), edge(r.x + r.w, self.width));
        for y in edge(r.y, self.height)..edge(r.y + r.h, self.height) {
            for pixel in &mut self.gray[y * self.width + x0..y * self.width + x1] {
                *pixel = change(*pixel);
            }
        }
    }

    /// Shades the paper and leaves the ink.
    pub fn shade(&mut self, r: Rect, gray: u8) {
        self.each_pixel(r, |pixel| (u16::from(pixel) * u16::from(gray) / 255) as u8);
    }

    pub fn invert(&mut self, r: Rect) {
        self.each_pixel(r, |pixel| 255 - pixel);
    }

    /// The text, shortened with an ellipsis to fit.
    pub fn fit(&mut self, text: &str, t: Type, max: f32) -> String {
        if self.text_width(text, t) <= max {
            return text.to_string();
        }
        let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        let shortened = |n: usize| format!("{}…", text[..ends[n]].trim_end());
        let (mut fits, mut over) = (0, ends.len());
        while over - fits > 1 {
            let middle = (fits + over) / 2;
            if self.text_width(&shortened(middle), t) <= max { fits = middle } else { over = middle }
        }
        shortened(fits)
    }

    /// A page at its own size.
    pub fn page(&mut self, page: &Page) {
        if page.cover {
            self.picture(page, 0.0, 0.0);
            return;
        }
        let w = self.width.min(page.width as usize);
        for y in 0..self.height.min(page.height as usize) {
            let from = y * page.width as usize;
            self.gray[y * self.width..y * self.width + w].copy_from_slice(&page.gray[from..from + w]);
        }
    }

    /// A cover, which keeps its own colours in dark mode.
    pub fn picture(&mut self, picture: &Page, x: f32, y: f32) {
        if self.dark {
            let gray = picture.gray.iter().map(|gray| 255 - gray).collect();
            self.place(&Page { gray, ..*picture }, x, y);
        } else {
            self.place(picture, x, y);
        }
    }

    /// A small copy of a page. The size is in pixels.
    pub fn shrink(page: &Page, w: usize, h: usize) -> Page {
        let (pw, ph) = (page.width as usize, page.height as usize);
        let mut gray = Vec::with_capacity(w * h);
        for y in 0..h {
            let (from, to) = (y * ph / h, ((y + 1) * ph / h).max(y * ph / h + 1));
            for x in 0..w {
                let (left, right) = (x * pw / w, ((x + 1) * pw / w).max(x * pw / w + 1));
                let sum: usize = (from..to)
                    .map(|row| page.gray[row * pw + left..row * pw + right].iter().map(|g| *g as usize).sum::<usize>())
                    .sum();
                gray.push((sum / ((to - from) * (right - left))) as u8);
            }
        }
        Page { width: w as u32, height: h as u32, gray, cover: page.cover }
    }

    /// A picture at its own size, with its corner at a position.
    pub fn place(&mut self, picture: &Page, x: f32, y: f32) {
        let (x0, y0) = ((x * self.scale).round() as usize, (y * self.scale).round() as usize);
        let w = (picture.width as usize).min(self.width.saturating_sub(x0));
        for (row, line) in picture.gray.chunks_exact(picture.width as usize).enumerate().take(self.height.saturating_sub(y0)) {
            let at = (y0 + row) * self.width + x0;
            self.gray[at..at + w].copy_from_slice(&line[..w]);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn outlines_are_read_as_svg_does() {
        let b = super::read_outline("M10 20l5 0-2-5C1 2 3 4 5 6c1-1 2-2 3-3z").unwrap().bounds();
        assert_eq!((b.right(), b.bottom()), (15.0, 20.0));
        assert!(super::read_outline("M10 20a1 1").is_none());
    }

    #[test]
    fn titles_in_any_writing_have_letters_instead_of_boxes() {
        let mut c = super::Canvas::new(600, 800, 300);
        c.add_fallbacks(&kuiwi_book::fallbacks(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/symbols").as_ref()));
        for title in ["红楼梦", "紅樓夢", "吾輩は猫である", "채식주의자", "ألف ليلة وليلة", "סיפור", "สี่แผ่นดิน", "गोदान", "গীতাঞ্জলি", "பொன்னியின்", "ვეფხისტყაოსანი", "Война и мир"] {
            for t in [super::plain(30.0), super::bold(30.0), super::Type { italic: true, ..super::plain(30.0) }] {
                let buffer = c.typeset(title, t);
                assert!(buffer.layout_runs().flat_map(|run| run.glyphs).all(|glyph| glyph.glyph_id != 0), "{title}, bold {}, italic {}", t.bold, t.italic);
            }
        }
    }
}
