#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cargo build --quiet --locked --release --manifest-path "${script_dir}/rust/Cargo.toml" \
  --target-dir "${script_dir}/rust/target" -j1 --bin arbuzas-local-release-gc
exec "${script_dir}/rust/target/release/arbuzas-local-release-gc" "$@"
