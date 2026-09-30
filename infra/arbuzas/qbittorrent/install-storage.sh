#!/usr/bin/env bash
set -euo pipefail
release_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
action="${1:-check}"
if (( $# > 0 )); then shift; fi
exec /usr/local/libexec/arbuzas-qbittorrent-storage "${action}" --release-dir "${release_dir}" "$@"
