<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

Free, open-source software made only for reading. It replaces everything you see on a Kindle or Kobo: the home screen, library, store
and settings. No account needed, and it works with Calibre.

[Unkindle](https://github.com/acestronautical/unkindle) shuts down the software that comes with the device, and starts Kuiwi in
its place.

### [Try it in your browser →](https://acestronautical.github.io/kuiwi/)

<p>
  <img src="docs/library.png" width="32%" alt="Kuiwi's library: covers of public-domain books, some with how far they have been read">
  <img src="docs/reading.png" width="32%" alt="A page of Pride and Prejudice in Kuiwi">
  <img src="docs/fonts.png" width="32%" alt="Choosing a font in Kuiwi, each shown in its own letters">
</p>

| Works on | |
|---|---|
| Kindle Oasis 3 (2019) | Tested with firmware 5.18.2. Needs a jailbreak. |
| Kindle Voyage | Tested with firmware 5.13.6. Needs a jailbreak. |
| Kobo Libra 2 | Tested with software 4.38. Needs no jailbreak. |
| Kindle Oasis 2, Paperwhite 3 and 4 | Close to those above, so they should work. Not tried yet. |
| Any other Kindle | May work. Not tried yet. |

Other Kobos are not supported yet.

## Features

- Opens EPUB, MOBI, AZW3, FB2, PDF, HTML and plain text, without DRM, and comics as CBZ or CBR.
- Takes over which books you have read, and where you stopped in the others.
- Gets books from Calibre over a cable or Wi-Fi, from a phone, and from Project Gutenberg.
- Highlights, notes, footnotes, themes, fonts and dictionaries.
- Finds the rest of a series, even when its books are labelled differently.
- Wi-Fi, brightness, warmth, dark mode, page buttons and a web browser.

**Not there yet:** Bluetooth page turners. See the [roadmap](ROADMAP.md).

## Installing it

Open the [setup page](https://acestronautical.github.io/unkindle/) in Chrome or Edge on a computer. It does everything, and can
undo it.

By hand, for a jailbroken Kindle with [Unkindle](https://github.com/acestronautical/unkindle) on it:

1. Download `kuiwi-kindle.zip` from [Releases](https://github.com/acestronautical/kuiwi/releases) and unpack it.
2. Connect the Kindle to a computer and copy the `kuiwi` folder to the top of its drive, beside `documents`. To update, let
   it replace what is there. Your place, notes and settings are in `kuiwi/data`, and stay.
3. In `unkindle/unkindle.conf`, set `app = kuiwi`.
4. Eject the Kindle and start Unkindle.

If anything goes wrong, press the power button seven times quickly to go back to the stock interface.

## Your Calibre library from the Kindle

In Calibre, choose **Connect/share**, then **Start Content server**. On the Kindle, open **Settings, Extras, Calibre, Browse your
library**. It finds Calibre by itself on the same Wi-Fi.

<details>
<summary>Using it away from home</summary>

Nobody has tried these steps yet, so please say how it goes.

1. In Calibre's preferences, under **Sharing over the net**, turn on **Require username and password**, add a user, and start
   the Content server again. Without this, anyone who finds the address can download your books.
2. Give Calibre an `https` address with a tunnel. Calibre has none of its own. With [Tailscale](https://tailscale.com/kb/1223/funnel)
   on the computer, that is `tailscale funnel 8080`, which shows the address.
3. On the Kindle, type that address under **Settings, Extras, Calibre, Address of your library**, then browse your library and
   sign in when it asks. Kuiwi remembers the password in `kuiwi/data/settings.json` on the Kindle, where anyone who connects it to
   a computer can read it. So use one that you use nowhere else.

The computer has to be on, with Calibre running.

</details>

## Adding fonts and dictionaries

Kuiwi makes two folders beside its settings, which is `.kuiwi` in your home folder on a computer:

- **`fonts`**: `.ttf` and `.otf` files, loose or in folders. Kuiwi puts regular, bold and italic together by the names
  inside them.
- **`dictionaries`**: StarDict dictionaries, unpacked. Each is an `.ifo`, an `.idx` or `.idx.gz`, and a `.dict` or
  `.dict.dz` file, and sometimes a `.syn`. Many can also be downloaded in Settings.

In the browser you can also drop files, or a whole dictionary folder, onto the page. New ones show up the next time you go
to the library. Dictionaries from Amazon do not work.

## Privacy

Kuiwi has no account and collects nothing. It only goes online for these:

| For | It asks |
|---|---|
| The time, once a day, unless you turn that off | [pool.ntp.org](https://www.ntppool.org) |
| **Update Covers and Metadata**, when you search online | [Open Library](https://openlibrary.org), [Inventaire](https://inventaire.io) and [Wikipedia](https://www.wikipedia.org), with the title and author |
| **Project Gutenberg** | [Its site](https://www.gutenberg.org) |
| **Calibre** | Only your own computer |
| New versions, fonts and dictionaries | [GitHub](https://github.com) |
| The web browser | The sites you open, and [DuckDuckGo](https://duckduckgo.com) to search |

It never changes your book files.

## Working on it

[CONTRIBUTING.md](CONTRIBUTING.md) says how to try Kuiwi on a computer, build it and find your way around.

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE). It uses [cre-rust](https://github.com/frankyifei/cre-rust), which is copied into
[vendor/](vendor/cre-rust) with [a few changes](vendor/CHANGES.md), and [FBInk](https://github.com/NiLuJe/FBInk)
(GPL-3.0-or-later) to tell e-readers apart and refresh their screens. The fonts in
[assets/fonts](assets/fonts) are under the SIL Open Font License, each with its licence beside it. The dictionary is made from
Open English WordNet and Simple English Wiktionary, and has [its own licences](assets/dictionary/LICENSE.md). The
icons are from [Lucide](https://lucide.dev), under the [ISC License](assets/icons/LUCIDE-LICENSE).

The web browser, in [web/](web), is a separate program under [AGPL-3.0-only](web/LICENSE). It is built on
[Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser) 0.2.16 and
[Blitz](https://github.com/DioxusLabs/blitz), with [some changes](web/vendor/CHANGES.md).

Kuiwi is an independent project, not affiliated with, endorsed or supported by Amazon. Kindle is a trademark of Amazon. No Amazon fonts, artwork or code are included.
