# Changes to cre-rust

Copied from commit `e19257d`, without `cre-lua`, `cre-render`, fixtures, examples and integration tests. Four `cre-epub`
tests need those fixtures and fail here.

- **Paragraph spacing in MOBI books.** `height="0pt" width="2em"` on a paragraph sets its space and indent. These were
  dropped. EPUBs converted from MOBI carry them too. (`cre-book/src/hints.rs`)
- **`<font size>` steps** follow the Kindle's, not a web browser's. (`cre-book/src/preprocess.rs`)
- **Space above the first line of a MOBI or AZW3 section** is kept. (`cre-mobi/src/lib.rs`, `cre-kf8/src/lib.rs`)
- **The reader's page margins** win over the book's own `body` rules. (`cre-engine-blitz/src/blitz.rs`)
- **Merged books:** files with different stylesheets no longer share a chunk, so one volume cannot restyle another.
  (`cre-epub/src/chunk.rs`)
- **A chapter that starts a new chunk keeps its stylesheet.** The list was cleared after the chapter was added to it.
  (`cre-epub/src/chunk.rs`)
- **Bolder text:** `Document::set_text_weight` thickens every letter without moving any. (`cre-paint/src/glyphs.rs`,
  `cre-lib/src/reading/render.rs`)
- **Footnotes:** `Document::text_at_href` gives the text a link points to, and `Document::link_at` finds the link at a point
  exactly. (`cre-lib/src/reading/navigate.rs`, `cre-lib/src/reading/text.rs`, `cre-lib/src/dom.rs`)
