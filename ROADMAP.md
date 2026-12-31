# Roadmap

What is left to do for Kuiwi and [Unkindle](https://github.com/acestronautical/unkindle). Finished things are in the [list of changes](CHANGELOG.md).

The aim: turn on an e-reader and see your books. Pick one, and it opens where you left off, with sharp text and pages that turn at once.
Nothing needs an account or talks to Amazon or Kobo. New things stay out of the way until someone wants them.

## 1.9

The kiwi without rough edges, books that open at once, and making sure that what is new in 1.8 works.

### The kiwi's pictures

All were lifted out of a drawing of the whole burrow by what differs from the empty one. Where the kiwi stood in front of something just as
dark, pieces are missing, and where the room was drawn a little differently, bits of it came along.

- [ ] A way to cut them out that keeps everything inside an outline and nothing outside it. Those that still do not come out clean are drawn
      again, on their own.
- [ ] Missing pieces: the hedgehog and the cups at tea, the edge of the board game, the takeout box, the kite's middle, the rim of the
      umbrella, the arm of the chair when its cushion is on the floor
- [ ] Bits of the old room: around the naps and the box of books in the library, under the kiwi hanging upside down, at the feet while
      eating, below the snow kiwi, and the white patches behind the lamp it swings on and the coffee on the stump
- [ ] Outlines that are too rough: sleeping in the chair, and digging
- [ ] White slivers between toes, in corners and around the furniture, which show on the gray walls at night
- [ ] Pieces of floor that belong to the rug and the chair, so that they fit wherever they stand
- [ ] A check that finds straight cuts and holes in every picture, so that they do not come back
- [ ] Looking at every scene once by day, in the evening and at night, with few books and with many
- [ ] Taking out the pictures that are no longer used

### The kiwi's life

It never gets sick, sad or hungry when you do not read, and says next to nothing.

- [ ] More for it to do in its second room, which has four scenes, and the first has more than forty
- [ ] A fort out of books as large as those on the shelf, with its blanket for a roof and the cushion from the chair on top
- [ ] More days to celebrate than Christmas, each for a few days and with one thing in the burrow: New Year, Lunar New Year, Easter, Matariki,
      which is the new year where kiwis live, Halloween, and the day Kuiwi was first opened. They also show when there are many books.
- [ ] Seeing how it feels over weeks of real reading: how often it comes by, what things cost, and whether anything repeats too soon

### Opening books

- [ ] The first page of a new book without a wait: only what it needs is laid out before it shows, and the rest while it is read
- [ ] The same for going back into the middle of a long chapter
- [ ] Every page exactly as before. That is compared on many books.

### What 1.8 brought, on real devices

- [ ] Syncing a place between two e-readers, through KOReader's server and one of your own
- [ ] The reading list in StoryGraph and the others
- [ ] A cloud drive on an e-reader, and not only on a computer
- [ ] Finding Calibre in more homes, also where its port was changed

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
- [ ] Making sure that Calibre notices over a cable what was deleted in Kuiwi. It should already.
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
- [ ] A display lab, for trying the screen's ways of refreshing. It helps with other models too.
- [ ] Plugins: features of your own without changing Kuiwi
- [ ] For fun: a flipbook animation program, in the spirit of [Animanatee](https://www.gamebrew.org/wiki/Animanatee), and a few games

## Less Amazon

- [ ] Keeping its software off the internet from the first moment of every start. Restarting from Kuiwi's power menu already does.
- [ ] Our own Wi-Fi and power management
- [ ] Last of all: only the kernel and hardware setup, and then Kuiwi. [Inkwell](https://github.com/pragyaangaur/inkwell) does this on the
      Paperwhite 3 and 4. It has to go back to Amazon's software by itself when a start fails.

## The project

- [ ] Offering [our changes](vendor/CHANGES.md) to the projects they are for. First [parley](https://github.com/linebender/parley), where a small
      one makes laying out text about a fifth faster, then [cre-rust](https://github.com/frankyifei/cre-rust).
- [ ] Replacing packages that nobody looks after any more. None has a known hole.

## Telling people

First it has to work for people we do not know, on models we do not have. Then, one place at a time, so that there is time to answer.

- [ ] A short video: from the original software to reading in Kuiwi, on a real e-reader
- [ ] Pictures of both side by side, and what is different, on the setup page
- [ ] Answers to what everyone asks first: can I go back, what happens to my books and my place in them, is it allowed, what if something
      goes wrong, does it run on mine
- [ ] A few testers for each model, found where people already talk about these devices, before anything larger
- [ ] A thread on [MobileRead](https://www.mobileread.com/forums/), where most of those who know these devices are
- [ ] The lists and wikis that people find by themselves, such as the one for Kindle modding and the awesome lists on GitHub
- [ ] Reddit, for Kindles, for Kobos and for e-readers in general, each by its own rules on showing your own work
- [ ] Hacker News, once the setup page can take the visitors and the questions above have answers
- [ ] A page on how to help: reporting a problem, trying another model, translating, and code
- [ ] A short text and pictures that anyone who writes about it may use, without logos or names of fonts that belong to others

## Not planned

- Collections and tags
- Reading statistics as charts, goals and streaks. The kiwi is for that.
- To-do lists, habit trackers, calculators, chatbots and an app store
- Converting books or combining several into one, as Calibre does it better
- Goodreads, LibraryThing, of which Amazon owns a part, or any account with Amazon
