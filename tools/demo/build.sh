#!/bin/bash
# Builds the demo, a web page with Kuiwi on it.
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
cargo build --profile demo --target "$target" -p kuiwi-demo

out=target/page
rm -rf "$out"
mkdir -p "$out/documents" "$out/assets/fonts" "$out/assets/dictionary"
cp -R demo/index.html demo/page.css demo/page.js demo/worker.js demo/wasi assets/icon.svg LICENSE "$out/"
cp demo/books/*.epub "$out/documents/"
cp assets/dictionary/english.dict assets/dictionary/LICENSE.md "$out/assets/dictionary/"
# Enough to show what changing the font does.
for font in Libron Literata "Atkinson Hyperlegible" "Source Serif 4"; do
    cp -R "assets/fonts/$font" "$out/assets/fonts/"
done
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
