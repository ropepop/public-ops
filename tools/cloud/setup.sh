#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
profile="${1:-ticket-web}"
require_tool() { command -v "$1" >/dev/null || { echo "Missing prerequisite: $1" >&2; exit 1; }; }
npm_prepare() { (cd "$1" && npm ci --ignore-scripts --no-audit --no-fund); }
cargo_prepare() { cargo fetch --locked --manifest-path "$1/Cargo.toml"; }
for tool in git python3; do require_tool "$tool"; done
case "$profile" in
  ticket-web) require_tool node; require_tool npm; npm_prepare workloads/ticket-remote/web-client ;;
  ticket|train|satiksme)
    for tool in node npm cargo rustc make; do require_tool "$tool"; done
    case "$profile" in
      ticket) workload=ticket-remote ;;
      train) workload=train-bot ;;
      satiksme) workload=satiksme-bot; require_tool go ;;
    esac
    npm_prepare "workloads/$workload/web-client"
    npm_prepare "workloads/$workload/spacetimedb"
    cargo_prepare "workloads/$workload/rust"
    if [[ "$profile" == ticket ]]; then
      cargo_prepare workloads/ticket-remote/spacetimedb
      cargo_prepare workloads/ticket-remote/spacetime-sidecar
    else
      cargo_prepare "workloads/$workload/spacetimedb-rust"
    fi
    ;;
  *) echo 'Usage: bash tools/cloud/setup.sh [ticket-web|ticket|train|satiksme]' >&2; exit 2 ;;
esac
echo "Dependencies prepared for $profile only. Other workloads follow their own guidance; no source sync, mirror or deployment performed."
