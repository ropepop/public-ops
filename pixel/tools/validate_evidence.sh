#!/usr/bin/env bash
set -euo pipefail
PIXEL_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
EVIDENCE_ROOT="${PIXEL_EVIDENCE_ROOT:-${PIXEL_ROOT}/.artifacts/evidence}"
if [[ ! -d "${EVIDENCE_ROOT}" ]]; then
  echo 'No current Pixel evidence directory exists'
  exit 0
fi
while IFS= read -r -d '' file; do
  jq -e . "${file}" >/dev/null
 done < <(find "${EVIDENCE_ROOT}" -type f -name '*.json' -print0)
echo 'Pixel evidence JSON is valid'
