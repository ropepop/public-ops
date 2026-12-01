#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PIXEL_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
WORKSPACE_ROOT="${PIXEL_ROOT}"
# shellcheck source=../../../tools/transport.sh
source "${WORKSPACE_ROOT}/tools/transport.sh"

BUILD_SCRIPT="${PIXEL_ROOT}/tools/build_orchestrator_apk.sh"
DEPLOY_SCRIPT="${PIXEL_ROOT}/tools/deploy_orchestrator_apk.sh"
PACKAGE_RUNTIME_SCRIPT="${PIXEL_ROOT}/tools/package_runtime_bundle.sh"
RUNTIME_FRESHNESS_SCRIPT="${PIXEL_ROOT}/tools/runtime_asset_freshness.sh"
HOST_MIRROR_SCRIPT="${PIXEL_ROOT}/../tools/example.invalid/host-mirror.sh"
HOST_MIRROR_ROOT="${PIXEL_HOST_MIRROR_ROOT:-${PIXEL_ROOT}/.artifacts/host-mirror}"


DEFAULT_CONFIG_FILE="${PIXEL_ROOT}/runtime/config/orchestrator-config-v1.production.json"

ORCHESTRATOR_CONFIG_FILE="${ORCHESTRATOR_CONFIG_FILE:-${DEFAULT_CONFIG_FILE}}"
SSH_PUBLIC_KEY_FILE="${SSH_PUBLIC_KEY_FILE:-}"
SSH_PASSWORD_HASH_FILE="${SSH_PASSWORD_HASH_FILE:-}"
VPN_AUTH_KEY_FILE="${VPN_AUTH_KEY_FILE:-}"

ADB_SERIAL=""
SCOPE="orchestrator"
SCOPE_EXPLICIT=0
MODE="auto"
PROFILE="${PIXEL_REDEPLOY_PROFILE:-standard}"
SKIP_BUILD=0
MIRROR_ACTION=""

PIXEL_RUN_ID="${PIXEL_RUN_ID:-$(date -u +%Y%m%dT%H%M%SZ)-$RANDOM}"
export PIXEL_TRANSPORT ADB_SERIAL PIXEL_SSH_HOST PIXEL_SSH_PORT PIXEL_RUN_ID
REPORT_DIR="${WORKSPACE_ROOT}/output/pixel/redeploy/${PIXEL_RUN_ID}"
REPORT_LOG="${REPORT_DIR}/redeploy.log"
SUMMARY_JSON="${REPORT_DIR}/summary.json"
PLAN_TEXT="${REPORT_DIR}/plan.txt"
TIMINGS_TSV="${REPORT_DIR}/phase-timings.tsv"
TICKET_FRESHNESS_PRE_REPORT="${REPORT_DIR}/ticket-freshness.pre.txt"
TICKET_FRESHNESS_POST_REPORT="${REPORT_DIR}/ticket-freshness.post.txt"

RUNTIME_BUNDLE_DIR=""
RUNTIME_MANIFEST_PATH=""
LAST_DEPLOY_RESULT_SOURCE="none"
DEPLOY_OPERATION_SEQUENCE=0

BOOTSTRAP_NEEDED=0
REPAIR_ACTION="none"
RUN_STATUS="failed"
PREFLIGHT_TICKET_FRESHNESS="unknown"
FINAL_TICKET_FRESHNESS="unknown"
FINAL_TICKET_FRESHNESS_REPORT=""
APK_INSTALL_PENDING=0
SELECTED_APK=""
SELECTED_APK_DIR=""
SELECTED_APK_ORIGINAL=""
SELECTED_APK_HASH=""
REDEPLOY_STARTED_MS=""
TOTAL_TIMING_MS=0

declare -a ACTIONS_EXECUTED=()
declare -a VALIDATION_RESULTS=()
declare -a PHASE_TIMINGS=()

usage() {
  cat <<USAGE
Usage: $(basename "$0") [options]

Options:
  --device SERIAL             adb serial to target
  --transport MODE            transport to use (adb|ssh|auto)
  --ssh-host IP               Tailscale or SSH host/IP
  --ssh-port PORT             SSH port (default: 2222)
  --scope orchestrator|ticket_screen|full|platform
                              Ticket/access deployment scope (default: orchestrator);
                              full and platform are aliases for orchestrator
  --profile fast|standard|full
                              fast defaults to orchestrator-only scope and reuses unchanged work;
                              standard preserves the current default; full keeps all strict checks
  --mode auto|force-bootstrap|force-refresh|validate-only
                              deployment mode (default: auto)
  --skip-build                skip orchestrator APK build
  --apk PATH                  use this APK for install, or as the validate-only asset oracle
  mirror-pull                 pull Pixel deployment variables and secrets into the local plaintext mirror
  mirror-audit                compare the local Pixel mirror with the device and report drift
  mirror-push                 push local Pixel mirror changes when the device has not drifted
  deploy-config               push local mirror changes and restart/resync only affected components
  -h, --help                  show help
USAGE
}

log() {
  printf '[%s] %s\n' "$(date '+%Y-%m-%dT%H:%M:%S%z')" "$*"
}

