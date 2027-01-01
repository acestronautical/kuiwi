//! How a page looks. Sizes are in pixels at 300 dpi, as measured on a Kindle Oasis 3, and scale to other screens.

use std::path::PathBuf;

/// Font sizes for each step of the size slider. Steps 2 to 8 were measured; the rest continue the curve.
pub const FONT_SIZES: [f32; 14] = [
    30.0, 33.0, 35.0, 39.5, 44.0, 48.0, 52.5, 58.5, 66.0, 76.0, 89.0, 105.0, 125.0, 150.0,
];

/// Smaller ones, for those who want more to choose from.
const SMALLER: [f32; 4] = [20.0, 22.5, 25.0, 27.5];

/// How many sizes there are with the smaller ones, and with one between every two of the others.
pub const FINE_SIZES: usize = SMALLER.len() + 2 * FONT_SIZES.len() - 1;

/// Which of those a size is, and the other way around. `nudge` is how far it is from one of `FONT_SIZES`.
pub fn fine_step(size: usize, nudge: i8) -> usize {
    (SMALLER.len() + 2 * size.clamp(1, FONT_SIZES.len()) - 1).saturating_add_signed(nudge.into()).clamp(1, FINE_SIZES)
}

pub fn from_fine_step(step: usize) -> (usize, i8) {
    let step = step.clamp(1, FINE_SIZES);
    match step.checked_sub(SMALLER.len() + 1) {
        Some(more) => (1 + more / 2, (more % 2) as i8),
        None => (1, step as i8 - SMALLER.len() as i8 - 1),
    }
}

/// Steps of the bold slider, besides none.
pub const BOLD_STEPS: usize = 5;

/// Steps of the slider that makes fixed pages darker, besides none.
pub const DARK_STEPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Margins {
    Narrow,
    Medium,
    Wide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Spacing {
    Tight,
    Normal,
    Loose,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageStyle {
    pub width: u32,
    pub height: u32,
    /// Older Kindles have 167 or 212 dots per inch, newer ones 300.
    pub dpi: u32,
    /// 1 to 14, as on the size slider.
    pub size: usize,
    /// See `fine_step`.
    pub nudge: i8,
    /// 0 to 5, as on the bold slider.
    pub bold: usize,
    pub margins: Margins,
    pub spacing: Spacing,
    pub justify: bool,
    /// Breaks long words at the ends of lines, in languages whose rules are known.
    pub hyphenate: bool,
    /// Fits letter pairs such as "To" closer together. Kindles leave it out for MOBI books.
    pub kerning: bool,
    /// Family name, as the font file declares it.
    pub family: String,
    /// Files for writing that the family does not have. See `fallbacks`.
    pub fallbacks: Vec<PathBuf>,
    /// The book's own fonts that this takes the place of. It keeps the others.
    pub replaced: Vec<String>,
    /// The rest is for pages that are fixed. This cuts away the empty margins around them.
    pub trim: bool,
    /// One column at a time, for pages with two.
    pub columns: bool,
    /// Makes thin or pale print darker, from 0 to 4.
    pub dark: usize,
}

impl PageStyle {
    pub fn new(width: u32, height: u32, dpi: u32) -> Self {
        Self {
            width,
            height,
            dpi,
            size: 3,
            nudge: 0,
            bold: 0,
            margins: Margins::Narrow,
            spacing: Spacing::Normal,
            justify: true,
            hyphenate: true,
            kerning: true,
            family: "Libron".into(),
            fallbacks: Vec::new(),
            replaced: Vec::new(),
            trim: true,
            columns: false,
            dark: 0,
        }
    }

    fn scaled(&self, px: f32) -> f32 {
        px * self.dpi as f32 / 300.0
    }

    pub fn font_px(&self) -> f32 {
        let (size, nudge) = from_fine_step(fine_step(self.size, self.nudge));
        self.scaled(match usize::try_from(nudge) {
            Ok(0) => FONT_SIZES[size - 1],
            Ok(_) => (FONT_SIZES[size - 1] + FONT_SIZES[size]) / 2.0,
            Err(_) => SMALLER[SMALLER.len() - usize::from(nudge.unsigned_abs())],
        })
    }

    /// How much thicker each stem is, as a share of the font size. The last step is about as heavy as a bold font.
    pub(crate) fn weight(&self) -> f32 {
        self.bold.min(BOLD_STEPS) as f32 * 0.01
    }

    /// Whole pixels, so every gap between lines is the same.
    pub fn line_px(&self) -> f32 {
        let ratio = match self.spacing {
            Spacing::Tight => 1.2,
            Spacing::Normal => 1.4,
            Spacing::Loose => 1.7,
        };
        (self.font_px() * ratio).round()
    }

    pub fn side_px(&self) -> f32 {
        self.scaled(match self.margins {
            Margins::Narrow => 82.0,
            Margins::Medium => 163.0,
            // A guess: as much again.
            Margins::Wide => 244.0,
        })
        .round()
    }

    /// Space above the text.
    pub fn top_px(&self) -> f32 {
        self.scaled(56.0).round()
    }

    /// Space below the lowest line, where the footer sits.
    pub fn bottom_px(&self) -> f32 {
        self.scaled(78.0).round()
    }

    pub fn css(&self) -> String {
        // On the body, so anything the book centres stays that way. MOBI books ask for justified text in each paragraph.
        let align = if self.justify {
            "body { text-align: justify; }"
        } else {
            "body, [align=justify] { text-align: left; }"
        };
        // Thicker letters take from the gaps between them, so they get that back. A book's own spacing stays. Letters that are
        // joined to each other must stay so.
        let spaced = if self.bold == 0 {
            String::new()
        } else {
            format!(
                "body, h1, h2, h3, h4, h5, h6 {{ letter-spacing: {}em; }}\n\
                 :lang(ar), :lang(fa), :lang(ur), :lang(ps), :lang(ug), :lang(syr), :lang(hi), :lang(mr), :lang(ne), :lang(sa), :lang(bn), :lang(pa) \
                 {{ letter-spacing: normal; }}\n",
                self.weight()
            )
        };
        // A ratio rather than pixels, so headings get taller lines. Words in narrow columns would be pulled apart and columns would
        // touch, unless the book has rules of its own for them.
        format!(
            ":root {{ --cre-dot: {dot:.3}; }}\n\
             body {{ font-feature-settings: \"kern\" {kerning}; }}\n\
             body, p, li, blockquote, dd {{ line-height: {ratio:.5} !important; }}\n\
             {spaced}{align}\n\
             :where(td, th) {{ padding: 0 0.3em; }}\n\
             :where(td), :where(td, th) [align=justify] {{ text-align: start; }}\n",
            // Measured on a Kindle Oasis 3.
            dot = (self.dpi as f32 / 212.0).max(1.0),
            kerning = u8::from(self.kerning),
            ratio = self.line_px() / self.font_px()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finer_steps_only_ever_get_larger() {
        let at = |step: usize| {
            let (size, nudge) = from_fine_step(step);
            assert_eq!(fine_step(size, nudge), step);
            PageStyle { size, nudge, ..PageStyle::new(600, 800, 300) }.font_px()
        };
        let all: Vec<f32> = (1..=FINE_SIZES).map(at).collect();
        assert!(all.is_sorted_by(|a, b| a < b), "{all:?}");
        for (n, size) in FONT_SIZES.iter().enumerate() {
            assert_eq!(PageStyle { size: n + 1, ..PageStyle::new(600, 800, 300) }.font_px(), *size);
            assert!(all.contains(size));
        }
    }
}
