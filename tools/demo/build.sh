#!/bin/bash
# Builds the homepage, guide and browser reader.
#
#   tools/demo/build.sh                             makes target/page
#   python3 -m http.server -d target/page           then open http://localhost:8000
#
# Needs Rust with the wasm32-wasip1 target. Uses KUIWI_TOOLCHAIN as tools/kindle/build.sh does. Smaller with wasm-opt.
set -euo pipefail
cd "$(dirname "$0")/../.."
target=wasm32-wasip1
if [ -n "${KUIWI_TOOLCHAIN:-}" ]; then
    export CARGO_HOME="$KUIWI_TOOLCHAIN/cargo" RUSTUP_HOME="$KUIWI_TOOLCHAIN/rustup"
    export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
    export PATH="$KUIWI_TOOLCHAIN/cargo/bin:$PATH"
fi
cargo build --locked --profile demo --target "$target" -p kuiwi-demo

rm -rf target/page
out=target/page/demo
mkdir -p "$out/documents" "$out/assets/fonts" "$out/assets/dictionary"
cp -R demo/site/. target/page/
cp assets/icon.svg docs/oasis-library.jpg docs/libra-2-page.jpg docs/oasis-page.jpg docs/voyage-settings.jpg docs/forma-library.jpg docs/workbench.jpg target/page/
cp docs/reading.png docs/fonts.png docs/add-books.png docs/lookup.png target/page/guide/
cp -R demo/index.html demo/page.css demo/page.js demo/worker.js demo/wasi assets/icon.svg LICENSE "$out/"
cp demo/books/*.epub "$out/documents/"
cp assets/dictionary/english.dict assets/dictionary/LICENSE.md "$out/assets/dictionary/"
cp -R assets/fonts/. "$out/assets/fonts/"
if command -v wasm-opt >/dev/null; then
    # Only what every browser has had for years, and Rust uses.
    wasm-opt -Os --enable-bulk-memory --enable-bulk-memory-opt --enable-multivalue --enable-mutable-globals \
        --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext -o "$out/kuiwi.wasm" "target/$target/demo/kuiwi_demo.wasm"
else
    cp "target/$target/demo/kuiwi_demo.wasm" "$out/kuiwi.wasm"
fi

# What worker.js puts on the drive: before Kuiwi starts, and after.
python3 - "$out" <<'E'
import json, pathlib, sys
out = pathlib.Path(sys.argv[1])
fonts = [str(f.relative_to(out)) for f in sorted(out.glob("assets/fonts/*/*")) if f.suffix.lower() in (".ttf", ".otf")]
first = [f for f in fonts if "/Libron/" in f]
later = [f for f in fonts if f not in first] + ["assets/dictionary/english.dict"]
books = [str(f.relative_to(out)) for f in sorted(out.glob("documents/*"))]
(out / "files.json").write_text(json.dumps({"first": first, "books": books, "later": later}))
E
du -sh "$out" "$out/kuiwi.wasm"
