#!/usr/bin/env bash
set -euo pipefail
CRATE_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROJECT_ROOT="$(cd "${CRATE_ROOT}/.." && pwd)"
GENERATED="${PROJECT_ROOT}/app/build/checkpoint-current-checks"
mkdir -p "${GENERATED}"
# Keep the aggregate prepare-only contract; current tests need no source injection.
printf '%s\n' 'gradle.projectsEvaluated {}' > "${GENERATED}/parity.gradle"
cd "${PROJECT_ROOT}"
if [[ -z "${JAVA_HOME:-}" && "$(uname -s)" == Darwin ]]; then export JAVA_HOME="$(/usr/libexec/java_home -v 17)"; fi
source "${CRATE_ROOT}/tests/parity-tail.sh"
pixel_parity_finish "${GENERATED}/parity.gradle" :app:testDebugUnitTest --tests '*TicketActivationCheckpointTest' --tests '*TicketVisualTerminalOwnershipTest.navigationOnlyCannotChangeRegistrationNotDispatchedToUnknown' --tests '*TicketVisualTerminalOwnershipTest.checkpointDispatchAndExplicitUncertaintyNeverBecomeNoDispatch' --console=plain
