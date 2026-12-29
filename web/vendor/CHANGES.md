# Where these come from

`kb-engine`, `kb-js` and `kb-net` are from [Primitive Browser](https://github.com/PrimitiveOS/kindle-primitive-browser)
0.2.16, commit `348f4433`, which is AGPL-3.0-only. Later versions have another licence and must not be copied here.
`blitz-dom` (MIT or Apache-2.0) and `rquickjs-sys` (MIT) are from crates.io, by way of the same commit, which has its own
patches to them. They are marked `KB patch`.

# Changes

- **kb-net:** `open` answers before the body is read, for files of any size. `forget` deletes cookies and copies of pages.
  Pictures inside the page's own HTML show even when pictures are off. It says it is Kuiwi.
- **kb-js:** timers wait for as long as they ask to, instead of all running while the page loads. `Js::tick` runs those that
  are due.
- **kb-engine:** scrolling sideways, pressing Enter in a field, `refresh` for pictures that come later, the value of the
  button that sends a form, and an article view in sizes that suit a scaled page. Signs the reading fonts lack come from two others.
- **blitz-dom:** a box without a width of its own is never wider than the room there is, and an element shown as a table but
  without rows is laid out like any other. (`src/layout/mod.rs`, `src/layout/construct.rs`)
- **rquickjs-sys:** without the parts for WebAssembly, tests, and processors Kuiwi is not built for.
