#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$ROOT_DIR/rust/target"
metadata="$(mktemp "$ROOT_DIR/rust/target/.metadata.XXXXXX")"
trap 'rm -f "$metadata"' EXIT
rustc "$ROOT_DIR/rust/build.rs" -o "$metadata"
exec "$metadata" --metadata-wrapper "$ROOT_DIR" "$0" "$@"
