//! Fit the current book to the drawing before the chair arm or foreground books go on.

use kuiwi_book::{Family, Page};

use crate::canvas::{Align, Canvas, Type, bold};
use super::{WIDE, layers::{Layer, Picture}, part};

/// Ignore isolated specks and stretch faint ink without amplifying paper grain.
fn jacket(mut cover: Page) -> Page {
    let mut tones = [0usize; 256];
    for &gray in &cover.gray {
        tones[gray as usize] += 1;
    }
    let percentile = |skip| {
        let mut count = 0;
        for (gray, pixels) in tones.iter().enumerate() {
            count += pixels;
            if count > skip {
                return gray as i32;
            }
        }
        255
    };
    let low = percentile(cover.gray.len() / 50);
    let high = percentile(cover.gray.len() * 49 / 50);
    if high - low >= 24 {
        let span = (high - low).max(100);
        let offset = (low - (span - (high - low)) / 2).clamp(0, 255 - span);
        for gray in &mut cover.gray {
            *gray = ((i32::from(*gray) - offset) * 255 / span).clamp(0, 255) as u8;
        }
    }
    cover
}

fn lettered(title: &str, binding: u32, fonts: impl FnOnce() -> Vec<Family>) -> Option<Page> {
    let (family, italic) = match binding % 4 {
        0 if title.len() <= 12 && title.is_ascii() => ("Cinzel Decorative", false),
        1 => ("Libron", true),
        2 => ("Noto Serif", false),
        _ => ("Libron", false),
    };
    let mut c = Canvas::new(192, 288, 600);
    let name = c.add_own_font(family, || {
        if family == "Cinzel Decorative" {
            return Some(include_bytes!("../../../../../assets/symbols/CinzelDecorative-Bold.ttf").to_vec());
        }
        let face = if italic { "BoldItalic" } else { "Bold" };
        let font = fonts().into_iter().find(|font| font.name == family)?;
        let file = font.files.iter().find(|path| path.file_stem().is_some_and(|stem| stem == face))?;
        std::fs::read(file).inspect_err(|e| eprintln!("book jacket font: {e}")).ok()
    })?;
    for size in (14..=32).rev().step_by(2) {
        let style = Type { family: Some(&name), italic, ..bold(size as f32) };
        let lines = c.break_lines(80., title, style);
        if lines.len() > 3 || lines.join(" ") != title || lines.iter().any(|line| c.text_width(line, style) > 80.) {
            continue;
        }
        let gap = style.size * 1.12;
        let first = 72. + style.size * 0.35 - (lines.len() - 1) as f32 * gap / 2.;
        for (i, line) in lines.iter().enumerate() {
            c.text(48., first + i as f32 * gap, line, style, Align::Center);
        }
        return Some(Page { width: 192, height: 288, gray: c.gray, cover: true });
    }
    None
}

pub(crate) struct Jacket {
    cloth: u8,
    pub(crate) design: Design,
}

pub(crate) enum Design {
    Plain,
    Tooled(Page),
    Art(Page),
    Lettering(Page),
}

/// A small amount of bookbinding detail, without a picture or title.
fn binding(style: usize) -> Design {
    let mut gray = vec![255; 72 * 108];
    for (at, pixel) in gray.iter_mut().enumerate() {
        let (x, y) = (at % 72, at / 72);
        let edge = x.min(71 - x).min(y.min(107 - y));
        let marked = match style {
            0 => x < 11 || x == 14,
            1 => (4..=5).contains(&edge),
            2 => matches!(y.min(107 - y), 9..=10 | 14..=15) && (5..67).contains(&x),
            3 => (14..=19).contains(&(x.abs_diff(36) * 3 + y.abs_diff(45) * 2)),
            _ => unreachable!(),
        };
        if marked {
            *pixel = if style == 0 { 160 } else { 86 };
        }
    }
    Design::Tooled(Page { width: 72, height: 108, gray, cover: true })
}

