#!/bin/bash
# Puts the folder made by build.sh on a Kindle over SSH, and restarts Kuiwi if it is running. What Kuiwi has saved stays.
#
#   tools/kindle/deploy.sh root@192.168.15.244
#
# SSH_OPTS adds SSH options, for example a shared connection: SSH_OPTS="-S $HOME/.ssh/kindle.sock"
set -euo pipefail
cd "$(dirname "$0")/../../target/kindle"
# A program that is running cannot be written to, so it is replaced.
# shellcheck disable=SC2086
COPYFILE_DISABLE=1 tar -cf - kuiwi | ssh ${SSH_OPTS:-} "$1" '
    set -e
    rm -rf /mnt/us/.kuiwi-new
    mkdir /mnt/us/.kuiwi-new
    tar -xf - -C /mnt/us/.kuiwi-new
    mkdir -p /mnt/us/kuiwi/fonts /mnt/us/kuiwi/dictionaries
    cd /mnt/us/.kuiwi-new/kuiwi
    rm -rf /mnt/us/kuiwi/assets
    mv assets /mnt/us/kuiwi/
    for file in kuiwi kuiwi-start LICENSE; do mv -f "$file" /mnt/us/kuiwi/; done
    rm -rf /mnt/us/.kuiwi-new
    sync
    pid=$(pidof kuiwi) && kill "$pid" || true'
