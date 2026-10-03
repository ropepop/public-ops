#!/usr/bin/env bash
set -euo pipefail

# Authenticated schema-only inventory: list and describe, never table rows.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
package_dir="${SCRIPT_DIR}/../../../tools/example.invalid/rust"
if ! cargo build --quiet --locked --release --manifest-path "${package_dir}/Cargo.toml" \
  --target-dir "${package_dir}/target" --bin arbuzas-deployment-validate -j1; then
  printf 'private log-source inventory: native build unavailable\n' >&2
  exit 4
fi
exec "${package_dir}/target/release/arbuzas-deployment-validate" private-log-inventory \
  "${SCRIPT_DIR}/private-log-source-classification.json" "$@"
