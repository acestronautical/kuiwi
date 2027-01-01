<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

**Open your library, not a shop.** Replace the stock home screen and reading software on your
Kindle or Kobo with Kuiwi.

No ads. No subscriptions. No account. Your reading history stays on your reader
unless you choose to share it. Kuiwi is free and open source.

[Home](https://acestronautical.github.io/kuiwi/) · [Interactive demo](https://acestronautical.github.io/kuiwi/demo/) · [Reader guide](https://acestronautical.github.io/kuiwi/guide/) · [Install](https://acestronautical.github.io/unkindle/)

<p>
  <img src="docs/oasis-page.jpg" width="24%" alt="Reading with the menu open on a Kindle Oasis">
  <img src="docs/forma-library.jpg" width="24%" alt="The library on a Kobo Forma">
  <img src="docs/voyage-settings.jpg" width="24%" alt="Settings on a Kindle Voyage">
  <img src="docs/libra-2-page.jpg" width="24%" alt="Reading with the menu open on a Kobo Libra 2">
</p>

## Reading with Kuiwi

[Try it in your browser](https://acestronautical.github.io/kuiwi/demo/) with a sample book or one of your own.

- Copy EPUBs over USB or send them from Calibre. No conversion needed.
- Browse your Calibre library, [book server](https://acestronautical.github.io/kuiwi/guide/#books) or cloud drive on the reader itself.
- Send a book from your phone by scanning a QR code, or download a free classic from Project Gutenberg.
- Read offline, without an account. Update checks, sync and setting the clock over Wi-Fi are off until you turn them on.

Kuiwi opens DRM-free EPUB, MOBI, AZW3, PDF, FB2, HTML, plain text and comics (CBZ, CBR, CBT).
It can't open KFX or remove DRM.

<p>
  <img src="docs/library.png" width="32%" alt="Library grid with book covers and reading progress">
  <img src="docs/lookup.png" width="32%" alt="Holding a word shows its dictionary entry">
  <img src="docs/fonts.png" width="32%" alt="Font picker with each typeface shown in its own lettering">
</p>

## Can I install it?

[Unkindle](https://acestronautical.github.io/unkindle/) installs Kuiwi and opens it when you turn on
your reader. The original software stays installed. **Setup is experimental.** Back up your files
and read the [setup guide](https://acestronautical.github.io/unkindle/guide.html) first.

- **Kindle:** already jailbroken, touchscreen, passcode off.
- **Kobo:** no jailbreak needed.
- **Both:** use Chrome or Edge on a computer. The reader must appear as a USB drive.

Tested on **Kindle Oasis 3 (2019), Kindle Voyage, Kobo Libra 2 and Kobo Forma**. Other models may work.
Check the [hardware notes](docs/hardware.md) for yours.

## From the workbench

I started Kuiwi because I liked the screen and buttons on my 2019 Kindle Oasis, but I didn't want a storefront on it.

A good screen can outlast the store behind it. In May 2026, [Amazon ended downloads and registration](https://www.amazon.com/gp/help/customer/display.html?nodeId=TRXsYxKJr4WTdsVs2P)
for Kindles released in 2012 or earlier. I don't trust Amazon to decide how long I get to use a device I own.

<img src="docs/workbench.jpg" width="78%" alt="Readers and cables on the desk where Kuiwi is tested">

[What is planned](ROADMAP.md) · [Working on it](CONTRIBUTING.md)

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE), and its [web browser](web) is a separate program under [AGPL-3.0-only](web/LICENSE). They are built on
[cre-rust](https://github.com/frankyifei/cre-rust) ([changes](vendor/CHANGES.md)), [FBInk](https://github.com/NiLuJe/FBInk) (GPL-3.0-or-later),
[Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser) and [Blitz](https://github.com/DioxusLabs/blitz)
([changes](web/vendor/CHANGES.md)). The [fonts](assets/fonts), [dictionary](assets/dictionary/LICENSE.md) and
[Lucide icons](assets/icons/LUCIDE-LICENSE) have their own licences. Some illustrations were made with AI.

Not affiliated with Amazon or Kobo.
