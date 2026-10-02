#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
case "${1:-quick}" in quick|full) profile="${1:-quick}" ;; *) echo 'Usage: bash tools/cloud/check.sh [quick|full]' >&2; exit 2 ;; esac
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
if [[ -d workloads/ticket-remote ]]; then
  (cd workloads/ticket-remote/web-client && npm test && npm run build)
  if [[ "$profile" == full ]]; then
    make -C workloads/ticket-remote test
    make -C workloads/satiksme-bot test
    make -C workloads/train-bot test
  fi
else
  if [[ "$profile" == full ]]; then
    bash orchestrator/scripts/android/build_orchestrator_apk.sh --profile standard
  else
    (cd orchestrator/android-orchestrator && ./gradlew :core-config:test :health:test :root-exec:test :runtime-installer:test :supervisor:test)
  fi
fi
echo 'Build/test profile passed. Phone, production and signed-in browser behavior remain unverified.'
