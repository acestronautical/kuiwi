#!/bin/bash
# Builds Kuiwi for a device and puts together the folder that goes on one. tools/kindle/build.sh and tools/kobo/build.sh run it.
#
#   tools/device.sh kindle|kobo            everything, as in a release: target/kindle/kuiwi or target/kobo/kuiwi
#   tools/device.sh kindle|kobo quick      the same for trying something out: built much faster, and nearly as fast to run
#
# GitHub does these at the same time, on a computer each:
#   tools/device.sh kindle|kobo kuiwi      only Kuiwi
#   tools/device.sh kindle|kobo others     only what is the same on both: the web browser and the SSH server
#   tools/device.sh kindle|kobo pack       only the folder, from those
#
# Needs Rust with the armv7-unknown-linux-musleabihf target, Zig 0.13 and cargo-zigbuild. KUIWI_TOOLCHAIN can name a
# folder that has all three, in cargo, rustup and zig-0.13.0.
set -euo pipefail
cd "$(dirname "$0")/.."
device=$1 step=${2:-all} profile=release target=armv7-unknown-linux-musleabihf
case "$device" in kindle) features=() ;; kobo) features=(--features kobo) ;; *) echo "there is no $device" >&2; exit 2 ;; esac
case "$step" in all | kuiwi | others | pack) ;; quick) step=all profile=quick ;; *) echo "there is no step $step" >&2; exit 2 ;; esac
if [ -n "${KUIWI_TOOLCHAIN:-}" ]; then
    export CARGO_HOME="$KUIWI_TOOLCHAIN/cargo" RUSTUP_HOME="$KUIWI_TOOLCHAIN/rustup"
    export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
    export PATH="$KUIWI_TOOLCHAIN/cargo/bin:$KUIWI_TOOLCHAIN/zig-0.13.0:$PATH"
fi
# The release baseline is ARMv7-A with NEON. Do not assume hardware integer division.
export RUSTFLAGS="-C target-cpu=cortex-a9 -C target-feature=+neon"
parts=target/parts

if [ "$step" = all ] || [ "$step" = kuiwi ]; then
    cargo zigbuild --locked --profile "$profile" --target "$target" -p kuiwi ${features[@]+"${features[@]}"}
    mkdir -p "$parts/$device"
    cp "target/$target/$profile/kuiwi" "$parts/$device/"
fi
if [ "$step" = all ] || [ "$step" = others ]; then
    # The web browser is a program of its own. It hardly changes, so there is no quick one.
    (cd web && cargo zigbuild --locked --release --target "$target")
    mkdir -p "$parts/both"
    cp "web/target/$target/release/kuiwi-web" "$parts/both/"
    tools/kindle/ssh/build.sh "$parts/both/kuiwi-ssh"
fi
[ "$step" = all ] || [ "$step" = pack ] || exit 0

out="target/$device/kuiwi"
rm -rf "${out:?}"
mkdir -p "$out/assets/dictionary" "$out/assets/ssh" "$out/fonts" "$out/dictionaries"
cp "$parts/both/kuiwi-web" "$parts/$device/kuiwi" LICENSE "$out/"
# The same on a Kobo, apart from what it tells Kuiwi.
if [ "$device" = kobo ]; then
    sed "s/ on a Kindle/ on a Kobo/; s/--kindle/--kobo/" tools/kindle/kuiwi-start >"$out/kuiwi-start"
    # Unkindle can bundle a development build with the same version as a release.
    echo experimental >"$out/assets/sunxi"
else
    cp tools/kindle/kuiwi-start "$out/"
fi
cp -R assets/fonts assets/symbols "$out/assets/"
cp "$parts/both/kuiwi-ssh" "$out/assets/ssh/"
cp tools/kindle/ssh/LICENSE-Dropbear.txt "$out/assets/ssh/LICENSE-Dropbear"
cp assets/dictionary/english.dict assets/dictionary/LICENSE.md "$out/assets/dictionary/"
# Unkindle's setup page reads this.
tools/release/version.sh >"$out/assets/version"
# Files that went through GitHub have lost this.
chmod 755 "$out/kuiwi" "$out/kuiwi-web" "$out/kuiwi-start" "$out/assets/ssh/kuiwi-ssh"
du -sh "$out" "$out/kuiwi" "$out/kuiwi-web"
