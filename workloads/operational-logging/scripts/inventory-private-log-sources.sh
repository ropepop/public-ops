#!/usr/bin/env bash
set -euo pipefail

# Authenticated schema-only inventory: list and describe, never table rows.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
package_dir="${SCRIPT_DIR}/../../../tools/example.invalid/go"
if ! make --silent --no-print-directory -C "${package_dir}" build-validator >&2; then
  printf 'private log-source inventory: native build unavailable\n' >&2
  exit 4
fi
exec "${package_dir}/bin/arbuzas-deployment-validate-native" private-log-inventory \
  "${SCRIPT_DIR}/private-log-source-classification.json" "$@"