now_ms() {
  if command -v python3 >/dev/null 2>&1; then
    python3 -c 'import time; print(time.monotonic_ns() // 1000000)'
  elif [[ -n "${EPOCHREALTIME:-}" ]]; then
    awk -v value="${EPOCHREALTIME}" 'BEGIN { printf "%.0f\n", value * 1000 }'
  else
    printf '%s\n' "$(( $(date +%s) * 1000 ))"
  fi
}

record_phase_timing() {
  local name="$1"
  local started_ms="$2"
  local finished_ms=""
  local duration_ms=""
  finished_ms="$(now_ms)"
  duration_ms=$((finished_ms - started_ms))
  PHASE_TIMINGS+=("${name}=${duration_ms}")
  log "Phase timing: ${name}=${duration_ms}ms"
}

run_phase() {
  local name="$1"
  local started_ms=""
  local rc=0
  shift
  started_ms="$(now_ms)"
  set +e
  "$@"
  rc=$?
  set -e
  record_phase_timing "${name}" "${started_ms}"
  return "${rc}"
}

record_action() {
  ACTIONS_EXECUTED+=("$1")
}

record_validation() {
  VALIDATION_RESULTS+=("$1=$2")
}

require_cmd() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "Missing required command: $1" >&2
    exit 1
  }
}

sha256_file() {
  local path="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "${path}" | awk '{print $1}'
  else
    shasum -a 256 "${path}" | awk '{print $1}'
  fi
}

stat_mode_octal() {
  local path="$1"
  if stat -f '%Lp' "${path}" >/dev/null 2>&1; then
    stat -f '%Lp' "${path}"
  else
    stat -c '%a' "${path}"
  fi
}

pixel_mirror_pull_remote_tree() (
  local destination="$1"
  local local_tar=""
  if [[ "${PIXEL_TRANSPORT_RESOLVED}" == "ssh" && -n "${PIXEL_DEVICE_SSH_PASSWORD:-}" ]]; then
    echo "Pixel mirror collection requires key-based SSH or ADB for binary-safe transfer" >&2
    return 1
  fi
  umask 077
  local_tar="$(mktemp "${TMPDIR:-/tmp}/pixel-host-mirror.XXXXXX")"
  trap 'rm -f "${local_tar}"' EXIT
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 143' TERM
  mkdir -p "${destination}"
  pixel_transport_root_shell "
    set -eu
    umask 077
    tmpdir=\$(mktemp -d /data/local/tmp/pixel-host-mirror.XXXXXX)
    trap 'rm -rf \"\${tmpdir}\"' EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 143' TERM
    list_file=\"\${tmpdir}/files\"
    if [ -d /data/local/pixel-stack/conf ]; then
      cd /
      find data/local/pixel-stack/conf \\
        \\( -path data/local/pixel-stack/conf/runtime/artifacts -o -path 'data/local/pixel-stack/conf/runtime/components/*/artifacts' \\) -prune \\
        -o -type f -print > \"\${list_file}\"
      tar -cf - -T \"\${list_file}\"
    else
      tar -cf - -C \"\${tmpdir}\" .
    fi
  " > "${local_tar}"
  tar -C "${destination}" -xf "${local_tar}"
  rm -rf "${destination}/data/local/pixel-stack/conf/runtime/artifacts"
  find "${destination}/data/local/pixel-stack/conf/runtime/components" -path '*/artifacts' -type d -prune -exec rm -rf {} + 2>/dev/null || true
)

pixel_mirror_run_helper() (
  local mirror_action="$1"
  local changed_paths_file="${2:-}"
  local tmpdir=""
  tmpdir="$(mktemp -d)"
  trap 'rm -rf "${tmpdir}"' EXIT
  pixel_mirror_pull_remote_tree "${tmpdir}/remote"
  case "${mirror_action}" in
    pull|audit)
      "${HOST_MIRROR_SCRIPT}" "${mirror_action}" --profile pixel --remote-root "${tmpdir}/remote" --mirror-root "${HOST_MIRROR_ROOT}"
      ;;
    push)
      "${HOST_MIRROR_SCRIPT}" push --profile pixel --remote-root "${tmpdir}/remote" --mirror-root "${HOST_MIRROR_ROOT}" --changed-paths-file "${changed_paths_file}"
      ;;
  esac
)

pixel_mirror_apply_changed_paths() {
  local changed_paths_file="$1"
  local rel=""
  local local_path=""
  local remote_path=""
  local mode=""
  while IFS= read -r rel; do
    [[ -n "${rel}" ]] || continue
    local_path="${HOST_MIRROR_ROOT}/${rel}"
    remote_path="/${rel}"
    if [[ -f "${local_path}" ]]; then
      pixel_transport_push "${local_path}" "${remote_path}" >/dev/null
      mode="$(stat_mode_octal "${local_path}")"
      pixel_transport_root_exec chmod "${mode}" "${remote_path}" >/dev/null 2>&1 || true
    else
      pixel_transport_root_exec rm -f "${remote_path}" >/dev/null 2>&1 || true
    fi
  done < "${changed_paths_file}"
}

