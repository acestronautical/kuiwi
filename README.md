<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

A calm, private, open-source reading app for jailbroken Kindles, without Amazon. It takes the place of the Kindle's own
interface, opens EPUB, MOBI and AZW3, and works with Calibre.

It runs under [Unkindle](https://github.com/acestronautical/unkindle), which shuts down Amazon's software and starts a
reading app in its place.

### [Try it in your browser →](https://acestronautical.github.io/kuiwi/)

<p>
  <img src="docs/library.png" width="32%" alt="Kuiwi's library: covers of public-domain books, some with how far they have been read">
  <img src="docs/reading.png" width="32%" alt="A page of Pride and Prejudice in Kuiwi">
  <img src="docs/text.png" width="32%" alt="Kuiwi's text settings: font, bold and size">
</p>

**Tested on one Kindle only so far: an Oasis from 2019 (10th generation), with firmware 5.18.2.** The Oasis from 2017 has
the same kind of screen and may work. Other Kindles are not supported yet, as Kuiwi cannot draw on their screens.

## What to expect

- A library of covers, clear pages and simple menus that feel familiar if you have used an e-reader before.
- Hyphenation, themes, footnotes, notes you can export, and your own fonts and dictionaries.
- A web browser made for reading, which puts the books you download straight into the library.
- Wi-Fi, brightness, warmth, dark mode, and the page buttons in either hand.
- No Home screen, account, store, Goodreads, Audible, sync or anything else that needs Amazon.
- EPUB, MOBI and AZW3 without DRM.

## Installing it

You need a jailbroken Kindle with [Unkindle](https://github.com/acestronautical/unkindle) on it.

1. Download `kuiwi-kindle.zip` from [Releases](https://github.com/acestronautical/kuiwi/releases) and unpack it.
2. Connect the Kindle to a computer and copy the `kuiwi` folder to the top of its drive, beside `documents`. To update, let
   it replace what is there. Your place, notes and settings are in `kuiwi/data`, and stay.
3. In `unkindle/unkindle.conf`, set `app = kuiwi`.
4. Eject the Kindle and start Unkindle.

If anything goes wrong, press the power button seven times to bring back Amazon's software.

**Not there yet:** Bluetooth page turners, PDF and comics, and Amazon's own KFX and DRM books.

The rest of what is planned is in the [roadmap](ROADMAP.md).

To build it yourself, see [tools/kindle/build.sh](tools/kindle/build.sh), or [tools/demo/build.sh](tools/demo/build.sh) for the demo.

## Trying it on a computer

You need [Rust](https://rustup.rs) 1.99 or later.

```sh
cargo run --release -- ~/Books
```

Give it a folder for a library, or one book to open it straight away. **Delete** in the library deletes the real file, so
try it on copies. The lights and airplane mode only pretend.

Then open http://127.0.0.1:8780/. Click to tap, drag to swipe, hold down on a word to select it, and use the arrow keys as
page buttons. Add `--screen 758x1024@212` to see it on an older Kindle's screen.

Your place, highlights and settings are kept in `.kuiwi` in your home folder, or wherever `--data` says.

To save a picture instead, give it steps:

```sh
cargo run --release -- book.epub --do page:12 --do shot:page.pgm
```

The web browser is a program of its own, and only shows up in the menus once it is built, with
`cd web && cargo build --release`.

## Adding fonts and dictionaries

Kuiwi makes two folders beside its settings, which is `.kuiwi` in your home folder on a computer:

- **`fonts`**: `.ttf` and `.otf` files, loose or in folders. Kuiwi puts regular, bold and italic together by the names
  inside them.
- **`dictionaries`**: StarDict dictionaries, unpacked. Each is an `.ifo`, an `.idx` or `.idx.gz`, and a `.dict` or
  `.dict.dz` file, and sometimes a `.syn`. [FreeDict](https://freedict.org/downloads/) has free ones for many languages.

In the browser you can also drop files, or a whole dictionary folder, onto the page. New ones show up the next time you go
to the library. Dictionaries from Amazon do not work.

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE). It stands on [cre-rust](https://github.com/frankyifei/cre-rust), which is copied into
[vendor/](vendor/cre-rust) with [a few changes](vendor/CHANGES.md). The fonts in
[assets/fonts](assets/fonts) are under the SIL Open Font License, each with its licence beside it. The dictionary is made from
Open English WordNet and Simple English Wiktionary, and has [its own licences](assets/dictionary/LICENSE.md). The Wi-Fi
icon is from Google's Material Icons, under the [Apache License 2.0](assets/icons/LICENSE).

The web browser, in [web/](web), is a separate program under [AGPL-3.0-only](web/LICENSE). It is built on
[Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser) 0.2.16 and
[Blitz](https://github.com/DioxusLabs/blitz), with [some changes](web/vendor/CHANGES.md).

Kuiwi goes online only when you ask it to. The web browser visits the sites you open and searches with
[DuckDuckGo](https://duckduckgo.com). Searching online from **Update Covers and Metadata** sends a book's title and
author to [Open Library](https://openlibrary.org), [Inventaire](https://inventaire.io) and
[Wikipedia](https://www.wikipedia.org). Your book files are never changed.

Kuiwi is an independent project, not affiliated with, endorsed or supported by Amazon. Kindle is a trademark of Amazon. No Amazon fonts, artwork or code are included.
