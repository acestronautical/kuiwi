<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

Kuiwi is a free, open-source reading app for Kindle and Kobo. It opens straight to your library.
You can read EPUBs, send books from Calibre and read offline without an account.

[Home](https://acestronautical.github.io/kuiwi/) · [Interactive demo](https://acestronautical.github.io/kuiwi/demo/) · [Reader guide](https://acestronautical.github.io/kuiwi/guide/) · [Install](https://acestronautical.github.io/unkindle/)

<p>
  <img src="docs/oasis-library.jpg" width="32%" alt="Kuiwi’s library on a Kindle Oasis">
  <img src="docs/libra-2-page.jpg" width="32%" alt="Reading with Kuiwi’s menu open on a Kobo Libra 2">
  <img src="docs/oasis-page.jpg" width="32%" alt="Reading with the menu open on a Kindle Oasis">
</p>

## Reading with Kuiwi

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

[Unkindle](https://acestronautical.github.io/unkindle/guide.html) installs Kuiwi and starts it when you turn on
your reader. Installation is experimental. Your computer must see the reader as a writable USB drive.
If it only appears as an MTP device, the installer can't use it. Kindles need a jailbreak. Kobos don't.

| Reader | Testing status |
|---|---|
| Kindle Oasis 3, Kindle Voyage, Kobo Libra 2 | Tested |
| Kindle Oasis 2, Paperwhite 3 and 4 | Not yet tested |
| Kobo Forma 32GB | Touch, buttons, sleep/wake and Wi-Fi tested |
| Kobo Mini | Experimental: boots, but stability and Wi-Fi are not verified |
| Other models | See the [hardware inventory](docs/hardware.md) for limitations. |

Read the [recovery instructions](https://acestronautical.github.io/unkindle/guide.html#recovery) before installing.
Already using Kuiwi? Check for updates in **Settings → About Kuiwi**. This updates the app, not Unkindle.

## Kiwi's burrow

When you finish a book, a little bird named Kiwi takes a copy home. Visit **Settings → Extras → Kiwi**
and you might find him reading it over breakfast. There's nothing you need to do for him.

Tap the scene three times quickly to see how many books you've finished this week and month,
your tracked pages and your daily average. Page tracking starts with your first new page in
1.9.95 or later. The average includes days off.

If you use two readers, you can [move Kiwi between them](https://acestronautical.github.io/kuiwi/guide/#kiwi).
This sends your visible reading history to your sync server. Syncing your place alone doesn't send the burrow.

## From the workbench

I started Kuiwi because I liked the screen and buttons on my 2019 Kindle Oasis, but I didn't want a storefront on it.

<img src="docs/workbench.jpg" width="78%" alt="Readers and cables on the desk where Kuiwi is tested">

[What is planned](ROADMAP.md) · [Working on it](CONTRIBUTING.md)

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE), and its [web browser](web) is a separate program under [AGPL-3.0-only](web/LICENSE). They are built on
[cre-rust](https://github.com/frankyifei/cre-rust) ([changes](vendor/CHANGES.md)), [FBInk](https://github.com/NiLuJe/FBInk) (GPL-3.0-or-later),
[Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser) and [Blitz](https://github.com/DioxusLabs/blitz)
([changes](web/vendor/CHANGES.md)). The [fonts](assets/fonts), [dictionary](assets/dictionary/LICENSE.md) and
[Lucide icons](assets/icons/LUCIDE-LICENSE) have their own licences. Some of Kiwi's illustrations were made with AI.

Not affiliated with Amazon or Kobo.
