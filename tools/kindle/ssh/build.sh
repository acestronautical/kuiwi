#!/bin/bash
# Builds Dropbear, the SSH server that comes with Kuiwi, for Kindles.
#
#   tools/kindle/ssh/build.sh OUT     makes OUT. Needs Zig 0.13.
#
# password.patch has it check the password Kuiwi made, instead of the Kindle's own. localoptions.h says what is left out.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
version=2026.95
sum=931b8ed5e8f5493951af656bf0e52164e7cc49a073f8942fabb580472680ad36
mkdir -p "$(dirname "$1")"
out=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
kept="$here/../../../target/ssh/$version-$(cat "$0" "$here/password.patch" "$here/localoptions.h" | cksum | cut -d' ' -f1)"
if [ ! -f "$kept" ]; then
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    curl -fsSL --retry 3 -o "$work/dropbear.tar.bz2" "https://matt.ucc.asn.au/dropbear/releases/dropbear-$version.tar.bz2"
    [ "$( (sha256sum "$work/dropbear.tar.bz2" 2>/dev/null || shasum -a 256 "$work/dropbear.tar.bz2") | cut -d' ' -f1)" = $sum ] ||
        { echo "that is not Dropbear $version" >&2; exit 1; }
    tar -xjf "$work/dropbear.tar.bz2" -C "$work"
    cd "$work/dropbear-$version"
    patch -p1 -s <"$here/password.patch"
    cp "$here/localoptions.h" .
    export CC="zig cc -target arm-linux-musleabihf -mcpu=cortex_a9" AR="zig ar" RANLIB="zig ranlib" STRIP=true
    ./configure --host=arm-linux-musleabihf --disable-zlib --enable-static --disable-syslog --disable-pam \
        --disable-lastlog --disable-utmp --disable-utmpx --disable-wtmp --disable-wtmpx \
        CFLAGS="-Os -ffunction-sections -fdata-sections" LDFLAGS="-Wl,--gc-sections -s" >"$work/log" 2>&1 &&
        make -j4 PROGRAMS="dropbear dropbearkey" MULTI=1 STATIC=1 >>"$work/log" 2>&1 || { tail -30 "$work/log" >&2; exit 1; }
    mkdir -p "$(dirname "$kept")"
    cp dropbearmulti "$kept"
fi
cp "$kept" "$out"
