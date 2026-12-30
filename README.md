<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

An open-source reading app for Kindles and Kobos, without Amazon or a store. It replaces the interface they come with, and
works with Calibre.

It runs under [Unkindle](https://github.com/acestronautical/unkindle), which shuts down the software that comes with the
device and starts a reading app in its place.

### [Try it in your browser →](https://acestronautical.github.io/kuiwi/)

<p>
  <img src="docs/library.png" width="32%" alt="Kuiwi's library: covers of public-domain books, some with how far they have been read">
  <img src="docs/reading.png" width="32%" alt="A page of Pride and Prejudice in Kuiwi">
  <img src="docs/text.png" width="32%" alt="Kuiwi's text settings: font, bold and size">
</p>

| Works on | |
|---|---|
| Kindle Oasis 3 (2019) | Tested with firmware 5.18.2. Needs a jailbreak. |
| Kobo Libra 2 | Tested with software 4.38. From version 1.3, which is not out yet. |
| Kindle Oasis 2 (2017) | Has the same kind of screen and may work. Not tried yet. |

Others are not supported yet, as Kuiwi does not know their hardware.

## Features

- EPUB, MOBI, AZW3, FB2, HTML and plain text, without DRM.
- Books from Calibre, over a cable or Wi-Fi, and from a phone.
- Highlights, notes, footnotes, themes, fonts and dictionaries.
- Free books from Project Gutenberg, browsing your own Calibre library, and a web browser.
- Wi-Fi, brightness, warmth, dark mode and page buttons.
- No account and no store.

## Installing it

Open the [setup page](https://acestronautical.github.io/unkindle/) in Chrome or Edge on a computer. It does everything, and can
undo it.

By hand, for a jailbroken Kindle with [Unkindle](https://github.com/acestronautical/unkindle) on it:

1. Download `kuiwi-kindle.zip` from [Releases](https://github.com/acestronautical/kuiwi/releases) and unpack it.
2. Connect the Kindle to a computer and copy the `kuiwi` folder to the top of its drive, beside `documents`. To update, let
   it replace what is there. Your place, notes and settings are in `kuiwi/data`, and stay.
3. In `unkindle/unkindle.conf`, set `app = kuiwi`.
4. Eject the Kindle and start Unkindle.

If anything goes wrong, press the power button seven times to go back to the stock interface.

**Not there yet:** Bluetooth page turners, PDF and comics, and Amazon's own KFX and DRM books.
 See the [roadmap](ROADMAP.md).


## Trying it on a computer

You need [Rust](https://rustup.rs) 1.99 or later.

```sh
cargo run --release -- ~/Books
```

Give it a folder for a library, or one book to open it straight away. **Delete** in the library deletes the real file, so
try it on copies.

Then open http://127.0.0.1:8780/. Click to tap, drag to swipe, hold down on a word to select it, and use the arrow keys as
page buttons. Add `--screen 758x1024@212` to see it on an older Kindle's screen.

Your place, highlights and settings are kept in `.kuiwi` in your home folder, or wherever `--data` says.

To save a picture instead, give it steps:

```sh
cargo run --release -- book.epub --do page:12 --do shot:page.pgm
```

The web browser is a program of its own, and only shows up in the menus once it is built, with
`cd web && cargo build --release`.

## Working on it

```sh
cargo test --workspace                                       # needs no Kindle
git config core.hooksPath tools/hooks                        # checks what GitHub would, before each push
tools/kindle/build.sh                                        # target/kindle/kuiwi, the folder that goes on a Kindle
tools/kobo/build.sh                                          # target/kobo/kuiwi, the same for a Kobo
tools/kindle/deploy.sh root@192.168.0.128                    # sends what has changed over Wi-Fi, and reloads Kuiwi
tools/kindle/screen.sh root@192.168.0.128 picture.png        # what is on the Kindle's screen
tools/demo/build.sh                                          # target/page, the demo
```

The Kindle's address is under **SSH over Wi-Fi** in Settings, Developer, once that is on. To log in without a password, put your
public key in `kuiwi/ssh/authorized_keys` on the Kindle's drive first.

| Folder | |
|---|---|
| [crates/kuiwi-ui](crates/kuiwi-ui) | Every screen. Knows nothing of devices. |
| [crates/kuiwi](crates/kuiwi) | The app: files, Calibre, updates and so on. `src/device`, `src/kindle` and `src/kobo` are all that needs one. |
| [crates/kuiwi-book](crates/kuiwi-book), [crates/kuiwi-dict](crates/kuiwi-dict) | Books and dictionaries |
| [crates/kuiwi-demo](crates/kuiwi-demo), [demo](demo) | The demo |
| [web](web) | The web browser, a program of its own |
| [vendor](vendor) | Libraries with [changes of ours](vendor/CHANGES.md) |

## Your Calibre library from the Kindle

In Calibre, choose **Connect/share**, then **Start Content server**. On the Kindle, open **Settings, Extras, Calibre, Browse your
library**. It finds Calibre by itself on the same Wi-Fi.

To use it away from home too (these steps have not been tried yet, so please say how it goes):

1. In Calibre's preferences, under **Sharing over the net**, turn on **Require username and password**, add a user, and start
   the Content server again. Without this, anyone who finds the address can download your books.
2. Give Calibre an `https` address with a tunnel. Calibre has none of its own. With [Tailscale](https://tailscale.com/kb/1223/funnel)
   on the computer, that is `tailscale funnel 8080`, which shows the address.
3. On the Kindle, type that address under **Settings, Extras, Calibre, Address of your library**, then browse your library and
   sign in when it asks. Kuiwi remembers the password in `kuiwi/data/settings.json` on the Kindle, where anyone who connects it to
   a computer can read it. So use one that you use nowhere else.

The computer has to be on, with Calibre running.

## Adding fonts and dictionaries

Kuiwi makes two folders beside its settings, which is `.kuiwi` in your home folder on a computer:

- **`fonts`**: `.ttf` and `.otf` files, loose or in folders. Kuiwi puts regular, bold and italic together by the names
  inside them.
- **`dictionaries`**: StarDict dictionaries, unpacked. Each is an `.ifo`, an `.idx` or `.idx.gz`, and a `.dict` or
  `.dict.dz` file, and sometimes a `.syn`. Many can also be downloaded in Settings.

In the browser you can also drop files, or a whole dictionary folder, onto the page. New ones show up the next time you go
to the library. Dictionaries from Amazon do not work.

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

Kuiwi goes online when you ask it to, and asks [pool.ntp.org](https://www.ntppool.org) for the time once a day, unless you turn
that off in Settings, Device options, Date and time. The web browser visits the sites you open and searches with
[DuckDuckGo](https://duckduckgo.com). Searching online from **Update Covers and Metadata** sends a book's title and
author to [Open Library](https://openlibrary.org), [Inventaire](https://inventaire.io) and
[Wikipedia](https://www.wikipedia.org). **Project Gutenberg** in Extras visits [its site](https://www.gutenberg.org), and **Calibre** only your own computer. Fonts and
dictionaries to download come from [GitHub](https://github.com). Your book files are never changed.

Kuiwi is an independent project, not affiliated with, endorsed or supported by Amazon. Kindle is a trademark of Amazon. No Amazon fonts, artwork or code are included.
