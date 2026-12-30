#!/bin/sh
# Prints what CHANGELOG.md says about a version, one change on each line. Fails if that is nothing.
set -eu
cd "$(dirname "$0")/../.."
awk -v version="$1" '
    /^## / { on = ($2 == version); next }
    on && /^ +[^ ]/ { print "CHANGELOG.md has a line that goes on, which would be cut off: " $0 > "/dev/stderr"; bad = 1; exit }
    on && /^- / { sub(/^- /, ""); gsub(/[*`]/, ""); print; found = 1 }
    END { exit bad ? 2 : !found }
' CHANGELOG.md || { [ $? = 2 ] || echo "CHANGELOG.md says nothing about $1" >&2; exit 1; }
