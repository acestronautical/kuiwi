<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

Free, open-source software made only for reading. It takes the place of everything you see on a Kindle or Kobo, with no account, and works
with Calibre.

### [Try it in your browser →](https://acestronautical.github.io/kuiwi/)

<p>
  <img src="docs/library.png" width="32%" alt="Kuiwi's library: covers of public-domain books, some with how far they have been read">
  <img src="docs/reading.png" width="32%" alt="A page of Pride and Prejudice in Kuiwi">
  <img src="docs/fonts.png" width="32%" alt="Choosing a font in Kuiwi, each shown in its own letters">
</p>

## Installing it

Use the [setup page](https://acestronautical.github.io/unkindle/) in Chrome or Edge on a computer. It can undo everything too. A Kindle has to be
jailbroken first. A Kobo does not.

If anything goes wrong, press the power button seven times quickly to go back to the original software.

| | |
|---|---|
| Kindle Oasis 3, Kindle Voyage, Kobo Libra 2 | Tested |
| Kindle Oasis 2, Paperwhite 3 and 4 | Not tested, but should work |
| Any other Kindle or Kobo | Not tested. Many may well work. |

## Good to know

- It opens EPUB, MOBI, AZW3, PDF, FB2, HTML, plain text and comics (CBZ, CBR, CBT), but not books locked with DRM.
- It takes over which books you have read, and where you stopped in the others.
- It collects nothing, and only goes online for the time, updates, and what you ask it for.

[What is planned](ROADMAP.md) · [Working on it](CONTRIBUTING.md)

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE), and its [web browser](web) is a separate program under [AGPL-3.0-only](web/LICENSE). They are built on
[cre-rust](https://github.com/frankyifei/cre-rust) ([changes](vendor/CHANGES.md)), [FBInk](https://github.com/NiLuJe/FBInk) (GPL-3.0-or-later),
[Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser) and [Blitz](https://github.com/DioxusLabs/blitz)
([changes](web/vendor/CHANGES.md)). The [fonts](assets/fonts), [dictionary](assets/dictionary/LICENSE.md) and
[Lucide icons](assets/icons/LUCIDE-LICENSE) have their own licences. Some AI image assets are used for the kiwi pet.

Not affiliated with Amazon or Kobo.
