#!/usr/bin/env bash
set -uo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
package_dir="${script_dir}/../reporter"
# Keep the established command and source-fresh build, using the existing Go owner.
# Parent make flags must not add directory notices to the clock output.
if ! make --no-print-directory -s -C "${script_dir}/../../../tools/example.invalid/go" build-deployment-reporter; then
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
