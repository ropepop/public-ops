#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
DEPLOY_SCRIPT="${REPO_ROOT}/tools/deploy_orchestrator_apk.sh"
TEST_ROOT="$(mktemp -d)"
trap 'rm -rf "${TEST_ROOT}"' EXIT

pixel_transport_root_exec() {
  if [[ "${FAIL_INSTALL:-0}" == 1 && "$1" == mv && "$2" == "$staged" ]]; then return 1; fi
  "$@"
}
sed -n '/^activate_manifest_with_previous() {/,/^}/p' "$DEPLOY_SCRIPT" > "$TEST_ROOT/activate.sh"
source "$TEST_ROOT/activate.sh"
active="$TEST_ROOT/manifest"
staged="$TEST_ROOT/staged"
previous="$TEST_ROOT/previous"
previous_tmp="$TEST_ROOT/previous.tmp"

activate() {
  printf '%s\n' "$1" > "$staged"
  activate_manifest_with_previous "$active" "$staged" "$previous" "$previous_tmp"
}
assert_pair() {
  [[ "$(cat "$active")" == "$1" && "$(cat "$previous")" == "$2" ]] ||
    { echo "Incorrect active or rollback generation" >&2; exit 1; }
}

activate first
[[ ! -e "$previous" ]]
activate first
[[ ! -e "$previous" ]]
activate second
assert_pair second first
activate second
assert_pair second first
if FAIL_INSTALL=1 activate third; then
  echo "Faulted manifest install unexpectedly succeeded" >&2
  exit 1
fi
assert_pair second first
[[ ! -e "$previous_tmp" && ! -e "$staged" ]]
echo "PASS: manifest activation preserves the rollback generation on failure"
