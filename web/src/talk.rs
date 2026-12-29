//! What Kuiwi and this program say to each other, one line of JSON at a time. The same types are in `kuiwi-ui/src/web/talk.rs`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
pub enum Ask {
    /// Opens a page at a height, in pixels. `back` means a copy from earlier will do.
    Open { url: String, look: Look, y: f64, back: bool },
    /// One screen on or back.
    Turn { forward: bool },
    /// Moves what is at a point sideways, or turns if it all fits.
    Side { x: f32, y: f32, by: f64 },
    /// Positions are in pixels from the corner of the picture.
    Tap { x: f32, y: f32 },
    /// Fills in a text field and, with `enter`, sends its form.
    Type { field: u64, text: String, enter: bool },
    Pick { field: u64, choice: usize },
    /// Only the article, or the whole page.
    Article { on: bool },
    /// Downloads the book it offered.
    Save,
    /// Deletes cookies and copies of pages.
    Forget,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Look {
    pub width: u32,
    pub height: u32,
    /// How many CSS pixels wide the page is.
    pub css_width: f32,
    pub pictures: bool,
}

#[derive(Debug, Serialize)]
#[serde(tag = "news", rename_all = "lowercase")]
pub enum News {
    /// On its way to a page or a file.
    Loading { url: String },
    /// What the page looks like now. The pixels follow, one byte each.
    Page {
        url: String,
        title: String,
        /// Whether this is another page than before.
        new: bool,
        article: bool,
        y: f64,
        tall: f64,
        /// How far to the right it has been scrolled, and how wide it all is.
        x: f64,
        wide: f64,
        width: u32,
        height: u32,
    },
    Field { field: u64, text: String, password: bool },
    Choices { field: u64, choices: Vec<(String, bool)> },
    /// The address leads to a book. The size is in bytes, if the site says.
    Offer { name: String, size: Option<u64> },
    Saving { name: String, percent: Option<u64> },
    Saved { name: String },
    Failed { why: String },
    /// Nothing came of it.
    Nothing,
}
