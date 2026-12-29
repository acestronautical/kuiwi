#!/bin/sh
# Prints what CHANGELOG.md says about a version, one change on each line. Fails if that is nothing.
set -eu
cd "$(dirname "$0")/../.."
awk -v version="$1" '
    /^## / { on = ($2 == version); next }
    on && /^- / { sub(/^- /, ""); gsub(/[*`]/, ""); print; found = 1 }
    END { exit !found }
' CHANGELOG.md || { echo "CHANGELOG.md says nothing about $1" >&2; exit 1; }
