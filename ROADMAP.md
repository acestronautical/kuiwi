# Roadmap

What is left to do for Kuiwi and [Unkindle](https://github.com/acestronautical/unkindle), roughly in order within each part.
Nothing here is promised.

## First: check what 1.0 has not been tested on

On an Oasis 3:

- [ ] Connecting to a computer from Kuiwi, copying books, ejecting, and coming back
- [ ] Calibre: both formats of a book, deleting one in Kuiwi, and connecting again
- [ ] Installing Kuiwi from the Unkindle setup page, on a Kindle without it
- [ ] Battery use overnight, asleep and with Wi-Fi on
- [ ] Auto brightness, both sliders, and the warmth schedule
- [ ] Setting the clock, and airplane mode
- [ ] Landscape and dark mode
- [ ] Switching between formats of a book, and deleting the one being read
- [ ] Finding covers and details online
- [ ] Sending a book with BookDrop, from start to finish
- [ ] Covers appearing in the library without scrolling first

New since 1.0:

- [ ] The power menu, and that the Kindle stays awake while it is open
- [ ] The pictures shown while connecting to a computer, and once connected
- [ ] SSH from the power menu
- [ ] Calibre over Wi-Fi
- [ ] Sending books from a phone
- [ ] Series, and joining books that are the same
- [ ] An update from About, including going back when the new version does not start

## Releases and updates

- [ ] Releases built by GitHub from a tag, instead of on one computer
- [ ] Tests on GitHub for every push
- [ ] Releases for Unkindle too, with version numbers
- [ ] A list of the licences of everything built into the programs
- [ ] Screenshots in the README and on the setup page, with public-domain books only
- [ ] Issue templates that ask for the model, the firmware and the log
- [ ] A way to save the log from Settings, for reporting problems

## More Kindles

Each family of screens needs its own drawing code, a look at its touchscreen and buttons, and someone to test it.

- [ ] Oasis 2: the same kind of screen as the Oasis 3, so it may work already
- [ ] Paperwhite 4
- [ ] Paperwhite 5 and later, and the Basic from 2022 on
- [ ] Paperwhite 2 and 3, Voyage, and the first Oasis
- [ ] Scribe, at first without its pen
- [ ] Colour screens
- [ ] Kindles that do not show up as a USB drive, which the setup page cannot reach

## Reading

- [ ] Faster first opening, by keeping chapters prepared from last time. A book that is not ready takes 1 to 3 seconds.
- [ ] No pause when moving into a chapter that is not ready
- [ ] No second blink when changing hands, by pausing Amazon's window manager in Unkindle
- [ ] Sharper bold text
- [ ] Bookerly from the Kindle itself, as a choice, without copying it anywhere
- [ ] Tap areas and margins to choose
- [ ] A slide along the left edge for brightness
- [ ] PDF, with cropping and zoom
- [ ] Comics: CBZ and CBR
- [ ] DOCX, HTML and RTF
- [ ] Tables, wide pictures and maths in books, with a way to zoom in on them
- [ ] Looking up words on Wikipedia, and translating them, only when asked
- [ ] A list of words that were looked up, with flash cards
- [ ] Reading statistics, kept on the Kindle
- [ ] Right-to-left and vertical text
- [ ] Reading aloud over Bluetooth

## Library

- [ ] Highlights and notes that move along when switching formats
- [ ] The next book of a series, offered at the end of one
- [ ] Collections, and Calibre's tags
- [ ] Choosing many books at once, to delete or mark as read
- [ ] Importing highlights from `My Clippings.txt`
- [ ] A backup of places, notes and settings, and a way to bring it back

## Getting books

- [ ] A password for Calibre's wireless connection, and Calibre knowing Kuiwi by name on a cable too
- [ ] OPDS catalogues, such as Calibre's own server and Standard Ebooks
- [ ] Project Gutenberg in the library, to search and download
- [ ] Downloading fonts and dictionaries from Settings
- [ ] Following news and blogs by RSS, to read as books
- [ ] Syncing places and notes between devices, through a server people choose themselves

## Web browser

- [ ] Forward, and a list of recent pages that is off unless wanted
- [ ] More than one tab
- [ ] Finding words on a page
- [ ] Saving an article to the library as a book
- [ ] The signs that show as empty boxes, with another font
- [ ] Chinese, Japanese and Korean, and other scripts the fonts lack
- [ ] Labels that tick their boxes, and sending files from forms
- [ ] Sites made with JavaScript modules, which do not run yet
- [ ] Choosing the search engine
- [ ] Renaming and sorting bookmarks
- [ ] Fixes to the layout engine sent back to Blitz

## Bluetooth

- [ ] Page turners. The Kindle's Bluetooth looks made for audio, so this may not be possible everywhere.
- [ ] Keyboards, for notes and the browser
- [ ] Headphones, for reading aloud and audiobooks

## Languages and access

- [ ] Kuiwi in other languages
- [ ] Keyboards for other languages, and letters with accents by holding a key
- [ ] Larger text in the menus
- [ ] Everything within reach of the page buttons, without touch

## Extras

- [ ] SSH without USBNetLite, which today has to be installed first and is only tried on the Oasis 3
- [ ] A folder for programs of your own, listed under Extras
- [ ] Notes, a clock and a calculator
- [ ] Chess, sudoku and crosswords
- [ ] Pictures of your own for the sleep screen

## Unkindle

- [ ] Installing and updating from the Kindle itself, without a computer
- [ ] Seeing how little of Amazon's software can be left running, a part at a time
- [ ] Blocking Amazon's software from the internet from the first moment, before the app appears
- [ ] Replacing its Wi-Fi and power services, instead of using them
- [ ] A faster start, without waiting for Amazon's interface to load first
- [ ] Safer recovery when the Kindle's own start has changed after an update
- [ ] Checking the setup page with every app before it is published
- [ ] A long look at starting from our own system with only Amazon's kernel, for models where that can be undone

## A demo in the browser

- [ ] Kuiwi on a web page, with a few public-domain books. The book engine uses background threads and files on a disk,
      so it needs a version that works without them.
