#!/usr/bin/env bash
set -euo pipefail
rust="$(cd "$(dirname "${BASH_SOURCE[0]}")/../rust" && pwd)"
cargo build --locked --manifest-path "$rust/Cargo.toml" --target-dir "$rust/target" --bin ticket-remote -j1
export TICKET_REPORT_PROGRAM="$0"
exec "$rust/target/debug/ticket-remote" activation-report "$@"
