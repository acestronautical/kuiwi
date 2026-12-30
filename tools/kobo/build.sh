#!/bin/bash
# Builds Kuiwi for Kobos and puts together the folder that goes on one.
#
#   tools/kobo/build.sh     makes target/kobo/kuiwi
#
# Needs the same as tools/kindle/build.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
target=armv7-unknown-linux-musleabihf
if [ -n "${KUIWI_TOOLCHAIN:-}" ]; then
    export CARGO_HOME="$KUIWI_TOOLCHAIN/cargo" RUSTUP_HOME="$KUIWI_TOOLCHAIN/rustup"
    export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
    export PATH="$KUIWI_TOOLCHAIN/cargo/bin:$KUIWI_TOOLCHAIN/zig-0.13.0:$PATH"
fi
export RUSTFLAGS="-C target-cpu=cortex-a9 -C target-feature=+neon"
# In a folder of its own, as it would otherwise build everything again after each build for a Kindle.
cargo zigbuild --locked --release --target "$target" -p kuiwi --features kobo --target-dir target/kobo/build
(cd web && cargo zigbuild --locked --release --target "$target")

out=target/kobo/kuiwi
rm -rf "${out:?}"
mkdir -p "$out/assets/dictionary" "$out/fonts" "$out/dictionaries"
cp "web/target/$target/release/kuiwi-web" "target/kobo/build/$target/release/kuiwi" LICENSE "$out/"
# The same as on a Kindle, apart from what it tells Kuiwi.
sed "s/ on a Kindle/ on a Kobo/; s/--kindle/--kobo/" tools/kindle/kuiwi-start >"$out/kuiwi-start"
chmod 755 "$out/kuiwi-start"
cp -R assets/fonts assets/symbols "$out/assets/"
# Unkindle's setup page reads this.
tools/release/version.sh >"$out/assets/version"
mkdir -p "$out/assets/ssh"
tools/kindle/ssh/build.sh "$out/assets/ssh/kuiwi-ssh"
cp tools/kindle/ssh/LICENSE-Dropbear.txt "$out/assets/ssh/LICENSE-Dropbear"
cp assets/dictionary/english.dict assets/dictionary/LICENSE.md "$out/assets/dictionary/"
du -sh "$out" "$out/kuiwi" "$out/kuiwi-web"
