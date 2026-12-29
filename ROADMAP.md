# Roadmap

What is left to do for Kuiwi and [Unkindle](https://github.com/acestronautical/unkindle), roughly in order within each part.
Finished things are taken off.

The aim: turn on a Kindle and see your books. Pick one, and it opens where you left off, with sharp text and pages that turn at
once. Calibre still works. Nothing needs an Amazon account or talks to Amazon, and others can use it on their own Kindles.

## Now, for 1.1

- [ ] Holding the power button does not bring up the power menu on the Oasis 3
- [ ] Coming back when a computer never takes the drive. A fix is written, but not tried on a Kindle.
- [ ] Not saying "Connected" before the computer really has the drive
- [ ] Trying on the Oasis 3: Calibre over Wi-Fi, sending from a phone, joining books that are the same, SSH from the power menu,
      and updating from About
- [ ] Releasing 1.1

## Sharp and fast

- [ ] Opening any book at once. One that is not ready takes 1 to 3 seconds.
- [ ] Changing the font, size or margins without a wait
- [ ] Moving into the next chapter without a pause
- [ ] Sharper bold text
- [ ] Comparing text and pictures side by side with Amazon's reader, and closing any gap

## Formats

Kuiwi opens EPUB, MOBI, AZW, AZW3, PRC, FB2, TXT and MD.

- [ ] PDF, with cropping and zoom
- [ ] Comics: CBZ and CBR
- [ ] DOCX, HTML and RTF
- [ ] KFX without DRM, if there is a good way to read it
- [ ] Books with messy formatting, as many downloaded ones have

## Getting books onto it

- [ ] Cloud storage: Dropbox, Google Drive and others. Off until someone sets it up.
- [ ] Finding and downloading public-domain books from the library, such as Project Gutenberg and Standard Ebooks
- [ ] BookDrop without going through the browser
- [ ] Calibre sending EPUB over a cable without changing its settings first
- [ ] A password for Calibre's wireless connection

## Fonts and dictionaries

Your own can be added over USB or from a phone, and deleted in Settings.

- [ ] Downloading fonts from a list in Settings, and deleting them there
- [ ] Downloading dictionaries by language in the same way

## More Kindles

- [ ] Oasis 2, which has the same kind of screen and may work already
- [ ] Paperwhite 4
- [ ] Older ones: Paperwhite 2 and 3, Voyage, and the first Oasis
- [ ] Newer ones: Paperwhite 5 and later, the Basic from 2022 on, and Scribe
- [ ] The power menu on each of them, and SSH that does not depend on USBNetLite
- [ ] Letting only Kuiwi online on Kindles where Unkindle now keeps everything offline
- [ ] Installing from the Kindle's own browser, also for those that do not show up as a USB drive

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
- [ ] In the long run, only the kernel and what the screen needs, on models where that can be undone

## The project

- [ ] A demo on a web page, linked from the README and the setup page. The book engine uses threads and files, so it needs a version
      without them.
- [ ] Dictionaries and public-domain books to choose in Unkindle's setup page
- [ ] Releases built by GitHub, and a list of the licences of everything built in

## Extras, for fun

- [ ] A flipbook animation program, in the spirit of [Animanatee](https://www.gamebrew.org/wiki/Animanatee) for the Nintendo DS:
      brush, eraser and fill, gray patterns, two layers, the frame before and after showing through, undo and zoom. The page
      buttons go from frame to frame. It plays animations at the speed the screen can keep up with, and saves them as GIFs.
- [ ] A few games

## Not planned

- Collections, series and tags
- More for notes and highlights
- Goodreads, or any account with Amazon
- Changing the Kindle's own startup files, which is a risk for little gain
