# Roadmap

What is left to do for Kuiwi and [Unkindle](https://github.com/acestronautical/unkindle), roughly in order within each part.
Finished things are taken off.

The aim: turn on a Kindle and see your books. Pick one, and it opens where you left off, with sharp text and pages that turn at
once. Calibre still works. Nothing needs an Amazon account or talks to Amazon, and others can use it on their own Kindles.

The library and the page stay as they are. Most of what is below belongs in the settings menus, off or out of the way until
someone wants it.

## Now, for 1.1

- [ ] Coming back when a computer never takes the drive. A fix is written, but not tried on a Kindle.
- [ ] Not saying "Connected" before the computer really has the drive
- [ ] Trying on the Oasis 3: sending from a phone, joining books that are the same, SSH from the power menu,
      and updating from About
- [ ] Releasing 1.1

## Next: a demo on a web page

- [ ] Kuiwi itself in a browser, on GitHub Pages, with a few public-domain books to open and read. Nothing to install, and nothing
      is sent anywhere.
- [ ] The book engine uses threads and files, so it needs a version that works without them
- [ ] Linked from both READMEs, and from Unkindle's setup page beside the choice of app

## Sharp and fast

- [ ] Opening any book at once. One that is not ready takes 1 to 3 seconds.
- [ ] Changing the font, size or margins without a wait
- [ ] Moving into the next chapter without a pause
- [ ] Sharper bold text
- [ ] Choosing how often the page flashes to clear away traces of earlier ones, in Settings
- [ ] Comparing text and pictures side by side with Amazon's reader, and closing any gap

## Formats

Kuiwi opens EPUB, MOBI, AZW, AZW3, PRC, FB2, TXT and MD.

- [ ] PDF, with cropping and zoom, and one column at a time for pages with two
- [ ] Comics: CBZ and CBR, panel by panel for those who like it, and right to left for manga
- [ ] DOCX, HTML and RTF
- [ ] KFX without DRM, if there is a good way to read it
- [ ] Books with messy formatting, as many downloaded ones have

## Calibre

There today: sending books over a cable, and over Wi-Fi from Settings, Extras, Calibre. Wi-Fi is not tried on a Kindle yet.

- [ ] Trying it over Wi-Fi on the Oasis 3, for 1.1: sending, deleting, and connecting again
- [ ] Sending EPUB over a cable without changing Calibre's settings first, with Calibre knowing Kuiwi by name
- [ ] A password for the wireless connection
- [ ] Several formats of a book, and ones joined or deleted in Kuiwi, showing up correctly in Calibre
- [ ] Saving a cover and details that were changed in Kuiwi into an EPUB itself, for those who want Calibre to see them too
- [ ] Part of the Sync button, once there is one

## Looking after books

In a book's own menu, so that the library stays as it is.

- [ ] Tapping an author's name to see their other books in the library
- [ ] Combine into One Book: several books as one EPUB, in an order to choose, each with its own part of the contents. The books it
      is made from stay, unless someone wants them gone.

## Getting books onto it

- [ ] Cloud storage: Dropbox, Google Drive and others. Off until someone sets it up.
- [ ] Book servers (OPDS), to browse and download from: Project Gutenberg and other public-domain books, Calibre-Web, Kavita
      and people's own
- [ ] Sending from a phone where there is no Wi-Fi, by the Kindle making a network of its own, if its Wi-Fi can do that
- [ ] BookDrop without going through the browser

## Sync

- [ ] Keeping the place in a book the same on other devices, through KOReader's sync server or one of your own
- [ ] A Sync button in the quick settings, once there is something to sync. It would do all that is set up at once: places, cloud
      storage and Calibre, and look for a new version of Kuiwi.

## Fonts and dictionaries

Your own can be added over USB or from a phone, and deleted in Settings.

- [ ] Downloading fonts from a list in Settings, and deleting them there
- [ ] Downloading dictionaries by language in the same way

## More Kindles

- [ ] Oasis 2, which has the same kind of screen and may work already
- [ ] Paperwhite 4
- [ ] Older ones: Paperwhite 2 and 3, Voyage, and the first Oasis
- [ ] Newer ones: Paperwhite 5 and later, the Basic from 2022 on, and Scribe
- [ ] The power menu on each of them
- [ ] Letting only Kuiwi online on Kindles where Unkindle now keeps everything offline
- [ ] Installing from the Kindle's own browser, also for those that do not show up as a USB drive

## Settings

- [ ] A passcode. Unkindle cannot start while Amazon's is on, so today there is none.

In Settings, under Extras, beside Calibre and sending from a phone:

- [ ] Setting up cloud storage, book servers and syncing places, from the parts above
- [ ] SSH over Wi-Fi without USBNetLite, off unless wanted, showing the address and password to use
- [ ] A display lab, as in folio-os, for trying the screen's ways of refreshing and seeing what traces they leave. It also helps
      with getting Kuiwi to work on other Kindles.

## Web browser

- [ ] Sites that do not work or look right yet, such as those made with JavaScript modules
- [ ] Signs that show as empty boxes

## Bluetooth

- [ ] Page turners. The Kindle's Bluetooth looks made for audio, so this may not be possible everywhere.
- [ ] Headphones, for audiobooks

## Less Amazon

- [ ] Stopping more of Amazon's software, a part at a time
- [ ] Keeping it off the internet from the first moment of a start, not only once Unkindle runs
- [ ] Our own Wi-Fi and power management instead of Amazon's

## The project

- [ ] Dictionaries and public-domain books to choose in Unkindle's setup page
- [ ] Releases built by GitHub, and a list of the licences of everything built in

## Plugins

- [ ] A way for people to add features of their own without changing Kuiwi. What it looks like is still open: what a plugin may
      do, what it is written in, and how Kuiwi stays fast, private and uncluttered with some installed. They would be kept under
      Extras.

## For fun, also under Extras

- [ ] A flipbook animation program, in the spirit of [Animanatee](https://www.gamebrew.org/wiki/Animanatee) for the Nintendo DS:
      brush, eraser and fill, gray patterns, two layers, the frame before and after showing through, undo and zoom. The page
      buttons go from frame to frame. It plays animations at the speed the screen can keep up with, and saves them as GIFs.
- [ ] A few games

## Last: starting without Amazon's software at all

- [ ] Only Amazon's kernel and hardware setup, and then Kuiwi, with Wi-Fi, power, sleep and USB of our own.
      [Inkwell](https://github.com/pragyaangaur/inkwell) (MIT) does this on the Paperwhite 3 and 4, and is ready about 16 seconds
      after the kernel starts. It needs one file added to the Kindle's own startup, so it waits until all else works well, and
      has to go back to Amazon's interface by itself when a start fails.

## Not planned

- Collections, series and tags
- More for notes and highlights, and reading statistics
- To-do lists, habit trackers, calculators, chatbots and an app store
- Converting books to other formats, as Kuiwi opens them as they are and Calibre does it better
- Goodreads, or any account with Amazon
