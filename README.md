<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

**Take back your e-reader.** Replace the stock home screen and reading software on your
Kindle or Kobo with Kuiwi. Open your library, not a shop.

No ads. No subscriptions. No account required. Your reading history stays on your reader
unless you choose to share it. Kuiwi is free and open source.

[Home](https://acestronautical.github.io/kuiwi/) · [Interactive demo](https://acestronautical.github.io/kuiwi/demo/) · [Reader guide](https://acestronautical.github.io/kuiwi/guide/) · [Install](https://acestronautical.github.io/unkindle/)

<p>
  <img src="docs/oasis-library.jpg" width="32%" alt="Kuiwi’s library on a Kindle Oasis">
  <img src="docs/libra-2-page.jpg" width="32%" alt="Reading with Kuiwi’s menu open on a Kobo Libra 2">
  <img src="docs/oasis-page.jpg" width="32%" alt="Reading with the menu open on a Kindle Oasis">
</p>

## Reading with Kuiwi

[Try it in your browser](https://acestronautical.github.io/kuiwi/demo/) without installing anything.
Tap a cover to start reading or open a book of your own. It stays in your browser.

Send books from Calibre or copy EPUBs over USB without converting them. Read offline.
Choose a font, adjust the margins and line spacing, and save your settings as a theme.
Hold a word to look it up. You can also highlight passages and export your notes as a text file.

Kuiwi opens DRM-free EPUB, MOBI, AZW3, PDF, FB2, HTML, plain text and comics (CBZ, CBR, CBT).
It can't open KFX or remove DRM.

<p>
  <img src="docs/library.png" width="32%" alt="Library grid with book covers and reading progress">
  <img src="docs/reading.png" width="32%" alt="A page of Pride and Prejudice in Kuiwi">
  <img src="docs/fonts.png" width="32%" alt="Font picker with each typeface shown in its own lettering">
</p>

## Can I install it?

[Unkindle](https://acestronautical.github.io/unkindle/) installs Kuiwi and starts it when you turn on
your reader. The original software stays installed. **Setup is experimental.** Back up your files
and read the [setup and recovery guide](https://acestronautical.github.io/unkindle/guide.html) first.

- **Kindle:** already jailbroken, touchscreen, passcode off. Untested models are welcome.
- **Kobo:** no jailbreak needed.
- **Both:** use Chrome or Edge on a computer. The reader must appear as a writable USB drive.

| Reader | Testing status |
|---|---|
| Kindle Oasis 3 (2019), Kindle Voyage, Kobo Libra 2 | Tested with the published installer |
| Kobo Forma 32 GB | Tested with a development build, not the published installer |
| Kobo Mini | Experimental: offline reading tested on USB power only |
| Kindle Oasis 2, Paperwhite 3 and 4 | Not yet tested |
| Kobo Sage and original Kobo Elipsa | Unsupported displays. Keep the original software |
| Other models | See the [hardware inventory](docs/hardware.md) for limitations. |

Already using Kuiwi? **Settings → About Kuiwi** updates Kuiwi without changing Unkindle.
If you use two readers, see [what sync shares](https://acestronautical.github.io/kuiwi/guide/#privacy).

## From the workbench

I started Kuiwi because I liked the screen and buttons on my 2019 Kindle Oasis, but I didn't want a storefront on it.

A good screen can outlast the store behind it. In May 2026, [Amazon ended downloads and registration](https://www.amazon.com/gp/help/customer/display.html?nodeId=TRXsYxKJr4WTdsVs2P)
for Kindles released in 2012 or earlier. That's why it matters to me that you can add books offline.
The Kindle Touch and first Paperwhite are untested. If you try setup, please report how it goes.

<img src="docs/workbench.jpg" width="78%" alt="Readers and cables on the desk where Kuiwi is tested">

[What is planned](ROADMAP.md) · [Working on it](CONTRIBUTING.md)

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE), and its [web browser](web) is a separate program under [AGPL-3.0-only](web/LICENSE). They are built on
[cre-rust](https://github.com/frankyifei/cre-rust) ([changes](vendor/CHANGES.md)), [FBInk](https://github.com/NiLuJe/FBInk) (GPL-3.0-or-later),
[Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser) and [Blitz](https://github.com/DioxusLabs/blitz)
([changes](web/vendor/CHANGES.md)). The [fonts](assets/fonts), [dictionary](assets/dictionary/LICENSE.md) and
[Lucide icons](assets/icons/LUCIDE-LICENSE) have their own licences. Some of the bird illustrations were made with AI.

Not affiliated with Amazon or Kobo.
