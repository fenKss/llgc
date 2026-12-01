#!/bin/sh
set -eu

if [ "$(id -u)" = "0" ]; then
    uid=$(stat -c '%u' /app)
    gid=$(stat -c '%g' /app)
    if [ "$uid" = "0" ]; then
        exec "$@"
    fi
    mkdir -p /cargo /app/target /app/.local/share /app/.cache
    chown -R "$uid:$gid" /cargo /app/target /app/.local /app/.cache
    exec gosu "$uid:$gid" "$@"
fi

exec "$@"
