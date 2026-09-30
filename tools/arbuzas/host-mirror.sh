#!/usr/bin/env bash
set -euo pipefail
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cargo build --quiet --locked --release --manifest-path "${script_dir}/rust/Cargo.toml" \
  --target-dir "${script_dir}/rust/target" --bin arbuzas-host-mirror -j1
exec "${script_dir}/rust/target/release/arbuzas-host-mirror" "$@"
