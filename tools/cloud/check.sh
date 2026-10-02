#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
case "${1:-jvm}" in
  jvm) (cd orchestrator/android-orchestrator && ./gradlew :core-config:test :health:test :root-exec:test :runtime-installer:test :supervisor:test) ;;
  apk) bash orchestrator/scripts/android/build_orchestrator_apk.sh --profile standard ;;
  *) echo 'Usage: bash tools/cloud/check.sh [jvm|apk]' >&2; exit 2 ;;
esac
echo 'Selected build checks passed. Installed release, mirror/config, Ticket browser journey and physical phone behavior remain separate.'
