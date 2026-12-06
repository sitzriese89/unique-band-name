#!/bin/sh
# Entrypoint of the Docker image: runs the command (the server) as the unprivileged `app` user.
#
# A Fly.io volume is mounted at /data owned by root, so while still root this hands the
# database directory to `app` first. Started as another user (`docker run --user`), it just
# runs the command.
set -eu

if [ "$(id -u)" = 0 ]; then
    data_dir=$(dirname "${DATABASE_PATH:-/data/cache.sqlite}")
    mkdir -p "$data_dir"
    if [ "$(stat -c %U "$data_dir")" != app ]; then
        chown -R app:app "$data_dir"
    fi
    exec setpriv --reuid=app --regid=app --init-groups -- "$@"
fi

exec "$@"