pub(crate) fn edition(index: usize, since: i64, decorated: impl FnOnce(bool) -> Option<Design>) -> Jacket {
    // The cloth belongs to the volume, even when it is picked up again years later.
    const CLOTH: [u8; 8] = [51, 187, 85, 221, 153, 34, 170, 68];
    let cloth = CLOTH[index % CLOTH.len()];
    // Use the start of this read, not today's visit. Keep the same bits on ARM and desktop.
    let mut design = match (super::mix(since, 51 + index as u64) as u32) % 10 {
        0..=4 => match super::mix(index as i64, 52) % 8 {
            style @ 0..=3 => binding(style),
            _ => Design::Plain,
        },
        choice => decorated(choice >= 7).unwrap_or(Design::Plain),
    };
    if let Design::Art(page) = &mut design {
        tone_match(page, cloth);
    }
    Jacket { cloth, design }
}

/// Move the average tone toward the cloth, compressing only the side that lacks headroom.
fn tone_match(page: &mut Page, cloth: u8) {
    let mean = (page.gray.iter().map(|&v| u64::from(v)).sum::<u64>() / page.gray.len() as u64) as i32;
    let target = (mean + 3 * i32::from(cloth) + 2) / 4;
    for pixel in &mut page.gray {
        let delta = i32::from(*pixel) - mean;
        let (from, to) = if delta < 0 { (mean, target) } else { (255 - mean, 255 - target) };
        *pixel = (target + delta * to.min(from) / from.max(1)) as u8;
    }
}

pub(crate) fn decorate(title: &str, lettering: bool, cover: Option<Page>, fonts: impl FnOnce() -> Vec<Family>) -> Option<Design> {
    let title = title.trim();
    let binding = title.bytes().fold(0x811c9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x01000193));
    if (cover.is_none() || lettering) && !title.is_empty() && title.len() <= 48
        && title.chars().all(|ch| matches!(ch, ' '..='~' | 'À'..='ɏ' | '’' | '–'))
        && let Some(page) = lettered(title, binding >> 16, fonts)
    {
        return Some(Design::Lettering(page));
    }
    cover.map(jacket).map(Design::Art)
}

// Last row of feather ink in each column where the duster touches the book.
fn feather(x: usize, y: usize) -> bool {
    const EDGE: [u8; 56] = [
        138, 138, 142, 144, 145, 146, 146, 146, 147, 146, 147, 148, 149, 149,
        149, 149, 149, 148, 149, 150, 151, 151, 150, 150, 150, 149, 150, 151,
        151, 151, 150, 150, 150, 151, 151, 150, 149, 148, 148, 149, 149, 149,
        148, 149, 148, 148, 146, 145, 145, 145, 142, 141, 141, 137, 136, 134,
    ];
    (44..100).contains(&x) && y <= usize::from(EDGE[x - 44])
}

