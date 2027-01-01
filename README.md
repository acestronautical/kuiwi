<img src="assets/icon.svg" alt="" width="160">

# Kuiwi

**Open your library, not a shop.** Kuiwi is a free, open-source reading interface for Kindle and Kobo.
Read your own EPUBs, send books from Calibre and use the page buttons on your reader. No account required.

[Home](https://acestronautical.github.io/kuiwi/) · [Interactive demo](https://acestronautical.github.io/kuiwi/demo/) · [Reader guide](https://acestronautical.github.io/kuiwi/guide/) · [Install](https://acestronautical.github.io/unkindle/)

<p>
  <img src="docs/oasis-library.jpg" width="39%" alt="Kuiwi’s library on a Kindle Oasis">
  <img src="docs/oasis-page.jpg" width="39%" alt="Reading with the menu open on the same Oasis">
</p>

## Reading with Kuiwi

- Set your font, spacing and margins, look up a word, highlight passages and export notes.
- Read DRM-free EPUB, MOBI, AZW3, PDF, FB2, HTML, text and comics (CBZ, CBR, CBT). KFX is not supported.
- Keep reading offline or opt into progress sync. Kiwi, an optional little bird, has a library of his own.

## Moving Kiwi between readers (1.9.9 and later)

In **Settings → Extras → Sync your place**, sign in to the same KOReader sync account on both readers.
Choose **Send Kiwi** on the first reader. Wait for verification, then choose **Receive Kiwi** on the other
and check the date and book count before replacing its burrow. Its reading list is combined with the incoming
list. Book files, bookmarks, notes, reading positions and per-book page credit are not part of the transfer.

This is a manual snapshot, not a merge of purchases or coins. Each send replaces the account's previous copy.
Send from one reader at a time. The server can read the burrow and visible reading history (titles, authors,
ISBNs and dates). Signing out does not delete the server copy. Normal progress sync never sends this snapshot.
Some servers may limit the size of progress notes.

## Installing it

Read the [Unkindle setup guide](https://acestronautical.github.io/unkindle/guide.html) before installing.
Unkindle manages startup and recovery. Installation is experimental and needs a writable USB drive,
not MTP. A Kindle has to be jailbroken first. A Kobo does not.

For temporary recovery, try seven quick power presses. On a Kobo with page buttons, hold one at startup.

| | |
|---|---|
| Kindle Oasis 3, Kindle Voyage, Kobo Libra 2 | Tested |
| Kindle Oasis 2, Paperwhite 3 and 4 | Not tested, but should work |
| Kobo Forma 32GB | 1.9.8 candidate: touch, buttons, sleep/wake and Wi-Fi tested |
| Kobo Mini | Experimental: boots, but stability and Wi-Fi are not verified |
| Other models | See the [hardware inventory](docs/hardware.md) for limitations. |

## From the workbench

This started with a 2019 Oasis and a wish to keep the hardware without the storefront.
Turn on airplane mode before restarting if you want to stay offline: the original software can run before Kuiwi starts.

<img src="docs/workbench.jpg" width="78%" alt="Readers and cables on the desk where Kuiwi is tested">

[What is planned](ROADMAP.md) · [Working on it](CONTRIBUTING.md)

## Licence and credits

Kuiwi is [AGPL-3.0-or-later](LICENSE), and its [web browser](web) is a separate program under [AGPL-3.0-only](web/LICENSE). They are built on
[cre-rust](https://github.com/frankyifei/cre-rust) ([changes](vendor/CHANGES.md)), [FBInk](https://github.com/NiLuJe/FBInk) (GPL-3.0-or-later),
[Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser) and [Blitz](https://github.com/DioxusLabs/blitz)
([changes](web/vendor/CHANGES.md)). The [fonts](assets/fonts), [dictionary](assets/dictionary/LICENSE.md) and
[Lucide icons](assets/icons/LUCIDE-LICENSE) have their own licences. Some AI image assets are used for the kiwi pet.

Not affiliated with Amazon or Kobo.
