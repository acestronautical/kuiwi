//! The help pages.

use crate::canvas::{Align, Canvas, bold, plain};

pub const TOPICS: [(&str, &[(&str, &str)]); 9] = [
    (
        "Turning pages",
        &[
            ("Forward and back", "Tap the right side of the page to go on, and the left edge to go back. You can also swipe, or use the page buttons if your Kindle has them."),
            ("Jumping", "Tap the top of the page for the menu. The two buttons at the bottom of it show pages in a row or nine at once, with a slider to move through the book."),
            ("Going back", "After a jump, the menu offers to take you back to where you were."),
        ],
    ),
    (
        "The menus",
        &[
            ("While reading", "Tap the top of the page. From left to right: text settings, contents and notes, bookmarks, search and more."),
            ("Brightness", "Tap or pull down the bar at the top of any screen for brightness, dark mode and settings."),
        ],
    ),
    (
        "Your library",
        &[
            ("Finding books", "Tap the sliders to filter your books, or the lines on the right to sort them. The book you are reading is always at the bottom."),
            ("Series", "Tap the lines on the right, then Series, to see each series in order. A book’s own menu shows the rest of its series."),
            ("One book that shows up twice", "Tap the dots on its cover, then Same Book as Another. They become one book with several formats. Undo it from Formats in the same menu."),
            ("A book’s cover and details", "Tap the dots on its cover, then Update Covers and Metadata. You choose what to use, and the book file is not changed."),
        ],
    ),
    (
        "Words, highlights and notes",
        &[
            ("Looking up a word", "Hold down on it. If you have several dictionaries, the arrow beside “Dictionary” switches between them. Your choice is remembered for books in the same language."),
            ("Highlighting", "Hold down on a word and drag to the end of the passage. Tap a highlight to change or delete it."),
            ("Taking notes with you", "Open the contents from the menu, choose Notes & Highlights, and tap Export. This saves everything as a text file in the notes folder."),
            ("Bookmarks", "Tap the top right corner of the page."),
        ],
    ),
    (
        "How the text looks",
        &[
            ("Text settings", "Tap the top of the page, then Aa. You can change the font, its size and weight, the margins, the spacing, and whether long words are broken at the ends of lines."),
            ("Themes", "Save settings you like as a theme, and switch with one tap."),
        ],
    ),
    (
        "Adding books",
        &[
            ("Which books work", "EPUB, MOBI and AZW3 without DRM, FB2, and plain text. Books in Amazon’s KFX format and books locked with DRM do not open."),
            ("From a phone", "Open Settings, then Extras, then Send from a phone. Scan the code with your phone’s camera and choose the files. This works from a computer’s web browser too, and also takes fonts and dictionaries."),
            ("From Calibre over Wi-Fi", "Open Settings, then Extras, then Calibre, and follow the steps there."),
            ("With a cable", "Connect to a computer, tap Connect, and copy them by hand or with Calibre. They show up in the library by themselves. If Kuiwi does not ask, hold the power button for a second and tap Connect to Computer."),
        ],
    ),
    (
        "Adding fonts and dictionaries",
        &[
            ("Fonts", "Put .ttf or .otf files in the fonts folder. Kuiwi sorts out which is bold and which is italic."),
            ("Dictionaries", "Put StarDict dictionaries in the dictionaries folder. Unpack them first. Each is a few files that end in .ifo, .idx and .dict or .dict.dz."),
            ("Removing them", "Open Settings, then Reading options, then Fonts and dictionaries."),
        ],
    ),
    (
        "The web browser",
        &[
            ("Opening it", "Choose Web browser from the menu in the library, or from Extras in Settings. Tap the bar at the top to search or to enter an address."),
            ("Getting around", "Tap links, and turn pages with the page buttons or a swipe. Swipe sideways to see the rest of something wide. The arrow at the top goes back."),
            ("Books", "Tap a link to an EPUB, MOBI or other book to download it. Kuiwi asks first, and then puts it in your library."),
            ("What to expect", "It is made for reading. There is no video, and sites that work like apps may not. If a page is slow or hard to read, try Reading View or Hide Pictures in its menu."),
        ],
    ),
    (
        "If something goes wrong",
        &[
            ("Going back to Amazon’s interface", "Hold the power button for a second, then tap Amazon’s Interface. Or press the power button seven times quickly, which works even if Kuiwi is stuck. Kuiwi comes back at the next restart."),
            ("Restarting", "Hold the power button for a second, then tap Restart. If nothing responds, hold it for about 40 seconds instead."),
            ("Updating Kuiwi", "Open Settings, then About Kuiwi, and tap Check for Updates. If a new version does not start, Kuiwi goes back to the one before by itself."),
            ("A book will not open", "It may be damaged, or locked with DRM. Try converting it to EPUB with Calibre."),
            ("Reporting a problem", "Tell us what you did and what happened at github.com/acestronautical/kuiwi/issues."),
        ],
    ),
];

pub fn draw(c: &mut Canvas, topic: usize, top: f32) {
    let w = c.width();
    let mut y = top + 70.0;
    for (name, text) in TOPICS.get(topic).map_or(&[][..], |(_, parts)| parts) {
        c.text(65.0, y, name, bold(35.0), Align::Left);
        let (lines, _) = c.paragraph(65.0, y + 54.0, w - 130.0, 48.0, 8, text, plain(33.0), None);
        y += 54.0 + lines as f32 * 48.0 + 44.0;
    }
}

#[cfg(test)]
mod tests {
    use super::TOPICS;

    #[test]
    fn every_topic_fits_on_the_smallest_screen() {
        use crate::canvas::{Canvas, plain};
        // A Paperwhite 2.
        let mut c = Canvas::new(758, 1024, 212);
        let width = c.width() - 130.0;
        for (name, parts) in TOPICS {
            let lines: usize = parts.iter().map(|(_, text)| c.count_lines(width, 99, text, plain(33.0))).sum();
            let height = 286.0 + lines as f32 * 48.0 + parts.len() as f32 * 98.0;
            assert!(height < c.height(), "{name}: {height}");
        }
    }
}
