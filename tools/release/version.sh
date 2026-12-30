#!/bin/sh
# Says which version this is, for people: "1.3.0", or "1.3.0 (build 47)" for one between releases, counted from the last one.
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
since=$(git describe --tags --match 'v*' --long 2>/dev/null | sed 's/.*-\([0-9]*\)-g[0-9a-f]*$/\1/')
if [ -z "$since" ] || [ "$since" = 0 ]; then echo "$version"; else echo "$version (build $since)"; fi
