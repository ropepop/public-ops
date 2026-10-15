#!/usr/bin/env bash
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
"${REPO_ROOT}/tools/example.invalid/host-mirror.sh" --help >/dev/null
python3 "${REPO_ROOT}/tools/example.invalid/rust/tests/host_mirror_journeys.py"
