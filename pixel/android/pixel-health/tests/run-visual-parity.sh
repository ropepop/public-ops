#!/usr/bin/env bash
set -euo pipefail
CRATE_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROJECT_ROOT="$(cd "${CRATE_ROOT}/.." && pwd)"
GENERATED="${PROJECT_ROOT}/app/build/visual-current-checks"
mkdir -p "${GENERATED}"
cat > "${GENERATED}/parity.gradle" <<'GRADLE'
gradle.projectsEvaluated {}
GRADLE
cd "${PROJECT_ROOT}"
if [[ -z "${JAVA_HOME:-}" && "$(uname -s)" == Darwin ]]; then export JAVA_HOME="$(/usr/libexec/java_home -v 17)"; fi
source "${CRATE_ROOT}/tests/parity-tail.sh"
pixel_parity_finish "${GENERATED}/parity.gradle" :app:testDebugUnitTest --tests '*TicketNoticeVisualTest' --tests '*TicketIdleRefreshTest' --tests '*TicketControlCodeVisualClassifierTest' --tests '*TicketControlCodeSubmitVisualProofTest' --console=plain
