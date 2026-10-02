#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
case "${1:-ticket-web}" in
  ticket-web) (cd workloads/ticket-remote/web-client && npm test && npm run build) ;;
  ticket) make -C workloads/ticket-remote test spacetime-build web-client-build ;;
  train) make -C workloads/train-bot test build ;;
  satiksme) make -C workloads/satiksme-bot test ;;
  *) echo 'Usage: bash tools/cloud/check.sh [ticket-web|ticket|train|satiksme]' >&2; exit 2 ;;
esac
echo 'Selected source checks passed. This does not prove other workloads, deployment, signed-in browser or phone behavior.'
