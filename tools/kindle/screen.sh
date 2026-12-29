#!/bin/bash
# Takes a picture of what is on a Kindle's screen, over SSH.
#
#   tools/kindle/screen.sh root@192.168.0.128 picture.png
#
# Needs Python with Pillow on this computer. PYTHON can say which one.
set -euo pipefail
raw=$(mktemp)
trap 'rm -f "$raw"' EXIT
# shellcheck disable=SC2086
about=$(ssh -o LogLevel=ERROR ${SSH_OPTS:-} "$1" 'cat /sys/class/graphics/fb0/stride; cat /sys/class/graphics/fb0/modes; gzip -1 </dev/fb0 >/tmp/screen.gz')
# shellcheck disable=SC2086
ssh -o LogLevel=ERROR ${SSH_OPTS:-} "$1" 'cat /tmp/screen.gz; rm /tmp/screen.gz' | gunzip -c >"$raw"
"${PYTHON:-python3}" - "$raw" "$2" $about <<'E'
import re, sys
from PIL import Image
raw, out, stride, mode = sys.argv[1:5]
wide, high = map(int, re.search(r"(\d+)x(\d+)", mode).groups())
data = open(raw, "rb").read()
Image.frombytes("L", (int(stride), high), data[: int(stride) * high]).crop((0, 0, wide, high)).save(out)
E