pixel_mirror_affected_actions() {
  local changed_paths_file="$1"
  local rel=""
  local -a actions=()
  local seen_ticket=0 seen_ssh=0 seen_vpn=0
  while IFS= read -r rel; do
    case "${rel}" in
      data/local/pixel-stack/conf/apps/ticket-screen.env|data/local/pixel-stack/conf/apps/operational-logging.env|data/local/pixel-stack/conf/apps/operational-logging-token|data/local/pixel-stack/conf/apps/pixel-orchestrator-observability.env|data/local/pixel-stack/conf/apps/pixel-orchestrator-observability-token) seen_ticket=1 ;;
      data/local/pixel-stack/conf/ssh/*) seen_ssh=1 ;;
      data/local/pixel-stack/conf/vpn/*) seen_vpn=1 ;;
    esac
  done < "${changed_paths_file}"
  (( seen_ticket == 1 )) && actions+=("restart_component ticket_screen")
  (( seen_ssh == 1 )) && actions+=("restart_component ssh")
  (( seen_vpn == 1 )) && actions+=("restart_component vpn")
  if (( ${#actions[@]} > 0 )); then
    printf '%s\n' "${actions[@]}"
  fi
}

pixel_mirror_deploy_config() (
  local changed_paths_file=""
  local action_line=""
  local action_name=""
  local component_name=""
  local -a deploy_args=()
  changed_paths_file="$(mktemp "${TMPDIR:-/tmp}/pixel-host-mirror-changed.XXXXXX")"
  trap 'rm -f "${changed_paths_file}"' EXIT
  pixel_mirror_run_helper push "${changed_paths_file}"
  pixel_mirror_apply_changed_paths "${changed_paths_file}"
  if [[ ! -s "${changed_paths_file}" ]]; then
    log "Deploy config: mirror is already in sync; no components need restart"
    return 0
  fi
  while IFS= read -r action_line; do
    [[ -n "${action_line}" ]] || continue
    action_name="${action_line%% *}"
    component_name="${action_line#* }"
    deploy_args=("${DEPLOY_SCRIPT}" --skip-build --action "${action_name}" --component "${component_name}")
    pixel_transport_append_cli_args deploy_args
    "${deploy_args[@]}"
  done < <(pixel_mirror_affected_actions "${changed_paths_file}")
)

ORIGINAL_ARGV=("$@")
while (( $# > 0 )); do
  if pixel_transport_parse_arg "$1" "${2:-}"; then
    shift "${PIXEL_TRANSPORT_PARSE_CONSUMED}"
    continue
  fi

  case "$1" in
    mirror-pull|mirror-audit|mirror-push|deploy-config)
      if [[ -n "${MIRROR_ACTION}" ]]; then
        echo "Only one mirror action is allowed" >&2
        exit 2
      fi
      MIRROR_ACTION="$1"
      ;;
    --scope)
      shift
      SCOPE="${1:-}"
      SCOPE_EXPLICIT=1
      ;;
    --profile)
      shift
      PROFILE="${1:-}"
      ;;
    --mode)
      shift
      MODE="${1:-}"
      ;;
    --rootfs-tarball)
      echo "DNS/rootfs deployment is retired on the phone; use the VPS" >&2
      exit 2
      ;;
    --skip-build)
      SKIP_BUILD=1
      ;;
    --apk)
      if (( $# < 2 )) || [[ -z "${2:-}" ]]; then
        echo "--apk requires a path" >&2
        exit 2
      fi
      shift
      SELECTED_APK="$1"
      ;;
    --destructive-e2e)
      echo "The retired whole-phone workload test is unavailable; use the Ticket-specific checks" >&2
      exit 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

case "${PROFILE}" in
  fast|standard|full) ;;
  *)
    echo "Unsupported --profile: ${PROFILE}" >&2
    exit 2
    ;;
esac

if [[ "${PROFILE}" == "fast" ]] && (( SCOPE_EXPLICIT == 0 )); then
  SCOPE="orchestrator"
fi

case "${SCOPE}" in
  full|platform) SCOPE="orchestrator" ;;
  orchestrator|ticket_screen) ;;
  dns|ddns|remote|train_bot|satiksme_bot|site_notifier|subscription_bot)
    echo "Phone scope ${SCOPE} is retired; only Ticket and ADB/SSH access belong on the phone; use the VPS" >&2
    exit 2 ;;
  *) echo "Unsupported --scope: ${SCOPE}" >&2; exit 2 ;;
esac
for retired_input in TRAIN_BOT_ENV_FILE SATIKSME_BOT_ENV_FILE SITE_NOTIFIER_ENV_FILE SUBSCRIPTION_BOT_ENV_FILE DDNS_TOKEN_FILE ADMIN_PASSWORD_FILE ACME_TOKEN_FILE IPINFO_LITE_TOKEN_FILE ROOTFS_TARBALL PIXEL_RUNTIME_ROOTFS_TARBALL PIXEL_RUNTIME_TRAIN_BOT_BUNDLE PIXEL_RUNTIME_SATIKSME_BOT_BUNDLE PIXEL_RUNTIME_SITE_NOTIFIER_BUNDLE PIXEL_RUNTIME_SUBSCRIPTION_BOT_BUNDLE; do
  if [[ -n "${!retired_input:-}" ]]; then
    echo "Phone input ${retired_input} is retired; use the VPS" >&2
    exit 2
  fi
done
admission_config="${ORCHESTRATOR_CONFIG_FILE}"
case "${MIRROR_ACTION}" in
  mirror-pull|mirror-audit) admission_config="" ;;
  mirror-push|deploy-config) admission_config="${HOST_MIRROR_ROOT}/data/local/pixel-stack/conf/orchestrator-config-v1.json" ;;
esac
if [[ -n "${admission_config}" ]]; then
  python3 "${PIXEL_ROOT}/tools/validate_phone_config.py" "${admission_config}" || exit 2
fi

for access_input in SSH_PUBLIC_KEY_FILE SSH_PASSWORD_HASH_FILE VPN_AUTH_KEY_FILE; do
  if [[ -n "${!access_input:-}" && ! -f "${!access_input}" ]]; then
    echo "Provisioning file not found: ${access_input}" >&2
    exit 2
  fi
done

if [[ -n "${SELECTED_APK}" ]]; then
  if [[ -n "${MIRROR_ACTION}" ]]; then
    echo "Selected APK is unused for this action" >&2
    exit 2
  fi
  if [[ -L "${SELECTED_APK}" || ! -f "${SELECTED_APK}" ]]; then
    echo "Selected APK must be a regular file: ${SELECTED_APK}" >&2
    exit 2
  fi
  case "${SELECTED_APK}" in
    *.json|*.JSON|*host-mirror*|*orchestrator-config*)
      echo "Selected APK path is a config or host-mirror input: ${SELECTED_APK}" >&2
      exit 2
      ;;
  esac
fi

if [[ -n "${MIRROR_ACTION}" ]]; then
  require_cmd python3
  require_cmd tar
  pixel_transport_require_device >/dev/null
  case "${MIRROR_ACTION}" in
    mirror-pull)
      pixel_mirror_run_helper pull
      ;;
    mirror-audit)
      pixel_mirror_run_helper audit
      ;;
    mirror-push)
      changed_paths_file="$(mktemp "${TMPDIR:-/tmp}/pixel-host-mirror-changed.XXXXXX")"
      trap 'rm -f "${changed_paths_file}"' EXIT
      pixel_mirror_run_helper push "${changed_paths_file}"
      pixel_mirror_apply_changed_paths "${changed_paths_file}"
      ;;
    deploy-config)
      pixel_mirror_deploy_config
      ;;
  esac
  exit 0
fi

case "${MODE}" in
  auto|force-bootstrap|force-refresh|validate-only) ;;
  *)
    echo "Unsupported --mode: ${MODE}" >&2
    exit 2
    ;;
esac

if [[ -n "${SELECTED_APK}" ]]; then
  trap '[[ -z "${SELECTED_APK_DIR}" ]] || rm -rf "${SELECTED_APK_DIR}"' EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  SELECTED_APK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/pixel-selected-apk.XXXXXX")"
  chmod 0700 "${SELECTED_APK_DIR}"
  cp -- "${SELECTED_APK}" "${SELECTED_APK_DIR}/selected.apk"
  chmod 0600 "${SELECTED_APK_DIR}/selected.apk"
  SELECTED_APK_HASH="$(sha256_file "${SELECTED_APK_DIR}/selected.apk")"
  SELECTED_APK_ORIGINAL="$(cd "$(dirname -- "${SELECTED_APK}")" && pwd)/$(basename -- "${SELECTED_APK}")"
  if ! "${RUNTIME_FRESHNESS_SCRIPT}" --print-specs --apk "${SELECTED_APK_DIR}/selected.apk" >/dev/null; then
    echo "Selected APK runtime assets are unusable" >&2
    exit 1
  fi
fi

REDEPLOY_STARTED_MS="$(now_ms)"
if [[ "${PROFILE}" == "fast" ]]; then
  log "Skipping workspace cleanup in fast profile"
else
  run_phase workspace_cleanup bash "${WORKSPACE_ROOT}/tools/cleanup_workspace.sh"
fi
mkdir -p "${REPORT_DIR}"
exec > >(tee "${REPORT_LOG}") 2>&1

require_cmd python3
require_cmd curl
require_cmd bash

connect_started_ms="$(now_ms)"
pixel_transport_require_device >/dev/null
adb_cmd=(pixel_transport_adb_compat)
"${adb_cmd[@]}" get-state >/dev/null
record_phase_timing connect_device "${connect_started_ms}"

scope_is_ticket_screen_only() {
  [[ "${SCOPE}" == "ticket_screen" ]]
}

add_optional_arg() {
  local ref_name="$1"
  local flag="$2"
  local path="$3"
  [[ -n "${path}" && -f "${path}" ]] || return 0
  # macOS still ships bash 3.2, so build the target array without namerefs.
  eval "${ref_name}+=(\"\${flag}\" \"\${path}\")"
}

deploy_base_args() {
  local -a args=()
  pixel_transport_append_cli_args args
  if (( SKIP_BUILD == 1 || APK_INSTALL_PENDING == 0 )); then
    args+=(--skip-build)
  fi
  printf '%s\n' "${args[@]}"
}

runtime_freshness_args() {
  local args=()
  pixel_transport_append_cli_args args
  printf '%s\n' "${args[@]}"
}

selected_target_label() {
  if [[ "$(pixel_transport_selected)" == "adb" ]]; then
    printf '%s\n' "${ADB_SERIAL}"
  else
    printf '%s:%s\n' "${PIXEL_SSH_HOST}" "${PIXEL_SSH_PORT}"
  fi
}

run_deploy() {
  local -a cmd=("${DEPLOY_SCRIPT}")
  local line=""
  local capture_file=""
  local rc=0
  local action="unknown"
  local component=""
  local previous=""
  local phase_name=""
  local started_ms=""
  local operation_id=""
  local attach_install=0
  for line in "$@"; do
    if [[ "${previous}" == "--action" ]]; then
      action="${line}"
    elif [[ "${previous}" == "--component" ]]; then
      component="${line}"
    fi
    previous="${line}"
  done
  while IFS= read -r line; do
    [[ -n "${line}" ]] && cmd+=("${line}")
  done < <(runtime_freshness_args)
  cmd+=(--profile "${PROFILE}" --skip-build)
  if [[ "${MODE}" != "validate-only" && "${action}" != "health" && "${action}" != "health_component" ]]; then
    if [[ -n "${SELECTED_APK_DIR}" && "${APK_INSTALL_PENDING}" == 1 ]]; then
      local current_hash=""
      current_hash="$(sha256_file "${SELECTED_APK_DIR}/selected.apk")"
      [[ "${current_hash}" == "${SELECTED_APK_HASH}" ]] || {
        echo "Selected APK snapshot no longer matches its captured hash" >&2
        return 1
      }
      cmd+=(--apk "${SELECTED_APK_DIR}/selected.apk" --install-apk)
      attach_install=1
    elif (( SKIP_BUILD == 0 && APK_INSTALL_PENDING == 1 )); then
      cmd+=(--install-apk)
      attach_install=1
    fi
  fi
  cmd+=("$@")
  phase_name="deploy_${action}${component:+_${component}}"
  DEPLOY_OPERATION_SEQUENCE=$((DEPLOY_OPERATION_SEQUENCE + 1))
  operation_id="${PIXEL_RUN_ID}-${DEPLOY_OPERATION_SEQUENCE}-${action}${component:+-${component}}"
  operation_id="$(printf '%s' "${operation_id}" | tr -c 'A-Za-z0-9._-' '-')"
  log "Running orchestrator deploy: ${cmd[*]}"
  capture_file="$(mktemp "${REPORT_DIR}/run-deploy.XXXXXX")"
  started_ms="$(now_ms)"
  set +e
  env PIXEL_RUN_ID="${operation_id}" "${cmd[@]}" 2>&1 | tee "${capture_file}"
  rc=${PIPESTATUS[0]}
  set -e
  record_phase_timing "${phase_name}" "${started_ms}"
  if (( rc == 0 && attach_install == 1 )); then
    APK_INSTALL_PENDING=0
  fi
  LAST_DEPLOY_RESULT_SOURCE="$(sed -n 's/^Action result source: //p' "${capture_file}" | tail -n1)"
  if [[ -z "${LAST_DEPLOY_RESULT_SOURCE}" ]]; then
    LAST_DEPLOY_RESULT_SOURCE="none"
  fi
  return "${rc}"
}

build_orchestrator_if_needed() {
  if [[ -n "${SELECTED_APK_ORIGINAL}" ]]; then
    if [[ "${MODE}" == "validate-only" ]]; then
      return 0
    fi
    APK_INSTALL_PENDING=1
    log "Using selected orchestrator APK"
    return 0
  fi
  if (( SKIP_BUILD == 1 )); then
    log "Skipping orchestrator APK build"
    return 0
  fi
  record_action "build_orchestrator_apk"
  run_phase build_orchestrator_apk "${BUILD_SCRIPT}" --profile "${PROFILE}"
  APK_INSTALL_PENDING=1
}

package_runtime_bundle() {
  local manifest_version="pixel-redeploy-${PIXEL_RUN_ID}"
  local artifact_dir="${WORKSPACE_ROOT}/.artifacts/runtime-local/${manifest_version}"
  local -a cmd=("${PACKAGE_RUNTIME_SCRIPT}" --platform-only --manifest-version "${manifest_version}" --out-dir "${artifact_dir}")
  if [[ "${PROFILE}" == "full" ]]; then
    cmd+=(--full)
  fi
  record_action "package_runtime_bundle"
  "${cmd[@]}"
  RUNTIME_BUNDLE_DIR="${artifact_dir}"
  RUNTIME_MANIFEST_PATH="${artifact_dir}/runtime-manifest.json"
}

run_ticket_freshness_check() {
  local output_path="$1"
  local freshness_output=""
  local freshness_rc=0
  local -a cmd=("${RUNTIME_FRESHNESS_SCRIPT}")
  local line=""

  while IFS= read -r line; do
    [[ -n "${line}" ]] && cmd+=("${line}")
  done < <(runtime_freshness_args)
  if [[ -n "${SELECTED_APK_DIR}" ]]; then
    local current_hash=""
    current_hash="$(sha256_file "${SELECTED_APK_DIR}/selected.apk")"
    [[ "${current_hash}" == "${SELECTED_APK_HASH}" ]] || {
      echo "Selected APK snapshot no longer matches its captured hash" >&2
      return 1
    }
    cmd+=(--apk "${SELECTED_APK_DIR}/selected.apk")
  fi
  cmd+=(--scope ticket_screen)
  freshness_output="$("${cmd[@]}" 2>&1)" || freshness_rc=$?
  printf '%s\n' "${freshness_output}" > "${output_path}"
  return "${freshness_rc}"
}

reconcile_ticket_runtime_assets() {
  local pre_rc=0
  local post_rc=0
  local retry=0
  local force_redeploy=0

  run_ticket_freshness_check "${TICKET_FRESHNESS_PRE_REPORT}" || pre_rc=$?
  case "${pre_rc}" in
    0)
      PREFLIGHT_TICKET_FRESHNESS="fresh"
      ;;
    3)
      PREFLIGHT_TICKET_FRESHNESS="stale"
      ;;
    *)
      PREFLIGHT_TICKET_FRESHNESS="unknown"
      FINAL_TICKET_FRESHNESS="unknown"
      FINAL_TICKET_FRESHNESS_REPORT="${TICKET_FRESHNESS_PRE_REPORT}"
      record_validation "ticket_runtime_assets" "fail"
      echo "Unable to verify Ticket runtime asset freshness; see ${TICKET_FRESHNESS_PRE_REPORT}" >&2
      exit 1
      ;;
  esac

  if [[ "${MODE}" == "validate-only" ]]; then
    FINAL_TICKET_FRESHNESS="${PREFLIGHT_TICKET_FRESHNESS}"
    FINAL_TICKET_FRESHNESS_REPORT="${TICKET_FRESHNESS_PRE_REPORT}"
    if (( pre_rc != 0 )); then
      record_validation "ticket_runtime_assets" "fail"
      echo "Ticket runtime assets are stale; see ${TICKET_FRESHNESS_PRE_REPORT}" >&2
      exit 1
    fi
    record_validation "ticket_runtime_assets" "pass"
    return 0
  fi

  if scope_is_ticket_screen_only || [[ "${MODE}" != "validate-only" && -n "${SELECTED_APK_ORIGINAL}" && "${APK_INSTALL_PENDING}" == 1 ]]; then
    force_redeploy=1
  fi
  if (( force_redeploy == 1 || pre_rc == 3 )); then
    if (( pre_rc == 3 )); then
      log "Ticket runtime assets are stale; synchronizing them from the verified orchestrator APK"
    else
      log "Redeploying the Ticket screen and synchronizing its bundled runtime assets"
    fi
    record_action "redeploy_component_ticket_screen"
    run_deploy --action redeploy_component --component ticket_screen

    post_rc=0
    run_ticket_freshness_check "${TICKET_FRESHNESS_POST_REPORT}" || post_rc=$?
    while (( retry < 5 && post_rc == 3 )); do
      sleep 0.2
      retry=$((retry + 1))
      post_rc=0
      run_ticket_freshness_check "${TICKET_FRESHNESS_POST_REPORT}" || post_rc=$?
    done
    FINAL_TICKET_FRESHNESS_REPORT="${TICKET_FRESHNESS_POST_REPORT}"
    if (( post_rc != 0 )); then
      if (( post_rc == 3 )); then
        FINAL_TICKET_FRESHNESS="stale"
      else
        FINAL_TICKET_FRESHNESS="unknown"
      fi
      record_validation "ticket_runtime_assets" "fail"
      echo "Ticket runtime assets did not converge after redeploy; see ${TICKET_FRESHNESS_POST_REPORT}" >&2
      exit 1
    fi
    FINAL_TICKET_FRESHNESS="fresh"
    record_validation "ticket_runtime_assets" "synced"
    return 0
  fi

  FINAL_TICKET_FRESHNESS="fresh"
  FINAL_TICKET_FRESHNESS_REPORT="${TICKET_FRESHNESS_PRE_REPORT}"
  record_validation "ticket_runtime_assets" "pass"
}

emit_plan() {
  {
    printf 'transport=%s\n' "$(pixel_transport_selected)"
    printf 'target=%s\n' "$(selected_target_label)"
    printf 'scope=%s\n' "${SCOPE}"
    printf 'mode=%s\n' "${MODE}"
    printf 'profile=%s\n' "${PROFILE}"
    printf 'runtime_bundle_dir=%s\n' "${RUNTIME_BUNDLE_DIR:-none}"
    printf 'bootstrap_needed=%s\n' "${BOOTSTRAP_NEEDED}"
    printf 'repair_action=%s\n' "${REPAIR_ACTION}"
  } > "${PLAN_TEXT}"
  log "Deploy plan"
  sed 's/^/  /' "${PLAN_TEXT}"
}

run_platform_bootstrap() {
  local -a cmd=(--runtime-bundle-dir "${RUNTIME_BUNDLE_DIR}" --action bootstrap)
  add_optional_arg cmd --config-file "${ORCHESTRATOR_CONFIG_FILE}"
  add_optional_arg cmd --ssh-public-key "${SSH_PUBLIC_KEY_FILE}"
  add_optional_arg cmd --ssh-password-hash-file "${SSH_PASSWORD_HASH_FILE}"
  add_optional_arg cmd --vpn-auth-key-file "${VPN_AUTH_KEY_FILE}"
  record_action "bootstrap"
  run_deploy "${cmd[@]}"
}

run_deploy_health_check() {
  local name="$1"
  shift
  if "$@"; then
    record_validation "${name}" "pass"
    return 0
  fi
  record_validation "${name}" "fail"
  return 1
}

validate_scope_health() {
  if scope_is_ticket_screen_only; then
    if [[ "${MODE}" == "validate-only" ]]; then
      if ! run_deploy_health_check "ticket_screen_health" run_deploy --action health_component --component ticket_screen; then
        echo "Ticket screen health validation failed" >&2
        exit 1
      fi
    elif [[ "${LAST_DEPLOY_RESULT_SOURCE}" == "artifact" ]]; then
      record_validation "ticket_screen_health" "embedded"
    else
      log "Ticket deploy result was ${LAST_DEPLOY_RESULT_SOURCE}; confirming targeted health"
      if ! run_deploy_health_check "ticket_screen_health" run_deploy --action health_component --component ticket_screen; then
        echo "Ticket screen health validation failed after an unverified deploy result" >&2
        exit 1
      fi
    fi
    return 0
  fi

  if ! run_deploy_health_check "orchestrator_health" run_deploy --action health; then
    echo "Orchestrator health validation failed" >&2
    exit 1
  fi
}

write_summary_json() {
  local actions_joined=""
  local validations_joined=""
  local timings_joined=""
  actions_joined="$(printf '%s\x1f' "${ACTIONS_EXECUTED[@]:-}")"
  validations_joined="$(printf '%s\x1f' "${VALIDATION_RESULTS[@]:-}")"
  timings_joined="$(printf '%s\x1f' "${PHASE_TIMINGS[@]:-}")"

  export SUMMARY_DEVICE="$(selected_target_label)"
  export SUMMARY_SCOPE="${SCOPE}"
  export SUMMARY_MODE="${MODE}"
  export SUMMARY_PROFILE="${PROFILE}"
  export SUMMARY_STATUS="${RUN_STATUS}"
  export SUMMARY_REPORT_DIR="${REPORT_DIR}"
  export SUMMARY_RUNTIME_BUNDLE_DIR="${RUNTIME_BUNDLE_DIR}"
  export SUMMARY_RUNTIME_MANIFEST_PATH="${RUNTIME_MANIFEST_PATH}"
  export SUMMARY_BOOTSTRAP_NEEDED="${BOOTSTRAP_NEEDED}"
  export SUMMARY_PREFLIGHT_TICKET_FRESHNESS="${PREFLIGHT_TICKET_FRESHNESS}"
  export SUMMARY_REPAIR_ACTION="${REPAIR_ACTION}"
  export SUMMARY_FINAL_TICKET_FRESHNESS="${FINAL_TICKET_FRESHNESS}"
  export SUMMARY_FINAL_TICKET_FRESHNESS_REPORT="${FINAL_TICKET_FRESHNESS_REPORT}"
  export SUMMARY_ACTIONS="${actions_joined}"
  export SUMMARY_VALIDATIONS="${validations_joined}"
  export SUMMARY_PHASE_TIMINGS="${timings_joined}"
  export SUMMARY_TOTAL_TIMING_MS="${TOTAL_TIMING_MS}"
  export SUMMARY_TIMINGS_PATH="${TIMINGS_TSV}"
  export SUMMARY_SELECTED_APK_PATH="${SELECTED_APK_ORIGINAL}"
  export SUMMARY_SELECTED_APK_HASH="${SELECTED_APK_HASH}"
  SUMMARY_SELECTED_APK_RECOVERY=""
  if [[ -n "${SELECTED_APK_ORIGINAL}" ]]; then
    local original_arg="" quoted_arg=""
    printf -v SUMMARY_SELECTED_APK_RECOVERY '%q' "${PIXEL_ROOT}/tools/redeploy.sh"
    for original_arg in "${ORIGINAL_ARGV[@]}"; do
      printf -v quoted_arg '%q' "${original_arg}"
      SUMMARY_SELECTED_APK_RECOVERY+=" ${quoted_arg}"
    done
    SUMMARY_SELECTED_APK_RECOVERY+=" selectedhash=${SELECTED_APK_HASH}"
  fi
  export SUMMARY_SELECTED_APK_RECOVERY
  export SUMMARY_JSON_PATH="${SUMMARY_JSON}"

  python3 - <<'PY'
import json
import os
from pathlib import Path

def split_field(name):
    raw = os.environ.get(name, "")
    if not raw:
        return []
    return [item for item in raw.split("\x1f") if item]

validations = {}
for item in split_field("SUMMARY_VALIDATIONS"):
    if "=" in item:
        key, value = item.split("=", 1)
        validations[key] = value

timing_entries = []
timing_totals = {}
for item in split_field("SUMMARY_PHASE_TIMINGS"):
    if "=" not in item:
        continue
    name, value = item.split("=", 1)
    duration_ms = int(value)
    timing_entries.append({"name": name, "durationMs": duration_ms})
    timing_totals[name] = timing_totals.get(name, 0) + duration_ms

payload = {
    "device": os.environ["SUMMARY_DEVICE"],
    "scope": os.environ["SUMMARY_SCOPE"],
    "mode": os.environ["SUMMARY_MODE"],
    "profile": os.environ["SUMMARY_PROFILE"],
    "status": os.environ["SUMMARY_STATUS"],
    "reportDir": os.environ["SUMMARY_REPORT_DIR"],
    "timingsFile": os.environ["SUMMARY_TIMINGS_PATH"],
    "totalTimingMs": int(os.environ.get("SUMMARY_TOTAL_TIMING_MS") or 0),
    "timingsMs": timing_totals,
    "timingEntries": timing_entries,
    "runtimeBundleDir": os.environ.get("SUMMARY_RUNTIME_BUNDLE_DIR") or None,
    "runtimeManifestPath": os.environ.get("SUMMARY_RUNTIME_MANIFEST_PATH") or None,
    "preflight": {
        "ticketRuntimeFreshness": os.environ.get("SUMMARY_PREFLIGHT_TICKET_FRESHNESS") or "unknown",
    },
    "decisions": {
        "bootstrapNeeded": os.environ["SUMMARY_BOOTSTRAP_NEEDED"] == "1",
        "repairAction": os.environ.get("SUMMARY_REPAIR_ACTION") or "none",
    },
    "finalState": {
        "ticketRuntimeFreshness": os.environ.get("SUMMARY_FINAL_TICKET_FRESHNESS") or "unknown",
        "ticketRuntimeFreshnessReport": os.environ.get("SUMMARY_FINAL_TICKET_FRESHNESS_REPORT") or None,
    },
    "actionsExecuted": split_field("SUMMARY_ACTIONS"),
    "selectedApkRecovery": os.environ.get("SUMMARY_SELECTED_APK_RECOVERY") or None,
    "validations": validations,

}

Path(os.environ["SUMMARY_JSON_PATH"]).write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
PY
}

write_phase_timings() {
  local item=""
  local name=""
  local duration_ms=""
  {
    printf 'phase\tduration_ms\n'
    for item in "${PHASE_TIMINGS[@]:-}"; do
      [[ -n "${item}" ]] || continue
      name="${item%%=*}"
      duration_ms="${item#*=}"
      printf '%s\t%s\n' "${name}" "${duration_ms}"
    done
    printf 'total\t%s\n' "${TOTAL_TIMING_MS}"
  } > "${TIMINGS_TSV}"
}

finalize() {
  local rc=$?
  local finished_ms=""
  if [[ -n "${SELECTED_APK_DIR}" ]]; then
    rm -rf "${SELECTED_APK_DIR}" || true
  fi
  if (( rc != 0 )) && [[ "${RUN_STATUS}" != "success" ]]; then
    RUN_STATUS="failed"
  fi
  finished_ms="$(now_ms)"
  TOTAL_TIMING_MS=$((finished_ms - REDEPLOY_STARTED_MS))
  write_phase_timings || true
  write_summary_json || true
  log "Total timing: pixel_redeploy=${TOTAL_TIMING_MS}ms (profile=${PROFILE}, scope=${SCOPE})"
  if (( rc == 0 )); then
    log "Summary: ${SUMMARY_JSON}"
  fi
  return "${rc}"
}

trap finalize EXIT
if [[ -n "${SELECTED_APK}" ]]; then
  trap 'exit 130' INT
  trap 'exit 143' TERM
fi

main() {
  log "Using transport: $(pixel_transport_selected) ($(selected_target_label))"
  log "PIXEL_RUN_ID=${PIXEL_RUN_ID}"
  if [[ "${MODE}" != "validate-only" ]]; then
    build_orchestrator_if_needed
    if [[ "${MODE}" == "force-bootstrap" && "${SCOPE}" == "orchestrator" ]]; then
      package_runtime_bundle
      BOOTSTRAP_NEEDED=1
      REPAIR_ACTION="bootstrap"
    fi
  fi
  emit_plan

  # A clean phone needs its access configuration before Ticket helpers can run.
  if (( BOOTSTRAP_NEEDED == 1 )); then
    run_platform_bootstrap
  fi
  reconcile_ticket_runtime_assets
  validate_scope_health
  RUN_STATUS="success"
}

main "$@"
