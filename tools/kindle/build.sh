#!/bin/bash
# Builds Kuiwi for Kindles and puts together the folder that goes on one: target/kindle/kuiwi. See tools/device.sh.
#
#   tools/kindle/build.sh [quick]
exec "$(dirname "$0")/../device.sh" kindle "$@"