impl Picture {
    fn bind(&mut self, pose: &str, origin: (usize, usize), cloth: u8) {
        // Original midtone and horizontal spans (row, left, right) along the drawn boards and spine.
        let (base, spans): (i32, &[(usize, i32, i32)]) = match pose {
            "book-rest" => (177, &[(9, 27, 27), (12, 27, 61), (76, 14, 49), (80, 49, 49)]),
            "book-stump" => (177, &[(6, 42, 42), (12, 13, 44), (66, 29, 61), (74, 31, 31)]),
            "k-chairreads" => (51, &[(33, 18, 18), (46, 22, 41), (64, 28, 46), (76, 49, 49)]),
            "k-back" => (204, &[(3, 127, 132), (32, 75, 181), (63, 64, 192)]),
            "k-nest-reads" => (51, &[(72, 51, 51), (76, 52, 165), (95, 54, 166), (121, 87, 167)]),
            "k-grass-reads" => (85, &[(62, 34, 34), (90, 47, 74), (95, 50, 143), (108, 55, 149), (130, 89, 158)]),
            "k-tome-reads" => (201, &[(38, 2, 139), (53, 4, 137), (132, 16, 128), (144, 59, 65)]),
            "k-dozes" => (158, &[(130, 60, 60), (139, 9, 69), (149, 7, 79), (164, 20, 98), (177, 32, 39), (185, 38, 38)]),
            "l-bookmark" => (132, &[(99, 140, 140), (105, 140, 201), (203, 140, 201), (214, 200, 200)]),
            "l-dusts" => (170, &[(133, 98, 98), (138, 44, 116), (148, 6, 157), (170, 76, 76)]),
            "l-dozes" => (145, &[(79, 10, 24), (90, 9, 85), (102, 10, 83), (113, 83, 83)]),
            _ => return,
        };
        for pair in spans.windows(2) {
            let [(top, left, right), (bottom, end_left, end_right)] = [pair[0], pair[1]];
            for y in top..bottom {
                let edge = |a, b| (a + (b - a) * (y - top) as i32 / (bottom - top) as i32) as usize;
                for x in edge(left, end_left)..=edge(right, end_right) {
                    if pose == "k-tome-reads" && y < 52 - x.abs_diff(60) / 5
                        || pose == "k-back" && y > 29 + x.abs_diff(130) / 2
                        || pose == "l-dusts" && feather(x, y)
                    {
                        continue;
                    }
                    let pixel = &mut self.pixels[(origin.1 + y) * WIDE + origin.0 + x];
                    let grain = i32::from(*pixel) - base;
                    if pose == "l-dusts" && *pixel > 42 {
                        *pixel = (i32::from(cloth) * i32::from(*pixel).min(base) / base) as u8;
                    } else if pose == "k-back" && *pixel > 243 && x < 124 && y < 26 + x.abs_diff(130) / 2 {
                        *pixel = cloth.saturating_add(34);
                    } else if (-47..=39).contains(&grain) && *pixel > 22 {
                        *pixel = (i32::from(cloth) + grain / 2).clamp(17, 238) as u8;
                    }
                }
            }
        }
    }

    pub(super) fn with_book(&mut self, pose: &str, shift: (isize, isize), cover: Option<&Jacket>) {
        self.put_moved(pose, shift);
        self.decorate_book(pose, shift, cover);
    }

