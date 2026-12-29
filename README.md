# Kuiwi

A reading app for jailbroken Kindles that looks and works like the Kindle's own, without Amazon.

**This is early work.** It can lay out and draw the pages of a book. There is no app to install yet.

It will run under [Unkindle](https://github.com/acestronautical/unkindle), which shuts down Amazon's software and starts a
reading app in its place.

## What to expect

- The Kindle's library, reading page, menus and gestures, matched closely.
- No Home screen, account, store, Goodreads, Audible, sync or anything else that needs Amazon.
- EPUB, MOBI and AZW3 without DRM.
- One build for old and new Kindles, with or without page buttons.

## Comparing pages

`kuiwi-page` draws the page that contains some text, to hold against a screenshot of another reader:

```sh
cargo run --release -- book.epub Literata page.pgm "some words on the page" assets/fonts/Literata.ttf
```

Add `--no-kerning` first to match how a Kindle sets MOBI books. With the same font, lines then break at the same words.

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE). It stands on [cre-rust](https://github.com/frankyifei/cre-rust), which is copied into
[vendor/](vendor/cre-rust) with [a few changes](vendor/CHANGES.md). The Literata font is under the
[SIL Open Font License](assets/fonts/Literata-OFL.txt).

Kuiwi is not affiliated with Amazon. Kindle is a trademark of Amazon. No Amazon fonts, artwork or code are included.
