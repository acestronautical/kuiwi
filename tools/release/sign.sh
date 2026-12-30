#!/bin/bash
# Signs the draft that GitHub has made of a version, once it is sure where that came from. Publishing it comes after.
#
#   tools/release/sign.sh 1.3.0
#
# The key comes from the macOS Keychain, which asks each time, as everything that Kuiwi is built with runs on this computer too.
# Put it there once with tools/release/keep-key.sh. KUIWI_KEY can name a file instead, such as the spare one on a USB stick.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$1 repo=acestronautical/kuiwi
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
files=(kuiwi-kindle.zip kuiwi-kobo.zip)

commit=$(git rev-parse "v$version^{commit}")
git merge-base --is-ancestor "$commit" origin/main || { echo "v$version is not on main" >&2; exit 1; }
for file in "${files[@]}"; do gh release download "v$version" --repo "$repo" --pattern "$file" --dir "$work"; done
# Only what GitHub built from this very commit, with the workflow for releases.
for file in "${files[@]}"; do
    gh attestation verify "$work/$file" --repo "$repo" --signer-workflow "$repo/.github/workflows/release.yml" \
        --source-ref "refs/tags/v$version" --source-digest "$commit" --deny-self-hosted-runners
done
tools/release/notes.sh "$version" >"$work/notes"

# Built before the key is asked for.
cargo build --locked --quiet -p kuiwi --example release
sign() { target/debug/examples/release sign "$1" "$version" "$work/notes" "${files[@]/#/$work/}"; }
if [ -n "${KUIWI_KEY:-}" ]; then
    sign "$KUIWI_KEY"
else
    security find-generic-password -s kuiwi-release-key -w | sign -
fi
gh release upload "v$version" "$work"/update*.json "$work"/update*.json.sig --repo "$repo" --clobber
echo "Look at it once more, then: gh release edit v$version --repo $repo --draft=false --latest"
