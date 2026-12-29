//! What Kuiwi remembers.

use kuiwi_book::{Margins, PageStyle, Spacing};
use serde::{Deserialize, Serialize};

/// How pages look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub size: usize,
    pub bold: usize,
    pub margins: Margins,
    pub spacing: Spacing,
    pub justify: bool,
    pub family: String,
}

impl Default for Look {
    fn default() -> Self {
        Self { size: 3, bold: 0, margins: Margins::Narrow, spacing: Spacing::Normal, justify: true, family: "Literata".into() }
    }
}

impl Look {
    pub fn apply(&self, style: &mut PageStyle) {
        style.size = self.size;
        style.bold = self.bold;
        style.margins = self.margins;
        style.spacing = self.spacing;
        style.justify = self.justify;
        style.family.clone_from(&self.family);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub size: usize,
    pub margins: Margins,
    pub spacing: Spacing,
    /// Built-in themes leave these as they are.
    #[serde(default)]
    pub bold: Option<usize>,
    pub justify: Option<bool>,
    pub family: Option<String>,
    /// Saved by the reader, so it can be renamed and deleted.
    pub own: bool,
    pub shown: bool,
}

impl Theme {
    fn built_in(name: &str, size: usize, spacing: Spacing, shown: bool) -> Self {
        Self { name: name.into(), size, margins: Margins::Narrow, spacing, bold: None, justify: None, family: None, own: false, shown }
    }

    pub fn save(name: String, look: &Look) -> Self {
        Self {
            name,
            size: look.size,
            margins: look.margins,
            spacing: look.spacing,
            bold: Some(look.bold),
            justify: Some(look.justify),
            family: Some(look.family.clone()),
            own: true,
            shown: true,
        }
    }

    pub fn apply(&self, look: &mut Look) {
        look.size = self.size;
        look.margins = self.margins;
        look.spacing = self.spacing;
        if let Some(bold) = self.bold {
            look.bold = bold;
        }
        if let Some(justify) = self.justify {
            look.justify = justify;
        }
        if let Some(family) = &self.family {
            look.family.clone_from(family);
        }
    }

    pub fn matches(&self, look: &Look) -> bool {
        let mut same = look.clone();
        self.apply(&mut same);
        same == *look
    }
}

/// What the bottom left corner shows while reading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Progress {
    #[default]
    Page,
    TimeInChapter,
    TimeInBook,
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    pub progress: Progress,
    pub clock: bool,
    pub themes: Vec<Theme>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            look: Look::default(),
            progress: Progress::default(),
            clock: false,
            themes: vec![
                Theme::built_in("Compact", 2, Spacing::Tight, true),
                Theme::built_in("Standard", 4, Spacing::Normal, true),
                Theme::built_in("Large", 7, Spacing::Normal, true),
                Theme::built_in("Low Vision", 11, Spacing::Normal, false),
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub place: String,
    /// The first words of the page.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Highlight {
    pub start: String,
    pub end: String,
    pub text: String,
    #[serde(default)]
    pub note: String,
}

/// Everything about one book.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookState {
    /// Where reading stopped.
    pub place: Option<String>,
    pub percent: usize,
    pub bookmarks: Vec<Bookmark>,
    pub highlights: Vec<Highlight>,
    pub seconds_per_page: f32,
    pub turns_seen: u32,
}

impl Default for BookState {
    fn default() -> Self {
        Self { place: None, percent: 0, bookmarks: Vec::new(), highlights: Vec::new(), seconds_per_page: 60.0, turns_seen: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::{Look, Settings, Theme};

    #[test]
    fn a_saved_theme_brings_everything_back() {
        let look = Look { size: 6, bold: 2, justify: false, family: "Charis".into(), ..Look::default() };
        let theme = Theme::save("Mine".into(), &look);
        let mut other = Look::default();
        assert!(!theme.matches(&other));
        theme.apply(&mut other);
        assert_eq!(other, look);
    }

    #[test]
    fn a_built_in_theme_keeps_the_font() {
        let mut look = Look { family: "Charis".into(), ..Look::default() };
        Settings::default().themes[2].apply(&mut look);
        assert_eq!((look.size, look.family.as_str()), (7, "Charis"));
    }
}
