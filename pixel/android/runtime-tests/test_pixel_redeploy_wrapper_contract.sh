#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
WORKSPACE_ROOT="${REPO_ROOT}"
TMP_ROOT="$(mktemp -d)"
trap 'rm -rf "${TMP_ROOT}"' EXIT
BIN_DIR="${TMP_ROOT}/bin"
FIXTURE="${TMP_ROOT}/fixture"
mkdir -p "${BIN_DIR}" "${FIXTURE}/tools"
for program in dirname date; do
  ln -s "$(command -v "${program}")" "${BIN_DIR}/${program}"
done
cp "${REPO_ROOT}/tools/redeploy.sh" "${REPO_ROOT}/tools/deploy_orchestrator_apk.sh" "${FIXTURE}/tools/"
cat > "${FIXTURE}/tools/transport.sh" <<'TRANSPORT'
pixel_transport_require_device() { : > "${TEST_DEVICE_CONTACT}"; return 1; }
TRANSPORT
for entry in redeploy.sh deploy_orchestrator_apk.sh; do
  if [[ "${entry}" == redeploy.sh ]]; then
    args=(--scope train_bot)
  else
    args=(--action redeploy_component --component train_bot)
  fi
  status=0
  env -i PATH="${BIN_DIR}" HOME="${TMP_ROOT}" TEST_DEVICE_CONTACT="${TMP_ROOT}/contacted" \
    /bin/bash "${FIXTURE}/tools/${entry}" "${args[@]}" >"${TMP_ROOT}/admission.log" 2>&1 || status=$?
  [[ "${status}" == 2 ]] && rg -q 'retired' "${TMP_ROOT}/admission.log" &&
    [[ ! -e "${FIXTURE}/output" && ! -e "${TMP_ROOT}/contacted" ]] || {
      cat "${TMP_ROOT}/admission.log" >&2
      exit 1
    }
done

sed -n '/^dispatch_orchestrator_action() {/,/^}/p' "${REPO_ROOT}/tools/deploy_orchestrator_apk.sh" > "${TMP_ROOT}/dispatch-current-function.sh"
cat > "${BIN_DIR}/am" <<'EOF_AM'
#!/usr/bin/env bash
set -eu
while (( $# > 2 )); do shift; done
[[ "$1" == pixel_run_id && "$2" == "$PIXEL_RUN_ID" ]]
printf checked > "$FAKE_AM_RECEIPT"
printf 'Starting service: owned witness\n'
EOF_AM
chmod +x "${BIN_DIR}/am"
owned="${TMP_ROOT}/dispatch-current"
mkdir -p "${owned}"
id="scope; printf owned > '${owned}/extra-effect'; # quote' dollar\$(printf ignored)"
env PATH="${BIN_DIR}:${PATH}" FAKE_AM_RECEIPT="${owned}/receipt" \
    PIXEL_RUN_ID="${id}" PIXEL_TRANSPORT_CONTROL_DIR="${owned}/control" \
    PIXEL_SSH_KNOWN_HOSTS_FILE="${owned}/known/hosts" TMPDIR="${owned}" \
    bash -c '
set -euo pipefail
source "$1"
source "$2"
pixel_transport_root_shell() { /bin/sh -c "$1"; }
fast_ticket_redeploy_enabled() { return 1; }
ACTION=health COMPONENT= ENABLE_TICKET_SERVICE=0 DRY_RUN=0
SUPERVISOR=lv.jolkins.pixelorchestrator/.app.SupervisorService
dispatch_orchestrator_action
' -- "${WORKSPACE_ROOT}/tools/transport.sh" "${TMP_ROOT}/dispatch-current-function.sh" >"${owned}/command.log" 2>&1
[[ ! -e "${owned}/extra-effect" ]] || { echo "FAIL: current run-ID dispatch still executed an extra command" >&2; exit 1; }
[[ "$(cat "${owned}/receipt")" == checked ]]
echo "PASS: Android dispatch preserves the literal run-ID argument without extra effects"
