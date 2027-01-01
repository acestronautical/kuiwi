# Working on Kuiwi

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

To see what Kuiwi takes over from a Kindle's own software, give it the Kindle's drive, or a copy, and its library `/var/local/cc.db`:
`--take-over DRIVE cc.db`.

To see it put away what is in the folder `Add to Kuiwi`, give it a folder that stands in for the drive: `--sort DRIVE`. It moves files there.

The web browser is a program of its own, and only shows up in the menus once it is built, with
`cd web && cargo build --release`.

## Working on it

The release workflow runs the whole workspace test suite without debug symbols or incremental build files.
To use the same settings locally, run `CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 cargo test --locked --workspace`.

Running **Release** by hand on `main` builds both readers without making a draft and warms the ARM dependency
caches for tags. Kindle and Kobo share reader dependencies; the browser has its own workspace and cache.
On a cache miss the same locked release build runs from scratch.

```sh
cargo test --workspace                                       # needs no Kindle
git config core.hooksPath tools/hooks                        # checks what GitHub would, before each push
tools/kindle/build.sh                                        # target/kindle/kuiwi, the folder that goes on a Kindle
tools/kobo/build.sh                                          # target/kobo/kuiwi, the same for a Kobo
tools/kindle/build.sh quick                                  # either of them, built much faster, for trying something out
tools/kindle/deploy.sh root@192.168.0.128                    # sends what has changed over Wi-Fi, and reloads Kuiwi
tools/kindle/screen.sh root@192.168.0.128 picture.png        # what is on the Kindle's screen
tools/demo/build.sh                                          # target/page: homepage, guide/ and demo/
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

Keep device access behind the UI's `Host` interface. The library and catalog each own their state and input,
with layout and touch targets in their respective `draw.rs` modules. Shared screen components go in `widgets`.
The shell coordinates screens; it does not install or start the device environment.

Kuiwi builds a `kuiwi/` folder with `kuiwi-start` and `assets/version`. Unkindle installs that folder and
manages device startup and recovery. Neither project needs a checkout of the other to build.
