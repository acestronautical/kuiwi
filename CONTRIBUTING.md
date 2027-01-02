# Working on Kuiwi

## Run on a computer

Install [Rust](https://rustup.rs) 1.99 or later. **Use copies of books: Delete removes the actual file.**

```sh
cargo run --release -- demo/books
```

Open <http://127.0.0.1:8780/>. Click to tap, drag to swipe and use the arrow keys to turn pages.
Pass a folder for a library or a file for one book.

| Task | Arguments after `--` |
|---|---|
| Simulate an older Kindle | `--screen 758x1024@212 demo/books` |
| Keep test settings and notes separate from `~/.kuiwi` | `--data ./test-data demo/books` |
| Save a screenshot without starting the server | `book.epub --do page:12 --do shot:page.pgm` |
| Test Kindle import on a **copy** of the drive and `/var/local/cc.db` | `--take-over DRIVE cc.db` |
| Move books out of `Add to Kuiwi` on a **copy** of the drive | `--sort DRIVE` |

## Test and build

No device is needed for the workspace tests. The `quick` profile matters, as some of them play through years of reading:

```sh
cargo test --locked --profile quick -p kuiwi-ui     # while working on one part
cargo test --locked --profile quick --workspace     # all of them, before pushing
```

Optional: `git config core.hooksPath tools/hooks` runs Clippy and all tests, and checks the browser demo, before pushing.
GitHub builds the demo and both readers, so there is no need to do that here except to try them.

| Build | Command | Output |
|---|---|---|
| Homepage, guide and interactive demo | `tools/demo/build.sh` | `target/page/` |
| Kindle | `tools/kindle/build.sh` | `target/kindle/kuiwi/` |
| Kobo | `tools/kobo/build.sh` | `target/kobo/kuiwi/` |
| Optional on-device browser | `cd web && cargo build --release` | Separate program required for the browser menu |

Preview the site with `python3 -m http.server -d target/page`. Edit [demo/site](demo/site) for the homepage
and guide, or [demo](demo) for the interactive reader. Pushing site changes to `main` publishes Pages without a release.

Append `quick` to either reader build for local testing. Running **Release** manually on `main`
builds both readers and warms the ARM caches without creating a release draft.

## Test on a Kindle

Enable **Settings → Device → Developer → SSH over Wi-Fi**. Substitute the address shown there.
For key login, copy your public key to `kuiwi/ssh/authorized_keys` on the Kindle drive.

`tools/drive.py HOST STEP...` uses the reader as if it were in your hands: `press:Extras` taps what says that, `read` lists
what is on the screen, `shot=FILE.png` keeps a picture and `awake:60` keeps it from sleeping for an hour.

```sh
tools/kindle/deploy.sh root@192.168.0.128             # copy changes and reload
tools/kindle/screen.sh root@192.168.0.128 picture.png # capture the screen
```

## Where to make a change

```mermaid
flowchart LR
    UI[Shared screens] --> Host{Host}
    Host --> App[Desktop, Kindle or Kobo]
    Host --> Demo[Browser demo]
```

| Folder | Responsibility |
|---|---|
| [crates/kuiwi-ui](crates/kuiwi-ui) | Every screen. Knows nothing of devices. |
| [crates/kuiwi](crates/kuiwi) | Files, Calibre, updates and hardware access (`src/device`, `src/kindle`, `src/kobo`) |
| [crates/kuiwi-book](crates/kuiwi-book), [crates/kuiwi-dict](crates/kuiwi-dict) | Books and dictionaries |
| [crates/kuiwi-demo](crates/kuiwi-demo), [demo](demo) | The demo |
| [web](web) | The web browser, a program of its own |
| [vendor](vendor) | Libraries with [local changes](vendor/CHANGES.md) |

Keep device access behind the UI's `Host` interface. The library and catalog each own their state and input,
with layout and touch targets in their respective `draw.rs` modules. Shared screen components go in `widgets`.
The shell coordinates screens; it does not install or start the device environment.

Kuiwi builds a `kuiwi/` folder with `kuiwi-start` and `assets/version`. Unkindle installs that folder and
manages device startup and recovery. Neither project needs a checkout of the other to build.
