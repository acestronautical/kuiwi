# Roadmap

What is left to do for Kuiwi and [Unkindle](https://github.com/acestronautical/unkindle), roughly in order within each part.
Finished things are taken off.

The aim: turn on an e-reader and see your books. Pick one, and it opens where you left off, with sharp text and pages that turn at
once. Calibre still works. Nothing needs an Amazon account or talks to Amazon, and others can use it on their own Kindles and Kobos.

The library and the page stay calm. Most of what is below belongs in the settings menus, off or out of the way until someone
wants it.

## Next

- [ ] What's new in About, which scrolls and can be read after updating too
- [ ] On a Kobo, a message on the screen when going back to Kobo's own interface

## Sharp and fast

- [ ] Opening very long books faster the first time. Ten novels in one file take 8 to 10 seconds on an Oasis 3.
- [ ] Opening a book at once the first time too, and after changing how pages look. That takes 1 to 3 seconds.
- [ ] Changing the font, size or margins without a wait
- [ ] Moving into the next chapter without a pause
- [ ] Sharper bold text
- [ ] Comparing text and pictures side by side with Amazon's reader, and closing any gap

## Formats

Kuiwi opens EPUB, MOBI, AZW, AZW3, PRC, FB2, HTML, TXT and MD, and as fixed pages PDF, CBZ and CBR.

- [ ] Zooming into a page of a PDF or a comic, with two fingers
- [ ] Comics panel by panel, for those who like it, and pages across two sides
- [ ] Comics in 7-Zip and TAR archives (CB7, CBT)
- [ ] PDFs with a password, and very large ones without reading them into memory
- [ ] PDF text that flows like a book's, for small screens
- [ ] DOCX and RTF, which the engine cannot read yet
- [ ] KFX without DRM, if there is a good way to read it
- [ ] The place where you stopped, in plain text and Markdown files of more than about 100 KB. It can come back wrong, as their parts
      are not told apart.
- [ ] Books with messy formatting, as many downloaded ones have

## Calibre

There today: sending books over a cable or Wi-Fi, and browsing your library from the Kindle.

- [ ] Sending EPUB over a cable without changing Calibre's settings first, with Calibre knowing Kuiwi by name
- [ ] Several formats of a book, and ones deleted in Kuiwi, showing up correctly in Calibre
- [ ] Saving a cover and details that were changed in Kuiwi into an EPUB itself, for those who want Calibre to see them too
- [ ] Part of the Sync button, once there is one

## Looking after books

- [ ] Taking over where someone left off: when Kuiwi first starts, books that were read, started or not opened yet in the original
      software stay so, with how far they were read, and highlights where possible. A Kindle keeps that in a database of its library
      (`cc.db`) and in the `.sdr` folders beside its books, and a Kobo in `KoboReader.sqlite`. It is only read, never changed.
In a book's own menu, so that the library stays as it is.

- [ ] Combine into One Book: several books as one EPUB, in an order to choose, each with its own part of the contents. The books it
      is made from stay, unless someone wants them gone.

## Getting books onto it

- [ ] One folder on the drive to drop anything into: books, comics, fonts and dictionaries. Kuiwi puts each where it belongs once the
      cable is out, books by author and series, and says what it did not know. Files left at the top of the drive count too. Today
      books are found in any folder under `documents`, but fonts and dictionaries each have a folder of their own to know about.
- [ ] Cloud storage: Dropbox, Google Drive and others. Off until someone sets it up. A big one, so it comes after the smaller
      things above and below. It works both ways: books in a chosen cloud folder come to the Kindle, and books added on the
      Kindle go there. Deleting a book from the Kindle leaves it in the cloud, unless someone asks for both, and it does not
      come back by itself.
- [ ] Other book servers, such as Calibre-Web and Kavita, if people ask for them
- [ ] Sending from a phone where there is no Wi-Fi, by the Kindle making a network of its own, if its Wi-Fi can do that
- [ ] BookDrop without going through the browser
- [ ] Later: sending a book from one Kuiwi to another on the same network, from the book's own menu. The other one has to be on its
      Send from phone page, or say yes first, so that nobody gets books they did not ask for. Only for books without DRM,
      which are the only ones Kuiwi opens anyway.

## Sync

- [ ] Keeping the place in a book the same on other devices, through KOReader's sync server or one of your own. Calibre's
      Content server is one too.
- [ ] A Sync button in the quick settings, once there is something to sync. It would do all that is set up at once: places, cloud
      storage and Calibre, and look for a new version of Kuiwi.

## Fonts and dictionaries

More can be downloaded in Settings, and your own added over USB or from a phone. All of those can be deleted there.

- [ ] Dutch, Swedish and Catalan dictionaries to download, and ones that explain English words in other languages

## More Kindles and Kobos

There today: the Kindle Oasis 3 and the Kobo Libra 2.

Others have worked out how each model differs, so Kuiwi should use what they made instead of finding it out again:
[FBInk](https://github.com/NiLuJe/FBInk) (GPL 3 or later) to tell models apart, refresh the screen, and find the touch screen and
buttons, and [KOReader](https://github.com/koreader/koreader)'s tables and scripts (AGPL 3) for lights, Wi-Fi and sleep. Our own code
is for what neither has.

- [ ] Oasis 2, which has the same kind of screen and may work already
- [ ] Paperwhite 4
- [ ] Older ones: Paperwhite 2 and 3, Voyage, and the first Oasis
- [ ] Newer ones: Paperwhite 5 and later, the Basic from 2022 on, and Scribe
- [ ] The power menu on each of them
- [ ] Other Kobos, beginning with those that share the Libra 2's parts, such as the Clara 2E
- [ ] SSH over the cable on a Kobo
- [ ] Letting only Kuiwi online on Kindles where Unkindle now keeps everything offline
- [ ] Installing from the Kindle's own browser, also for those that do not show up as a USB drive

## Settings

- [ ] A passcode. Unkindle cannot start while Amazon's is on, so today there is none.

In Settings, under Extras, beside Calibre and sending from a phone:

- [ ] Setting up cloud storage, Calibre and syncing places, from the parts above
- [ ] A display lab, as in folio-os, for trying the screen's ways of refreshing and seeing what traces they leave. It also helps
      with getting Kuiwi to work on other Kindles.

## Web browser

- [ ] Sites that do not work or look right yet, such as those made with JavaScript modules

## Bluetooth

- [ ] Page turners. The Kindle's Bluetooth looks made for audio, so this may not be possible everywhere.
- [ ] Headphones, for audiobooks

## Less Amazon

- [ ] Stopping more of Amazon's software, a part at a time
- [ ] Keeping it off the internet from the first moment of a start after a crash or a forced restart too. Restarting from the power
      menu already does.
- [ ] Our own Wi-Fi and power management instead of Amazon's

## The project

- [ ] Replacing packages that nobody looks after any more: chrono and chrono-tz for dates, and the ones cosmic-text 0.12 uses to shape
      the text of menus. None has a known hole.
- [ ] Dictionaries and public-domain books to choose in Unkindle's setup page
- [ ] Offering our changes to the projects they are for, so that others have them too and there is less to carry along with each new
      version. Kuiwi does not depend on that. What we changed is in [vendor/CHANGES.md](vendor/CHANGES.md).
  - [cre-rust](https://github.com/frankyifei/cre-rust), after asking its author how. Small mistakes first, as they are easy to check:
    paragraph spacing and font sizes in MOBI, stylesheets mixed up in merged books or lost at a new part, and phrases that go on in
    the next line. Then speed: drawing pages, preparing EPUBs, searching part by part, and keeping the count of pages.
  - [parley](https://github.com/linebender/parley), which many programs lay out their text with: keeping fonts prepared from one
    paragraph to the next. A small change that makes it about a fifth faster, so this one is worth offering first.
  - parley_web: hyphenation, if it is wanted there
  - Kept to ourselves, as they are about how Kuiwi works: bolder text, smaller parts, waiting before counting, and WebAssembly

## Plugins

- [ ] A way for people to add features of their own without changing Kuiwi. What it looks like is still open: what a plugin may
      do, what it is written in, and how Kuiwi stays fast, private and uncluttered with some installed. They would be kept under
      Extras.

## For fun, also under Extras

- [ ] A flipbook animation program, in the spirit of [Animanatee](https://www.gamebrew.org/wiki/Animanatee) for the Nintendo DS:
      brush, eraser and fill, gray patterns, two layers, the frame before and after showing through, undo and zoom. The page
      buttons go from frame to frame. It plays animations at the speed the screen can keep up with, and saves them as GIFs.
- [ ] A few games

## Stretch

Not important, for when there is nothing better to do.

- [ ] A password for Calibre's wireless connection
- [ ] A list of the licences of everything built in

## Last: starting without Amazon's software at all

- [ ] Only Amazon's kernel and hardware setup, and then Kuiwi, with Wi-Fi, power, sleep and USB of our own.
      [Inkwell](https://github.com/pragyaangaur/inkwell) (MIT) does this on the Paperwhite 3 and 4, and is ready about 16 seconds
      after the kernel starts. It needs one file added to the Kindle's own startup, so it waits until all else works well, and
      has to go back to Amazon's interface by itself when a start fails.

## Not planned

- Collections and tags
- More for notes and highlights, and reading statistics
- To-do lists, habit trackers, calculators, chatbots and an app store
- Converting books to other formats, as Kuiwi opens them as they are and Calibre does it better
- Goodreads, or any account with Amazon
