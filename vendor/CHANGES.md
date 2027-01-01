# Changes to cre-rust

Copied from commit `e19257d`, without `cre-lua`, `cre-render`, fixtures, examples and integration tests. Four `cre-epub`
tests need those fixtures and fail here.

- **Paragraph spacing in MOBI books.** `height="0pt" width="2em"` on a paragraph sets its space and indent. These were
  dropped. EPUBs converted from MOBI carry them too. (`cre-book/src/hints.rs`)
- **Empty elements such as `<h1/>`** are closed before a chapter is read as HTML, where the slash means nothing and the heading
  would take in the whole chapter. Places written down before that still resolve. (`cre-book/src/html.rs`, `cre-epub/src/lib.rs`,
  `cre-kf8/src/lib.rs`, `cre-lib/src/reading/xpointer.rs`)
- **`<font size>` steps** follow the Kindle's, not a web browser's. (`cre-book/src/preprocess.rs`)
- **Space above the first line of a MOBI or AZW3 section** is kept. (`cre-mobi/src/lib.rs`, `cre-kf8/src/lib.rs`)
- **The reader's page margins** win over the book's own `body` rules. (`cre-engine-blitz/src/blitz.rs`)
- **Merged books:** files with different stylesheets no longer share a chunk, so one volume cannot restyle another.
  (`cre-epub/src/chunk.rs`)
- **A chapter that starts a new chunk keeps its stylesheet.** The list was cleared after the chapter was added to it.
  (`cre-epub/src/chunk.rs`)
- **Bolder text:** `Document::set_text_weight` thickens every letter without moving any or blurring their tops and bottoms. (`cre-paint/src/glyphs.rs`,
  `cre-lib/src/reading/render.rs`)
- **Footnotes:** `Document::text_at_href` gives the text a link points to, and `Document::link_at` finds the link at a point
  exactly. (`cre-lib/src/reading/navigate.rs`, `cre-lib/src/reading/text.rs`, `cre-lib/src/dom.rs`)
- **Hyphenation.** Lines that end inside a word get a hyphen when they are painted, and the word stays whole for looking
  up, selecting and searching. (`cre-engine-blitz/src/hyphens.rs`, `cre-lib/src/reading/text.rs`, `search.rs`)
- **Searching for a phrase** finds it where it goes on in the next line. (`cre-lib/src/reading/search.rs`)
- **Smaller chunks.** Sections are only put together up to 32 KB, so opening a book or changing its style lays out about a
  chapter before the first page shows. (`cre-book/src/memory.rs`, `cre-book/src/chunk.rs`, `cre-epub/src/chunk.rs`)
- **Opening at a place:** `Document::start_at` lays out the chunk being read first, once, with everything already set. The
  rest follows from there to the end, and then from the beginning. (`cre-lib/src/document/open.rs`, `lifecycle.rs`)
- **Finding a passage** without laying out the whole book: `Document::find_chunk`. (`cre-lib/src/document/lifecycle.rs`)
- **The book's own fonts are unpacked once.** They were kept, but unpacked again before looking whether they were. That was more than
  half of the time to lay out a chunk in books with many of them. (`cre-lib/src/net.rs`)
- **How far a page is in the text:** `Document::chunk_shares`. (`cre-lib/src/document/lifecycle.rs`)
- **Fonts whose files have the wrong labels** get the right family and style: those on Kindles, and any whose name says that it is italic. (`cre-engine-blitz/src/blitz.rs`)
- **The reader's font can take the place of the book's main one,** while the others stay: `Document::main_font` and `replace_fonts`.
  (`cre-book/src/fonts.rs`, `cre-lib/src/document/query.rs`, `cre-engine-blitz/src/inline.rs`)
- **Drawing a page takes half as long:** letters are drawn a row at a time with whole numbers, and white is skipped when a page is
  turned gray. (`cre-paint/src/glyphs.rs`, `lib.rs`)
- **Counting pages waits a moment** after a change of settings, so that the page itself comes first. (`cre-lib/src/document/lifecycle.rs`)
- **Which chunk a page or a place is in**, without laying anything out: `Document::chunk_of_page` and `chunk_of_xpointer`.
  (`cre-lib/src/document/lifecycle.rs`)
- **Searching a chunk at a time**, and only those that have the words: `Document::chunk_passes` and `find_text_in_chunk`.
  (`cre-lib/src/document/lifecycle.rs`, `cre-lib/src/reading/search.rs`)
- **Three chunks stay laid out** instead of one, so turning pages back and forth across a boundary is quick, and
  `Document::prepare_after` gets the next one ready. (`cre-lib/src/document/layout_pass.rs`)
- **Going to a link or to a share of the text**, laying out only that part: `Document::page_at_href` and `page_at_share`.
  (`cre-lib/src/document/lifecycle.rs`, `query.rs`)
- **Plain layers are drawn straight onto the page** instead of being copied there. (`cre-paint/src/raster.rs`)
- **Preparing an EPUB is about twice as fast.** Tags with nothing to rewrite are passed on, those seen before are remembered, and
  the first 6 MB of chapters are not compressed. (`cre-epub/src/html.rs`, `cre-book/src/hints.rs`, `cre-lib/src/pagination/chunk.rs`)
- **MOBI and AZW3 are split** where the memory is not known too, as on a Mac or a web page. (`cre-book/src/memory.rs`)
- **Text searches** use `memchr`. (`cre-book/src/html.rs`, `images.rs`, `fonts.rs`, `cre-lib/src/pagination/chunk.rs`)
- **It works as WebAssembly**, where files cannot be mapped into memory and there are no threads: the rest of a book is laid out a
  chunk at a time instead. (`cre-pdb/src/lib.rs`, `cre-lib/src/document/lifecycle.rs`)
- **Layouts can be kept:** `Document::layouts` gives where all pages begin and end, and `start_at_with` and `use_layouts` take that in
  again. Each chunk is known by its text, so a book with more chapters only has those laid out. (`cre-lib/src/document/kept.rs`)
- **Version 9 of `zip`**, whose names can be unreadable. (`cre-epub/src/resources.rs`, `cre-epub/src/lib.rs`, `cre-fb2/src/fb3.rs`)

# Changes to parley_web

Copied from version 0.2.0, without its tests.

- **Hyphenation**, with the patterns in [hypher](https://github.com/typst/hypher). (`src/hyphenate.rs`, `src/builder.rs`)

# Changes to parley

Copied from version 0.14.0.

- **What is prepared of each font is kept** from one paragraph to the next. It was made again for each, which took about a fifth of
  the time of a layout. (`src/layout/line_break.rs`)

# FBInk

Copied from commit `c5235d1` without any changes, and only the files that Kuiwi's build needs. It is built by
`crates/kuiwi/build.rs`, and `crates/kuiwi/src/device/fbink.c` is all that calls it.