    pub(super) fn decorate_book(&mut self, pose: &str, shift: (isize, isize), cover: Option<&Jacket>) {
        let Some(cover) = cover.filter(|_| !self.pixels.is_empty()) else { return };
        let at = part(pose);
        let origin = (at.x.saturating_add_signed(shift.0), at.y.saturating_add_signed(shift.1));
        let cloth = cover.cloth;
        self.bind(pose, origin, cloth);
        let (cover, ink) = match &cover.design {
            Design::Plain => return,
            Design::Art(page) => (page, None),
            Design::Lettering(mask) | Design::Tooled(mask) => (mask, Some(if cover.cloth < 128 { 255 } else { 0 })),
        };
        // Top left and the two edges of the visible board, in the pose's coordinates.
        let (corner, across, down) = match pose {
            "book-rest" => ((29, 11), (32, 2), (-13, 65)),
            "book-stump" => ((14, 13), (28, -6), (18, 55)),
            "k-chairreads" => ((19, 34), (21, 13), (9, 29)),
            "k-back" => ((76, 35), (47, -26), (-9, 23)),
            "k-nest-reads" => ((114, 91), (48, -13), (1, if ink.is_some() { 36 } else { 47 })),
            "k-grass-reads" => ((94, 96), (47, -1), (12, 32)),
            "k-tome-reads" => ((75, 53), (56, -11), (0, 62)),
            "k-dozes" => ((14, 140), (46, -8), (30, 34)),
            "l-bookmark" => ((141, 101), (58, 6), (0, 103)),
            "l-dusts" => ((80, 135), (72, 15), (-68, 19)),
            "l-dozes" => ((43, 78), (29, -5), (51, 7)),
            _ => {
                // Only the tail of the ribbon shows between the pages at the foot of the spine.
                let (x, y) = match pose {
                    "k-reads" => (25, 137),
                    "k-brush-reads" => (64, 146),
                    "k-reads2" => (155, 137),
                    "k-reads3" => (160, 137),
                    "k-nest-dozes" => (107, 108),
                    "l-reads" => (65, 149),
                    "l-turns" => (57, 111),
                    "l-naps" => (64, 164),
                    _ => return,
                };
                let mut ribbon = Layer::open("book-ribbon");
                let high = ribbon.pixels.len() / (2 * ribbon.wide);
                for (row, line) in ribbon.pixels.chunks_exact_mut(2 * ribbon.wide).enumerate() {
                    let ink = cover.gray[(row * cover.height as usize / high) * cover.width as usize + cover.width as usize / 2];
                    for pixel in line.as_chunks_mut::<2>().0 {
                        pixel[0] = pixel[0].min(ink.max(68));
                    }
                }
                self.copy(&ribbon, (0, 0, ribbon.wide, high), (origin.0 + x - 12, origin.1 + y - 3));
                return;
            }
        };
        let (a, b): (i32, i32) = across;
        let (c, d): (i32, i32) = down;
        let area = a * d - b * c;
        // Fade the print into the cloth over the same narrow margin in book coordinates.
        let margin = area / 6;
        for y in b.min(0)..b.max(0) + d {
            for x in c.min(0)..c.max(0) + a {
                // Invert the two edge vectors to sample the miniature without leaving gaps.
                let (u, v) = (x * d - y * c, y * a - x * b);
                if (0..area).contains(&u) && (0..area).contains(&v) {
                    // The feathers lie over the far edge of the jacket.
                    if pose == "l-dusts" && feather((corner.0 + x) as usize, (corner.1 + y) as usize) {
                        continue;
                    }
                    // The braided rim hides the foot of the book.
                    if pose == "k-nest-reads" && y >= 25 {
                        continue;
                    }
                    // Average across the screen pixel, especially on foreshortened covers.
                    let mut sum = 0;
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let col = (3 * u + dx * d - dy * c).clamp(0, 3 * area - 1) as usize * cover.width as usize / (3 * area) as usize;
                            let row = (3 * v + dy * a - dx * b).clamp(0, 3 * area - 1) as usize * cover.height as usize / (3 * area) as usize;
                            sum += i32::from(cover.gray[row * cover.width as usize + col]);
                        }
                    }
                    let dest = (origin.1 + (corner.1 + y) as usize) * WIDE + origin.0 + (corner.0 + x) as usize;
                    let gray = (sum + 4) / 9;
                    // White in the lettering mask leaves the original cloth and shading untouched.
                    self.pixels[dest] = match ink {
                        Some(ink) => ((gray * i32::from(self.pixels[dest]) + (255 - gray) * ink + 127) / 255) as u8,
                        None => {
                            // Let the cloth show through the print, including the shadow under the feathers.
                            let under = i32::from(self.pixels[dest]);
                            let print = (3 * gray + under + 2) / 4;
                            let shaded = if pose == "l-dusts" {
                                print * under.min(i32::from(cloth)) / i32::from(cloth)
                            } else {
                                print
                            };
                            let edge = (2 * u.min(area - u)).min(3 * v.min(area - v)).min(margin);
                            ((shaded * edge + under * (margin - edge) + margin / 2) / margin) as u8
                        }
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphic_covers_follow_the_cloth_without_losing_the_ink() {
        for (cloth, paper) in [(51u8, 255u8), (221, 0)] {
            let mut page = Page { width: 5, height: 1, gray: vec![paper, paper, paper, paper, 255 - paper], cover: true };
            tone_match(&mut page, cloth);
            assert!(page.gray[0].abs_diff(cloth) * 2 < paper.abs_diff(cloth));
            assert!(page.gray[0].abs_diff(page.gray[4]) >= 68);
        }
    }

    #[test]
    fn print_fades_at_the_edges_without_washing_out_the_middle() {
        let page = Page { width: 1, height: 1, gray: vec![255], cover: true };
        let book = Jacket { cloth: 51, design: Design::Art(page) };
        let mut p = Picture { pixels: vec![255; WIDE * super::super::HIGH], names: Vec::new() };
        let at = part("l-bookmark");
        p.with_book(at.name, (0, 0), Some(&book));
        let sample = |x: usize| p.pixels[(at.y + 150) * WIDE + at.x + x];
        assert!(sample(141) < sample(143) && sample(143) < sample(170));
        assert!(sample(198) < sample(196) && sample(196) < sample(170));
        assert!(sample(170).abs_diff(204) <= 2);
    }

    #[test]
    fn printed_art_picks_up_the_cloth_and_the_shadow_but_not_the_feathers() {
        let sample = |cloth| {
            let page = Page { width: 1, height: 1, gray: vec![240], cover: true };
            let book = Jacket { cloth, design: Design::Art(page) };
            let mut p = Picture { pixels: vec![255; WIDE * super::super::HIGH], names: Vec::new() };
            let brush = part("l-dusts");
            p.with_book(brush.name, (0, 0), Some(&book));
            let at = |x: usize, y: usize| p.pixels[(brush.y + y) * WIDE + brush.x + x];
            (at(75, 144), at(75, 152), at(75, 161))
        };
        let (feather, shadow, face) = sample(51);
        let (other_feather, _, pale) = sample(187);
        assert_eq!(feather, other_feather);
        assert!(shadow < face && 51 < face && face < pale && pale < 240, "{shadow}, {face}, {pale}");
    }

    #[test]
    fn the_same_volume_keeps_its_cloth_in_every_room() {
        let mut p = Picture { pixels: vec![255; WIDE * super::super::HIGH], names: Vec::new() };
        let mut shades = std::collections::HashSet::new();
        for index in 0..8 {
            let book = edition(index, 3, |_| None);
            assert_eq!(book.cloth, edition(index, 91, |_| None).cloth);
            shades.insert(book.cloth);
            for (pose, x, y) in [("book-rest", 36, 38), ("k-nest-reads", 141, 101), ("k-grass-reads", 119, 107), ("k-tome-reads", 102, 87), ("k-dozes", 55, 153), ("l-bookmark", 170, 160)] {
                p.pixels.fill(255);
                p.with_book(pose, (0, 0), Some(&book));
                let at = part(pose);
                let gray = p.pixels[(at.y + y) * WIDE + at.x + x];
                assert!(gray.abs_diff(book.cloth) <= 17, "{pose}: {gray} instead of {}", book.cloth);
            }
        }
        assert!(shades.len() > 1);
    }

    #[test]
    fn short_titles_fit_in_distinct_bindings_without_cutting_words_off() {
        let fonts = || kuiwi_book::families(&["../../assets/fonts/Libron".into(), "../../assets/fonts/Noto Serif".into()]);
        let mut designs = std::collections::HashSet::new();
        for binding in 0..4 {
            let page = lettered("Emma", binding, fonts).unwrap();
            assert!(page.gray.chunks_exact(page.width as usize).skip(90).take(108).any(|row| row[24..168].iter().any(|&g| g < 80)));
            assert!(designs.insert(page.gray));
        }
        assert!(decorate("AnUnreasonablyLongUnbrokenWord", true, None, fonts).is_none());
    }

    #[test]
    fn titles_leave_the_binding_visible_between_letters() {
        for (pose, cloth) in [("book-rest", 51), ("k-nest-reads", 187), ("k-dozes", 51)] {
            let title = Jacket { cloth, design: Design::Lettering(lettered("Emma", 0, Vec::new).unwrap()) };
            let mut p = Picture { pixels: vec![255; WIDE * super::super::HIGH], names: Vec::new() };
            p.with_book(pose, (0, 0), Some(&Jacket { cloth, design: Design::Plain }));
            let plain = p.pixels.clone();
            p.pixels.fill(255);
            p.with_book(pose, (0, 0), Some(&title));
            let mut changed = 0;
            for (before, after) in plain.into_iter().zip(p.pixels) {
                if before != after {
                    assert_eq!(after > before, cloth < 128);
                    changed += 1;
                }
            }
            assert!((10..600).contains(&changed), "{pose}: {changed} pixels changed");
        }
    }

    #[test]
    fn faint_ink_gains_contrast_without_posterizing_the_picture() {
        let page = Page { width: 10, height: 10, gray: (70..170).collect(), cover: true };
        let gray = jacket(page).gray;
        assert!(gray[90] - gray[10] > 160);
        assert!(gray.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
