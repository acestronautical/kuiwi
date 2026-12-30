#!/bin/bash
# Builds Kuiwi for Kindles and puts together the folder that goes on one.
#
#   tools/kindle/build.sh     makes target/kindle/kuiwi
#
# Needs Rust with the armv7-unknown-linux-musleabihf target, Zig 0.13 and cargo-zigbuild. KUIWI_TOOLCHAIN can name a
# folder that has all three, in cargo, rustup and zig-0.13.0.
set -euo pipefail
cd "$(dirname "$0")/../.."
target=armv7-unknown-linux-musleabihf
if [ -n "${KUIWI_TOOLCHAIN:-}" ]; then
    export CARGO_HOME="$KUIWI_TOOLCHAIN/cargo" RUSTUP_HOME="$KUIWI_TOOLCHAIN/rustup"
    export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
    export PATH="$KUIWI_TOOLCHAIN/cargo/bin:$KUIWI_TOOLCHAIN/zig-0.13.0:$PATH"
fi
# The oldest processor among the Kindles Unkindle supports.
# All of them have NEON, which Rust does not take for granted.
export RUSTFLAGS="-C target-cpu=cortex-a9 -C target-feature=+neon"
cargo zigbuild --locked --release --target "$target" -p kuiwi
# The web browser is a program of its own.
(cd web && cargo zigbuild --locked --release --target "$target")

out=target/kindle/kuiwi
rm -rf "${out:?}"
mkdir -p "$out/assets/dictionary" "$out/fonts" "$out/dictionaries"
cp "web/target/$target/release/kuiwi-web" "target/$target/release/kuiwi" tools/kindle/kuiwi-start LICENSE "$out/"
cp -R assets/fonts assets/symbols "$out/assets/"
# Unkindle's setup page reads this.
tools/release/version.sh >"$out/assets/version"
mkdir -p "$out/assets/ssh"
tools/kindle/ssh/build.sh "$out/assets/ssh/kuiwi-ssh"
cp tools/kindle/ssh/LICENSE-Dropbear.txt "$out/assets/ssh/LICENSE-Dropbear"
cp assets/dictionary/english.dict assets/dictionary/LICENSE.md "$out/assets/dictionary/"
du -sh "$out" "$out/kuiwi" "$out/kuiwi-web"
