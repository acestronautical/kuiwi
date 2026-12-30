#!/bin/bash
# Puts the key that signs releases in the macOS Keychain, which then asks before anything may read it.
#
#   tools/release/keep-key.sh ~/.config/kuiwi/release-key
set -euo pipefail
[ -s "$1" ]
# Not as an argument, which other programs could see. Without trusted programs (-T ""), each use has to be allowed.
printf 'add-generic-password -U -a kuiwi -s kuiwi-release-key -l "Kuiwi release key" -T "" -w %s\n' "$(xxd -p "$1" | tr -d '\n')" | security -i
echo "It is in the Keychain. Once it has signed something, delete the file, and keep the copy somewhere else."
