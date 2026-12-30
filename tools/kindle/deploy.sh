#!/bin/bash
# Puts the folder made by build.sh on a Kindle over SSH, and restarts Kuiwi. Only sends what has changed. What Kuiwi has
# saved stays.
#
#   tools/kindle/deploy.sh root@192.168.0.128
#
# SSH is in Kuiwi's settings under Developer, and in the power menu under Advanced. SSH_OPTS adds SSH options.
set -euo pipefail
cd "$(dirname "$0")/../../target/kindle/kuiwi"
to=$1
# shellcheck disable=SC2086
kindle() { ssh -o LogLevel=ERROR ${SSH_OPTS:-} "$to" "$@"; }
kindle true || { echo "$to does not answer" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

sums() { if command -v md5sum >/dev/null; then md5sum "$@"; else md5 -r "$@"; fi; }
find assets kuiwi kuiwi-web kuiwi-start LICENSE -type f ! -name '.*' -print0 | xargs -0 bash -c "$(declare -f sums); sums \"\$@\"" _ |
    sed 's/^\([0-9a-f]*\) [ *]*/\1 /' | sort >"$work/here"
kindle 'cd /mnt/us/kuiwi && find assets kuiwi kuiwi-web kuiwi-start LICENSE -type f -exec md5sum {} +' 2>/dev/null |
    sed 's/^\([0-9a-f]*\) [ *]*/\1 /' | sort >"$work/there" || true
comm -23 "$work/here" "$work/there" | cut -d' ' -f2- >"$work/send"
cut -d' ' -f2- "$work/here" | sort >"$work/names"
cut -d' ' -f2- "$work/there" | sort | comm -13 "$work/names" - >"$work/gone"
if [ ! -s "$work/send" ] && [ ! -s "$work/gone" ]; then
    echo "it is all there already"
    exit 0
fi
sed 's/^/new:  /' "$work/send"
sed 's/^/gone: /' "$work/gone"

# Kuiwi reads fonts and dictionaries straight from their files, and crashes if those are deleted while it runs. So the old
# ones are only moved away until it has closed. Unkindle starts it again.
cp "$work/gone" gone.list
trap 'rm -rf "${work:?}" gone.list' EXIT
echo gone.list >>"$work/send"
COPYFILE_DISABLE=1 tar -czf - -T "$work/send" | kindle '
    set -e
    new=/mnt/us/.kuiwi-new old=/mnt/us/.kuiwi-old
    rm -rf $new $old
    mkdir $new $old
    tar -xzf - -C $new
    cd /mnt/us/kuiwi
    away() { mkdir -p "$old/$(dirname "$1")"; [ ! -e "$1" ] || mv "$1" "$old/$1"; }
    while read -r name; do [ -z "$name" ] || away "$name"; done <$new/gone.list
    rm $new/gone.list
    (cd $new && find . -type f) | while read -r name; do
        away "$name"
        mkdir -p "$(dirname "$name")"
        mv "$new/$name" "$name"
    done
    find assets -type d | sort -r | while read -r folder; do rmdir "$folder" 2>/dev/null || :; done
    sync
    if pid=$(pidof kuiwi); then
        kill "$pid"
        while [ -d "/proc/$pid" ]; do sleep 1; done
    fi
    rm -rf $new $old'
echo "done"
