#!/bin/bash
# Puts the folder made by build.sh on a Kindle over SSH, and restarts Kuiwi if it is running. What Kuiwi has saved stays.
#
#   tools/kindle/deploy.sh root@192.168.15.244
#
# SSH_OPTS adds SSH options, for example a shared connection: SSH_OPTS="-S $HOME/.ssh/kindle.sock"
set -euo pipefail
cd "$(dirname "$0")/../../target/kindle"
# Kuiwi reads fonts and dictionaries straight from their files, and crashes if those are deleted while it runs. So the old
# ones are only moved away until it has closed. Unkindle starts it again.
# shellcheck disable=SC2086
COPYFILE_DISABLE=1 tar -cf - kuiwi | ssh ${SSH_OPTS:-} "$1" '
    set -e
    new=/mnt/us/.kuiwi-new old=/mnt/us/.kuiwi-old
    rm -rf $new $old
    mkdir $new $old
    tar -xf - -C $new
    mkdir -p /mnt/us/kuiwi/fonts /mnt/us/kuiwi/dictionaries
    for name in assets kuiwi kuiwi-web kuiwi-start LICENSE; do
        [ ! -e /mnt/us/kuiwi/$name ] || mv /mnt/us/kuiwi/$name $old/
        mv $new/kuiwi/$name /mnt/us/kuiwi/
    done
    sync
    if pid=$(pidof kuiwi); then
        kill "$pid"
        while [ -d "/proc/$pid" ]; do sleep 1; done
    fi
    rm -rf $new $old'
