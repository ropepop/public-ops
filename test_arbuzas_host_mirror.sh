#!/usr/bin/env bash
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
"${REPO_ROOT}/tools/arbuzas/host-mirror.sh" --help >/dev/null
cargo build --quiet --locked --manifest-path "${REPO_ROOT}/tools/arbuzas/rust/Cargo.toml" \
  --target-dir "${REPO_ROOT}/tools/arbuzas/rust/target" --bin arbuzas-host-mirror -j1
python3 "${REPO_ROOT}/tools/arbuzas/rust/tests/host_mirror_journeys.py"
