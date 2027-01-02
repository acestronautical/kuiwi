//! The help pages.

use crate::canvas::{Align, Canvas, bold, plain};

pub const TOPICS: [(&str, &[(&str, &str)]); 10] = [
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
            ("Finding a setting", "In settings, tap the magnifier at the top. Any word for it will do, such as dark or font."),
        ],
    ),
    (
        "Your library",
        &[
            ("Finding books", "Tap the sliders to filter, or the lines on the right to sort. The book you are reading is at the bottom."),
            ("Finished", "Turning the last page marks a book as read. If you leave near the end, Kuiwi asks once. You can also hold its cover."),
            ("Read Again", "Hold a finished book and choose Read Again to start at page one. Your notes and previous finish stay in place."),
            ("A book’s cover and details", "Tap the dots on its cover, then Update Covers and Metadata. The book file is not changed."),
        ],
    ),
    (
        "Words, highlights and notes",
        &[
            ("Looking up a word", "Hold down on it. The arrow beside “Dictionary” switches to another one."),
            ("Highlighting", "Turn on Highlights and bookmarks in Settings, Reading. Then hold down on a word and drag. Tap a highlight to change or delete it."),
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
            ("From a phone", "Open Settings, Add books, Send from phone. This also works from a computer, and for fonts and dictionaries."),
            ("From Calibre over Wi-Fi", "Open Settings, Add books, Calibre. Connect as device to send books from the computer, or browse your library from here."),
            ("Online", "In Settings, Add books: free classics from Project Gutenberg, your own cloud drive, and a friend’s reader with Browse another Kuiwi."),
            ("With a cable", "On readers that appear as a USB drive, plug in and tap Connect. The folder Add to Kuiwi takes books, fonts and dictionaries. For EPUBs from Calibre to a Kindle, choose the arrow beside Device there, Configure this device, and move EPUB to the top. MTP transfers are not supported."),
        ],
    ),
    (
        "Adding fonts and dictionaries",
        &[
            ("Fonts", "Download them in Settings, Reading, Fonts and dictionaries, or put .ttf or .otf files in the fonts folder at the top of the drive."),
            ("Dictionaries", "Download them in the same place, or put unpacked StarDict dictionaries in the dictionaries folder there."),
            ("Removing them", "Open Settings, Reading, Fonts and dictionaries."),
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
        "Kiwi",
        &[
            ("The burrow", "Look in under Settings, Kiwi, Visit Kiwi. Tap the scene to see what he's up to. Tap three times quickly for pages tracked, daily average and books finished this week and month."),
            ("Books", "When you finish a book, he takes a copy home. He chooses what to read and sometimes goes back to an old favourite."),
            ("Footprints", "Once you have finished a book, he comes by after every 25 new pages, even across books, in the reading menu. You can visit then or keep reading."),
            ("The jar", "He saves a coin for every 25 new pages. Rereading a page does not count twice. His wish stays on the wall until he buys it. Tap the jar or note to check savings."),
        ],
    ),
    (
        "If something goes wrong",
        &[
            ("Using the original software", "Press the power button seven times quickly to switch to Amazon’s or Kobo’s software. This works even if Kuiwi is stuck. Restart to open Kuiwi again unless you chose to try it just once."),
            ("Restarting", "Hold the power button and tap Restart, or open Settings, Device. If nothing responds, hold the button for about 40 seconds."),
            ("Updating Kuiwi", "Open Settings, About Kuiwi, and tap Check for Updates. To be told about new ones, turn on Let Kuiwi check for updates in Settings, Device."),
            ("A book will not open", "It may be damaged or locked with DRM."),
            ("Reporting a problem", "Open Settings, Device, Developer, then Save a problem report. Send it to github.com/acestronautical/kuiwi/issues."),
        ],
    ),
];

pub fn draw(c: &mut Canvas, topic: usize, top: f32) -> f32 {
    let parts = TOPICS.get(topic).map_or(&[][..], |(_, parts)| parts);
    let width = c.width() - 130.0;
    let lines: usize = parts.iter().map(|(_, text)| c.count_lines(width, 99, text, plain(33.0))).sum();
    let compact = top + lines as f32 * 48.0 + parts.len() as f32 * 98.0 > c.height();
    let (left, size, gap, heading, space) = if compact { (40.0, 29.0, 38.0, 42.0, 18.0) } else { (65.0, 33.0, 48.0, 54.0, 44.0) };
    let mut y = top + if compact { 50.0 } else { 70.0 };
    for (name, text) in parts {
        c.text(left, y, name, bold(size + 2.0), Align::Left);
        let (lines, _) = c.paragraph(left, y + heading, c.width() - 2.0 * left, gap, 99, text, plain(size), None);
        y += heading + lines as f32 * gap + space;
    }
    y - space - gap
}

#[cfg(test)]
mod tests {
    use super::TOPICS;

    #[test]
    fn every_topic_fits_on_the_smallest_screen() {
        for (w, h, dpi) in [(600, 800, 200), (758, 1024, 212), (1264, 1680, 300)] {
            let mut c = crate::canvas::Canvas::new(w, h, dpi);
            for (topic, (name, _)) in TOPICS.iter().enumerate() {
                let bottom = super::draw(&mut c, topic, 216.0);
                assert!(bottom + 20.0 <= c.height(), "{name}: {bottom} on {w}x{h}");
            }
        }
    }
}
