# Roadmap

Plans for Kuiwi and [Unkindle](https://github.com/acestronautical/unkindle). See the [changelog](CHANGELOG.md) for what’s already available.

## Next

### Opening books

- [ ] Reduce the wait for the first page of a new book and for reopening a long chapter halfway through.
- [ ] Compare page breaks across a range of books before and after layout changes.

### Testing on readers

- [ ] Sync a reading position between two readers using both KOReader’s server and a self-hosted server.
- [ ] Check that StoryGraph and other reading trackers import the exported reading list correctly.
- [ ] Test WebDAV transfers on readers as well as on a computer.
- [ ] Test Calibre discovery on more home networks, including installations that use a different port.

### Kiwi

- [ ] Check how often Kiwi visits, how long he saves for each purchase and how often scenes repeat over several weeks of reading.
- [ ] Let Kiwi explore the forest and occasionally bring something home.

## After that

- [ ] Unkindle checks that the original software really came back, and restarts the Kindle if it did not
- [ ] Titles in Chinese, Japanese and other scripts, which show as boxes in the library and menus. Kindles have fonts for
      these.

## Formats

- [ ] Comics in CB7, panel by panel, and with pages across two sides
- [ ] PDFs with a password, very large ones, and PDF text that flows like a book's
- [ ] DOCX and RTF, and KFX without DRM if there is a good way
- [ ] Books with messy formatting, as many downloaded ones have
- [ ] The right place in plain text and Markdown files of more than about 100 KB. It can come back wrong.

## Getting and looking after books

- [ ] Highlights, notes and bookmarks from the original software, as is done for how far each book was read
- [ ] Check that Calibre notices books deleted in Kuiwi the next time the reader connects over USB.
- [ ] Saving a changed cover and details into the EPUB itself, for those who want that
- [ ] More than one cloud drive, and drives without WebDAV, if there is a way that needs no account of ours with their makers
- [ ] Other book servers, such as Calibre-Web and Kavita, if people ask for them
- [ ] Sending books from a phone where there is no Wi-Fi

## Sync

- [ ] Sending KOReader the exact place, and not only how much was read
- [ ] Maybe, later: two Kuiwis on the same Wi-Fi that find each other, for moving books and your place without any server

## What you have read

It stays on your e-reader, and services only ever get a copy.

- [ ] Sending it to [BookWyrm](https://joinbookwyrm.com) directly, once that has an official way in for apps
- [ ] Hardcover, if people ask for it. Off to begin with, and nothing depends on it.

## More Kindles and Kobos

- [ ] Hearing from people with other models, and fixing what does not work there. The Oasis 2 and the Paperwhite 3 and 4 come first.
- [ ] Installing on Kindles that do not show up as a USB drive, as many from 2024 on
- [ ] SSH over the cable on a Kobo
- [ ] Saying when Unkindle is old. Kuiwi only updates itself, so that needs the setup page again.

## Settings and extras

- [ ] A passcode
- [ ] Web browser: sites that do not work or look right yet
- [ ] Bluetooth page turners, and headphones for audiobooks, where the hardware can do it
- [ ] Plugins: features of your own without changing Kuiwi
- [ ] For fun: a flipbook animation program, in the spirit of [Animanatee](https://www.gamebrew.org/wiki/Animanatee), and a few games

## Less Amazon

- [ ] Keep Amazon's software offline from the start of every boot, before Unkindle takes over.
- [ ] Our own Wi-Fi and power management
- [ ] Last of all: only the kernel and hardware setup, and then Kuiwi. [Inkwell](https://github.com/pragyaangaur/inkwell) does this on the
      Paperwhite 3 and 4. It has to go back to Amazon's software by itself when a start fails.

## The project

- [ ] Offering [our changes](vendor/CHANGES.md) to the projects they are for. First [parley](https://github.com/linebender/parley), where a small
      one makes laying out text about a fifth faster, then [cre-rust](https://github.com/frankyifei/cre-rust).
- [ ] Replace unmaintained dependencies.

## Telling people

Start with a few testers per model so we can follow up on problems before recommending installation more widely.

- [ ] A short video: from the original software to reading in Kuiwi, on a real e-reader
- [ ] Pictures of both side by side, and what is different, on the setup page
- [ ] Answers to what everyone asks first: can I go back, what happens to my books and my place in them, is it allowed, what if something
      goes wrong, does it run on mine
- [ ] A thread on [MobileRead](https://www.mobileread.com/forums/), where most of those who know these devices are
- [ ] The lists and wikis that people find by themselves, such as the one for Kindle modding and the awesome lists on GitHub
- [ ] Reddit, for Kindles, for Kobos and for e-readers in general, each by its own rules on showing your own work
- [ ] Hacker News, once the setup page can take the visitors and the questions above have answers
- [ ] A page on how to help: reporting a problem, trying another model, translating, and code
- [ ] A short text and pictures that anyone who writes about it may use, without logos or names of fonts that belong to others

## Not planned

- Collections and tags
- Reading goals, streaks and statistics dashboards
- To-do lists, habit trackers, calculators, chatbots and an app store
- Converting books or combining several into one, as Calibre does it better
- Goodreads, LibraryThing, of which Amazon owns a part, or any account with Amazon
