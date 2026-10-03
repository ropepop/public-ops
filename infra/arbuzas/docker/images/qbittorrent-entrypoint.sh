#!/bin/sh
set -eu
/usr/local/bin/arbuzas-qbittorrent-runtime entrypoint-guard
exec /init "$@"
