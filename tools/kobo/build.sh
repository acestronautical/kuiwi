#!/bin/bash
# Builds Kuiwi for Kobos and puts together the folder that goes on one: target/kobo/kuiwi. See tools/device.sh.
#
#   tools/kobo/build.sh [quick]
exec "$(dirname "$0")/../device.sh" kobo "$@"
