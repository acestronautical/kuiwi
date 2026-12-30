//! The help pages.

use crate::canvas::{Align, Canvas, bold, plain};

pub const TOPICS: [(&str, &[(&str, &str)]); 9] = [
    (
        "Turning pages",
        &[
            ("Forward and back", "Tap the right side of the page to go forward, and the left edge to go back. You can also swipe or use the page buttons."),
            ("Jumping", "Tap the top of the page for the menu. The two icons at the bottom show one page at a time or nine at once."),
            ("Going back", "After a jump, the menu has a way back."),
            ("Looking closer", "Spread two fingers on a PDF or a comic, and swipe to move around. In other books, that makes the text larger."),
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
            ("Finding books", "Tap the sliders to filter, or the lines on the right to sort. The book you are reading is at the bottom."),
            ("A book’s cover and details", "Tap the dots on its cover, then Update Covers and Metadata. The book file is not changed."),
        ],
    ),
    (
        "Words, highlights and notes",
        &[
            ("Looking up a word", "Hold down on it. The arrow beside “Dictionary” switches to another one."),
            ("Highlighting", "Turn on Highlights and bookmarks in Settings, Reading options. Then hold down on a word and drag. Tap a highlight to change or delete it."),
            ("Exporting notes", "Open the contents, choose Notes & Highlights, and tap Export. This saves a text file in the notes folder."),
            ("Bookmarks", "Tap the top right corner of the page."),
        ],
    ),
    (
        "How the text looks",
        &[
            ("Text settings", "Tap the top of the page, then Aa."),
            ("Themes", "Save your text settings as a theme to switch between them."),
        ],
    ),
    (
        "Adding books",
        &[
            ("Which books work", "EPUB, MOBI, AZW3, PDF, FB2, HTML, plain text, and comics as CBZ, CBR or CBT. Books in Amazon’s KFX format or locked with DRM do not open."),
            ("From a phone", "Open Settings, Extras, Send from phone. This also works from a computer, and for fonts and dictionaries."),
            ("From Calibre over Wi-Fi", "Open Settings, Extras, Calibre. Connect as device to send books from the computer, or browse your library from here."),
            ("Online", "In Settings, Extras: free classics from Project Gutenberg, and your own cloud drive. Hold a book in the library to send it there."),
            ("With a cable", "Plug it in and tap Connect. The folder Add to Kuiwi takes books, fonts and dictionaries. For EPUBs from Calibre to a Kindle, choose the arrow beside Device there, Configure this device, and move EPUB to the top."),
        ],
    ),
    (
        "Adding fonts and dictionaries",
        &[
            ("Fonts", "Download them in Settings, Reading options, or put .ttf or .otf files in the fonts folder at the top of the drive."),
            ("Dictionaries", "Download them in the same place, or put unpacked StarDict dictionaries in the dictionaries folder there."),
            ("Removing them", "Open Settings, Reading options, Fonts and dictionaries."),
        ],
    ),
    (
        "The web browser",
        &[
            ("Opening it", "Choose Web browser from the library’s menu. Tap the bar at the top to search or enter an address."),
            ("Getting around", "Swipe or use the page buttons to scroll. Swipe sideways to see the rest of something wide."),
            ("Books", "Tap a link to a book to add it to your library."),
            ("What to expect", "There is no video, and some sites do not work. If a page is slow or hard to read, try Reading View or Hide Pictures."),
        ],
    ),
    (
        "If something goes wrong",
        &[
            ("Going back to the stock interface", "Press the power button seven times quickly. This works even if Kuiwi is stuck. Kuiwi comes back at the next restart."),
            ("Restarting", "Hold the power button and tap Restart, or open Settings, Device options. If nothing responds, hold the button for about 40 seconds."),
            ("Updating Kuiwi", "Open Settings, About Kuiwi, and tap Check for Updates."),
            ("A book will not open", "It may be damaged or locked with DRM."),
            ("Reporting a problem", "Open Settings, Developer, then Save a problem report. Send it to github.com/acestronautical/kuiwi/issues."),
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
