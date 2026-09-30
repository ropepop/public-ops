#!/usr/bin/env bash
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
package_dir="${script_dir}/../reporter"
# The established command remains available from a source checkout. Cargo's
# dependency checks prevent a previously built reporter from hiding source edits.
if ! cargo build --quiet --locked --release --manifest-path "${package_dir}/Cargo.toml" \
  --target-dir "${package_dir}/target" -j1; then
  for argument in "$@"; do
    if [[ "${argument}" == --strict ]]; then
      printf 'operational deployment reporter: native build unavailable\n' >&2
      exit 1
    fi
  done
  printf 'operational deployment reporter (best effort): native build unavailable\n' >&2
  exit 0
fi
exec "${package_dir}/target/release/operational-deployment-report" "$@"
