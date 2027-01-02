#!/usr/bin/env python3
"""Uses a reader over SSH as if it were in your hands. SSH is in Kuiwi's settings under Developer.

  tools/drive.py kuiwi-kindle menu "press:All Settings" press:Extras shot=extras.png
  tools/drive.py root@192.168.0.123 state
  tools/drive.py kuiwi-kindle awake:60          stays awake for an hour

Steps: press:WORDS taps what says that. read lists everything that can be read, and where. shot=FILE.png keeps a picture. leave
and close are the arrow and the cross at the top, menu the quick panel. state, sleep, wake, awake:MINUTES (0 ends it), wait:MS, and
those of crates/kuiwi/src/steps.rs, such as tap:X,Y and type:WORDS. SSH_OPTS adds options for ssh.
"""

import os
import shlex
import struct
import subprocess
import sys
import zlib

FIND = "for k in /mnt/us/kuiwi /mnt/onboard/.adds/kuiwi; do [ -x $k/kuiwi ] && exec $k/kuiwi --drive {}; done; echo 'there is no Kuiwi' >&2; exit 1"


def ask(host, steps):
    command = FIND.format(" ".join(shlex.quote(step) for step in steps))
    ssh = ["ssh", "-o", "LogLevel=ERROR", *shlex.split(os.environ.get("SSH_OPTS", "")), host, command]
    done = subprocess.run(ssh, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
    if done.returncode:
        sys.exit(done.returncode)
    return done.stdout


def png(pgm):
    _, size, _, pixels = pgm.split(b"\n", 3)
    width, height = map(int, size.split())
    rows = b"".join(b"\0" + pixels[y * width:(y + 1) * width] for y in range(height))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    host, waiting = sys.argv[1], []
    for step in sys.argv[2:]:
        if step.startswith("shot="):
            # Alone, as a picture is all that comes back.
            sys.stdout.buffer.write(ask(host, waiting) if waiting else b"")
            waiting = []
            with open(step[5:], "wb") as file:
                file.write(png(ask(host, ["shot"])))
        else:
            waiting.append(step)
    if waiting:
        sys.stdout.buffer.write(ask(host, waiting))


main()
