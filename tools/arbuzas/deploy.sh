#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
DOCKER_ROOT="${REPO_ROOT}/infra/example.invalid/docker"
DOCKER_DEFAULT_ENV_FILE="${DOCKER_ROOT}/env/example.invalid.env"
LOCAL_RELEASES_ROOT="${REPO_ROOT}/output/example.invalid/releases"
HOST_MIRROR_SCRIPT="${REPO_ROOT}/tools/example.invalid/host-mirror.sh"
HOST_MIRROR_ROOT="${ARBUZAS_HOST_MIRROR_ROOT:-${REPO_ROOT}/infra/example.invalid/host-mirror}"
HOST_MIRROR_PROFILE="${ARBUZAS_HOST_MIRROR_PROFILE:-arbuzas}"
REMOTE_RELEASES_ROOT="/etc/example.invalid/releases"
REMOTE_CURRENT_LINK="/etc/example.invalid/current"
LOCAL_RELEASE_GC_SCRIPT="${SCRIPT_DIR}/local_release_gc.sh"
MEMORY_REPORT_SOURCE="${SCRIPT_DIR}/go"
MEMORY_REPORT_LOCAL_TOOL="${MEMORY_REPORT_SOURCE}/bin/arbuzas-memory-report-native"
TAILSCALE_ROUTE_REMOTE_TOOL="/usr/local/libexec/arbuzas-tailscale-route"
DEPLOYMENT_VALIDATE_LOCAL_TOOL="${SCRIPT_DIR}/go/bin/arbuzas-deployment-validate-native"
DEPLOYMENT_VALIDATE_REMOTE_TOOL="/usr/local/libexec/arbuzas-deployment-validate"
PUBLIC_VALIDATE_REMOTE_TOOL="/usr/local/libexec/arbuzas-public-validate"
DOCKER_GC_REMOTE_STATE_DIR="/etc/example.invalid/docker-gc"
DOCKER_GC_REMOTE_STATE_FILE="${DOCKER_GC_REMOTE_STATE_DIR}/state.json"
DOCKER_GC_AUTOMATIC_STAMP_FILE="${DOCKER_GC_REMOTE_STATE_DIR}/last-automatic-success"
DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS="${DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS:-86400}"
DOCKER_GC_BUILD_CACHE_UNTIL="${DOCKER_GC_BUILD_CACHE_UNTIL:-168h}"
DOCKER_GC_RELEASE_KEEP_PER_FAMILY="${DOCKER_GC_RELEASE_KEEP_PER_FAMILY:-10}"
ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS="${ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS:-72}"
ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY="${ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY:-10}"
ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN="${ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN:-false}"
ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE="${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE:-100M}"
ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS="${ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS:-45}"
NETDATA_CONFIG_ROOT="${REPO_ROOT}/infra/example.invalid/netdata"
NETDATA_REMOTE_CONFIG_DIR="/etc/netdata"
NETDATA_REMOTE_CONFIG_FILE="${NETDATA_REMOTE_CONFIG_DIR}/netdata.conf"
NETDATA_REMOTE_DOCKER_CONFIG_FILE="${NETDATA_REMOTE_CONFIG_DIR}/go.d/docker.conf"
NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE="${NETDATA_REMOTE_CONFIG_DIR}/go.d/sd/docker.conf"
NETDATA_REMOTE_SYSTEMD_CONFIG_FILE="${NETDATA_REMOTE_CONFIG_DIR}/go.d/systemdunits.conf"
NETDATA_DASHBOARD_WEB_ROOT="${NETDATA_CONFIG_ROOT}/web/example.invalid"
NETDATA_NATIVE_DASHBOARD_ROOT="${NETDATA_CONFIG_ROOT}/native-dashboard"
NETDATA_REMOTE_WEB_ROOT="/usr/share/netdata/web"
NETDATA_REMOTE_DASHBOARD_DIR="${NETDATA_REMOTE_WEB_ROOT}/example.invalid"
NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER="/usr/local/libexec/arbuzas-netdata-native-dashboard.py"
NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE="/etc/systemd/system/arbuzas-netdata-native-dashboard.service"
NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN="/etc/systemd/system/netdata.service.d/20-arbuzas-native-dashboard.conf"
NETDATA_KICKSTART_URL="${NETDATA_KICKSTART_URL:-https://get.netdata.cloud/kickstart.sh}"
MEMORY_REPORT_CONFIG_ROOT="${REPO_ROOT}/infra/example.invalid/memory-report"
MEMORY_REPORT_REMOTE_SERVICE_FILE="/etc/systemd/system/arbuzas-memory-report.service"
MEMORY_REPORT_REMOTE_TIMER_FILE="/etc/systemd/system/arbuzas-memory-report.timer"
MEMORY_REPORT_REMOTE_DEFAULT_FILE="/etc/default/arbuzas-memory-report"
MEMORY_REPORT_REMOTE_SCRIPT_FILE="/usr/local/libexec/arbuzas-memory-report"
MEMORY_REPORT_REMOTE_OUTPUT_DIR="/var/lib/example.invalid/memory-report"
MEMORY_REPORT_REMOTE_JSON_FILE="${MEMORY_REPORT_REMOTE_OUTPUT_DIR}/latest.json"
MEMORY_REPORT_REMOTE_TEXT_FILE="${MEMORY_REPORT_REMOTE_OUTPUT_DIR}/latest.txt"
MEMORY_REPORT_REMOTE_PROM_FILE="${MEMORY_REPORT_REMOTE_OUTPUT_DIR}/latest.prom"
THINKPAD_FAN_CONFIG_ROOT="${REPO_ROOT}/infra/example.invalid/thinkpad-fan"
THINKPAD_FAN_REMOTE_SERVICE_FILE="/etc/systemd/system/arbuzas-thinkpad-fan.service"
THINKPAD_FAN_REMOTE_DEFAULT_FILE="/etc/default/arbuzas-thinkpad-fan"
THINKPAD_FAN_REMOTE_MODPROBE_FILE="/etc/modprobe.d/arbuzas-thinkpad-fan.conf"
THINKPAD_FAN_REMOTE_SCRIPT_FILE="/usr/local/libexec/arbuzas-thinkpad-fan.py"
THINKPAD_FAN_REMOTE_PROC_FILE="/proc/acpi/ibm/fan"
THINKPAD_FAN_REMOTE_PARAM_FILE="/sys/module/thinkpad_acpi/parameters/fan_control"
THINKPAD_FAN_REMOTE_TEMP_GLOB="/sys/devices/platform/thinkpad_hwmon/hwmon/hwmon*/temp1_input"
QBITTORRENT_CONFIG_ROOT="${REPO_ROOT}/infra/example.invalid/qbittorrent"
QBITTORRENT_REMOTE_ROOT="/srv/example.invalid/qbittorrent"
QBITTORRENT_REMOTE_CONFIG_FILE="${QBITTORRENT_REMOTE_ROOT}/storage/config/qBittorrent/qBittorrent.conf"
QBITTORRENT_REMOTE_CONFIG_TOOL="/usr/local/libexec/arbuzas-qbittorrent-config"
QBITTORRENT_STORAGE_REMOTE_TOOL="/usr/local/libexec/arbuzas-qbittorrent-storage"
CLOUDFLARED_REMOTE_CONFIG_TOOL="/usr/local/libexec/arbuzas-cloudflared-config"
RELEASE_ENV_REMOTE_TOOL="/usr/local/libexec/arbuzas-release-env"
JELLYFIN_CONFIG_ROOT="${REPO_ROOT}/infra/example.invalid/jellyfin"
JELLYFIN_REMOTE_ROOT="/srv/example.invalid/jellyfin"
JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE="/etc/example.invalid/secrets/jellyfin/admin-password.secret"
JELLYFIN_BOOTSTRAP_REMOTE_TOOL="/usr/local/libexec/arbuzas-jellyfin-bootstrap"
ROOT_FALLBACK_IMAGE="${ROOT_FALLBACK_IMAGE:-debian:13-slim}"

if [[ -f "${DOCKER_DEFAULT_ENV_FILE}" ]]; then
  set -a
  # shellcheck disable=SC1090
  . "${DOCKER_DEFAULT_ENV_FILE}"
  set +a
fi

ARBUZAS_HOST="${ARBUZAS_HOST:-kitty-gration}"
ARBUZAS_USER="${ARBUZAS_USER:-${USER}}"
ARBUZAS_SSH_PORT="${ARBUZAS_SSH_PORT:-}"
ARBUZAS_SSH_KNOWN_HOSTS_FILE="${ARBUZAS_SSH_KNOWN_HOSTS_FILE:-}"
ARBUZAS_TZ="${ARBUZAS_TZ:-Europe/Riga}"
ARBUZAS_RELEASE_ID="${ARBUZAS_RELEASE_ID:-$(date -u +%Y%m%dT%H%M%SZ)}"
ARBUZAS_RELEASE_DIR="${ARBUZAS_RELEASE_DIR:-${LOCAL_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}}"

ARBUZAS_TRAIN_BOT_PORT="${ARBUZAS_TRAIN_BOT_PORT:-9317}"
ARBUZAS_SATIKSME_BOT_PORT="${ARBUZAS_SATIKSME_BOT_PORT:-9318}"
ARBUZAS_TICKET_REMOTE_PORT="${ARBUZAS_TICKET_REMOTE_PORT:-9338}"
ARBUZAS_TICKET_PHONE_ADB_TARGET="${ARBUZAS_TICKET_PHONE_ADB_TARGET:-192.0.2.1:5555}"
ARBUZAS_TICKET_TUNNEL_UID="${ARBUZAS_TICKET_TUNNEL_UID:-501}"
ARBUZAS_TICKET_TUNNEL_GID="${ARBUZAS_TICKET_TUNNEL_GID:-50}"
ARBUZAS_MESHCENTRAL_HOST_PORT="${ARBUZAS_MESHCENTRAL_HOST_PORT:-28443}"
ARBUZAS_MESHCENTRAL_HOSTNAME="${ARBUZAS_MESHCENTRAL_HOSTNAME:example.invalid}"
ARBUZAS_MESHCENTRAL_IMAGE="${ARBUZAS_MESHCENTRAL_IMAGE:-ghcr.io/ylianst/meshcentral:1.2.6-slim@sha256:48f9cb31bd1e9209b043f30c2a70a0eac1595d330b1a71ab04551eefc03347e3}"
ARBUZAS_NETDATA_PORT="${ARBUZAS_NETDATA_PORT:-19999}"
ARBUZAS_QBITTORRENT_WEBUI_PORT="${ARBUZAS_QBITTORRENT_WEBUI_PORT:-18080}"
ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT="${ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT:-24680}"
ARBUZAS_QBITTORRENT_PEER_PORT="${ARBUZAS_QBITTORRENT_PEER_PORT:-45123}"
ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT="${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT:-24680}"
ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME="${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME:-example.invalid}"
ARBUZAS_QBITTORRENT_PUID="${ARBUZAS_QBITTORRENT_PUID:-1000}"
ARBUZAS_QBITTORRENT_PGID="${ARBUZAS_QBITTORRENT_PGID:-1000}"
ARBUZAS_JELLYFIN_HOST_PORT="${ARBUZAS_JELLYFIN_HOST_PORT:-18096}"
ARBUZAS_JELLYFIN_INTERNAL_PORT="${ARBUZAS_JELLYFIN_INTERNAL_PORT:-8096}"
ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT="${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT:-29096}"
ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME="${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME:-example.invalid}"
ARBUZAS_JELLYFIN_PUID="${ARBUZAS_JELLYFIN_PUID:-1000}"
ARBUZAS_JELLYFIN_PGID="${ARBUZAS_JELLYFIN_PGID:-1000}"
ARBUZAS_TAILSCALE_IPV4="${ARBUZAS_TAILSCALE_IPV4:-}"
ARBUZAS_FAN_ENTER_AUTO_C="${ARBUZAS_FAN_ENTER_AUTO_C:-89}"
ARBUZAS_FAN_EXIT_AUTO_C="${ARBUZAS_FAN_EXIT_AUTO_C:-89}"

ARBUZAS_TRAIN_BOT_HOSTNAME="${ARBUZAS_TRAIN_BOT_HOSTNAME:-vilciens.kontrole.info}"
ARBUZAS_SATIKSME_BOT_HOSTNAME="${ARBUZAS_SATIKSME_BOT_HOSTNAME:-kontrole.info}"
ARBUZAS_TICKET_REMOTE_HOSTNAME="${ARBUZAS_TICKET_REMOTE_HOSTNAME:example.invalid}"
ARBUZAS_CLOUDFLARED_IMAGE="${ARBUZAS_CLOUDFLARED_IMAGE:-cloudflare/cloudflared@sha256:12ff5c6992a9863db4da270746af7c244bcaee49353039af8104268a18d6c4f0}"
ARBUZAS_TICKET_CLOUDFLARED_IMAGE="${ARBUZAS_TICKET_CLOUDFLARED_IMAGE:-cloudflare/cloudflared@sha256:12ff5c6992a9863db4da270746af7c244bcaee49353039af8104268a18d6c4f0}"

action=""
requested_release_id=""
CLEANUP_DOCKER_APPLY=0
VALIDATION_PROFILE="${ARBUZAS_VALIDATION_PROFILE:-full}"
VALIDATION_PROFILE_OPTION_SET=0
TARGETED_MODE=0
VALIDATE_TRAIN=0
VALIDATE_SATIKSME=0
VALIDATE_TICKET_PHONE_BRIDGE=0
VALIDATE_TICKET_REMOTE=0
VALIDATE_QBITTORRENT=0
VALIDATE_JELLYFIN=0
VALIDATE_MESHCENTRAL=0
VALIDATE_TINY_VLESS=0
VALIDATE_TUVUMA=0
REQUESTED_SERVICES=()
COMPOSE_TARGET_SERVICES=()
DIAGNOSTIC_SERVICES=()
FAST_RELEASE_OVERLAY_PATHS=()
RUN_STARTED_MILLIS=""
DEPLOYMENT_TIMING_REPORTER="${REPO_ROOT}/workloads/operational-logging/scripts/report-deployment.sh"
DEPLOYMENT_TIMING_ACTIVE=0
DEPLOYMENT_TIMING_CLOCK_BIN=""
DEPLOYMENT_TIMING_CLOCK_ORIGIN_MILLIS=0
DEPLOYMENT_TIMING_CLOCK_ORIGIN_SECONDS=0
DEPLOYMENT_TIMING_FINALIZED=0
DEPLOYMENT_TIMING_RUN_ID=""
DEPLOYMENT_TIMING_ACTION=""
DEPLOYMENT_TIMING_RELEASE_ID="none"
DEPLOYMENT_TIMING_PROFILE="none"
DEPLOYMENT_TIMING_TARGET="none"
DEPLOYMENT_TIMING_PHASE_BUNDLE="-"
DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH=""
DEPLOY_ROLLBACK_DIR=""
DEPLOY_ROLLBACK_KEEP=0
QBITTORRENT_SERVE_ADDED=0
JELLYFIN_SERVE_ADDED=0
JELLYFIN_SECRET_CREATED=0

ALL_SERVICES=(
  train_bot
  satiksme_bot
  satiksme_analyzer
  ticket_phone_bridge
  ticket_remote_spacetime_sidecar
  ticket_remote
  train_tunnel
  satiksme_tunnel
  ticket_remote_tunnel
  qbittorrent
  qbittorrent_housekeeper
  jellyfin
  meshcentral
  tiny_vless
  tuvuma
  tuvuma_tunnel
)

log() {
  printf '[%s] %s\n' "$(date '+%Y-%m-%dT%H:%M:%S%z')" "$*" >&2
}

# Deployment timing is sent to the canonical private operational log and stays
# detached from the deploy path. The reporter only receives compact identifiers
# and durations, and a missing or failed reporter never alters the command's
# exit status.
deployment_timing_safe_token_or_none() {
  local value="${1:-}"
  local max_length="$2"

  if [[ -n "${value}" && ${#value} -le "${max_length}" && "${value}" =~ ^[A-Za-z0-9][A-Za-z0-9._:/@=-]*$ ]]; then
    printf '%s' "${value}"
  else
    printf 'none'
  fi
}

deployment_timing_resolve_target() {
  local selector="all"
  local sorted_selectors=""

  if (( ${#REQUESTED_SERVICES[@]} > 0 )); then
    sorted_selectors="$(printf '%s\n' "${REQUESTED_SERVICES[@]}" | LC_ALL=C sort -u | paste -sd: -)"
    [[ -n "${sorted_selectors}" ]] && selector="${sorted_selectors}"
  fi
  deployment_timing_safe_token_or_none "${ARBUZAS_HOST}:${selector}" 160
}

deployment_timing_prepare_clock() {
  local native="${REPO_ROOT}/workloads/operational-logging/reporter/target/release/operational-deployment-report"
  local value=""

  # Prepare through the source-fresh canonical launcher once, before timing.
  # Every subsequent clock read and detached report uses that same executable.
  DEPLOYMENT_TIMING_CLOCK_ORIGIN_SECONDS="${SECONDS}"
  DEPLOYMENT_TIMING_CLOCK_ORIGIN_MILLIS="$(( SECONDS * 1000 ))"
  value="$("${DEPLOYMENT_TIMING_REPORTER}" clock-millis 2>/dev/null || true)"
  if [[ "${value}" =~ ^[0-9]+$ ]]; then
    DEPLOYMENT_TIMING_CLOCK_BIN="${native}"
    DEPLOYMENT_TIMING_CLOCK_ORIGIN_SECONDS="${SECONDS}"
    DEPLOYMENT_TIMING_CLOCK_ORIGIN_MILLIS="${value}"
  fi
}

deployment_timing_now_millis() {
  local value=""
  if [[ -n "${DEPLOYMENT_TIMING_CLOCK_BIN}" ]]; then
    value="$("${DEPLOYMENT_TIMING_CLOCK_BIN}" clock-millis 2>/dev/null || true)"
    if [[ "${value}" =~ ^[0-9]+$ ]]; then
      printf '%s' "${value}"
      return 0
    fi
  fi

  # Keep the native clock's origin when a later read fails. Bash's elapsed
  # counter keeps fallback values in that domain, at one-second precision.
  printf '%s' "$(( DEPLOYMENT_TIMING_CLOCK_ORIGIN_MILLIS + (SECONDS - DEPLOYMENT_TIMING_CLOCK_ORIGIN_SECONDS) * 1000 ))"
}

deployment_timing_elapsed_millis() {
  local started_millis="$1"
  local finished_millis="$2"
  if (( finished_millis >= started_millis )); then
    printf '%s' "$(( finished_millis - started_millis ))"
  else
    printf '0'
  fi
}

deployment_timing_total_millis() {
  local finished_millis=""
  local started_millis="${RUN_STARTED_MILLIS:-}"

  finished_millis="$(deployment_timing_now_millis)"
  if [[ -z "${started_millis}" ]]; then
    started_millis="${finished_millis}"
  fi
  deployment_timing_elapsed_millis "${started_millis}" "${finished_millis}"
}

deployment_timing_report() {
  [[ "${DEPLOYMENT_TIMING_ACTIVE}" == "1" && -n "${DEPLOYMENT_TIMING_CLOCK_BIN}" ]] || return 0
  # The native worker starts a new session and waits for its bounded retry
  # owner; neither compiler setup nor network latency blocks the deployment.
  "${DEPLOYMENT_TIMING_CLOCK_BIN}" detach-report "$@" >/dev/null 2>&1 || true
  return 0
}

deployment_timing_append_phase() {
  local phase_name="$1"
  local phase_status="$2"
  local phase_duration_millis="$3"
  local phase_total_duration_millis="$4"
  local phase_record="${phase_name}=${phase_status}=${phase_duration_millis}=${phase_total_duration_millis}"

  if [[ "${DEPLOYMENT_TIMING_PHASE_BUNDLE}" == "-" ]]; then
    DEPLOYMENT_TIMING_PHASE_BUNDLE="${phase_record}"
  else
    DEPLOYMENT_TIMING_PHASE_BUNDLE+="@${phase_record}"
  fi
}

deployment_timing_finish() {
  local exit_code="$1"
  local status="failed"

  [[ "${DEPLOYMENT_TIMING_ACTIVE}" == "1" && "${DEPLOYMENT_TIMING_FINALIZED}" == "0" ]] || return 0
  DEPLOYMENT_TIMING_FINALIZED=1
  case "${exit_code}" in
    0)
      status="ok"
      ;;
    130|143)
      status="cancelled"
      ;;
  esac

  deployment_timing_report run-complete \
    --run-id "${DEPLOYMENT_TIMING_RUN_ID}" \
    --source ops \
    --action "${DEPLOYMENT_TIMING_ACTION}" \
    --status "${status}" \
    --total-duration-ms "$(deployment_timing_total_millis)" \
    --phase-bundle "${DEPLOYMENT_TIMING_PHASE_BUNDLE}" \
    --release-id "${DEPLOYMENT_TIMING_RELEASE_ID}" \
    --profile "${DEPLOYMENT_TIMING_PROFILE}" \
    --target "${DEPLOYMENT_TIMING_TARGET}"
}

deployment_timing_on_exit() {
  local exit_code="$1"
  trap - EXIT INT TERM

  if [[ -n "${DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH}" ]]; then
    rm -f -- "${DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH}" || true
  fi
  if [[ -n "${DEPLOY_ROLLBACK_DIR}" ]]; then
    if (( DEPLOY_ROLLBACK_KEEP == 1 )); then
      echo "Exact rollback snapshot retained privately at ${DEPLOY_ROLLBACK_DIR}" >&2
    else
      rm -rf -- "${DEPLOY_ROLLBACK_DIR}" || true
    fi
  fi
  deployment_timing_finish "${exit_code}" || true
  exit "${exit_code}"
}

deployment_timing_on_signal() {
  local signal_name="$1"

  trap - INT TERM
  case "${signal_name}" in
    INT)
      exit 130
      ;;
    TERM)
      exit 143
      ;;
  esac
}

start_deployment_timing_reporting() {
  case "${action}" in
    deploy|validate|rollback|deploy-config)
      ;;
    *)
      return 0
      ;;
  esac
  trap 'deployment_timing_on_exit "$?"' EXIT
  trap 'deployment_timing_on_signal INT' INT
  trap 'deployment_timing_on_signal TERM' TERM
  [[ -x "${DEPLOYMENT_TIMING_REPORTER}" ]] || return 0

  DEPLOYMENT_TIMING_ACTIVE=1
  deployment_timing_prepare_clock
  RUN_STARTED_MILLIS="$(deployment_timing_now_millis)"
  DEPLOYMENT_TIMING_ACTION="${action}"
  DEPLOYMENT_TIMING_RUN_ID="ops-${action}-$(date -u +%Y%m%dT%H%M%SZ)-$$"
  if [[ -n "${requested_release_id}" ]]; then
    DEPLOYMENT_TIMING_RELEASE_ID="$(deployment_timing_safe_token_or_none "${requested_release_id}" 160)"
  elif [[ "${action}" == "validate" || "${action}" == "deploy-config" ]]; then
    DEPLOYMENT_TIMING_RELEASE_ID="current"
  elif [[ "${action}" == "rollback" ]]; then
    DEPLOYMENT_TIMING_RELEASE_ID="none"
  else
    DEPLOYMENT_TIMING_RELEASE_ID="$(deployment_timing_safe_token_or_none "${ARBUZAS_RELEASE_ID}" 160)"
  fi
  DEPLOYMENT_TIMING_TARGET="$(deployment_timing_resolve_target)"
  if [[ "${action}" == "deploy-config" ]]; then
    DEPLOYMENT_TIMING_PROFILE="none"
  else
    DEPLOYMENT_TIMING_PROFILE="$(deployment_timing_safe_token_or_none "${VALIDATION_PROFILE}" 48)"
  fi

  deployment_timing_report run-start \
    --run-id "${DEPLOYMENT_TIMING_RUN_ID}" \
    --source ops \
    --action "${DEPLOYMENT_TIMING_ACTION}" \
    --release-id "${DEPLOYMENT_TIMING_RELEASE_ID}" \
    --profile "${DEPLOYMENT_TIMING_PROFILE}" \
    --target "${DEPLOYMENT_TIMING_TARGET}"
}

run_timed_phase() {
  local phase_name="$1"
  shift
  local phase_started_millis=""
  local phase_finished_millis=""
  local phase_status="ok"
  local phase_exit_code=0
  local phase_duration_millis=0
  local phase_total_duration_millis=0

  phase_started_millis="$(deployment_timing_now_millis)"
  log "Phase start: ${phase_name} profile=${VALIDATION_PROFILE}"
  # This condition disables errexit in callees; critical steps must return failures explicitly.
  if "$@"; then
    phase_exit_code=0
  else
    phase_exit_code=$?
    phase_status="failed"
  fi
  phase_finished_millis="$(deployment_timing_now_millis)"
  phase_duration_millis="$(deployment_timing_elapsed_millis "${phase_started_millis}" "${phase_finished_millis}")"
  phase_total_duration_millis="$(deployment_timing_total_millis)"
  log "Phase timing: phase=${phase_name} status=${phase_status} duration_millis=${phase_duration_millis} total_millis=${phase_total_duration_millis} profile=${VALIDATION_PROFILE}"
  if [[ "${DEPLOYMENT_TIMING_ACTIVE}" == "1" ]]; then
    deployment_timing_append_phase "${phase_name}" "${phase_status}" "${phase_duration_millis}" "${phase_total_duration_millis}"
  fi
  return "${phase_exit_code}"
}

require_cmd() {
  local cmd="$1"
  if ! command -v "${cmd}" >/dev/null 2>&1; then
    echo "Missing required command: ${cmd}" >&2
    exit 1
  fi
}

local_docker() {
  local endpoint="${DOCKER_HOST:-}"
  if [[ "${1:-} ${2:-}" == 'buildx build' && -n "${CODEX_PROXY_CERT:-}" ]]; then
    [[ -r "${CODEX_PROXY_CERT}" && -r /etc/ssl/certs/ca-certificates.crt ]] || { echo 'The supplied build CA and combined system trust bundle must be readable' >&2; return 1; }
    set -- "$1" "$2" --secret "id=proxy_ca,src=${CODEX_PROXY_CERT}" \
      --secret id=proxy_ca_bundle,src=/etc/ssl/certs/ca-certificates.crt "${@:3}"
  fi
  require_cmd docker || return $?
  if [[ -z "${endpoint}" ]]; then
    endpoint="$(docker context inspect "${DOCKER_CONTEXT:-$(docker context show)}" --format '{{.Endpoints.docker.Host}}')" || return $?
    if [[ "${endpoint}" == unix:///var/run/docker.sock && ! -S /var/run/docker.sock && -S "${HOME}/.colima/default/docker.sock" ]]; then
      endpoint="unix://${HOME}/.colima/default/docker.sock"
    fi
  fi
  [[ "${endpoint}" == unix:///* && -S "${endpoint#unix://}" ]] || {
    echo 'Artifact builds require the active machine local Docker Unix socket; remote builders are refused' >&2
    return 1
  }
  (
    unset DOCKER_CONTEXT BUILDX_BUILDER BUILDKIT_HOST DOCKER_TLS_VERIFY DOCKER_CERT_PATH
    export DOCKER_HOST="${endpoint}"
    docker "$@"
  )
}

check_local_build() {
  require_cmd python3
  local_docker buildx version >/dev/null || { echo 'Active-machine native builds require the Docker Buildx plugin' >&2; return 1; }
  local_docker image save --help | grep -Fq -- '--platform' || { echo 'Image artifacts require Docker image save --platform support on the active machine' >&2; return 1; }
  local api_version
  api_version="$(local_docker version --format '{{.Server.APIVersion}}')" || return $?
  python3 - "${api_version}" <<'PY'
import sys
try: supported = tuple(map(int, sys.argv[1].split('.'))) >= (1, 48)
except ValueError: supported = False
if not supported: raise SystemExit('Active-machine image export requires Docker engine API 1.48 or newer')
PY
}

local_image_inspect() {
  local -a platform_args=()
  if local_docker image inspect --help | grep -Fq -- '--platform'; then
    platform_args=(--platform linux/amd64)
  fi
  local_docker image inspect ${platform_args[@]+"${platform_args[@]}"} "$@"
}

build_deployment_validator() {
  require_cmd go || return $?
  MAKEFLAGS= MAKEFILES= MFLAGS= GNUMAKEFLAGS= make --silent --no-print-directory -C "${SCRIPT_DIR}/go" build-validator >&2 || return $?
}

build_local_native_tools() {
  (
    local source="$1" destination="$2" package=arbuzas-tools context="" context_q="" source_archive="" source_hash="" program="" target=""
    shift 2
    build_deployment_validator || exit $?
    (( $# > 0 )) || exit 2
    for program in "$@"; do
      case "${program}" in
        arbuzas-qbittorrent-config|arbuzas-cloudflared-config|arbuzas-release-env|arbuzas-tailscale-route|arbuzas-jellyfin-bootstrap|arbuzas-qbittorrent-storage|arbuzas-deployment-validate|arbuzas-public-validate|arbuzas-netdata-dashboard|arbuzas-meshcentral-renew-cert|arbuzas-ticket-phone-bridge|arbuzas-qbittorrent-runtime|arbuzas-docker-gc) ;;
        tiny-vless-manager|tiny-vless-host-policy) package=tiny-vless-go ;;
        *) echo 'Unsupported native artifact program' >&2; exit 2 ;;
      esac
    done
    context="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-native-source.XXXXXX")" || exit $?
    printf -v context_q '%q' "${context}"
    trap "rm -rf -- ${context_q}" EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    source_archive="${context}/source.tar"
    source_hash="$(config_tools_prepare_source "${source_archive}" "${source}" "${package}")" || exit $?
    tar -xf "${source_archive}" -C "${context}" || exit $?
    rm -f -- "${source_archive}" || exit $?
    mkdir -p "${destination}" || exit $?
    for program in "$@"; do
      target="build-${program}-linux"
      [[ "${program}" != arbuzas-deployment-validate ]] || target=build-validator-linux
      MAKEFLAGS= MAKEFILES= MFLAGS= GNUMAKEFLAGS= make --silent --no-print-directory -C "${context}/go" "${target}" >&2 || exit $?
      cp "${context}/go/bin/${program}" "${destination}/${program}" || exit $?
      chmod 0755 "${destination}/${program}" || exit $?
    done
    local -a programs=()
    for program in "$@"; do programs+=("${destination}/${program}"); done
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-native "${programs[@]}" || exit $?
    if [[ "${package}" == tiny-vless-go ]]; then
      python3 - "${destination}" "${source_hash}" <<'PY' || exit $?
import hashlib, sys
from pathlib import Path
root = Path(sys.argv[1])
(root / 'tiny-vless-source.sha256').write_text(sys.argv[2] + '\n')
(root / 'tiny-vless-binaries.sha256').write_text(''.join(
    hashlib.sha256((root / name).read_bytes()).hexdigest() + '  ' + name + '\n'
    for name in ('tiny-vless-manager', 'tiny-vless-host-policy')))
for name in ('tiny-vless-source.sha256', 'tiny-vless-binaries.sha256'):
    (root / name).chmod(0o644)
PY
    fi
  )
}

stage_native_tools_to_remote() {
  (
    local local_root="$1" remote_root="" archive="" program=""
    shift
    remote_root="$(remote_shell 'umask 077; mktemp -d /tmp/arbuzas-config-tools.XXXXXX')" || exit $?
    [[ "${remote_root}" =~ ^/tmp/arbuzas-config-tools\.[A-Za-z0-9]+$ ]] || exit 1
    trap 'status=$?; [[ -z "${archive}" ]] || rm -f -- "${archive}"; if (( status != 0 )); then remote_shell "rm -rf -- $(shell_quote "${remote_root}")" || true; fi; exit "${status}"' EXIT
    remote_shell "mkdir -m 0700 '${remote_root}/native'" || exit $?
    upload_remote_file "${local_root}/arbuzas-deployment-validate" \
      "${remote_root}/native/arbuzas-deployment-validate" bootstrap-native || exit $?
    archive="$(mktemp "${TMPDIR:-/tmp}/arbuzas-native-artifacts.XXXXXX.tar")" || exit $?
    archive_tar -C "${local_root}" --exclude=arbuzas-deployment-validate -cf "${archive}" "$@" || exit $?
    upload_remote_file "${archive}" "${remote_root}/programs.tar" \
      "${remote_root}/native/arbuzas-deployment-validate" || exit $?
    local program_args=""
    for program in "$@"; do program_args+=" $(shell_quote "${remote_root}/native/${program}")"; done
    remote_shell "tar --no-same-owner -xf '${remote_root}/programs.tar' -C '${remote_root}/native'; rm -f '${remote_root}/programs.tar'; '${remote_root}/native/arbuzas-deployment-validate' artifact-native${program_args}; for program in${program_args}; do \"\${program}\" --help >/dev/null; done" || exit $?
    printf '%s\n' "${remote_root}"
  )
}

remote_target() {
  printf '%s@%s' "${ARBUZAS_USER}" "${ARBUZAS_HOST}"
}

archive_tar() {
  local -a metadata_options=(--no-xattrs)
  [[ "$(uname -s)" != Darwin ]] || metadata_options+=(--no-mac-metadata)
  COPYFILE_DISABLE=1 tar "${metadata_options[@]}" "$@"
}

run_ssh() {
  local -a args=()
  if [[ -n "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}" ]]; then
    args+=(-o StrictHostKeyChecking=yes -o "UserKnownHostsFile=${ARBUZAS_SSH_KNOWN_HOSTS_FILE}")
  fi
  if [[ -n "${ARBUZAS_SSH_PORT}" ]]; then
    args+=(-p "${ARBUZAS_SSH_PORT}")
  fi
  if (( ${#args[@]} > 0 )); then
    ssh "${args[@]}" "$@"
  else
    ssh "$@"
  fi
}

shell_quote() {
  printf '%q' "$1"
}

remote_shell() {
  local script="$1"
  {
    printf '%s\n' 'set -euo pipefail'
    printf '%s\n' "${script}"
  } | run_ssh "$(remote_target)" 'bash -s'
}

remote_root_dispatch() {
  local command="$1"
  printf '%s\n' "
    if [[ \"\$(id -u)\" -eq 0 ]]; then
      exec ${command}
    fi
    if command -v sudo >/dev/null 2>&1 && sudo -n true >/dev/null 2>&1; then
      exec sudo -n ${command}
    fi
    command -v docker >/dev/null 2>&1 || {
      echo 'root, passwordless sudo, or Docker access is required on this host' >&2
      exit 1
    }
    docker info >/dev/null 2>&1 || {
      echo 'Docker access is required for the root fallback on this host' >&2
      exit 1
    }
    echo 'sudo unavailable; using Docker root fallback via chroot' >&2
    exec docker run --rm -i --privileged \
      --pid=host --network=host --uts=host --ipc=host \
      -v /:/host -v /proc:/host/proc -v /sys:/host/sys \
      -v /dev:/host/dev -v /run:/host/run \
      '${ROOT_FALLBACK_IMAGE}' chroot /host ${command}
  "
}

remote_root_shell() {
  local script="$1"
  {
    printf '%s\n' 'set -euo pipefail'
    printf '%s\n' "${script}"
  } | run_ssh "$(remote_target)" "$(remote_root_dispatch 'bash -s')"
}

remote_inline_shell() {
  local script="$1"
  local script_base64=""
  local attempt=0

  script_base64="$(printf '%s\n' 'set -euo pipefail' "${script}" | base64 | tr -d '\n')"
  for attempt in 1 2 3; do
    if run_ssh \
      -o ConnectTimeout=15 \
      -o ServerAliveInterval=15 \
      -o ServerAliveCountMax=3 \
      "$(remote_target)" \
      "printf '%s' '${script_base64}' | base64 -d | bash -s"; then
      return 0
    fi
    if (( attempt < 3 )); then
      log "Remote command attempt ${attempt} failed on ${ARBUZAS_HOST}; retrying"
      sleep 2
    fi
  done

  return 1
}

remote_root_command() {
  local script="$1"
  local max_attempts="${2:-3}"
  local attempt=0

  [[ "${max_attempts}" =~ ^[1-9][0-9]*$ ]] || {
    echo "remote_root_command retry count must be a positive integer" >&2
    return 2
  }
  for (( attempt = 1; attempt <= max_attempts; attempt++ )); do
    if { printf '%s\n' 'set -euo pipefail' "${script}"; } | run_ssh \
      -o ConnectTimeout=15 \
      -o ServerAliveInterval=15 \
      -o ServerAliveCountMax=3 \
      "$(remote_target)" "$(remote_root_dispatch 'bash -s')"; then
      return 0
    fi
    if (( attempt < max_attempts )); then
      log "Remote root command attempt ${attempt} failed on ${ARBUZAS_HOST}; retrying"
      sleep 2
    fi
  done

  return 1
}

remote_compose_shell() {
  local remote_release_dir="$1"
  local script="$2"
  # Compose expands every service-level env_file while loading the project,
  # including root-only files for services that were not selected. Keep those
  # files private and run project parsing through the existing root boundary.
  remote_root_shell "
    if [[ '${VALIDATE_TUVUMA}' == '1' ]]; then export COMPOSE_PROFILES=tuvuma-preview; fi
    compose() {
      docker compose --project-name example.invalid --env-file '${remote_release_dir}/release.env' -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml' \"\$@\"
    }

    wait_until_ok() {
      wait_until_ok_for 90 \"\$@\"
    }

    wait_until_ok_for() {
      local timeout_seconds=\"\$1\"
      shift
      local deadline=\$((SECONDS + timeout_seconds))
      while true; do
        if \"\$@\"; then
          return 0
        fi
        if (( SECONDS >= deadline )); then
          return 1
        fi
        sleep 5
      done
    }

    ${script}
  "
}

compose_image_admission_script() {
  printf 'DEPLOYMENT_VALIDATE_REMOTE_TOOL=%q\n' "${DEPLOYMENT_VALIDATE_REMOTE_TOOL}"
  cat <<'SH'
  require_release_images() {
  local release="$1" images image model
  shift
  model="$(docker compose --project-name example.invalid --env-file "${release}/release.env" -f "${release}/infra/example.invalid/docker/compose.yml" config --format json "$@")" || return $?
  images="$(printf '%s' "$model" | "${DEPLOYMENT_VALIDATE_REMOTE_TOOL}" artifact-compose-images - "$@")" || return $?
  printf '%s' "$model" | "${DEPLOYMENT_VALIDATE_REMOTE_TOOL}" artifact-compose-programs - "$@" || return $?
  [[ -n "${images}" ]] || { echo 'No runtime image artifacts declared' >&2; return 1; }
  while IFS= read -r image; do
    [[ -n "${image}" ]] || continue
    docker image inspect "${image}" >/dev/null 2>&1 || { echo 'Required runtime image artifact is unavailable; prepare it on the active machine' >&2; return 1; }
  done <<< "${images}"
  }
SH
}

run_local_release_cleanup() {
  local protect_release_id="${1:-${ARBUZAS_RELEASE_ID}}"
  local -a cleanup_args

  [[ -f "${LOCAL_RELEASE_GC_SCRIPT}" ]] || {
    echo "missing local release cleanup helper: ${LOCAL_RELEASE_GC_SCRIPT}" >&2
    return 1
  }
  if [[ ! "${ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS}" =~ ^[0-9]+$ ]]; then
    echo "ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS must be a non-negative integer" >&2
    return 2
  fi
  if [[ ! "${ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY}" =~ ^[0-9]+$ ]]; then
    echo "ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY must be a non-negative integer" >&2
    return 2
  fi
  case "${ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN}" in
    true|false)
      ;;
    *)
      echo "ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN must be true or false" >&2
      return 2
      ;;
  esac

  cleanup_args=(
    "${LOCAL_RELEASE_GC_SCRIPT}"
    --releases-root "${LOCAL_RELEASES_ROOT}"
    --protect-release-id "${protect_release_id}"
    --max-age-hours "${ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS}"
    --keep-per-family "${ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY}"
  )
  if [[ "${ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN}" == "true" ]]; then
    cleanup_args+=(--dry-run)
  fi
  "${cleanup_args[@]}"
}

remote_run_docker_gc() {
  local mode="${1:-preview}"
  local local_root="${LOCAL_NATIVE_ARTIFACT_DIR:-}" temporary="" remote_root=""
  local dry_run_arg=""

  if [[ ! "${DOCKER_GC_RELEASE_KEEP_PER_FAMILY}" =~ ^[0-9]+$ ]]; then
    echo "DOCKER_GC_RELEASE_KEEP_PER_FAMILY must be a non-negative integer" >&2
    return 2
  fi
  case "${mode}" in
    preview)
      dry_run_arg=" --dry-run"
      ;;
    apply)
      ;;
    *)
      echo "Docker GC mode must be preview or apply" >&2
      return 2
      ;;
  esac

  (
    trap 'status=$?; [[ -z "${temporary}" ]] || rm -rf -- "${temporary}"; [[ -z "${remote_root}" ]] || remote_shell "rm -rf -- $(shell_quote "${remote_root}")" || true; exit "${status}"' EXIT
    if [[ -z "${local_root}" ]]; then
      temporary="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-gc-output.XXXXXX")" || exit $?
      local_root="${temporary}"
      build_local_native_tools "${SCRIPT_DIR}/go" "${local_root}" arbuzas-deployment-validate arbuzas-docker-gc || exit $?
    fi
    remote_root="$(stage_native_tools_to_remote "${local_root}" arbuzas-deployment-validate arbuzas-docker-gc)" || exit $?
    remote_shell "
    sudo -n '${remote_root}/native/arbuzas-docker-gc' \
      --current-link '${REMOTE_CURRENT_LINK}' \
      --releases-root '${REMOTE_RELEASES_ROOT}' \
      --state-file '${DOCKER_GC_REMOTE_STATE_FILE}' \
      --build-cache-until '${DOCKER_GC_BUILD_CACHE_UNTIL}' \
      --release-keep-per-family '${DOCKER_GC_RELEASE_KEEP_PER_FAMILY}'${dry_run_arg}
  "
  )
}

build_memory_report() {
  (
    local destination="$1"
    require_cmd go || exit $?
    mkdir -p "$(dirname "${destination}")" || exit $?
    cd "${MEMORY_REPORT_SOURCE}" || exit $?
    env GOTOOLCHAIN=go1.26.7 GOENV=off CGO_ENABLED=0 GOFLAGS= GOWORK=off GOOS="${2:-}" GOARCH="${3:-}" GOAMD64=v1 \
      go build -buildvcs=false -trimpath -ldflags='-s -w' -o "${destination}" ./cmd/arbuzas-memory-report
  )
}

remote_run_memory_report() {
  build_memory_report "${MEMORY_REPORT_LOCAL_TOOL}"
  (
    meminfo_file="$(mktemp "${TMPDIR:-/tmp}/arbuzas-meminfo.XXXXXX")"
    trap 'rm -f "${meminfo_file}"' EXIT
    run_ssh "$(remote_target)" 'cat /proc/meminfo' > "${meminfo_file}" || exit $?
    "${MEMORY_REPORT_LOCAL_TOOL}" \
      --meminfo "${meminfo_file}" --source-label "/proc/meminfo on ${ARBUZAS_HOST}"
  )
}

configure_remote_journald_limit() {
  if [[ ! "${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}" =~ ^[0-9]+[KMGTP]?$ ]]; then
    echo "ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE must be a systemd size such as 100M" >&2
    return 2
  fi

  remote_root_command "
    policy_dir='/etc/systemd/journald.conf.d'
    policy_path=\"\${policy_dir}/20-arbuzas-size.conf\"
    mkdir -p \"\${policy_dir}\"
    policy_tmp=\$(mktemp \"\${policy_dir}/.20-arbuzas-size.XXXXXX\")
    trap 'rm -f \"\${policy_tmp}\"' EXIT
    printf '%s\n' \
      '[Journal]' \
      'SystemMaxUse=${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}' \
      'RuntimeMaxUse=${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}' > \"\${policy_tmp}\"
    if [[ ! -f \"\${policy_path}\" ]] || ! cmp -s \"\${policy_tmp}\" \"\${policy_path}\"; then
      install -o root -g root -m 0644 \"\${policy_tmp}\" \"\${policy_path}\"
      systemctl restart systemd-journald.service
      journalctl --vacuum-size='${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}'
    fi
  "
}

stage_netdata_config_to_remote() {
  local remote_tmp_dir="/tmp/arbuzas-netdata.$$"
  local remote_tarball="${remote_tmp_dir}.tar"
  local local_tarball=""
  local native_stage_root=""
  local attempt=0

  [[ -d "${NETDATA_CONFIG_ROOT}" ]] || {
    echo "missing Netdata config root: ${NETDATA_CONFIG_ROOT}" >&2
    return 1
  }
  [[ -f "${NETDATA_DASHBOARD_WEB_ROOT}/index.html" && -f "${NETDATA_DASHBOARD_WEB_ROOT}/build.json" ]] || {
    echo "missing built example.invalid dashboard under ${NETDATA_DASHBOARD_WEB_ROOT}" >&2
    return 1
  }
  [[ -f "${SCRIPT_DIR}/go/cmd/arbuzas-netdata-dashboard/main.go" && \
     -f "${NETDATA_NATIVE_DASHBOARD_ROOT}/arbuzas-netdata-native-dashboard.service" && \
     -f "${NETDATA_NATIVE_DASHBOARD_ROOT}/netdata-native-dashboard.conf" ]] || {
    echo "missing native Netdata dashboard mobile adaptation under ${NETDATA_NATIVE_DASHBOARD_ROOT}" >&2
    return 1
  }
  native_stage_root="$(stage_config_tools_to_remote arbuzas-deployment-validate arbuzas-netdata-dashboard)" || return $?
  [[ "${native_stage_root}" =~ ^/tmp/arbuzas-config-tools\.[A-Za-z0-9]+$ ]] || {
    echo 'invalid native Netdata staging path' >&2
    return 1
  }
  local_tarball="$(mktemp "${TMPDIR:-/tmp}/arbuzas-netdata.XXXXXX.tar")"
  trap "rm -f -- '${local_tarball}'; remote_shell \"rm -rf -- '${native_stage_root}'\" >/dev/null 2>&1 || true; trap - RETURN" RETURN
  (
    cd "${NETDATA_CONFIG_ROOT}"
    archive_tar \
      --exclude=native-dashboard/arbuzas_netdata_native_dashboard.py \
      -cf "${local_tarball}" \
      netdata.conf go.d web/example.invalid native-dashboard
  )

  log "Staging Netdata config on ${ARBUZAS_HOST}:${remote_tmp_dir}"
  for attempt in 1 2 3; do
    if upload_remote_file "${local_tarball}" "${remote_tarball}" \
         "${native_stage_root}/native/arbuzas-deployment-validate" && \
       remote_inline_shell "
         trap 'rm -f -- \"${remote_tarball}\"' EXIT
         rm -rf '${remote_tmp_dir}'
         install -d '${remote_tmp_dir}'
         tar -C '${remote_tmp_dir}' -xf '${remote_tarball}'
         source='${native_stage_root}/native/arbuzas-netdata-dashboard'
         [[ -f \"\${source}\" && ! -L \"\${source}\" && -x \"\${source}\" ]] || { echo 'unsafe native Netdata artifact' >&2; exit 1; }
         \"\${source}\" --help >/dev/null
         install -m 0755 \"\${source}\" '${remote_tmp_dir}/native-dashboard/arbuzas-netdata-native-dashboard'
       "; then
      printf '%s\n' "${remote_tmp_dir}"
      return 0
    fi
    if (( attempt < 3 )); then
      log "Netdata config staging attempt ${attempt} failed; retrying"
      sleep 2
    fi
  done

  echo "failed to stage Netdata config on ${ARBUZAS_HOST}" >&2
  return 1
}

prepare_remote_netdata_rollback() {
  local remote_backup_root="$1"

  remote_root_command "
    rm -rf '${remote_backup_root}'
    install -d -m 0700 '${remote_backup_root}'
    if [[ -d '${NETDATA_REMOTE_CONFIG_DIR}' ]]; then
      tar -C /etc -cpf '${remote_backup_root}/netdata-config.tar' netdata
    fi
    if [[ -d '${NETDATA_REMOTE_DASHBOARD_DIR}' ]]; then
      touch '${remote_backup_root}/dashboard-present'
      tar -C '${NETDATA_REMOTE_WEB_ROOT}' -cpf '${remote_backup_root}/dashboard.tar' example.invalid
    fi
    native_entrypoints_ready=1
    for native_entrypoint in \
      '${NETDATA_REMOTE_WEB_ROOT}/index.html' \
      '${NETDATA_REMOTE_WEB_ROOT}/v3/agent.html' \
      '${NETDATA_REMOTE_WEB_ROOT}/v3/index.html' \
      '${NETDATA_REMOTE_WEB_ROOT}/v3/local-agent.html'; do
      if [[ ! -f \"\${native_entrypoint}\" || -L \"\${native_entrypoint}\" ]]; then
        native_entrypoints_ready=0
      fi
    done
    if [[ \"\${native_entrypoints_ready}\" == '1' ]]; then
      tar -C '${NETDATA_REMOTE_WEB_ROOT}' -cpf '${remote_backup_root}/native-dashboard-entrypoints.tar' \
        index.html v3/agent.html v3/index.html v3/local-agent.html
    fi
    if dpkg-query -W netdata-dashboard >/dev/null 2>&1; then
      dpkg-query -W netdata-dashboard | awk '{print \$2}' > '${remote_backup_root}/netdata-dashboard-package-version'
    fi
    if [[ -e '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' || -L '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' ]]; then
      touch '${remote_backup_root}/native-dashboard-patcher-present'
      cp -a -- '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' '${remote_backup_root}/native-dashboard-patcher'
    fi
    if [[ -e '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}' || -L '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}' ]]; then
      touch '${remote_backup_root}/native-dashboard-service-present'
      cp -a -- '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}' '${remote_backup_root}/native-dashboard-service'
    fi
    if [[ -e '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}' || -L '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}' ]]; then
      touch '${remote_backup_root}/native-dashboard-dropin-present'
      cp -a -- '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}' '${remote_backup_root}/native-dashboard-dropin'
    fi
    if systemctl cat netdata.service >/dev/null 2>&1; then
      touch '${remote_backup_root}/service-present'
      if systemctl is-active --quiet netdata.service; then
        touch '${remote_backup_root}/service-active'
      fi
      if systemctl is-enabled --quiet netdata.service; then
        touch '${remote_backup_root}/service-enabled'
      fi
    fi
    tailscale serve status --json > '${remote_backup_root}/tailscale-serve.json'
  "
}

restore_remote_netdata_rollback() {
  local remote_backup_root="$1"

  log "Recovery: restoring the previous Netdata config, dashboards, service state, and private route"
  remote_root_command "
    [[ -f '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' && ! -L '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' && -x '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' ]] || { echo 'missing native deployment validator; run install-config-tools first' >&2; exit 1; }
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' --help | grep -Fq 'netdata-route-previous FILE PORT' || { echo 'native deployment validator needs current Netdata commands; run install-config-tools first' >&2; exit 1; }
    [[ -d '${remote_backup_root}' ]] || {
      echo 'missing Netdata rollback snapshot: ${remote_backup_root}' >&2
      exit 1
    }

    if [[ -f '${remote_backup_root}/netdata-config.tar' ]]; then
      rm -rf '${NETDATA_REMOTE_CONFIG_DIR}'
      tar -C /etc -xpf '${remote_backup_root}/netdata-config.tar'
    else
      rm -rf '${NETDATA_REMOTE_CONFIG_DIR}'
    fi

    rm -rf '${NETDATA_REMOTE_DASHBOARD_DIR}'
    if [[ -f '${remote_backup_root}/dashboard-present' ]]; then
      [[ -f '${remote_backup_root}/dashboard.tar' ]] || {
        echo 'missing Netdata dashboard rollback archive' >&2
        exit 1
      }
      install -d -m 0755 '${NETDATA_REMOTE_WEB_ROOT}'
      tar -C '${NETDATA_REMOTE_WEB_ROOT}' -xpf '${remote_backup_root}/dashboard.tar'
    fi

    if [[ -x '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' ]]; then
      '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' remove \
        --web-root '${NETDATA_REMOTE_WEB_ROOT}' \
        --best-effort || true
    fi

    snapshot_dashboard_version=''
    current_dashboard_version=''
    if [[ -f '${remote_backup_root}/netdata-dashboard-package-version' ]]; then
      snapshot_dashboard_version=\$(cat '${remote_backup_root}/netdata-dashboard-package-version')
    fi
    if dpkg-query -W netdata-dashboard >/dev/null 2>&1; then
      current_dashboard_version=\$(dpkg-query -W netdata-dashboard | awk '{print \$2}')
    fi
    if [[ -f '${remote_backup_root}/native-dashboard-entrypoints.tar' && \
          \"\${snapshot_dashboard_version}\" == \"\${current_dashboard_version}\" ]]; then
      tar -C '${NETDATA_REMOTE_WEB_ROOT}' -xpf '${remote_backup_root}/native-dashboard-entrypoints.tar'
    fi

    rm -f '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}'
    if [[ -f '${remote_backup_root}/native-dashboard-patcher-present' ]]; then
      install -d -m 0755 \"\$(dirname '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}')\"
      cp -a -- '${remote_backup_root}/native-dashboard-patcher' '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}'
    fi
    rm -f '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}'
    if [[ -f '${remote_backup_root}/native-dashboard-service-present' ]]; then
      install -d -m 0755 \"\$(dirname '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}')\"
      cp -a -- '${remote_backup_root}/native-dashboard-service' '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}'
    fi
    rm -f '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}'
    if [[ -f '${remote_backup_root}/native-dashboard-dropin-present' ]]; then
      install -d -m 0755 \"\$(dirname '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}')\"
      cp -a -- '${remote_backup_root}/native-dashboard-dropin' '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}'
    else
      rmdir \"\$(dirname '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}')\" >/dev/null 2>&1 || true
    fi

    if [[ -f '${remote_backup_root}/native-dashboard-patcher-present' && \
          -x '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' && \
          \"\${snapshot_dashboard_version}\" != \"\${current_dashboard_version}\" ]]; then
      '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' apply \
        --web-root '${NETDATA_REMOTE_WEB_ROOT}' \
        --best-effort || true
    fi
    systemctl daemon-reload

    if [[ -f '${remote_backup_root}/service-present' ]]; then
      if [[ -f '${remote_backup_root}/service-enabled' ]]; then
        systemctl enable netdata.service >/dev/null
      else
        systemctl disable netdata.service >/dev/null 2>&1 || true
      fi
      if [[ -f '${remote_backup_root}/service-active' ]]; then
        systemctl restart netdata.service
      else
        systemctl stop netdata.service >/dev/null 2>&1 || true
      fi
    else
      systemctl disable --now netdata.service >/dev/null 2>&1 || true
    fi

    previous_route_state=\$('${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route-previous '${remote_backup_root}/tailscale-serve.json' '${ARBUZAS_NETDATA_PORT}')

    case \"\${previous_route_state}\" in
      absent)
        tailscale serve --yes --https ${ARBUZAS_NETDATA_PORT} off >/dev/null 2>&1 || true
        tailscale serve --yes --tcp ${ARBUZAS_NETDATA_PORT} off >/dev/null 2>&1 || true
        ;;
      legacy_tcp)
        tailscale serve --yes --https ${ARBUZAS_NETDATA_PORT} off >/dev/null 2>&1 || true
        tailscale serve --bg --yes --tcp ${ARBUZAS_NETDATA_PORT} tcp://127.0.0.1:${ARBUZAS_NETDATA_PORT}
        ;;
      exact)
        tailscale serve --yes --tcp ${ARBUZAS_NETDATA_PORT} off >/dev/null 2>&1 || true
        tailscale serve --bg --yes --https ${ARBUZAS_NETDATA_PORT} http://127.0.0.1:${ARBUZAS_NETDATA_PORT}
        ;;
      conflict)
        echo 'Netdata rollback left the pre-existing conflicting Tailscale route untouched' >&2
        ;;
      *)
        echo \"unexpected Netdata rollback route state: \${previous_route_state}\" >&2
        exit 1
        ;;
    esac

    rm -rf '${remote_backup_root}'
  "
}

cleanup_remote_netdata_rollback() {
  local remote_backup_root="$1"

  remote_root_command "rm -rf '${remote_backup_root}'"
}

install_remote_netdata() {
  local remote_stage_root="$1"

  log "Maintenance: installing Netdata and host collectors on ${ARBUZAS_HOST}"
  remote_root_command "
    [[ -f '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' && ! -L '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' && -x '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' ]] || { echo 'missing native deployment validator; run install-config-tools first' >&2; exit 1; }
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' --help | grep -Fq 'netdata-route-state FILE PORT' || { echo 'native deployment validator needs current Netdata commands; run install-config-tools first' >&2; exit 1; }
    command -v tailscale >/dev/null 2>&1 || {
      echo 'tailscale is required for private example.invalid Netdata access' >&2
      exit 1
    }

    netdata_serve_json=\$(tailscale serve status --json)
    netdata_serve_state=\$(printf '%s\\n' \"\${netdata_serve_json}\" | '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route-state - '${ARBUZAS_NETDATA_PORT}')
    netdata_serve_before=\$(printf '%s\\n' \"\${netdata_serve_json}\" | base64 | tr -d '\\n')
    case \"\${netdata_serve_state}\" in
      absent|exact|legacy_tcp)
        ;;
      *)
        echo 'Tailscale Serve port ${ARBUZAS_NETDATA_PORT} is already configured for another target; refusing to overwrite it' >&2
        exit 1
        ;;
    esac

    tmpdir=\$(mktemp -d)
    trap 'rm -rf \"\${tmpdir}\" \"\${dashboard_next:-}\" \"\${dashboard_previous:-}\" \"${remote_stage_root}\"; [[ -z \"\${patcher_next:-}\" ]] || rm -f -- \"\${patcher_next}\"' EXIT

    if command -v netdata >/dev/null 2>&1 && systemctl cat netdata.service >/dev/null 2>&1; then
      echo 'Existing Netdata Agent detected; keeping its installed package version'
    else
      command -v apt-get >/dev/null 2>&1 || {
        echo 'apt-get is required for the initial example.invalid Netdata install' >&2
        exit 1
      }
      export DEBIAN_FRONTEND=noninteractive
      apt-get update
      apt-get install -y ca-certificates curl lm-sensors smartmontools
      curl -fsSL '${NETDATA_KICKSTART_URL}' -o \"\${tmpdir}/kickstart.sh\"
      printf 'Netdata kickstart sha256: '
      sha256sum \"\${tmpdir}/kickstart.sh\" | awk '{print \$1}'
      DISABLE_TELEMETRY=1 sh \"\${tmpdir}/kickstart.sh\" \
        --stable-channel \
        --native-only \
        --non-interactive \
        --no-updates \
        --disable-telemetry
    fi

    [[ -f '${remote_stage_root}/web/example.invalid/index.html' ]] || {
      echo 'staged example.invalid dashboard is missing index.html' >&2
      exit 1
    }
    [[ -f '${remote_stage_root}/web/example.invalid/build.json' ]] || {
      echo 'staged example.invalid dashboard is missing build.json' >&2
      exit 1
    }
    [[ -f '${remote_stage_root}/native-dashboard/arbuzas-netdata-native-dashboard' && \
       -x '${remote_stage_root}/native-dashboard/arbuzas-netdata-native-dashboard' && \
       ! -L '${remote_stage_root}/native-dashboard/arbuzas-netdata-native-dashboard' ]] || {
      echo 'staged native Netdata dashboard patcher is missing' >&2
      exit 1
    }
    [[ -f '${remote_stage_root}/native-dashboard/arbuzas-netdata-native-dashboard.service' ]] || {
      echo 'staged native Netdata dashboard systemd service is missing' >&2
      exit 1
    }
    [[ -f '${remote_stage_root}/native-dashboard/netdata-native-dashboard.conf' ]] || {
      echo 'staged native Netdata dashboard systemd drop-in is missing' >&2
      exit 1
    }

    install -d -m 0755 \
      '${NETDATA_REMOTE_CONFIG_DIR}' \
      '${NETDATA_REMOTE_CONFIG_DIR}/go.d' \
      '${NETDATA_REMOTE_CONFIG_DIR}/go.d/sd'
    install -o root -g netdata -m 0644 \
      '${remote_stage_root}/netdata.conf' \
      '${NETDATA_REMOTE_CONFIG_FILE}'
    install -o root -g netdata -m 0644 \
      '${remote_stage_root}/go.d/docker.conf' \
      '${NETDATA_REMOTE_DOCKER_CONFIG_FILE}'
    install -o root -g netdata -m 0644 \
      '${remote_stage_root}/go.d/sd/docker.conf' \
      '${NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE}'
    install -o root -g netdata -m 0644 \
      '${remote_stage_root}/go.d/systemdunits.conf' \
      '${NETDATA_REMOTE_SYSTEMD_CONFIG_FILE}'

    install -d -o root -g root -m 0755 \
      \"\$(dirname '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}')\" \
      \"\$(dirname '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}')\" \
      \"\$(dirname '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}')\"
    [[ ! -L '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' && \
       ( ! -e '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' || -f '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' ) ]] || { echo 'unsafe Netdata helper destination' >&2; exit 1; }
    '${remote_stage_root}/native-dashboard/arbuzas-netdata-native-dashboard' --help >/dev/null
    patcher_next=\$(mktemp '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}.next.XXXXXX')
    install -o root -g root -m 0755 \
      '${remote_stage_root}/native-dashboard/arbuzas-netdata-native-dashboard' \
      \"\${patcher_next}\"
    mv -fT -- \"\${patcher_next}\" '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}'
    patcher_next=''
    install -o root -g root -m 0644 \
      '${remote_stage_root}/native-dashboard/arbuzas-netdata-native-dashboard.service' \
      '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}'
    install -o root -g root -m 0644 \
      '${remote_stage_root}/native-dashboard/netdata-native-dashboard.conf' \
      '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}'

    dashboard_next='${NETDATA_REMOTE_DASHBOARD_DIR}.next.'\$\$
    dashboard_previous='${NETDATA_REMOTE_DASHBOARD_DIR}.previous.'\$\$
    rm -rf "\${dashboard_next}" "\${dashboard_previous}"
    install -d -o root -g netdata -m 0755 "\${dashboard_next}"
    tar -C '${remote_stage_root}/web/example.invalid' -cf - . | \
      tar --no-same-owner -C "\${dashboard_next}" -xf -
    find "\${dashboard_next}" -type f -exec touch {} +
    if [[ -d '${NETDATA_REMOTE_DASHBOARD_DIR}' && -f '${NETDATA_REMOTE_DASHBOARD_DIR}/build.json' ]]; then
      previous_active_assets=\$(
        '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' active-assets '${NETDATA_REMOTE_DASHBOARD_DIR}/build.json'
      )
      for previous_asset in \
        '${NETDATA_REMOTE_DASHBOARD_DIR}'/app.*.js \
        '${NETDATA_REMOTE_DASHBOARD_DIR}'/app.*.css \
        '${NETDATA_REMOTE_DASHBOARD_DIR}'/native-mobile.*.js \
        '${NETDATA_REMOTE_DASHBOARD_DIR}'/native-mobile.*.css; do
        [[ -f "\${previous_asset}" && ! -L "\${previous_asset}" ]] || continue
        previous_name=\${previous_asset##*/}
        [[ "\${previous_name}" =~ ^(app|native-mobile)\.[A-Z0-9]{8}\.(js|css)$ ]] || continue
        retain_previous=0
        previous_was_active=0
        if printf '%s\n' "\${previous_active_assets}" | grep -Fxq "\${previous_name}"; then
          retain_previous=1
          previous_was_active=1
        elif [[ -n \$(find "\${previous_asset}" -mmin -1500 -print -quit) ]]; then
          retain_previous=1
        fi
        if [[ "\${retain_previous}" == '1' && ! -e "\${dashboard_next}/\${previous_name}" ]]; then
          if [[ "\${previous_was_active}" == '1' ]]; then
            cp "\${previous_asset}" "\${dashboard_next}/\${previous_name}"
          else
            cp -p "\${previous_asset}" "\${dashboard_next}/\${previous_name}"
          fi
        fi
      done
    fi
    chown -R root:netdata "\${dashboard_next}"
    find "\${dashboard_next}" -type d -exec chmod 0755 {} +
    find "\${dashboard_next}" -type f -exec chmod 0644 {} +
    if [[ -d '${NETDATA_REMOTE_DASHBOARD_DIR}' ]]; then
      mv '${NETDATA_REMOTE_DASHBOARD_DIR}' "\${dashboard_previous}"
    fi
    mv "\${dashboard_next}" '${NETDATA_REMOTE_DASHBOARD_DIR}'
    rm -rf "\${dashboard_previous}"

    '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' apply \
      --web-root '${NETDATA_REMOTE_WEB_ROOT}' \
      --manifest '${NETDATA_REMOTE_DASHBOARD_DIR}/build.json'
    systemctl daemon-reload

    rm -f /var/lib/netdata/cloud.d/claim.conf '${NETDATA_REMOTE_CONFIG_DIR}/claim.conf'

    systemctl enable netdata
    systemctl restart netdata

    deadline=\$((SECONDS + 90))
    while true; do
      if systemctl is-active --quiet netdata && \
         curl -fsS 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}/api/v1/info' >/dev/null 2>/dev/null; then
        break
      fi
      if (( SECONDS >= deadline )); then
        echo 'Netdata did not become ready on localhost after install' >&2
        exit 1
      fi
      sleep 5
    done

    netdata_https_added=0
    netdata_legacy_tcp_removed=0
    if [[ \"\${netdata_serve_state}\" == 'legacy_tcp' ]]; then
      tailscale serve --yes --tcp ${ARBUZAS_NETDATA_PORT} off
      netdata_legacy_tcp_removed=1
    fi
    if [[ \"\${netdata_serve_state}\" != 'exact' ]]; then
      if ! tailscale serve --bg --yes --https ${ARBUZAS_NETDATA_PORT} http://127.0.0.1:${ARBUZAS_NETDATA_PORT}; then
        if [[ \"\${netdata_legacy_tcp_removed}\" == '1' ]]; then
          tailscale serve --bg --yes --tcp ${ARBUZAS_NETDATA_PORT} tcp://127.0.0.1:${ARBUZAS_NETDATA_PORT} || true
        fi
        echo 'failed to publish Netdata through private Tailscale HTTPS' >&2
        exit 1
      fi
      netdata_https_added=1
    fi

    netdata_serve_after=\$(tailscale serve status --json | base64 | tr -d '\\n')
    if ! '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route-post \
         <(printf '%s' \"\${netdata_serve_before}\" | base64 -d) \
         <(printf '%s' \"\${netdata_serve_after}\" | base64 -d) \
         '${ARBUZAS_NETDATA_PORT}'; then
      if [[ \"\${netdata_https_added}\" == '1' ]]; then
        tailscale serve --yes --https ${ARBUZAS_NETDATA_PORT} off || true
      fi
      if [[ \"\${netdata_legacy_tcp_removed}\" == '1' ]]; then
        tailscale serve --bg --yes --tcp ${ARBUZAS_NETDATA_PORT} tcp://127.0.0.1:${ARBUZAS_NETDATA_PORT} || true
      fi
      echo 'failed to add the Netdata Tailscale route without changing unrelated routes' >&2
      exit 1
    fi
  " 1
}

stage_config_tools_to_remote() {
  (
    local local_root="${LOCAL_NATIVE_ARTIFACT_DIR:-}" temporary=""
    local -a programs=()
    if (( $# > 0 )); then
      programs=("$@")
    else
      while IFS= read -r program; do programs+=("${program}"); done < <(config_tools_names)
      programs+=(arbuzas-netdata-dashboard arbuzas-meshcentral-renew-cert)
    fi
    if [[ -z "${local_root}" ]]; then
      temporary="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-native-output.XXXXXX")" || exit $?
      trap 'rm -rf -- "${temporary}"' EXIT
      local_root="${temporary}"
      build_local_native_tools "${SCRIPT_DIR}/go" "${local_root}" "${programs[@]}" || exit $?
    fi
    stage_native_tools_to_remote "${local_root}" "${programs[@]}"
  )
}

config_tools_names() {
  printf '%s\n' \
    arbuzas-qbittorrent-config \
    arbuzas-cloudflared-config \
    arbuzas-release-env \
    arbuzas-tailscale-route \
    arbuzas-jellyfin-bootstrap \
    arbuzas-qbittorrent-storage \
    arbuzas-deployment-validate \
    arbuzas-public-validate
}

config_tools_recipe() {
  cat "${SCRIPT_DIR}/go/Makefile" || return $?
  cat "${SCRIPT_DIR}/deploy.sh" || return $?
  config_tools_names
}

config_tools_prepare_source() {
  local archive="$1" source_root="${2:-${SCRIPT_DIR}/go}" package="${3:-arbuzas-tools}"
  python3 - "${source_root}" "$archive" "${package}" <<'PY'
import hashlib, io, os, stat, sys, tarfile
from pathlib import Path
root, archive = Path(sys.argv[1]), Path(sys.argv[2])
if root.is_symlink() or not root.is_dir():
    raise SystemExit('unsupported configuration source entry')
rows = []
if sys.argv[3] in ('arbuzas-tools', 'tiny-vless-go'):
    go = root / 'go' if (root / 'go').exists() or (root / 'go').is_symlink() else root
    paths = [go / 'go.mod', go / 'go.sum', go / 'Makefile']
    commands = ('arbuzas-deployment-validate', 'arbuzas-qbittorrent-config',
                'arbuzas-cloudflared-config', 'arbuzas-release-env',
                'arbuzas-tailscale-route', 'arbuzas-jellyfin-bootstrap',
                'arbuzas-qbittorrent-storage', 'arbuzas-public-validate',
                'arbuzas-docker-gc', 'arbuzas-netdata-dashboard',
                'arbuzas-meshcentral-renew-cert', 'arbuzas-ticket-phone-bridge',
                'arbuzas-qbittorrent-runtime')
    if sys.argv[3] == 'tiny-vless-go':
        commands = ('tiny-vless-manager', 'tiny-vless-host-policy')
    directories = [go / 'cmd' / name for name in commands]
    parents = [go, go / 'cmd']
    directories.append(go / 'internal' / 'configutil')
    parents.append(go / 'internal')
    for parent in (*parents, *directories):
        mode = parent.lstat().st_mode
        if stat.S_ISLNK(mode) or not stat.S_ISDIR(mode):
            raise SystemExit('unsupported configuration source entry')
    for directory in directories:
        for path in sorted(directory.iterdir()):
            if path.name.endswith('_test.go'):
                continue
            if path.suffix != '.go':
                raise SystemExit('unsupported configuration source entry')
            paths.append(path)
    for path in paths:
        mode = path.lstat().st_mode
        if stat.S_ISLNK(mode) or not stat.S_ISREG(mode):
            raise SystemExit('unsupported configuration source entry')
        rows.append(('go/' + path.relative_to(go).as_posix(), path.read_bytes()))
else:
    for name in ('Cargo.toml', 'Cargo.lock', 'Dockerfile'):
        path = root / name
        info = path.lstat() if path.exists() or path.is_symlink() else None
        if info is None or stat.S_ISLNK(info.st_mode) or not stat.S_ISREG(info.st_mode):
            raise SystemExit('unsupported configuration source entry')
        rows.append((name, path.read_bytes()))
    source = root / 'src'
    info = source.lstat() if source.exists() or source.is_symlink() else None
    if info is None or stat.S_ISLNK(info.st_mode) or not stat.S_ISDIR(info.st_mode):
        raise SystemExit('unsupported configuration source entry')
    for dirpath, dirnames, filenames in os.walk(source):
        current = Path(dirpath)
        if current.is_symlink():
            raise SystemExit('unsupported configuration source entry')
        for name in list(dirnames):
            child = current / name
            mode = child.lstat().st_mode
            if stat.S_ISLNK(mode) or not stat.S_ISDIR(mode):
                raise SystemExit('unsupported configuration source entry')
        for name in filenames:
            path = current / name
            mode = path.lstat().st_mode
            if stat.S_ISLNK(mode) or not stat.S_ISREG(mode):
                raise SystemExit('unsupported configuration source entry')
            rows.append((path.relative_to(root).as_posix(), path.read_bytes()))
rows.sort()
digest = hashlib.sha256()
with tarfile.open(archive, 'w') as tar:
    for rel, data in rows:
        digest.update(rel.encode())
        digest.update(b'\0')
        digest.update(hashlib.sha256(data).digest())
        info = tarfile.TarInfo(rel)
        info.size = len(data)
        info.mode = 0o644
        info.mtime = 0
        tar.addfile(info, io.BytesIO(data))
print(digest.hexdigest())
PY
}

config_tools_cache_query() {
  local toolchain="$1" platform="$2" recipe_hash="$3" source_hash="$4"
  [[ "$toolchain" == go1.26.7 && "$platform" == linux/amd64 && "$recipe_hash" =~ ^[0-9a-f]{64}$ && "$source_hash" =~ ^[0-9a-f]{64}$ ]] || return 1
  remote_root_command "
    toolchain='$toolchain'
    platform='$platform'
    recipe_hash='$recipe_hash'
    source_hash='$source_hash'
    parent=/usr/local/libexec
    receipt=\"\${parent}/arbuzas-config-tools.receipt\"
    tools='arbuzas-qbittorrent-config arbuzas-cloudflared-config arbuzas-release-env arbuzas-tailscale-route arbuzas-jellyfin-bootstrap arbuzas-qbittorrent-storage arbuzas-deployment-validate arbuzas-public-validate'
    miss() { printf 'miss\n'; exit 0; }
    for ancestor in /usr /usr/local; do
      [[ -d \"\${ancestor}\" && ! -L \"\${ancestor}\" && \"\$(stat -c '%u:%g:%a' \"\${ancestor}\")\" == '0:0:755' ]] || miss
    done
    [[ -d \"\${parent}\" && ! -L \"\${parent}\" && \"\$(stat -c '%u:%g:%a' \"\${parent}\")\" == '0:0:755' ]] || miss
    [[ -f \"\${receipt}\" && ! -L \"\${receipt}\" && \"\$(stat -c '%u:%g:%a:%h' \"\${receipt}\")\" == '0:0:644:1' ]] || miss
    for tool in \${tools}; do
      path=\"\${parent}/\${tool}\"
      [[ -f \"\${path}\" && ! -L \"\${path}\" && \"\$(stat -c '%u:%g:%a:%h' \"\${path}\")\" == '0:0:755:1' ]] || miss
    done
    python3 - \"\${receipt}\" \"\${toolchain}\" \"\${platform}\" \"\${recipe_hash}\" \"\${source_hash}\" <<'PY' || miss
import hashlib, sys
receipt, toolchain, platform, recipe, source = sys.argv[1:6]
tools = ['arbuzas-qbittorrent-config', 'arbuzas-cloudflared-config', 'arbuzas-release-env', 'arbuzas-tailscale-route', 'arbuzas-jellyfin-bootstrap', 'arbuzas-qbittorrent-storage', 'arbuzas-deployment-validate', 'arbuzas-public-validate']
data = open(receipt, 'rb').read()
if (not data.endswith(b'\n')) or data.endswith(b'\n\n') or (b'\r' in data):
    raise SystemExit(1)
lines = data.decode().split('\n')[:-1]
if any(line != line.strip() or '  ' in line or '\t' in line for line in lines):
    raise SystemExit(1)
if lines[:4] != [f'toolchain {toolchain}', f'platform {platform}', f'recipe {recipe}', f'source {source}'] or len(lines) != 12:
    raise SystemExit(1)
parent = receipt.rsplit('/', 1)[0]
for tool, line in zip(tools, lines[4:]):
    parts = line.split(' ')
    if len(parts) != 3 or parts[:2] != ['tool', tool] or len(parts[2]) != 64 or any(c not in '0123456789abcdef' for c in parts[2]):
        raise SystemExit(1)
    blob = open(parent + '/' + tool, 'rb').read()
    if not (len(blob) >= 64 and blob[:4] == b'\x7fELF' and blob[4] == 2 and blob[5] == 1 and blob[6] == 1 and blob[16:18] in (b'\x02\x00', b'\x03\x00') and blob[18:20] == b'\x3e\x00' and blob[20:24] == b'\x01\x00\x00\x00' and blob[52:54] == b'\x40\x00' and hashlib.sha256(blob).hexdigest() == parts[2]):
        raise SystemExit(1)
PY
    printf 'hit\n'
  " 1
}

config_tools_stage_eight() {
  (
    local archive="$1" temporary="" temporary_q="" local_root="${LOCAL_NATIVE_ARTIFACT_DIR:-}"
    local -a programs=()
    while IFS= read -r program; do programs+=("${program}"); done < <(config_tools_names)
    if [[ -z "${local_root}" ]]; then
      temporary="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-native-output.XXXXXX")" || exit $?
      printf -v temporary_q '%q' "${temporary}"
      trap "rm -rf -- ${temporary_q}" EXIT
      trap 'exit 130' INT
      trap 'exit 143' TERM
      mkdir "${temporary}/source" || exit $?
      tar -xf "${archive}" -C "${temporary}/source" || exit $?
      local_root="${temporary}/native"
      build_local_native_tools "${temporary}/source" "${local_root}" "${programs[@]}" || exit $?
    fi
    stage_native_tools_to_remote "${local_root}" "${programs[@]}"
  )
}

config_tools_publish_eight() {
  local stage_root="$1" toolchain="$2" platform="$3" recipe_hash="$4" source_hash="$5"
  [[ "${stage_root}" =~ ^/tmp/arbuzas-config-tools\.[A-Za-z0-9]+$ ]] || {
    echo 'invalid native configuration staging path' >&2
    return 1
  }
  remote_root_command "
    stage_root='${stage_root}'
    toolchain='${toolchain}'
    platform='${platform}'
    recipe_hash='${recipe_hash}'
    source_hash='${source_hash}'
    install_root=''
    trap 'rm -rf -- \"\${stage_root}\"; [[ -z \"\${install_root}\" ]] || rm -rf -- \"\${install_root}\"' EXIT
    [[ -d \"\${stage_root}\" && ! -L \"\${stage_root}\" ]] || { echo 'unsafe native configuration staging directory' >&2; exit 1; }
    for ancestor in /usr /usr/local; do
      [[ -d \"\${ancestor}\" && ! -L \"\${ancestor}\" && \"\$(stat -c '%u:%g:%a' \"\${ancestor}\")\" == '0:0:755' ]] || { echo \"unsafe configuration ancestor: \${ancestor}\" >&2; exit 1; }
    done
    parent=/usr/local/libexec
    if [[ -L \"\${parent}\" ]]; then echo 'unsafe libexec directory' >&2; exit 1; fi
    if [[ ! -e \"\${parent}\" ]]; then install -d -o root -g root -m 0755 \"\${parent}\"; fi
    [[ -d \"\${parent}\" && ! -L \"\${parent}\" && \"\$(stat -c '%u:%g:%a' \"\${parent}\")\" == '0:0:755' ]] || { echo 'unsafe libexec directory' >&2; exit 1; }
    install_root=\$(mktemp -d \"\${parent}/.arbuzas-config-tools.XXXXXX\")
    chmod 0700 \"\${install_root}\"
    for tool in arbuzas-qbittorrent-config arbuzas-cloudflared-config arbuzas-release-env arbuzas-tailscale-route arbuzas-jellyfin-bootstrap arbuzas-qbittorrent-storage arbuzas-deployment-validate arbuzas-public-validate; do
      source=\"\${stage_root}/native/\${tool}\"
      destination=\"\${parent}/\${tool}\"
      [[ -f \"\${source}\" && ! -L \"\${source}\" && -x \"\${source}\" ]] || { echo \"unsafe native configuration tool: \${tool}\" >&2; exit 1; }
      if [[ -L \"\${destination}\" || ( -e \"\${destination}\" && ! -f \"\${destination}\" ) ]]; then echo \"non-regular native configuration destination: \${tool}\" >&2; exit 1; fi
      python3 - \"\${source}\" <<'PY' || { echo \"staged configuration tool is not a Linux amd64 executable: \${tool}\" >&2; exit 1; }
import sys
data = open(sys.argv[1], 'rb').read()
raise SystemExit(0 if len(data) >= 64 and data[:4] == b'\x7fELF' and data[4] == 2 and data[5] == 1 and data[6] == 1 and data[16:18] in (b'\x02\x00', b'\x03\x00') and data[18:20] == b'\x3e\x00' and data[20:24] == b'\x01\x00\x00\x00' and data[52:54] == b'\x40\x00' else 1)
PY
      hash=\$(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1], \"rb\").read()).hexdigest())' \"\${source}\")
      printf '%s\\n' \"\${hash}\" > \"\${install_root}/\${tool}.sha256\"
      install -o root -g root -m 0755 \"\${source}\" \"\${install_root}/\${tool}\"
      [[ -f \"\${install_root}/\${tool}\" && ! -L \"\${install_root}/\${tool}\" && \"\$(stat -c '%u:%g:%a:%h' \"\${install_root}/\${tool}\")\" == '0:0:755:1' ]] || { echo \"unverified staged configuration tool: \${tool}\" >&2; exit 1; }
      python3 - \"\${install_root}/\${tool}\" \"\${hash}\" <<'PY' || { echo \"unverified staged configuration tool: \${tool}\" >&2; exit 1; }
import hashlib, sys
data = open(sys.argv[1], 'rb').read()
raise SystemExit(0 if len(data) >= 64 and data[:4] == b'\x7fELF' and data[4] == 2 and data[5] == 1 and data[6] == 1 and data[16:18] in (b'\x02\x00', b'\x03\x00') and data[18:20] == b'\x3e\x00' and data[20:24] == b'\x01\x00\x00\x00' and data[52:54] == b'\x40\x00' and hashlib.sha256(data).hexdigest() == sys.argv[2] else 1)
PY
    done
    for tool in arbuzas-qbittorrent-config arbuzas-cloudflared-config arbuzas-release-env arbuzas-tailscale-route arbuzas-jellyfin-bootstrap arbuzas-qbittorrent-storage arbuzas-deployment-validate arbuzas-public-validate; do
      \"\${install_root}/\${tool}\" --help >/dev/null
    done
    receipt=\"\${parent}/arbuzas-config-tools.receipt\"
    if [[ -L \"\${receipt}\" || ( -e \"\${receipt}\" && ! -f \"\${receipt}\" ) ]]; then echo 'unsafe configuration tool receipt' >&2; exit 1; fi
    rm -f -- \"\${receipt}\"
    for tool in arbuzas-qbittorrent-config arbuzas-cloudflared-config arbuzas-release-env arbuzas-tailscale-route arbuzas-jellyfin-bootstrap arbuzas-qbittorrent-storage arbuzas-deployment-validate arbuzas-public-validate; do
      mv -fT -- \"\${install_root}/\${tool}\" \"\${parent}/\${tool}\"
      hash=\$(cat \"\${install_root}/\${tool}.sha256\")
      [[ -f \"\${parent}/\${tool}\" && ! -L \"\${parent}/\${tool}\" && \"\$(stat -c '%u:%g:%a:%h' \"\${parent}/\${tool}\")\" == '0:0:755:1' ]] || { echo \"unverified published configuration tool: \${tool}\" >&2; exit 1; }
      python3 - \"\${parent}/\${tool}\" \"\${hash}\" <<'PY' || { echo \"unverified published configuration tool: \${tool}\" >&2; exit 1; }
import hashlib, sys
data = open(sys.argv[1], 'rb').read()
raise SystemExit(0 if len(data) >= 64 and data[:4] == b'\x7fELF' and data[4] == 2 and data[5] == 1 and data[6] == 1 and data[16:18] in (b'\x02\x00', b'\x03\x00') and data[18:20] == b'\x3e\x00' and data[20:24] == b'\x01\x00\x00\x00' and data[52:54] == b'\x40\x00' and hashlib.sha256(data).hexdigest() == sys.argv[2] else 1)
PY
    done
    receipt_tmp=\$(mktemp \"\${install_root}/receipt.XXXXXX\")
    {
      printf 'toolchain %s\\n' \"\${toolchain}\"
      printf 'platform %s\\n' \"\${platform}\"
      printf 'recipe %s\\n' \"\${recipe_hash}\"
      printf 'source %s\\n' \"\${source_hash}\"
      for tool in arbuzas-qbittorrent-config arbuzas-cloudflared-config arbuzas-release-env arbuzas-tailscale-route arbuzas-jellyfin-bootstrap arbuzas-qbittorrent-storage arbuzas-deployment-validate arbuzas-public-validate; do
        printf 'tool %s %s\\n' \"\${tool}\" \"\$(cat \"\${install_root}/\${tool}.sha256\")\"
      done
    } > \"\${receipt_tmp}\"
    install -o root -g root -m 0644 \"\${receipt_tmp}\" \"\${receipt}\"
    cmp -s \"\${receipt_tmp}\" \"\${receipt}\" || { echo 'unverified configuration tool receipt' >&2; exit 1; }
    [[ -f \"\${receipt}\" && ! -L \"\${receipt}\" && \"\$(stat -c '%u:%g:%a:%h' \"\${receipt}\")\" == '0:0:644:1' ]] || { echo 'unverified configuration tool receipt' >&2; exit 1; }
  " 1
}

install_remote_config_tools() {
  (
    local archive="" source_hash="" toolchain=go1.26.7 platform=linux/amd64 recipe_hash="" decision="" stage_root="" status=0
    cleanup_config_tools() {
      status=$?
      trap - EXIT
      [[ -z "$archive" ]] || rm -f -- "$archive" || true
      [[ -z "$stage_root" ]] || remote_shell "rm -rf -- $(shell_quote "$stage_root")" || true
      exit "$status"
    }
    trap cleanup_config_tools EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    archive="$(mktemp "${TMPDIR:-/tmp}/arbuzas-config-source.XXXXXX.tar")" || exit $?
    source_hash="$(config_tools_prepare_source "$archive")" || exit 1
    [[ "$source_hash" =~ ^[0-9a-f]{64}$ ]] || { echo 'invalid configuration source identity' >&2; exit 1; }
    recipe_hash="$(config_tools_recipe | sha256sum | awk '{print $1}')" || exit $?
    decision="$(config_tools_cache_query "$toolchain" "$platform" "$recipe_hash" "$source_hash")" || exit 1
    if [[ "$decision" == hit ]]; then
      exit 0
    fi
    [[ "$decision" == miss ]] || { echo 'invalid configuration cache decision' >&2; exit 1; }
    stage_root="$(config_tools_stage_eight "$archive")" || exit 1
    rm -f -- "$archive" || true
    archive=""
    if config_tools_publish_eight "$stage_root" "$toolchain" "$platform" "$recipe_hash" "$source_hash"; then
      stage_root=""
    else
      status=$?
      exit "$status"
    fi
  )
}

stage_memory_report_config_to_remote() {
  (
    local remote_tmp_dir="/tmp/arbuzas-memory-report.$$" native_stage="" archive="" status=0
    local local_root="${LOCAL_NATIVE_ARTIFACT_DIR:-}" temporary=""
    [[ -d "${MEMORY_REPORT_CONFIG_ROOT}" ]] || exit 1
    trap 'status=$?; [[ -z "${archive}" ]] || rm -f -- "${archive}"; [[ -z "${temporary}" ]] || rm -rf -- "${temporary}"; [[ -z "${native_stage}" ]] || remote_shell "rm -rf -- $(shell_quote "${native_stage}")" || true; exit "${status}"' EXIT
    if [[ -z "${local_root}" ]]; then
      temporary="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-memory-native.XXXXXX")" || exit $?
      local_root="${temporary}"
      build_local_native_tools "${SCRIPT_DIR}/go" "${local_root}" arbuzas-deployment-validate || exit $?
      build_memory_report "${local_root}/arbuzas-memory-report" linux amd64 || exit $?
    fi
    native_stage="$(stage_native_tools_to_remote "${local_root}" arbuzas-deployment-validate arbuzas-memory-report)" || exit $?
    archive="$(mktemp "${TMPDIR:-/tmp}/arbuzas-memory-report.XXXXXX.tar")" || exit $?
    archive_tar -C "${MEMORY_REPORT_CONFIG_ROOT}" -cf "${archive}" . || exit $?
    upload_remote_file "${archive}" "${native_stage}/config.tar" "${native_stage}/native/arbuzas-deployment-validate" || exit $?
    remote_shell "
      mkdir -p '${remote_tmp_dir}/usr/local/libexec'
      tar --no-same-owner -xf '${native_stage}/config.tar' -C '${remote_tmp_dir}'
      install -m 0755 '${native_stage}/native/arbuzas-memory-report' '${remote_tmp_dir}/usr/local/libexec/arbuzas-memory-report'
    " || exit $?
    printf '%s\n' "${remote_tmp_dir}"
  )
}

install_remote_memory_report() {
  local remote_stage_root="$1"

  log "Maintenance: installing the corrected memory report service on ${ARBUZAS_HOST}"
  remote_root_command "
    [[ -r /proc/meminfo ]] || {
      echo '/proc/meminfo is required for the example.invalid memory report service' >&2
      exit 1
    }

    trap 'rm -rf \"${remote_stage_root}\"' EXIT

    '${remote_stage_root}/usr/local/libexec/arbuzas-memory-report' --format json >/dev/null
    tar -C '${remote_stage_root}' -cf - . | (umask 022; tar --no-overwrite-dir --no-same-owner --no-same-permissions -C / -xf -)
    chmod 0644 '${MEMORY_REPORT_REMOTE_DEFAULT_FILE}' '${MEMORY_REPORT_REMOTE_SERVICE_FILE}' '${MEMORY_REPORT_REMOTE_TIMER_FILE}'
    chmod 0755 '${MEMORY_REPORT_REMOTE_SCRIPT_FILE}'
    install -d -m 0755 '${MEMORY_REPORT_REMOTE_OUTPUT_DIR}'

    systemctl daemon-reload
    systemctl enable arbuzas-memory-report.timer >/dev/null
    systemctl restart arbuzas-memory-report.timer
    systemctl start arbuzas-memory-report.service

    deadline=\$((SECONDS + 30))
    while true; do
      if systemctl is-active --quiet arbuzas-memory-report.timer && \
         [[ -s '${MEMORY_REPORT_REMOTE_JSON_FILE}' ]] && \
         [[ -s '${MEMORY_REPORT_REMOTE_TEXT_FILE}' ]] && \
         [[ -s '${MEMORY_REPORT_REMOTE_PROM_FILE}' ]]; then
        break
      fi
      if (( SECONDS >= deadline )); then
        echo 'example.invalid memory report service did not publish a snapshot' >&2
        exit 1
      fi
      sleep 2
    done
  "
}

stage_thinkpad_fan_config_to_remote() {
  local remote_tmp_dir="/tmp/arbuzas-thinkpad-fan.$$"
  local thinkpad_fan_tree_base64=""
  local attempt=0

  [[ -d "${THINKPAD_FAN_CONFIG_ROOT}" ]] || {
    echo "missing ThinkPad fan config root: ${THINKPAD_FAN_CONFIG_ROOT}" >&2
    return 1
  }
  thinkpad_fan_tree_base64="$(archive_tar -C "${THINKPAD_FAN_CONFIG_ROOT}" -cf - . | base64 | tr -d '\n')"

  log "Staging ThinkPad fan config on ${ARBUZAS_HOST}:${remote_tmp_dir}"
  for attempt in 1 2 3; do
    if remote_inline_shell "
      rm -rf '${remote_tmp_dir}'
      install -d '${remote_tmp_dir}'
      printf '%s' '${thinkpad_fan_tree_base64}' | base64 -d | tar -xf - -C '${remote_tmp_dir}'
    "; then
      printf '%s\n' "${remote_tmp_dir}"
      return 0
    fi
    if (( attempt < 3 )); then
      log "ThinkPad fan config staging attempt ${attempt} failed; retrying"
      sleep 2
    fi
  done

  echo "failed to stage ThinkPad fan config on ${ARBUZAS_HOST}" >&2
  return 1
}

install_remote_thinkpad_fan() {
  local remote_stage_root="$1"

  log "Maintenance: installing the ThinkPad fan controller on ${ARBUZAS_HOST}"
  remote_root_command "
    command -v python3 >/dev/null 2>&1 || {
      echo 'python3 is required for the example.invalid ThinkPad fan controller' >&2
      exit 1
    }

    [[ -f '${THINKPAD_FAN_REMOTE_PROC_FILE}' ]] || {
      echo 'missing ThinkPad fan control path: ${THINKPAD_FAN_REMOTE_PROC_FILE}' >&2
      exit 1
    }

    trap 'rm -rf \"${remote_stage_root}\"' EXIT

    tar -C '${remote_stage_root}' -cf - . | (umask 022; tar --no-overwrite-dir --no-same-owner --no-same-permissions -C / -xf -)
    chmod 0644 '${THINKPAD_FAN_REMOTE_DEFAULT_FILE}' '${THINKPAD_FAN_REMOTE_MODPROBE_FILE}' '${THINKPAD_FAN_REMOTE_SERVICE_FILE}'
    chmod 0755 '${THINKPAD_FAN_REMOTE_SCRIPT_FILE}'

    systemctl stop arbuzas-thinkpad-fan.service >/dev/null 2>&1 || true
    printf 'watchdog 0\n' > '${THINKPAD_FAN_REMOTE_PROC_FILE}' || true
    printf 'level auto\n' > '${THINKPAD_FAN_REMOTE_PROC_FILE}' || true

    fan_control_status=\$(cat '${THINKPAD_FAN_REMOTE_PARAM_FILE}' 2>/dev/null || printf 'N')
    if [[ \"\${fan_control_status}\" != 'Y' ]]; then
      modprobe -r thinkpad_acpi
      modprobe thinkpad_acpi fan_control=1
    fi

    systemctl daemon-reload
    systemctl enable arbuzas-thinkpad-fan.service >/dev/null
    systemctl restart arbuzas-thinkpad-fan.service

    deadline=\$((SECONDS + 30))
    while true; do
      fan_control_status=\$(cat '${THINKPAD_FAN_REMOTE_PARAM_FILE}' 2>/dev/null || printf 'N')
      if systemctl is-active --quiet arbuzas-thinkpad-fan.service && [[ \"\${fan_control_status}\" == 'Y' ]]; then
        break
      fi
      if (( SECONDS >= deadline )); then
        echo 'example.invalid ThinkPad fan controller did not become ready' >&2
        exit 1
      fi
      sleep 2
    done
  "
}

automatic_docker_gc_classify() {
  local decision="" message=""
  automatic_gc_next=""
  if ! decision="$("${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" automatic-gc-policy "$@")"; then
    log "Cleanup warning: automatic cleanup cooldown could not be checked; skipping cleanup without affecting the release"
    return 1
  fi
  IFS=$'\t' read -r automatic_gc_next message <<< "${decision}"
  case "${automatic_gc_next}" in
    check|skip|apply|stamp|done) ;;
    *) return 1 ;;
  esac
  if [[ -n "${message}" ]]; then
    log "${message}"
  fi
}

run_automatic_remote_docker_gc() {
  local cooldown_status="" automatic_gc_next="" outcome="ok"
  automatic_docker_gc_classify interval "${DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS}" || return 0
  [[ "${automatic_gc_next}" == "check" ]] || return 0
  if ! cooldown_status="$(remote_root_command "
    now=\$(date +%s)
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' automatic-gc-due '${DOCKER_GC_AUTOMATIC_STAMP_FILE}' \"\${now}\" '${DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS}'
  " 1 | tail -n 1 | tr -d '\r\n')"; then
    outcome="failed"
  fi
  automatic_docker_gc_classify cooldown "${outcome}" "${cooldown_status}" || return 0
  [[ "${automatic_gc_next}" == "apply" ]] || return 0
  outcome="ok"
  if ! remote_run_docker_gc apply; then
    outcome="failed"
  fi
  automatic_docker_gc_classify applied "${outcome}" "${ARBUZAS_HOST}" || return 0
  [[ "${automatic_gc_next}" == "stamp" ]] || return 0
  outcome="ok"
  if ! remote_root_command "
    stamp_tmp=\$(mktemp '${DOCKER_GC_REMOTE_STATE_DIR}/.automatic-success.XXXXXX')
    trap 'rm -f \"\${stamp_tmp}\"' EXIT
    date +%s > \"\${stamp_tmp}\"
    install -o root -g root -m 0600 \"\${stamp_tmp}\" '${DOCKER_GC_AUTOMATIC_STAMP_FILE}'
  " 1; then
    outcome="failed"
  fi
  automatic_docker_gc_classify stamped "${outcome}" || return 0
}

upload_remote_file() {
  local local_path="$1"
  local remote_path="$2"
  local remote_path_q=""
  local finalizer="${3:-${DEPLOYMENT_VALIDATE_REMOTE_TOOL}}"
  local finalizer_q=""
  local receipt="" upload_size="" upload_hash="" bootstrap=0
  build_deployment_validator || return $?
  receipt="$("${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" upload-receipt "${local_path}")" || return $?
  [[ "${receipt}" =~ ^[0-9]+\ [a-f0-9]{64}$ ]] || { echo 'invalid native upload receipt' >&2; return 1; }
  read -r upload_size upload_hash <<< "${receipt}"
  if [[ "${finalizer}" == bootstrap-native ]]; then
    bootstrap=1
    [[ "${remote_path}" =~ ^/tmp/arbuzas-config-tools\.[A-Za-z0-9]+/native/arbuzas-deployment-validate$ ]] || return 1
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-native "${local_path}" || return $?
  fi

  remote_path_q="$(shell_quote "${remote_path}")"
  finalizer_q="$(shell_quote "${finalizer}")"

  run_ssh \
    -o ConnectTimeout=15 \
    -o ServerAliveInterval=15 \
    -o ServerAliveCountMax=3 \
    "$(remote_target)" \
    "set -euo pipefail;
     if [[ '${bootstrap}' != 1 ]]; then
     [[ -f ${finalizer_q} && ! -L ${finalizer_q} && -x ${finalizer_q} ]] || {
       echo 'missing native upload finalizer; run install-config-tools first' >&2; exit 1;
     };
     ${finalizer_q} --help | grep -Fq 'upload-finalize STAGING_DIR SOURCE DESTINATION LENGTH SHA256' || {
       echo 'native upload finalizer needs current commands; run install-config-tools first' >&2; exit 1;
     };
     fi;
     umask 077;
     remote_path=${remote_path_q};
     remote_dir=\$(dirname -- \"\${remote_path}\");
     mkdir -p \"\${remote_dir}\";
     [[ -d \"\${remote_dir}\" && ! -L \"\${remote_dir}\" ]] || {
       echo \"refusing unsafe remote upload directory: \${remote_dir}\" >&2;
       exit 1;
     };
     if [[ -e \"\${remote_path}\" || -L \"\${remote_path}\" ]]; then
       [[ -f \"\${remote_path}\" && ! -L \"\${remote_path}\" ]] || {
         echo \"refusing unsafe remote upload target: \${remote_path}\" >&2;
         exit 1;
       };
     fi;
     staging_dir=\$(mktemp -d \"\${remote_dir}/.arbuzas-upload.XXXXXXXX\");
     chmod 0700 \"\${staging_dir}\";
     staged_path=\"\${staging_dir}/payload\";
     cleanup_upload() {
       rm -f -- \"\${staged_path}\";
       rmdir -- \"\${staging_dir}\" 2>/dev/null || true;
     };
     trap cleanup_upload EXIT;
     trap 'exit 1' HUP INT TERM;
     : > \"\${staged_path}\";
     chmod 0600 \"\${staged_path}\";
     cat > \"\${staged_path}\";
     if [[ '${bootstrap}' == 1 ]]; then
       python3 - \"\${staged_path}\" '${upload_size}' '${upload_hash}' <<'BOOTSTRAP_PY'
import hashlib, os, stat, sys
filename, length, expected = sys.argv[1:]
with os.fdopen(os.open(filename, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), 'rb') as source:
    info = os.fstat(source.fileno())
    if not stat.S_ISREG(info.st_mode) or stat.S_IMODE(info.st_mode) != 0o600 or info.st_size != int(length):
        raise SystemExit('refusing incomplete native bootstrap')
    header = source.read(64)
    if len(header) != 64 or header[:6] != b'\\x7fELF\\x02\\x01' or header[18:20] != b'\\x3e\\x00':
        raise SystemExit('native bootstrap is not Linux amd64')
    source.seek(0)
    digest = hashlib.sha256()
    for block in iter(lambda: source.read(65536), b''):
        digest.update(block)
    actual = digest.hexdigest()
    if actual != expected:
        raise SystemExit('refusing changed native bootstrap')
BOOTSTRAP_PY
       chmod 0755 \"\${staged_path}\";
       mv -f -- \"\${staged_path}\" \"\${remote_path}\";
       \"\${remote_path}\" --help >/dev/null;
     else
       ${finalizer_q} upload-finalize \
         \"\${staging_dir}\" \"\${staged_path}\" \"\${remote_path}\" '${upload_size}' '${upload_hash}';
     fi;" \
    < "${local_path}"
}

usage() {
  cat <<'EOF'
Usage: deploy.sh ACTION [options]

Actions:
  check-local-build  Check local Docker build/export readiness without building or contacting the live host
  deploy            Prepare, build, activate, and validate a release on the live host
  validate          Validate the active or requested release on the live host
  rollback          Point /etc/example.invalid/current at a previous release and redeploy it
  cleanup-docker    Preview the bounded Docker image, release, and build-cache cleanup policy; use --apply to delete
  memory-report     Report corrected host memory pressure and provider-like cached-inclusive memory from /proc/meminfo
  install-memory-report   Install the corrected host memory report service and timer on the live host
  install-config-tools    Install native configuration programs without changing settings or services
  validate-memory-report  Validate the corrected host memory report service, timer, and latest snapshot
  install-netdata   Install Netdata plus hardware monitoring packages on the live host and publish it privately over Tailscale
  validate-netdata  Validate the live Netdata host install, private Tailscale access, and expected host charts
  install-thinkpad-fan   Install the example.invalid ThinkPad fan controller on the live host
  validate-thinkpad-fan  Validate the live ThinkPad fan controller and current control mode
  mirror-pull       Pull deployment variables and secrets from the host into the local plaintext mirror
  mirror-audit      Compare the local host mirror with the host and report drift before deploy
  mirror-push       Push local host mirror changes to the host when the host has not drifted
  deploy-config     Push local mirror changes and restart/reload only affected services; no build or release upload

Options:
  --release-id VALUE
  --services NAME[,NAME...]
  --validation-profile fast|standard|full
  --ssh-host HOST
  --ssh-user USER
  --ssh-port PORT
  --ssh-known-hosts-file PATH
  --env-file PATH
  --apply            Apply cleanup-docker candidates (preview is the default)

Services:
  train_bot, train_tunnel, satiksme_bot, satiksme_analyzer, satiksme_tunnel, ticket_phone_bridge,
  ticket_remote_spacetime_sidecar, ticket_remote, ticket_remote_tunnel,
  qbittorrent, qbittorrent_housekeeper,
  jellyfin,
  tuvuma, tuvuma_tunnel (preview; explicit selection and verified energy cap required),
  tiny_vless (separate Compose project; explicit selection required to recreate)
EOF
}

array_contains() {
  local needle="$1"
  shift || true
  local item
  for item in "$@"; do
    if [[ "${item}" == "${needle}" ]]; then
      return 0
    fi
  done
  return 1
}

append_unique() {
  local array_name="$1"
  local value="$2"
  local current_len=0
  local index
  local item
  eval "current_len=\${#${array_name}[@]}"
  for (( index = 0; index < current_len; index++ )); do
    eval "item=\${${array_name}[${index}]}"
    if [[ "${item}" == "${value}" ]]; then
      return 0
    fi
  done
  eval "${array_name}[${current_len}]=\$value"
}

trim_whitespace() {
  local value="$1"
  value="${value#"${value%%[![:space:]]*}"}"
  value="${value%"${value##*[![:space:]]}"}"
  printf '%s\n' "${value}"
}

validate_validation_profile() {
  case "${VALIDATION_PROFILE}" in
    fast|standard|full)
      ;;
    *)
      echo "Unknown validation profile: ${VALIDATION_PROFILE}; expected fast, standard, or full" >&2
      exit 2
      ;;
  esac
}

validate_qbittorrent_fixed_parameters() {
  local actual=""
  local expected=""
  local name=""
  for name in \
    ARBUZAS_QBITTORRENT_WEBUI_PORT \
    ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT \
    ARBUZAS_QBITTORRENT_PEER_PORT \
    ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT \
    ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME; do
    case "${name}" in
      ARBUZAS_QBITTORRENT_WEBUI_PORT) expected=18080 ;;
      ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT) expected=24680 ;;
      ARBUZAS_QBITTORRENT_PEER_PORT) expected=45123 ;;
      ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT) expected=24680 ;;
      ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME) expected=example.invalid ;;
    esac
    eval "actual=\${${name}}"
    if [[ "${actual}" != "${expected}" ]]; then
      echo "${name} is fixed at ${expected} for the managed qBittorrent config (found: ${actual})" >&2
      exit 2
    fi
  done
}

validate_jellyfin_fixed_parameters() {
  local actual=""
  local expected=""
  local name=""
  for name in \
    ARBUZAS_JELLYFIN_HOST_PORT \
    ARBUZAS_JELLYFIN_INTERNAL_PORT \
    ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT \
    ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME; do
    case "${name}" in
      ARBUZAS_JELLYFIN_HOST_PORT) expected=18096 ;;
      ARBUZAS_JELLYFIN_INTERNAL_PORT) expected=8096 ;;
      ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT) expected=29096 ;;
      ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME) expected=example.invalid ;;
    esac
    eval "actual=\${${name}}"
    if [[ "${actual}" != "${expected}" ]]; then
      echo "${name} is fixed at ${expected} for the managed Jellyfin service (found: ${actual})" >&2
      exit 2
    fi
  done
}

is_known_service() {
  local service_name="$1"
  array_contains "${service_name}" "${ALL_SERVICES[@]}"
}



resolve_requested_services() {
  case "${action}" in deploy|validate|rollback) ;; *) return 0 ;; esac
  local plan="" key="" values="" index=0
  local -a keys=(targeted compose diagnostic validation build pull tunnels all all_tunnels)
  build_deployment_validator || return $?
  plan="$("${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" service-plan \
    "${VALIDATION_PROFILE}" ${REQUESTED_SERVICES[@]+"${REQUESTED_SERVICES[@]}"})" || return $?
  while IFS=$'\t' read -r key values; do
    if [[ "${key}" != "${keys[index]:-}" ]]; then
      echo 'Invalid native service plan' >&2
      return 2
    fi
    case "${key}" in
      targeted)
        case "${values}" in 0|1) TARGETED_MODE="${values}" ;; *) return 2 ;; esac
        ;;
      compose) IFS=' ' read -r -a COMPOSE_TARGET_SERVICES <<< "${values}" ;;
      diagnostic) IFS=' ' read -r -a DIAGNOSTIC_SERVICES <<< "${values}" ;;
      validation)
        [[ "${values}" =~ ^[01](\ [01]){8}$ ]] || return 2
        read -r VALIDATE_TRAIN VALIDATE_SATIKSME VALIDATE_TICKET_PHONE_BRIDGE VALIDATE_TICKET_REMOTE \
          VALIDATE_QBITTORRENT VALIDATE_JELLYFIN VALIDATE_MESHCENTRAL VALIDATE_TINY_VLESS VALIDATE_TUVUMA <<< "${values}"
        ;;
      build) IFS=' ' read -r -a COMPOSE_BUILD_SERVICES <<< "${values}" ;;
      pull) IFS=' ' read -r -a COMPOSE_PULL_SERVICES <<< "${values}" ;;
      tunnels) IFS=' ' read -r -a COMPOSE_TUNNEL_SERVICES <<< "${values}" ;;
      all) IFS=' ' read -r -a COMPOSE_ALL_SERVICES <<< "${values}" ;;
      all_tunnels) IFS=' ' read -r -a COMPOSE_ALL_TUNNEL_SERVICES <<< "${values}" ;;
    esac
    index=$((index + 1))
  done <<< "${plan}"
  [[ "${index}" == 9 ]] || { echo 'Incomplete native service plan' >&2; return 2; }
}

populate_current_diagnostic_services() {
  IFS=' ' read -r -a "$1" <<< "${DIAGNOSTIC_SERVICES[*]-}"
}

compose_service_args() {
  if (( $# > 0 )); then printf ' %s' "$@"; fi
}

compose_target_service_args() {
  compose_service_args ${COMPOSE_TARGET_SERVICES[@]+"${COMPOSE_TARGET_SERVICES[@]}"}
}

compose_target_service_args_without_tunnels() {
  local service_name
  for service_name in ${COMPOSE_TARGET_SERVICES[@]+"${COMPOSE_TARGET_SERVICES[@]}"}; do
    array_contains "${service_name}" ${COMPOSE_TUNNEL_SERVICES[@]+"${COMPOSE_TUNNEL_SERVICES[@]}"} && continue
    printf ' %s' "${service_name}"
  done
}

compose_target_tunnel_service_args() {
  (( TARGETED_MODE == 1 )) || return 0
  compose_service_args ${COMPOSE_TUNNEL_SERVICES[@]+"${COMPOSE_TUNNEL_SERVICES[@]}"}
}

compose_all_service_args() {
  compose_service_args ${COMPOSE_ALL_SERVICES[@]+"${COMPOSE_ALL_SERVICES[@]}"}
}

compose_all_tunnel_service_args() {
  compose_service_args ${COMPOSE_ALL_TUNNEL_SERVICES[@]+"${COMPOSE_ALL_TUNNEL_SERVICES[@]}"}
}

compose_build_service_args() {
  compose_service_args ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}
}

compose_pull_service_args() {
  compose_service_args ${COMPOSE_PULL_SERVICES[@]+"${COMPOSE_PULL_SERVICES[@]}"}
}

targeted_service_selected() {
  local wanted="$1"
  local service_name

  if (( TARGETED_MODE == 0 )); then
    return 0
  fi

  for service_name in ${COMPOSE_TARGET_SERVICES[@]+"${COMPOSE_TARGET_SERVICES[@]}"}; do
    if [[ "${service_name}" == "${wanted}" ]]; then
      return 0
    fi
  done

  return 1
}

tiny_vless_deployment_selected() {
  local service_name

  # Unscoped application deploys validate the external VPN component but do
  # not recreate it. A restart requires an explicit tiny_vless selection.
  (( TARGETED_MODE == 1 )) || return 1
  for service_name in "${REQUESTED_SERVICES[@]}"; do
    [[ "${service_name}" == "tiny_vless" ]] && return 0
  done
  return 1
}

require_tuvuma_budget_verification() {
  (( VALIDATE_TUVUMA == 1 )) || return 0
  case "${action}" in deploy|rollback) ;; *) return 0 ;; esac
  if [[ "${TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED:-}" != "40000" ]]; then
    echo 'Tuvuma deployment requires verified 40000-TeV account monthly spending protection. After verifying the saved provider limit, set TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED=40000; this flag does not configure a limit.' >&2
    return 1
  fi
}

tiny_vless_manager_source_dir() {
  local release_id="${1:-${ARBUZAS_RELEASE_ID}}"
  printf '%s/infra/example.invalid/tiny-vless' "${REMOTE_RELEASES_ROOT}/${release_id}"
}

prepare_remote_tiny_vless_native_at_source() {
  local source_dir="$1"
  local remote_script="source_dir=$(shell_quote "${source_dir}")"
  remote_script+=$'\n'
  remote_script+="$(cat <<'REMOTE_TINY_NATIVE'
source_dir=$(readlink -f "$source_dir")
[[ -d "$source_dir" ]] || exit 1
release_root=$(dirname "$(dirname "$(dirname "$source_dir")")")
native_root="$release_root/generated/native"
[[ ! -L "$release_root/generated" && ! -L "$native_root" ]] || exit 1
go_root="$release_root/tools/example.invalid/go"
# Retained Cargo source must not select the old producer in a current Go release.
if [[ -f "$go_root/Makefile" ]] && grep -Eq '^OPS_PROGRAMS[[:space:]]*:=[^#]*[[:space:]]tiny-vless-manager([[:space:]]|$)' "$go_root/Makefile"; then
  source_hash=$(python3 - "$go_root" <<'PY'
import hashlib, stat, sys
from pathlib import Path
root = Path(sys.argv[1])
directories = [root / 'cmd' / name for name in ('tiny-vless-manager', 'tiny-vless-host-policy')]
directories.append(root / 'internal' / 'configutil')
for parent in (root.parent.parent, root.parent, root, root / 'cmd', root / 'internal', *directories):
    if not stat.S_ISDIR(parent.lstat().st_mode) or parent.is_symlink():
        raise SystemExit('unsupported configuration source entry')
paths = [root / name for name in ('go.mod', 'go.sum', 'Makefile')]
for directory in directories:
    for path in sorted(directory.iterdir()):
        if path.name.endswith('_test.go'): continue
        if path.suffix != '.go': raise SystemExit('unsupported configuration source entry')
        paths.append(path)
digest = hashlib.sha256()
for path in sorted(paths):
    if not stat.S_ISREG(path.lstat().st_mode) or path.is_symlink():
        raise SystemExit('unsupported configuration source entry')
    digest.update(('go/' + path.relative_to(root).as_posix()).encode() + b'\0')
    digest.update(hashlib.sha256(path.read_bytes()).digest())
print(digest.hexdigest())
PY
  ) || exit $?
else
  [[ ! -L "$source_dir/rust" ]] || exit 1
  for path in Cargo.toml Cargo.lock src/main.rs src/manager.rs; do
    [[ -f "$source_dir/rust/$path" && ! -L "$source_dir/rust/$path" ]] || exit 1
  done
  [[ -z $(find "$source_dir/rust/src" -type l -print -quit) ]] || exit 1
  source_hash=$(cd "$source_dir/rust" && { printf '%s\n' rust:1.94-bookworm; sha256sum Cargo.toml Cargo.lock; find src -type f -print0 | sort -z | xargs -0 sha256sum; } | sha256sum | cut -d' ' -f1)
fi
cache_valid() {
  local root="${1:-$native_root}" strict_owner="${2:-1}"
  [[ -f "$root/tiny-vless-source.sha256" && ! -L "$root/tiny-vless-source.sha256" && $(cat "$root/tiny-vless-source.sha256") == "$source_hash" ]] || return 1
  [[ -f "$root/tiny-vless-binaries.sha256" && ! -L "$root/tiny-vless-binaries.sha256" ]] || return 1
  for bin in tiny-vless-manager tiny-vless-host-policy; do
    [[ -f "$root/$bin" && ! -L "$root/$bin" && -x "$root/$bin" ]] || return 1
    [[ "$strict_owner" != 1 || $(stat -c '%u:%g:%a' "$root/$bin") == 0:0:755 ]] || return 1
    [[ $(od -An -tx1 -N6 "$root/$bin" | tr -d ' \n') == 7f454c460201 ]] || return 1
    [[ $(od -An -tx1 -j18 -N2 "$root/$bin" | tr -d ' \n') == 3e00 ]] || return 1
  done
  (cd "$root" && sha256sum tiny-vless-manager tiny-vless-host-policy | cmp -s - tiny-vless-binaries.sha256)
}
if cache_valid; then exit 0; fi
cache_valid "$native_root" 0 || { echo 'missing or invalid prebuilt Tiny-VLESS artifacts; build the release on the active machine' >&2; exit 1; }
"$native_root/tiny-vless-manager" --help >/dev/null
"$native_root/tiny-vless-host-policy" --help >/dev/null
stage_root=$(mktemp -d /tmp/tiny-vless-native.XXXXXX)
install_root=''
trap 'rm -rf -- "$stage_root"; [[ -z "$install_root" ]] || sudo -n rm -rf -- "$install_root"' EXIT
trap 'exit 143' TERM
trap 'exit 130' INT
mkdir "$stage_root/native"
cp "$native_root/tiny-vless-manager" "$native_root/tiny-vless-host-policy" "$native_root/tiny-vless-source.sha256" "$native_root/tiny-vless-binaries.sha256" "$stage_root/native/"
sudo -n install -d -o root -g root -m 0755 "$release_root/generated" "$native_root"
install_root=$(sudo -n mktemp -d "$native_root/.tiny-vless-install.XXXXXX")
sudo -n chmod 0755 "$install_root"
for file in tiny-vless-manager tiny-vless-host-policy tiny-vless-source.sha256 tiny-vless-binaries.sha256; do
  mode=0755
  [[ "$file" != *.sha256 ]] || mode=0644
  sudo -n install -o root -g root -m "$mode" "$stage_root/native/$file" "$install_root/$file"
done
cache_valid "$install_root" || exit 1
for file in tiny-vless-manager tiny-vless-host-policy tiny-vless-binaries.sha256 tiny-vless-source.sha256; do
  sudo -n mv -T "$install_root/$file" "$native_root/$file"
done
cache_valid || exit 1
REMOTE_TINY_NATIVE
)"
  remote_shell "${remote_script}" || return $?
}

run_remote_tiny_vless_manager_at_source() {
  local manager_action="$1"
  local source_dir="$2"
  local validation_level="${3:-${VALIDATION_PROFILE}}"
  local manager_path=""
  local manager_prefix=""
  local source_kind=""
  local level_args=""
  local action_args=""

  source_dir="$(remote_shell "readlink -f $(shell_quote "${source_dir}")")" || return $?
  [[ -n "${source_dir}" ]] || return 1
  source_kind="$(remote_shell "
    [[ -d $(shell_quote "${source_dir}") ]] || exit 1
    manifest=$(shell_quote "${source_dir}/rust/Cargo.toml")
    go_recipe=$(shell_quote "${source_dir%/infra/example.invalid/tiny-vless}/tools/example.invalid/go/Makefile")
    if [[ -L \"\${manifest}\" || ( -e \"\${manifest}\" && ! -f \"\${manifest}\" ) ]]; then
      echo 'invalid tiny-vless native manifest in release' >&2
      exit 1
    elif [[ -f \"\${manifest}\" ]] || {
      [[ -f \"\${go_recipe}\" ]] && grep -Eq '^OPS_PROGRAMS[[:space:]]*:=[^#]*[[:space:]]tiny-vless-manager([[:space:]]|$)' \"\${go_recipe}\"
    }; then
      printf '%s\\n' native
    else
      [[ -f $(shell_quote "${source_dir}/manage.py") && ! -L $(shell_quote "${source_dir}/manage.py") ]] || exit 1
      printf '%s\\n' historical
    fi
  ")" || return $?
  case "${source_kind}" in
    native)
      prepare_remote_tiny_vless_native_at_source "${source_dir}" || return $?
      manager_path="${source_dir%/infra/example.invalid/tiny-vless}/generated/native/tiny-vless-manager"
      ;;
    historical)
      # Retained releases without Rust keep their frozen rollback owner.
      manager_path="${source_dir}/manage.py"
      manager_prefix="python3 "
      ;;
    *) return 1 ;;
  esac
  if [[ "${manager_action}" == "validate" ]]; then
    level_args=" --level $(shell_quote "${validation_level}")"
  fi
  if [[ "${manager_action}" == "deploy" ]]; then
    action_args=" --defer-rollback"
  fi
  remote_root_command "
    [[ -f $(shell_quote "${manager_path}") && ! -L $(shell_quote "${manager_path}") ]] || {
      echo 'missing tiny-vless component manager in release' >&2
      exit 1
    }
    if [[ '${source_kind}' == historical ]]; then
      # The frozen owner has no build recipe. Admit its one pinned runtime
      # artifact before allowing its historical deploy/rollback coordination.
      if grep -Eq '^[[:space:]]*build:' $(shell_quote "${source_dir}/docker-compose.yml"); then echo 'Historical VPN release declares a build; refusing server compilation' >&2; exit 1; fi
      images=\$(docker compose --project-name tiny-vless --env-file /etc/example.invalid/env/tiny-vless.env -f $(shell_quote "${source_dir}/docker-compose.yml") config --images) || exit \$?
      [[ -n \"\${images}\" ]] || exit 1
      while IFS= read -r image; do docker image inspect \"\${image}\" >/dev/null || exit \$?; done <<< \"\${images}\"
    fi
    ${manager_prefix}$(shell_quote "${manager_path}") $(shell_quote "${manager_action}") \\
      --source-dir $(shell_quote "${source_dir}")${level_args}${action_args}
  " 1
}

run_remote_tiny_vless_manager() {
  local manager_action="$1"
  local release_id="${2:-${ARBUZAS_RELEASE_ID}}"
  local validation_level="${3:-${VALIDATION_PROFILE}}"
  run_remote_tiny_vless_manager_at_source \
    "${manager_action}" \
    "$(tiny_vless_manager_source_dir "${release_id}")" \
    "${validation_level}"
}

adopt_remote_tiny_vless() {
  tiny_vless_deployment_selected || return 0
  run_remote_tiny_vless_manager adopt
}

deploy_remote_tiny_vless() {
  tiny_vless_deployment_selected || return 0
  run_remote_tiny_vless_manager deploy
}

commit_remote_tiny_vless() {
  tiny_vless_deployment_selected || return 0
  run_remote_tiny_vless_manager commit
}

rollback_remote_tiny_vless() {
  tiny_vless_deployment_selected || return 0
  run_remote_tiny_vless_manager rollback
}

abort_remote_tiny_vless() {
  tiny_vless_deployment_selected || return 0
  run_remote_tiny_vless_manager abort
}

deploy_remote_tiny_vless_from_release() {
  local release_id="$1"
  tiny_vless_deployment_selected || return 0
  run_remote_tiny_vless_manager deploy "${release_id}"
}

validate_remote_tiny_vless_workload_health() {
  local remote_release_dir="${1:-${REMOTE_CURRENT_LINK}}"
  local level="${2:-${VALIDATION_PROFILE}}"
  if run_remote_tiny_vless_manager_at_source \
    validate \
    "${remote_release_dir}/infra/example.invalid/tiny-vless" \
    "${level}"; then
    return 0
  fi
  mark_remote_validation_failed
  return 1
}

resolve_remote_release_dir() {
  local target_release_id="${1:-${requested_release_id}}"
  if [[ -n "${target_release_id}" ]]; then
    printf '%s\n' "${REMOTE_RELEASES_ROOT}/${target_release_id}"
  else
    printf '%s\n' "${REMOTE_CURRENT_LINK}"
  fi
}

collect_remote_validation_diagnostics() {
  local diagnostics_release_dir="$1"
  shift || true
  local services=("$@")
  local service_args=""

  for service_name in ${services[@]+"${services[@]}"}; do
    service_args+=" ${service_name}"
  done

  remote_compose_shell "${diagnostics_release_dir}" "
    compose ps >&2 || true
    for service_name in${service_args}; do
      case \"\${service_name}\" in tuvuma|tuvuma_tunnel) continue ;; esac
      echo \"--- logs: \${service_name} ---\" >&2
      compose logs --tail=80 \"\${service_name}\" >&2 || true
    done
  " || true
}

mark_remote_validation_failed() {
  REMOTE_VALIDATION_FAILED=1
}

return_remote_validation_status() {
  (( ${REMOTE_VALIDATION_FAILED:-0} == 0 ))
}

validate_remote_probe() {
  local probe_release_dir="$1"
  local label="$2"
  local script="$3"
  shift 3
  local services=("$@")

  log "Validate: ${label}"
  if ! remote_compose_shell "${probe_release_dir}" "${script}"; then
    log "Validation failed: ${label}"
    mark_remote_validation_failed
    collect_remote_validation_diagnostics "${probe_release_dir}" ${services[@]+"${services[@]}"}
    return 1
  fi
}

validate_remote_host_probe() {
  local diagnostics_release_dir="$1"
  local label="$2"
  local script="$3"
  shift 3
  local services=("$@")

  log "Validate: ${label}"
  if ! remote_shell "${script}"; then
    log "Validation failed: ${label}"
    mark_remote_validation_failed
    collect_remote_validation_diagnostics "${diagnostics_release_dir}" ${services[@]+"${services[@]}"}
    return 1
  fi
}

validate_remote_root_probe() {
  local diagnostics_release_dir="$1"
  local label="$2"
  local script="$3"
  shift 3
  local services=("$@")

  log "Validate: ${label}"
  if ! remote_root_shell "${script}"; then
    log "Validation failed: ${label}"
    mark_remote_validation_failed
    collect_remote_validation_diagnostics "${diagnostics_release_dir}" ${services[@]+"${services[@]}"}
    return 1
  fi
}

wait_until_local_ok() {
  local deadline=$((SECONDS + 90))
  while true; do
    if "$@"; then
      return 0
    fi
    if (( SECONDS >= deadline )); then
      return 1
    fi
    sleep 5
  done
}


resolve_remote_tailnet_self_name() {
  local hostname=""

  hostname="$(
    remote_inline_shell "
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' tailnet-self-name
    " 2>/dev/null | tail -n 1 | tr -d '\r\n[:space:]'
  )" || return 1

  [[ -n "${hostname}" ]] || return 1
  printf '%s\n' "${hostname}"
}

validate_remote_netdata() {
  local tailnet_dns_name=""

  log "Validate: netdata service active"
  remote_root_command "
    deadline=\$((SECONDS + 90))
    while true; do
      if systemctl is-active --quiet netdata; then
        break
      fi
      if (( SECONDS >= deadline )); then
        echo 'netdata service is not active' >&2
        exit 1
      fi
      sleep 5
    done
  "

  log "Validate: netdata local API responds"
  remote_root_command "
    deadline=\$((SECONDS + 90))
    while true; do
      if curl -fsS 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}/api/v1/info' >/dev/null 2>/dev/null; then
        break
      fi
      if (( SECONDS >= deadline )); then
        echo 'Netdata local API did not answer on 127.0.0.1:${ARBUZAS_NETDATA_PORT}' >&2
        exit 1
      fi
      sleep 5
    done
  "

  log "Validate: the shared dashboard API contract returns current data"
  remote_root_command "
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-api 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}'
  "

  log "Validate: Netdata stays private, unclaimed, and opted out of telemetry"
  remote_root_command "
    [[ ! -f /var/lib/netdata/cloud.d/claim.conf ]]
    [[ ! -f '${NETDATA_REMOTE_CONFIG_DIR}/claim.conf' ]]
    [[ -f '${NETDATA_REMOTE_CONFIG_DIR}/.opt-out-from-anonymous-statistics' ]]
  "

  log "Validate: Netdata keeps focused host-service collection and Docker polling disabled"
  remote_root_command "
    [[ -f '${NETDATA_REMOTE_DOCKER_CONFIG_FILE}' ]] || {
      echo 'missing Netdata Docker override: ${NETDATA_REMOTE_DOCKER_CONFIG_FILE}' >&2
      exit 1
    }
    [[ -f '${NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE}' ]] || {
      echo 'missing Netdata Docker service-discovery override: ${NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE}' >&2
      exit 1
    }
    [[ -f '${NETDATA_REMOTE_SYSTEMD_CONFIG_FILE}' ]] || {
      echo 'missing Netdata systemd units config: ${NETDATA_REMOTE_SYSTEMD_CONFIG_FILE}' >&2
      exit 1
    }
    grep -F 'disabled: yes' '${NETDATA_REMOTE_DOCKER_CONFIG_FILE}' >/dev/null
    grep -F 'disabled: yes' '${NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE}' >/dev/null
    grep -F 'name: kitty-gration-core' '${NETDATA_REMOTE_SYSTEMD_CONFIG_FILE}' >/dev/null
  "

  log "Validate: the native Netdata dashboard is responsive and package-update resilient"
  remote_root_command "
    [[ -x '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' && \
       ! -L '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' ]] || {
      echo 'missing safe native Netdata dashboard patcher' >&2
      exit 1
    }
    [[ -f '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}' && \
       ! -L '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}' ]] || {
      echo 'missing native Netdata dashboard systemd service' >&2
      exit 1
    }
    [[ -f '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}' && \
       ! -L '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}' ]] || {
      echo 'missing native Netdata dashboard systemd drop-in' >&2
      exit 1
    }
    [[ \$(stat -c '%u:%g:%a' '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}') == '0:0:755' ]]
    [[ \$(stat -c '%u:%g:%a' '${NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE}') == '0:0:644' ]]
    [[ \$(stat -c '%u:%g:%a' '${NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN}') == '0:0:644' ]]
    systemctl show --value --property=Wants netdata.service | tr ' ' '\n' | \
      grep -Fx 'arbuzas-netdata-native-dashboard.service' >/dev/null
    systemctl show --value --property=After netdata.service | tr ' ' '\n' | \
      grep -Fx 'arbuzas-netdata-native-dashboard.service' >/dev/null
    '${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' check \
      --web-root '${NETDATA_REMOTE_WEB_ROOT}'

    netdata_package_verify=\$(mktemp)
    trap 'rm -f \"\${netdata_package_verify}\"' EXIT
    dpkg --verify netdata-dashboard > \"\${netdata_package_verify}\" || true
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-native '${NETDATA_REMOTE_WEB_ROOT}' \"\${netdata_package_verify}\" 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}'
  "

  log "Validate: the shared example.invalid dashboard is installed and served"
  remote_root_command "
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-dashboard '${NETDATA_REMOTE_DASHBOARD_DIR}' 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}/example.invalid/'
  "

  log "Validate: netdata binds only to loopback"
  remote_root_command "
    netdata_pid=\$(systemctl show --value --property=MainPID netdata)
    [[ \"\${netdata_pid}\" =~ ^[1-9][0-9]*$ ]] || {
      echo 'Netdata has no active main process' >&2
      exit 1
    }
    netdata_listeners=\$(ss -ltnpH 'sport = :${ARBUZAS_NETDATA_PORT}' | grep -F \"pid=\${netdata_pid},\" || true)
    [[ -n \"\${netdata_listeners}\" ]] || {
      echo 'Netdata is not listening on port ${ARBUZAS_NETDATA_PORT}' >&2
      exit 1
    }
    unexpected_netdata_listeners=\$(
      printf '%s\n' \"\${netdata_listeners}\" |
        awk '{print \$4}' |
        grep -Ev '^(127\\.0\\.0\\.1|\\[::1\\]):${ARBUZAS_NETDATA_PORT}$' || true
    )
    if [[ -n \"\${unexpected_netdata_listeners}\" ]]; then
      printf 'Netdata has non-loopback listeners:\n%s\n' \"\${unexpected_netdata_listeners}\" >&2
      exit 1
    fi
  "

  log "Validate: Netdata charts cover the host, disks, containers, and core services"
  remote_root_command "
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-charts 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}/api/v1/info' 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}/api/v1/charts' \"\$(docker ps --filter 'label=com.docker.compose.project=example.invalid' --format '{{.Names}}' | sort | tr '\\n' ',')\"
  "

  log "Validate: current Netdata restart logs stay free of Docker collector activity"
  remote_root_command "
    invocation_id=\$(systemctl show --value --property=InvocationID netdata)
    [[ -n \"\${invocation_id}\" ]] || {
      echo 'failed to resolve the active Netdata invocation id' >&2
      exit 1
    }
    docker_log_matches=\$(journalctl _SYSTEMD_INVOCATION_ID=\"\${invocation_id}\" --namespace=netdata --no-pager | grep -E 'collector=docker|/images/json|/containers/json' || true)
    if [[ -n \"\${docker_log_matches}\" ]]; then
      printf '%s\n' \"\${docker_log_matches}\" >&2
      echo 'Netdata still logged Docker collector activity after restart' >&2
      exit 1
    fi
  "

  log "Validate: Tailscale Serve publishes the exact private Netdata HTTPS proxy"
  remote_root_command "
    netdata_serve_json=\$(tailscale serve status --json)
    printf '%s' \"\${netdata_serve_json}\" | '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route - '${ARBUZAS_NETDATA_PORT}'
  "

  tailnet_dns_name="$(resolve_remote_tailnet_self_name)" || {
    echo "failed to resolve the example.invalid Tailscale DNS name" >&2
    exit 1
  }

  log "Validate: netdata is reachable from this operator machine at https://${tailnet_dns_name}:${ARBUZAS_NETDATA_PORT}"
  if ! wait_until_local_ok curl -fsS "https://${tailnet_dns_name}:${ARBUZAS_NETDATA_PORT}/api/v1/info" >/dev/null 2>&1; then
    echo "Netdata did not answer over Tailscale at https://${tailnet_dns_name}:${ARBUZAS_NETDATA_PORT}/api/v1/info" >&2
    exit 1
  fi
  native_netdata_html="$(curl -fsS "https://${tailnet_dns_name}:${ARBUZAS_NETDATA_PORT}/")" || {
    echo "Native Netdata dashboard did not answer over Tailscale HTTPS" >&2
    exit 1
  }
  if ! grep -F 'width=device-width' <<< "${native_netdata_html}" >/dev/null || \
     ! grep -F 'data-kitty-netdata-mobile="stylesheet"' <<< "${native_netdata_html}" >/dev/null || \
     ! grep -F 'data-kitty-netdata-mobile="script"' <<< "${native_netdata_html}" >/dev/null; then
    echo "Native Netdata dashboard did not serve its responsive viewport over Tailscale HTTPS" >&2
    exit 1
  fi
  if ! curl -fsS "https://${tailnet_dns_name}:${ARBUZAS_NETDATA_PORT}/example.invalid/" | grep -F 'example.invalid Operations' >/dev/null; then
    echo "example.invalid dashboard did not render its server-owned shell over Tailscale HTTPS" >&2
    exit 1
  fi
}

validate_remote_memory_report() {
  log "Validate: corrected memory report service files are installed"
  remote_root_command "
    [[ -f '${MEMORY_REPORT_REMOTE_SERVICE_FILE}' ]] || {
      echo 'missing memory report service file: ${MEMORY_REPORT_REMOTE_SERVICE_FILE}' >&2
      exit 1
    }
    [[ -f '${MEMORY_REPORT_REMOTE_TIMER_FILE}' ]] || {
      echo 'missing memory report timer file: ${MEMORY_REPORT_REMOTE_TIMER_FILE}' >&2
      exit 1
    }
    [[ -f '${MEMORY_REPORT_REMOTE_DEFAULT_FILE}' ]] || {
      echo 'missing memory report defaults file: ${MEMORY_REPORT_REMOTE_DEFAULT_FILE}' >&2
      exit 1
    }
    [[ -x '${MEMORY_REPORT_REMOTE_SCRIPT_FILE}' ]] || {
      echo 'missing executable memory report script: ${MEMORY_REPORT_REMOTE_SCRIPT_FILE}' >&2
      exit 1
    }
  "

  log "Validate: corrected memory report timer is active"
  remote_root_command "
    systemctl is-enabled --quiet arbuzas-memory-report.timer
    systemctl is-active --quiet arbuzas-memory-report.timer
  "

  log "Validate: corrected memory report publishes real pressure and cache separately"
  remote_root_command "
    systemctl start arbuzas-memory-report.service
    [[ -s '${MEMORY_REPORT_REMOTE_JSON_FILE}' ]] || {
      echo 'missing memory report JSON output: ${MEMORY_REPORT_REMOTE_JSON_FILE}' >&2
      exit 1
    }
    [[ -s '${MEMORY_REPORT_REMOTE_TEXT_FILE}' ]] || {
      echo 'missing memory report text output: ${MEMORY_REPORT_REMOTE_TEXT_FILE}' >&2
      exit 1
    }
    [[ -s '${MEMORY_REPORT_REMOTE_PROM_FILE}' ]] || {
      echo 'missing memory report metrics output: ${MEMORY_REPORT_REMOTE_PROM_FILE}' >&2
      exit 1
    }
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' memory-report '${MEMORY_REPORT_REMOTE_JSON_FILE}'
    grep -F 'Source of truth:' '${MEMORY_REPORT_REMOTE_TEXT_FILE}' >/dev/null
    grep -F 'arbuzas_memory_real_pressure_percent' '${MEMORY_REPORT_REMOTE_PROM_FILE}' >/dev/null
  "
}

validate_remote_thinkpad_fan() {
  log "Validate: ThinkPad fan controller service active"
  remote_root_command "
    systemctl is-active --quiet arbuzas-thinkpad-fan.service
  "

  log "Validate: ThinkPad fan controller files are installed and manual control is enabled"
  remote_root_command "
    [[ -f '${THINKPAD_FAN_REMOTE_SERVICE_FILE}' ]] || {
      echo 'missing ThinkPad fan controller service file: ${THINKPAD_FAN_REMOTE_SERVICE_FILE}' >&2
      exit 1
    }
    [[ -f '${THINKPAD_FAN_REMOTE_DEFAULT_FILE}' ]] || {
      echo 'missing ThinkPad fan controller defaults file: ${THINKPAD_FAN_REMOTE_DEFAULT_FILE}' >&2
      exit 1
    }
    [[ -f '${THINKPAD_FAN_REMOTE_MODPROBE_FILE}' ]] || {
      echo 'missing ThinkPad fan controller modprobe file: ${THINKPAD_FAN_REMOTE_MODPROBE_FILE}' >&2
      exit 1
    }
    [[ -x '${THINKPAD_FAN_REMOTE_SCRIPT_FILE}' ]] || {
      echo 'missing executable ThinkPad fan controller script: ${THINKPAD_FAN_REMOTE_SCRIPT_FILE}' >&2
      exit 1
    }
    grep -Fx 'options thinkpad_acpi fan_control=1' '${THINKPAD_FAN_REMOTE_MODPROBE_FILE}' >/dev/null
    [[ \$(cat '${THINKPAD_FAN_REMOTE_PARAM_FILE}' 2>/dev/null) == 'Y' ]]
  "

  log "Validate: ThinkPad fan controller matches the expected mode for the current temperature"
  remote_root_command "
    temp_file=\$(ls ${THINKPAD_FAN_REMOTE_TEMP_GLOB} 2>/dev/null | head -n 1)
    [[ -n \"\${temp_file}\" ]] || {
      echo 'missing ThinkPad CPU temperature sensor' >&2
      exit 1
    }
    temp_c=\$(awk '{printf \"%.1f\", \$1/1000}' \"\${temp_file}\")
    fan_state=\$(cat '${THINKPAD_FAN_REMOTE_PROC_FILE}')
    level=\$(printf '%s\n' \"\${fan_state}\" | awk -F': *' '/^level:/ {gsub(/^[[:space:]]+|[[:space:]]+$/, \"\", \$2); print \$2}')
    if awk 'BEGIN { exit !('"\"\${temp_c}\""' >= '"${ARBUZAS_FAN_ENTER_AUTO_C}"') }'; then
      [[ \"\${level}\" == 'auto' ]] || {
        echo \"unexpected ThinkPad fan level \${level} for temp \${temp_c}C; expected auto\" >&2
        exit 1
      }
    elif awk 'BEGIN { exit !('"\"\${temp_c}\""' <= '"${ARBUZAS_FAN_EXIT_AUTO_C}"') }'; then
      [[ \"\${level}\" == '1' ]] || {
        echo \"unexpected ThinkPad fan level \${level} for temp \${temp_c}C; expected level 1\" >&2
        exit 1
      }
    else
      [[ \"\${level}\" == '1' || \"\${level}\" == 'auto' ]] || {
        echo \"unexpected ThinkPad fan level \${level} for temp \${temp_c}C; expected level 1 or auto\" >&2
        exit 1
      }
    fi
  "
}

copy_tree_into_release() {
  local path="$1"
  (
    cd "${REPO_ROOT}" || exit $?
    archive_tar \
      --exclude='node_modules' \
      --exclude='target' \
      --exclude="${path}/.artifacts" \
      --exclude="${path}/.codex-tmp" \
      --exclude='.DS_Store' \
      --exclude="${path}/.env" \
      --exclude="${path}/.env.*" \
      --exclude="${path}/.gradle" \
      --exclude="${path}/.kotlin" \
      --exclude="${path}/.pytest_cache" \
      --exclude="${path}/.venv" \
      --exclude='__pycache__' \
      --exclude="${path}/bin" \
      --exclude='tools/example.invalid/go/bin' \
      --exclude="${path}/bot" \
      --exclude="${path}/build" \
      --exclude="${path}/dogfood-output" \
      --exclude="${path}/node_modules" \
      --exclude="${path}/ops/evidence" \
      --exclude="${path}/output" \
      --exclude="${path}/state" \
      --exclude="${path}/*.env" \
      --exclude="${path}/*.secret" \
      --exclude="${path}/*.db" \
      --exclude="${path}/*.db.lock" \
      --exclude="${path}/*.instance.lock" \
      --exclude="${path}/data/*.db" \
      --exclude="${path}/data/*.db.lock" \
      --exclude="${path}/data/catalog" \
      --exclude="${path}/data/public-bundles" \
      --exclude="${path}/data/schedules/*.json" \
      --exclude="${path}/spacetimedb/dist" \
      --exclude="${path}/web-client/dist" \
      --exclude="${path}/spacetime-sidecar/dist" \
      --exclude='workloads/tuvuma/server/dist' \
      --exclude='workloads/tuvuma/design' \
      --exclude='workloads/train-bot/internal/web/static/live-client.js' \
      --exclude="${path}/tmp" \
      --exclude="${path}/web-client/src/generated" \
      -cf - "${path}"
  ) | (
    cd "${ARBUZAS_RELEASE_DIR}" || exit $?
    tar -xf -
  )
}

compute_release_source_commit() {
  if git -C "${REPO_ROOT}" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    git -C "${REPO_ROOT}" rev-parse HEAD 2>/dev/null || printf 'nogit\n'
  else
    printf 'nogit\n'
  fi
}

compute_release_source_dirty() {
  local source_status=""
  if ! git -C "${REPO_ROOT}" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    printf 'unknown\n'
    return
  fi
  source_status="$(git -C "${REPO_ROOT}" status --porcelain --untracked-files=all -- infra/example.invalid/docker infra/example.invalid/qbittorrent infra/example.invalid/jellyfin infra/example.invalid/tiny-vless tools/example.invalid test_arbuzas_deploy_contract.sh test_ticket_phone_bridge_hardening.sh workloads/shared-go workloads/shared-rust workloads/shared-web workloads/train-bot workloads/satiksme-bot workloads/ticket-remote workloads/qbittorrent-housekeeper workloads/tuvuma)" || return $?
  if [[ -n "${source_status}" ]]; then
    printf 'dirty\n'
  else
    printf 'clean\n'
  fi
}

enforce_release_source_policy() {
  local source_dirty message=""
  source_dirty="$(compute_release_source_dirty)" || return $?
  message="$("${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" release-source-admission "${VALIDATION_PROFILE}" "${source_dirty}" "${ARBUZAS_ALLOW_DIRTY_FAST_RELEASE:-0}")" || return $?
  if [[ -n "${message}" ]]; then
    log "${message}"
  fi
}

compute_release_source_sha256() {
  require_cmd go || return $?
  MAKEFLAGS= MAKEFILES= MFLAGS= GNUMAKEFLAGS= make --silent --no-print-directory -C "${SCRIPT_DIR}/go" build-release-source >&2 || return $?
  "${SCRIPT_DIR}/go/bin/arbuzas-release-source-native" "${ARBUZAS_RELEASE_DIR}"
}

validate_release_identity_values() {
  case "${ARBUZAS_RELEASE_SOURCE_DIRTY}" in
    clean | dirty | unknown) ;;
    *)
      echo "Invalid ARBUZAS_RELEASE_SOURCE_DIRTY=${ARBUZAS_RELEASE_SOURCE_DIRTY}; expected clean, dirty, or unknown" >&2
      return 1
      ;;
  esac
  if ! [[ "${ARBUZAS_RELEASE_SOURCE_SHA256}" =~ ^[0-9a-f]{64}$ ]]; then
    echo "Invalid ARBUZAS_RELEASE_SOURCE_SHA256=${ARBUZAS_RELEASE_SOURCE_SHA256}; expected 64 lowercase hex characters" >&2
    return 1
  fi
}

prepare_local_release_metadata() {
  local runtime_ids runtime_uid runtime_gid
  local ticket_service_event_token="${ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN:-}"
  runtime_ids="$(remote_inline_shell "printf '%s:%s\\n' \"\$(id -u)\" \"\$(id -g)\"")" || return $?
  IFS=: read -r runtime_uid runtime_gid <<< "${runtime_ids}"
  [[ "${runtime_uid}" =~ ^[1-9][0-9]*$ && "${runtime_gid}" =~ ^[1-9][0-9]*$ ]] || {
    echo "Unable to resolve a positive runtime UID/GID for ${ARBUZAS_USER} on ${ARBUZAS_HOST}" >&2
    return 1
  }
  ARBUZAS_QBITTORRENT_PUID="${runtime_uid}"
  ARBUZAS_QBITTORRENT_PGID="${runtime_gid}"
  ARBUZAS_JELLYFIN_PUID="${runtime_uid}"
  ARBUZAS_JELLYFIN_PGID="${runtime_gid}"

  copy_tree_into_release "tools/example.invalid" || return $?

  ARBUZAS_RELEASE_SOURCE_COMMIT="$(compute_release_source_commit)" || return $?
  ARBUZAS_RELEASE_SOURCE_DIRTY="$(compute_release_source_dirty)" || return $?
  ARBUZAS_RELEASE_SOURCE_SHA256="$(compute_release_source_sha256)" || return $?
  validate_release_identity_values || return $?

  # An unrelated service deployment must retain Ticket's private logging token.
  if [[ -z "${ticket_service_event_token}" ]]; then
    bash "${HOST_MIRROR_SCRIPT}" permissions --profile "${HOST_MIRROR_PROFILE}" --mirror-root "${HOST_MIRROR_ROOT}" || return $?
    ticket_service_event_token="$(python3 - "${HOST_MIRROR_ROOT}/etc/example.invalid/current/release.env" "${previous_release_id:-}" <<'PY'
import os
import stat
import sys

path, expected_release = sys.argv[1:]
if not expected_release:
    sys.exit("Cannot preserve service token without the active release identity")
try:
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), encoding="utf-8") as source:
        metadata = os.fstat(source.fileno())
        if not stat.S_ISREG(metadata.st_mode) or stat.S_IMODE(metadata.st_mode) & 0o077:
            sys.exit("Service-token snapshot must be a private regular file; run mirror-pull")
        text = source.read()
except (OSError, UnicodeError):
    sys.exit("Cannot read service-token snapshot; run mirror-pull")
keys = {"ARBUZAS_RELEASE_ID": [], "ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN": []}
for line in text.splitlines():
    key, separator, value = line.partition("=")
    if separator and key in keys:
        keys[key].append(value)
if any(len(values) != 1 for values in keys.values()):
    sys.exit("Invalid service-token snapshot; run mirror-pull")
if keys["ARBUZAS_RELEASE_ID"][0] != expected_release:
    sys.exit("Stale service-token snapshot; run mirror-pull")
sys.stdout.write(keys["ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN"][0])
PY
)" || return $?
  fi

  (
    umask 077
    cat > "${ARBUZAS_RELEASE_DIR}/release.env" <<EOF
ARBUZAS_RELEASE_ID=${ARBUZAS_RELEASE_ID}
ARBUZAS_RELEASE_SOURCE_COMMIT=${ARBUZAS_RELEASE_SOURCE_COMMIT}
ARBUZAS_RELEASE_SOURCE_DIRTY=${ARBUZAS_RELEASE_SOURCE_DIRTY}
ARBUZAS_RELEASE_SOURCE_SHA256=${ARBUZAS_RELEASE_SOURCE_SHA256}
ARBUZAS_TZ=${ARBUZAS_TZ}
ARBUZAS_TRAIN_BOT_PORT=${ARBUZAS_TRAIN_BOT_PORT}
ARBUZAS_SATIKSME_BOT_PORT=${ARBUZAS_SATIKSME_BOT_PORT}
ARBUZAS_TICKET_REMOTE_PORT=${ARBUZAS_TICKET_REMOTE_PORT}
ARBUZAS_QBITTORRENT_WEBUI_PORT=${ARBUZAS_QBITTORRENT_WEBUI_PORT}
ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT=${ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT}
ARBUZAS_QBITTORRENT_PEER_PORT=${ARBUZAS_QBITTORRENT_PEER_PORT}
ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT=${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}
ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME=${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}
ARBUZAS_QBITTORRENT_PUID=${ARBUZAS_QBITTORRENT_PUID}
ARBUZAS_QBITTORRENT_PGID=${ARBUZAS_QBITTORRENT_PGID}
ARBUZAS_JELLYFIN_HOST_PORT=${ARBUZAS_JELLYFIN_HOST_PORT}
ARBUZAS_JELLYFIN_INTERNAL_PORT=${ARBUZAS_JELLYFIN_INTERNAL_PORT}
ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT=${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}
ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME=${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}
ARBUZAS_JELLYFIN_PUID=${ARBUZAS_JELLYFIN_PUID}
ARBUZAS_JELLYFIN_PGID=${ARBUZAS_JELLYFIN_PGID}
ARBUZAS_TICKET_PHONE_ADB_TARGET=${ARBUZAS_TICKET_PHONE_ADB_TARGET}
ARBUZAS_TICKET_TUNNEL_UID=${ARBUZAS_TICKET_TUNNEL_UID}
ARBUZAS_TICKET_TUNNEL_GID=${ARBUZAS_TICKET_TUNNEL_GID}
ARBUZAS_MESHCENTRAL_HOST_PORT=${ARBUZAS_MESHCENTRAL_HOST_PORT}
ARBUZAS_MESHCENTRAL_HOSTNAME=${ARBUZAS_MESHCENTRAL_HOSTNAME}
ARBUZAS_MESHCENTRAL_IMAGE=${ARBUZAS_MESHCENTRAL_IMAGE}
ARBUZAS_TRAIN_BOT_HOSTNAME=${ARBUZAS_TRAIN_BOT_HOSTNAME}
ARBUZAS_SATIKSME_BOT_HOSTNAME=${ARBUZAS_SATIKSME_BOT_HOSTNAME}
ARBUZAS_TICKET_REMOTE_HOSTNAME=${ARBUZAS_TICKET_REMOTE_HOSTNAME}
ARBUZAS_TICKET_REMOTE_AUTH_MODE=${ARBUZAS_TICKET_REMOTE_AUTH_MODE:-spacetime}
ARBUZAS_TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN=${ARBUZAS_TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN:-}
ARBUZAS_TICKET_REMOTE_CF_ACCESS_AUDIENCE=${ARBUZAS_TICKET_REMOTE_CF_ACCESS_AUDIENCE:-}
ARBUZAS_TICKET_REMOTE_SPACETIME_AUTH_ISSUER=${ARBUZAS_TICKET_REMOTE_SPACETIME_AUTH_ISSUER:-https://auth.spacetimedb.com/oidc}
ARBUZAS_TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID=${ARBUZAS_TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID:-}
ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN=${ticket_service_event_token}
OPERATIONAL_LOGGING_HOST=${OPERATIONAL_LOGGING_HOST:-https://maincloud.spacetimedb.com}
OPERATIONAL_LOGGING_DATABASE=${OPERATIONAL_LOGGING_DATABASE:-operational-logging-prod}
ARBUZAS_CLOUDFLARED_IMAGE=${ARBUZAS_CLOUDFLARED_IMAGE}
ARBUZAS_TICKET_CLOUDFLARED_IMAGE=${ARBUZAS_TICKET_CLOUDFLARED_IMAGE}
EOF
  ) || return $?
  chmod 0600 "${ARBUZAS_RELEASE_DIR}/release.env"
}

prepare_local_release_bundle() {
  log "Preparing local release bundle ${ARBUZAS_RELEASE_ID}"
  rm -rf "${ARBUZAS_RELEASE_DIR}" || return $?
  mkdir -p "${ARBUZAS_RELEASE_DIR}/generated/cloudflared" || return $?

  copy_tree_into_release "infra/example.invalid/docker" || return $?
  copy_tree_into_release "infra/example.invalid/host-security" || return $?
  copy_tree_into_release "infra/example.invalid/qbittorrent" || return $?
  copy_tree_into_release "infra/example.invalid/jellyfin" || return $?
  copy_tree_into_release "infra/example.invalid/meshcentral" || return $?
  copy_tree_into_release "infra/example.invalid/tiny-vless" || return $?
  copy_tree_into_release "workloads/shared-go" || return $?
  copy_tree_into_release "workloads/shared-rust" || return $?
  copy_tree_into_release "workloads/shared-web" || return $?
  copy_tree_into_release "workloads/train-bot" || return $?
  copy_tree_into_release "workloads/satiksme-bot" || return $?
  copy_tree_into_release "workloads/ticket-remote" || return $?
  copy_tree_into_release "workloads/qbittorrent-housekeeper" || return $?
  copy_tree_into_release "workloads/tuvuma" || return $?

  prepare_local_release_metadata
}

copy_tree_into_fast_release_overlay() {
  local path="$1"

  if array_contains "${path}" ${FAST_RELEASE_OVERLAY_PATHS[@]+"${FAST_RELEASE_OVERLAY_PATHS[@]}"}; then
    return
  fi
  copy_tree_into_release "${path}" || return $?
  append_unique FAST_RELEASE_OVERLAY_PATHS "${path}"
}

prepare_local_fast_release_overlay() {
  local service_name

  log "Preparing selected-service release overlay ${ARBUZAS_RELEASE_ID}"
  rm -rf "${ARBUZAS_RELEASE_DIR}" || return $?
  mkdir -p "${ARBUZAS_RELEASE_DIR}" || return $?
  FAST_RELEASE_OVERLAY_PATHS=()

  copy_tree_into_fast_release_overlay "infra/example.invalid/docker" || return $?
  if (( VALIDATE_TINY_VLESS == 1 )); then
    copy_tree_into_fast_release_overlay "infra/example.invalid/tiny-vless" || return $?
  fi
  for service_name in ${COMPOSE_TARGET_SERVICES[@]+"${COMPOSE_TARGET_SERVICES[@]}"}; do
    case "${service_name}" in
      train_bot)
        copy_tree_into_fast_release_overlay "workloads/shared-go" || return $?
        copy_tree_into_fast_release_overlay "workloads/shared-rust" || return $?
        copy_tree_into_fast_release_overlay "workloads/shared-web" || return $?
        copy_tree_into_fast_release_overlay "workloads/train-bot" || return $?
        ;;
      satiksme_bot|satiksme_analyzer)
        copy_tree_into_fast_release_overlay "workloads/shared-go" || return $?
        copy_tree_into_fast_release_overlay "workloads/shared-rust" || return $?
        copy_tree_into_fast_release_overlay "workloads/shared-web" || return $?
        copy_tree_into_fast_release_overlay "workloads/satiksme-bot" || return $?
        ;;
      ticket_remote_spacetime_sidecar|ticket_hdr_transformer|ticket_remote)
        copy_tree_into_fast_release_overlay "workloads/ticket-remote" || return $?
        ;;
      qbittorrent|qbittorrent_housekeeper)
        copy_tree_into_fast_release_overlay "infra/example.invalid/host-security" || return $?
        copy_tree_into_fast_release_overlay "infra/example.invalid/qbittorrent" || return $?
        copy_tree_into_fast_release_overlay "workloads/qbittorrent-housekeeper" || return $?
        ;;
      jellyfin)
        copy_tree_into_fast_release_overlay "infra/example.invalid/host-security" || return $?
        copy_tree_into_fast_release_overlay "infra/example.invalid/qbittorrent" || return $?
        copy_tree_into_fast_release_overlay "infra/example.invalid/jellyfin" || return $?
        ;;
      meshcentral)
        copy_tree_into_fast_release_overlay "infra/example.invalid/meshcentral" || return $?
        ;;
      tuvuma|tuvuma_tunnel)
        copy_tree_into_fast_release_overlay "workloads/tuvuma" || return $?
        ;;
      train_tunnel|satiksme_tunnel|ticket_phone_bridge|ticket_remote_tunnel)
        ;;
      *)
        echo "No fast release overlay mapping for service: ${service_name}" >&2
        return 2
        ;;
    esac
  done

  prepare_local_release_metadata || return $?
  append_unique FAST_RELEASE_OVERLAY_PATHS "tools/example.invalid"
  append_unique FAST_RELEASE_OVERLAY_PATHS "release.env"
}

prepare_remote_ticket_runtime_permissions() {
  local explicit_service_selection=0
  if [[ "${1:-}" == "--selected-services" ]]; then
    explicit_service_selection=1
    shift
  fi
  local train_selected=0
  local satiksme_selected=0
  local meshcentral_selected=0
  local service_name=""
  if (( explicit_service_selection == 1 )); then
    for service_name in "$@"; do
      case "${service_name}" in
        train_bot|train_tunnel)
          train_selected=1
          ;;
        satiksme_bot|satiksme_analyzer|satiksme_tunnel)
          satiksme_selected=1
          ;;
        meshcentral)
          meshcentral_selected=1
          ;;
      esac
    done
  else
    if (( TARGETED_MODE == 0 || VALIDATE_TRAIN == 1 )); then
      train_selected=1
    fi
    if (( TARGETED_MODE == 0 || VALIDATE_SATIKSME == 1 )); then
      satiksme_selected=1
    fi
    if (( TARGETED_MODE == 0 )) || targeted_service_selected meshcentral; then
      meshcentral_selected=1
    fi
  fi
  remote_root_command "
    secure_private_file() {
      local path=\"\$1\"
      local owner=\"\$2\"
      if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
        [[ -f \"\${path}\" && ! -L \"\${path}\" ]] || {
          echo \"refusing unsafe private deployment file: \${path}\" >&2
          exit 1
        }
        chown \"\${owner}\" \"\${path}\"
        chmod 0600 \"\${path}\"
      fi
    }

    find '/etc/example.invalid/env' -mindepth 1 -maxdepth 1 \
      \( -type f -o -type l \) \
      \( -name '*.bak*' -o -name '*.before-*' -o -name '*.retired-*' -o -name '*~' \) \
      -delete

    if (( ${train_selected} == 1 )); then
      secure_private_file '/etc/example.invalid/secrets/train-bot-test-ticket.secret' 'root:root'
      for path in \
        '/etc/example.invalid/env/train-bot.env' \
        '/etc/example.invalid/secrets/train-bot-spacetime.key' \
        '/etc/example.invalid/secrets/train-bot-web-session-secret'; do
        secure_private_file \"\${path}\" '1001:1001'
      done
      secure_private_file '/etc/example.invalid/cloudflared/train-bot.json' '501:50'
      for path in \
        '/srv/example.invalid/train-bot/state' \
        '/srv/example.invalid/train-bot/data/schedules' \
        '/srv/example.invalid/train-bot/data/public-bundles'; do
        if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
          [[ -d \"\${path}\" && ! -L \"\${path}\" ]] || {
            echo \"refusing unsafe Train application state directory: \${path}\" >&2
            exit 1
          }
          if find \"\${path}\" -xdev -type l -print -quit | grep -q .; then
            echo \"refusing symbolic link inside Train application state directory: \${path}\" >&2
            exit 1
          fi
          find \"\${path}\" -xdev -exec chown 1001:1001 {} +
          chmod 0750 \"\${path}\"
        fi
      done
    fi

    if (( ${satiksme_selected} == 1 )); then
      for path in \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer' \
        '/srv/example.invalid/satiksme-chat-analyzer' \
        '/srv/example.invalid/satiksme-chat-analyzer/state' \
        '/srv/example.invalid/satiksme-bot/state'; do
        if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
          [[ -d \"\${path}\" && ! -L \"\${path}\" ]] || {
            echo \"refusing unsafe Satiksme analyzer directory: \${path}\" >&2
            exit 1
          }
        fi
      done
      install -d -o root -g root -m 0700 \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer' \
        '/srv/example.invalid/satiksme-chat-analyzer' \
        '/srv/example.invalid/satiksme-chat-analyzer/state'

      old_analyzer_session='/srv/example.invalid/satiksme-bot/state/chat-analyzer.session'
      analyzer_session='/srv/example.invalid/satiksme-chat-analyzer/state/chat-analyzer.session'
      for path in \"\${old_analyzer_session}\" \"\${analyzer_session}\"; do
        if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
          [[ -f \"\${path}\" && ! -L \"\${path}\" ]] || {
            echo \"refusing unsafe Satiksme analyzer session: \${path}\" >&2
            exit 1
          }
        fi
      done
      if [[ -e \"\${old_analyzer_session}\" ]]; then
        [[ \"\$(stat -c '%d' \"\$(dirname \"\${old_analyzer_session}\")\")\" == \
           \"\$(stat -c '%d' \"\$(dirname \"\${analyzer_session}\")\")\" ]] || {
          echo 'Satiksme analyzer session migration must stay on one filesystem' >&2
          exit 1
        }
        if [[ -e \"\${analyzer_session}\" ]] && ! cmp -s \"\${old_analyzer_session}\" \"\${analyzer_session}\"; then
          echo 'refusing to overwrite a different restricted Satiksme analyzer session' >&2
          exit 1
        fi
        mv -f \"\${old_analyzer_session}\" \"\${analyzer_session}\"
      fi
      secure_private_file \"\${analyzer_session}\" 'root:root'
      secure_private_file '/etc/example.invalid/env/satiksme-chat-analyzer.env' 'root:root'

      for path in \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer/telegram-api-id.secret' \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer/telegram-api-hash.secret' \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer/google-api-key.secret'; do
        secure_private_file \"\${path}\" 'root:root'
      done
      for path in \
        '/etc/example.invalid/env/satiksme-bot.env' \
        '/etc/example.invalid/secrets/satiksme-bot-spacetime.key' \
        '/etc/example.invalid/secrets/satiksme-bot-web-session-secret' \
        '/etc/example.invalid/secrets/satiksme-telegram-client.secret'; do
        secure_private_file \"\${path}\" '1001:1001'
      done
      secure_private_file '/etc/example.invalid/cloudflared/satiksme-bot.json' '501:50'
      for path in \
        '/srv/example.invalid/satiksme-bot/state' \
        '/srv/example.invalid/satiksme-bot/data/catalog/source' \
        '/srv/example.invalid/satiksme-bot/data/catalog/generated' \
        '/srv/example.invalid/satiksme-bot/data/public-bundles'; do
        if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
          [[ -d \"\${path}\" && ! -L \"\${path}\" ]] || {
            echo \"refusing unsafe Satiksme application state directory: \${path}\" >&2
            exit 1
          }
          if find \"\${path}\" -xdev -type l -print -quit | grep -q .; then
            echo \"refusing symbolic link inside Satiksme application state directory: \${path}\" >&2
            exit 1
          fi
          find \"\${path}\" -xdev -exec chown 1001:1001 {} +
          chmod 0750 \"\${path}\"
        fi
      done
    fi

    install -d -o 1001 -g 1001 -m 0750 '/srv/example.invalid/ticket-remote/state'
    for path in \
      '/etc/example.invalid/env/ticket-remote.env' \
      '/etc/example.invalid/secrets/ticket-remote/spacetime-jwt-private-key.pem' \
      '/etc/example.invalid/secrets/ticket-remote/web-push.secret' \
      '/etc/example.invalid/secrets/ticket-remote/sidecar-write-token.secret'; do
      secure_private_file \"\${path}\" '1001:1001'
    done
    for path in '/etc/example.invalid/secrets/android-adb/adbkey' '/etc/example.invalid/secrets/android-adb/adbkey.pub' '/etc/example.invalid/secrets/android-adb/adb_known_hosts.pb'; do
      secure_private_file \"\${path}\" '1002:1002'
    done
    secure_private_file \
      '/etc/example.invalid/cloudflared/ticket-remote.json' \
      '${ARBUZAS_TICKET_TUNNEL_UID}:${ARBUZAS_TICKET_TUNNEL_GID}'
    if (( ${meshcentral_selected} == 1 )); then
      secure_private_file '/etc/example.invalid/env/meshcentral.env' 'root:root'
      secure_private_file '/etc/example.invalid/env/meshcentral-config.json' 'root:root'
      install -d -o root -g root -m 0700 '/etc/example.invalid/secrets/meshcentral'
      find '/etc/example.invalid/secrets/meshcentral' -maxdepth 1 -type f -exec chown root:root {} + -exec chmod 0600 {} +
      for path in \
        '/srv/example.invalid/meshcentral/data' \
        '/srv/example.invalid/meshcentral/files' \
        '/srv/example.invalid/meshcentral/web' \
        '/srv/example.invalid/meshcentral/backups'; do
        if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
          [[ -d \"\${path}\" && ! -L \"\${path}\" ]] || {
            echo \"refusing unsafe MeshCentral state directory: \${path}\" >&2
            exit 1
          }
          if find \"\${path}\" -xdev -type l -print -quit | grep -q .; then
            echo \"refusing symbolic link inside MeshCentral state directory: \${path}\" >&2
            exit 1
          fi
          if find \"\${path}\" -xdev ! -type d ! -type f ! -type l -print -quit | grep -q .; then
            echo \"refusing unsupported object inside MeshCentral state directory: \${path}\" >&2
            exit 1
          fi
          find \"\${path}\" -xdev -type d -exec chown root:root {} + -exec chmod 0700 {} +
          find \"\${path}\" -xdev -type f -exec chown root:root {} + -exec chmod 0600 {} +
        fi
      done
    fi
  "
}

prepare_remote_host_layout() {
  local train_selected=0
  local satiksme_selected=0
  if (( TARGETED_MODE == 0 || VALIDATE_TRAIN == 1 )); then
    train_selected=1
  fi
  if (( TARGETED_MODE == 0 || VALIDATE_SATIKSME == 1 )); then
    satiksme_selected=1
  fi
  remote_root_command "
    command -v docker >/dev/null 2>&1 || { echo 'docker is required on ${ARBUZAS_HOST}' >&2; exit 1; }
    docker compose version >/dev/null 2>&1 || { echo 'docker compose is required on ${ARBUZAS_HOST}' >&2; exit 1; }
    command -v python3 >/dev/null 2>&1 || { echo 'python3 is required on ${ARBUZAS_HOST}' >&2; exit 1; }
    if (( ${train_selected} == 1 )); then
      install -d -o 1001 -g 1001 -m 0750 \
        '/srv/example.invalid/train-bot/state' \
        '/srv/example.invalid/train-bot/data/schedules' \
        '/srv/example.invalid/train-bot/data/public-bundles'
      touch '/etc/example.invalid/env/train-bot.env' 2>/dev/null || true
    fi
    if (( ${satiksme_selected} == 1 )); then
      install -d -o 1001 -g 1001 -m 0750 \
        '/srv/example.invalid/satiksme-bot/state' \
        '/srv/example.invalid/satiksme-bot/data/catalog/source' \
        '/srv/example.invalid/satiksme-bot/data/catalog/generated' \
        '/srv/example.invalid/satiksme-bot/data/public-bundles'
      touch '/etc/example.invalid/env/satiksme-bot.env' 2>/dev/null || true
    fi
    mkdir -p \
      '/srv/example.invalid/ticket-remote/run' \
      '/srv/example.invalid/ticket-remote/state' \
      '/srv/example.invalid/meshcentral/data' \
      '/srv/example.invalid/meshcentral/files' \
      '/srv/example.invalid/meshcentral/web' \
      '/srv/example.invalid/meshcentral/backups' \
      '/etc/example.invalid/env' \
      '/etc/example.invalid/releases' \
      '/etc/example.invalid/docker-gc' \
      '/etc/example.invalid/cloudflared' \
      '/etc/example.invalid/secrets'
    install -d -o root -g root -m 0700 '/etc/example.invalid/secrets/meshcentral'
    if [[ ! -f '${DOCKER_GC_REMOTE_STATE_FILE}' && -r '/srv/example.invalid/docker-gc/state.json' ]]; then
      cp '/srv/example.invalid/docker-gc/state.json' '${DOCKER_GC_REMOTE_STATE_FILE}'
    fi
    touch '/etc/example.invalid/env/ticket-remote.env' 2>/dev/null || true
  " || return $?
  configure_remote_journald_limit || return $?
  prepare_remote_ticket_runtime_permissions
}

qbittorrent_deployment_selected() {
  targeted_service_selected qbittorrent
}

stabilize_remote_declared_docker_no_swap_limits() {
  if (( TARGETED_MODE == 1 && ${#COMPOSE_TARGET_SERVICES[@]} == 0 )); then return 0; fi
  remote_root_command "
    command -v docker >/dev/null 2>&1 || { echo 'docker is required to stabilize declared no-swap limits' >&2; exit 1; }
    command -v systemctl >/dev/null 2>&1 || { echo 'systemctl is required to stabilize declared no-swap limits' >&2; exit 1; }

    while IFS= read -r container_id; do
      [[ -n \"\${container_id}\" ]] || continue
      [[ \"\${container_id}\" =~ ^[0-9a-f]{64}$ ]] || {
        echo \"Docker returned an invalid full container ID: \${container_id}\" >&2
        exit 1
      }
      read -r memory_limit memory_swap_limit < <(
        docker inspect --format '{{.HostConfig.Memory}} {{.HostConfig.MemorySwap}}' \"\${container_id}\"
      )
      [[ \"\${memory_limit}\" =~ ^[1-9][0-9]*$ ]] || continue
      [[ \"\${memory_swap_limit}\" == \"\${memory_limit}\" ]] || continue

      docker update \
        --memory \"\${memory_limit}\" \
        --memory-swap \"\${memory_swap_limit}\" \
        \"\${container_id}\" >/dev/null

      scope_unit=\"docker-\${container_id}.scope\"
      systemctl is-active --quiet \"\${scope_unit}\" || {
        echo \"Missing active Docker systemd scope: \${scope_unit}\" >&2
        exit 1
      }
      systemctl set-property --runtime \"\${scope_unit}\" MemorySwapMax=0 >/dev/null

      systemd_swap_limit=\$(systemctl show --property=MemorySwapMax --value \"\${scope_unit}\")
      [[ \"\${systemd_swap_limit}\" == '0' ]] || {
        echo \"\${scope_unit} retained MemorySwapMax=\${systemd_swap_limit}\" >&2
        exit 1
      }
      control_group=\$(systemctl show --property=ControlGroup --value \"\${scope_unit}\")
      [[ \"\${control_group}\" == /*/\"\${scope_unit}\" ]] || {
        echo \"Unexpected control group for \${scope_unit}: \${control_group}\" >&2
        exit 1
      }
      cgroup_swap_file=\"/sys/fs/cgroup\${control_group}/memory.swap.max\"
      [[ -r \"\${cgroup_swap_file}\" ]] || {
        echo \"Unreadable swap limit for \${scope_unit}: \${cgroup_swap_file}\" >&2
        exit 1
      }
      grep -Fx '0' \"\${cgroup_swap_file}\" >/dev/null || {
        echo \"\${scope_unit} did not retain a zero cgroup swap limit\" >&2
        exit 1
      }
    done < <(docker ps -q --no-trunc)
  "
}

restart_existing_qbittorrent_slice() {
  remote_shell "
    for service_name in qbittorrent qbittorrent_housekeeper; do
      container_id=\$(docker ps -aq \
        --filter 'label=com.docker.compose.project=example.invalid' \
        --filter \"label=com.docker.compose.service=\${service_name}\" \
        | head -n 1)
      if [[ -n \"\${container_id}\" ]]; then
        docker start \"\${container_id}\" >/dev/null
      fi
    done
  " || return $?
  stabilize_remote_declared_docker_no_swap_limits
}

prepare_remote_qbittorrent_runtime() {
  local release_id="${1:-${ARBUZAS_RELEASE_ID}}"
  local force_prepare="${2:-0}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${release_id}"
  local remote_ids=""
  local qbittorrent_uid=""
  local qbittorrent_gid=""

  if [[ "${force_prepare}" != "1" ]] && ! qbittorrent_deployment_selected; then
    return 0
  fi

  remote_shell "
    [[ -f '${QBITTORRENT_REMOTE_CONFIG_TOOL}' && ! -L '${QBITTORRENT_REMOTE_CONFIG_TOOL}' && -x '${QBITTORRENT_REMOTE_CONFIG_TOOL}' ]] || { echo 'missing native qBittorrent config tool; run install-config-tools first' >&2; exit 1; }
    '${QBITTORRENT_REMOTE_CONFIG_TOOL}' --help >/dev/null
    [[ -f '${RELEASE_ENV_REMOTE_TOOL}' && ! -L '${RELEASE_ENV_REMOTE_TOOL}' && -x '${RELEASE_ENV_REMOTE_TOOL}' ]] || { echo 'missing native release env tool; run install-config-tools first' >&2; exit 1; }
    '${RELEASE_ENV_REMOTE_TOOL}' --help >/dev/null
    if grep -Fq 'exec /usr/local/libexec/arbuzas-qbittorrent-storage ' '${remote_release_dir}/infra/example.invalid/qbittorrent/install-storage.sh'; then
      [[ -f '${QBITTORRENT_STORAGE_REMOTE_TOOL}' && ! -L '${QBITTORRENT_STORAGE_REMOTE_TOOL}' && -x '${QBITTORRENT_STORAGE_REMOTE_TOOL}' ]] || { echo 'missing native qBittorrent storage tool; run install-config-tools first' >&2; exit 1; }
      '${QBITTORRENT_STORAGE_REMOTE_TOOL}' --help >/dev/null
    fi
  " || return $?

  remote_ids="$(remote_inline_shell "printf '%s:%s\\n' \"\$(id -u)\" \"\$(id -g)\"")" || return $?
  IFS=: read -r qbittorrent_uid qbittorrent_gid <<< "${remote_ids}"
  [[ "${qbittorrent_uid}" =~ ^[1-9][0-9]*$ ]] || {
    echo "Unable to resolve a positive qBittorrent PUID for ${ARBUZAS_USER} on ${ARBUZAS_HOST}" >&2
    return 1
  }
  [[ "${qbittorrent_gid}" =~ ^[1-9][0-9]*$ ]] || {
    echo "Unable to resolve a positive qBittorrent PGID for ${ARBUZAS_USER} on ${ARBUZAS_HOST}" >&2
    return 1
  }

  # qBittorrent rewrites its preferences while stopping. Stop both members of
  # this isolated slice before reconciling the deployment-owned preferences.
  if ! remote_shell "
    for service_name in qbittorrent_housekeeper qbittorrent; do
      container_id=\$(docker ps -q \
        --filter 'label=com.docker.compose.project=example.invalid' \
        --filter \"label=com.docker.compose.service=\${service_name}\" \
        | head -n 1)
      if [[ -n \"\${container_id}\" ]]; then
        docker stop --time 30 \"\${container_id}\" >/dev/null
      fi
    done
  "; then
    log "qBittorrent stop failed; restarting any previously active slice members"
    restart_existing_qbittorrent_slice || log "Warning: the previous qBittorrent slice could not be restarted automatically"
    return 1
  fi

  if ! remote_root_command "
    storage_installer='${remote_release_dir}/infra/example.invalid/qbittorrent/install-storage.sh'
    config_reconciler='${QBITTORRENT_REMOTE_CONFIG_TOOL}'
    release_env='${remote_release_dir}/release.env'
    [[ -f \"\${storage_installer}\" ]] || { echo \"missing qBittorrent storage installer: \${storage_installer}\" >&2; exit 1; }
    [[ -f \"\${config_reconciler}\" ]] || { echo \"missing qBittorrent config reconciler: \${config_reconciler}\" >&2; exit 1; }
    [[ -f \"\${release_env}\" && ! -L \"\${release_env}\" ]] || { echo \"invalid release env: \${release_env}\" >&2; exit 1; }

    bash \"\${storage_installer}\" install --uid '${qbittorrent_uid}' --gid '${qbittorrent_gid}'
    \"\${config_reconciler}\" \
      --path '${QBITTORRENT_REMOTE_CONFIG_FILE}' \
      --uid '${qbittorrent_uid}' \
      --gid '${qbittorrent_gid}'
    \"\${config_reconciler}\" \
      --path '${QBITTORRENT_REMOTE_CONFIG_FILE}' \
      --uid '${qbittorrent_uid}' \
      --gid '${qbittorrent_gid}' \
      --check

    '${RELEASE_ENV_REMOTE_TOOL}' \"\${release_env}\" '${qbittorrent_uid}' '${qbittorrent_gid}'
  "; then
    log "qBittorrent preparation failed; restarting the previously active slice"
    restart_existing_qbittorrent_slice || log "Warning: the previous qBittorrent slice could not be restarted automatically"
    return 1
  fi
}

jellyfin_deployment_selected() {
  targeted_service_selected jellyfin
}

jellyfin_only_deployment_selected() {
  (( TARGETED_MODE == 1 )) || return 1
  (( ${#COMPOSE_TARGET_SERVICES[@]} == 1 )) || return 1
  [[ "${COMPOSE_TARGET_SERVICES[0]}" == jellyfin ]]
}

prepare_remote_jellyfin_runtime() {
  local release_id="${1:-${ARBUZAS_RELEASE_ID}}"
  local force_prepare="${2:-0}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${release_id}"
  local remote_ids=""
  local jellyfin_uid=""
  local jellyfin_gid=""
  local prepare_output=""

  if [[ "${force_prepare}" != "1" ]] && ! jellyfin_deployment_selected; then
    return 0
  fi

  remote_ids="$(remote_inline_shell "printf '%s:%s\\n' \"\$(id -u)\" \"\$(id -g)\"")" || return $?
  IFS=: read -r jellyfin_uid jellyfin_gid <<< "${remote_ids}"
  [[ "${jellyfin_uid}" =~ ^[1-9][0-9]*$ ]] || {
    echo "Unable to resolve a positive Jellyfin PUID for ${ARBUZAS_USER} on ${ARBUZAS_HOST}" >&2
    return 1
  }
  [[ "${jellyfin_gid}" =~ ^[1-9][0-9]*$ ]] || {
    echo "Unable to resolve a positive Jellyfin PGID for ${ARBUZAS_USER} on ${ARBUZAS_HOST}" >&2
    return 1
  }

  remote_shell "
    [[ -f '${RELEASE_ENV_REMOTE_TOOL}' && ! -L '${RELEASE_ENV_REMOTE_TOOL}' && -x '${RELEASE_ENV_REMOTE_TOOL}' ]] || { echo 'missing native release env tool; run install-config-tools first' >&2; exit 1; }
    '${RELEASE_ENV_REMOTE_TOOL}' --help >/dev/null
    [[ -f '${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' && ! -L '${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' && -x '${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' ]] || { echo 'missing native Jellyfin bootstrap; run install-config-tools first' >&2; exit 1; }
    '${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' --help | grep -Fq 'create-password PATH' || { echo 'native Jellyfin bootstrap needs password creation; run install-config-tools first' >&2; exit 1; }
    [[ -f '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' && ! -L '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' && -x '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' ]] || { echo 'missing native deployment validator; run install-config-tools first' >&2; exit 1; }
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' --help >/dev/null
  " || return $?

  # This intentionally leaves the running qBittorrent containers and their
  # systemd cgroups alone. The media-only storage action verifies the live
  # capped filesystem and installs .ignore without reloading systemd.
  if ! prepare_output="$(remote_root_command "
    storage_installer='${remote_release_dir}/infra/example.invalid/qbittorrent/install-storage.sh'
    release_env='${remote_release_dir}/release.env'
    [[ -f \"\${storage_installer}\" && ! -L \"\${storage_installer}\" ]] || { echo \"missing qBittorrent storage installer: \${storage_installer}\" >&2; exit 1; }
    [[ -f \"\${release_env}\" && ! -L \"\${release_env}\" ]] || { echo \"invalid release env: \${release_env}\" >&2; exit 1; }

    bash \"\${storage_installer}\" prepare-media --uid '${jellyfin_uid}' --gid '${jellyfin_gid}'

    secret_dir=\$(dirname '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}')
    secret_created=0
    if [[ -e \"\${secret_dir}\" || -L \"\${secret_dir}\" ]]; then
      [[ -d \"\${secret_dir}\" && ! -L \"\${secret_dir}\" ]] || {
        echo \"refusing unsafe Jellyfin secret directory: \${secret_dir}\" >&2
        exit 1
      }
    else
      install -d -m 0700 -o root -g root \"\${secret_dir}\"
    fi
    chown root:root \"\${secret_dir}\"
    chmod 0700 \"\${secret_dir}\"
    if [[ -e '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}' || -L '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}' ]]; then
      [[ -f '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}' && ! -L '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}' ]] || {
        echo 'refusing unsafe Jellyfin admin password file' >&2
        exit 1
      }
    else
      '${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' create-password '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'
      secret_created=1
    fi
    [[ \"\$(stat -c '%u:%g:%a' '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}')\" == '0:0:600' ]] || {
      echo 'Jellyfin admin password file must be owned by root with mode 0600' >&2
      exit 1
    }
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' jellyfin-password '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'

    for path in \
      '${JELLYFIN_REMOTE_ROOT}' \
      '${JELLYFIN_REMOTE_ROOT}/config' \
      '${JELLYFIN_REMOTE_ROOT}/cache' \
      '${JELLYFIN_REMOTE_ROOT}/tmp' \
      '${JELLYFIN_REMOTE_ROOT}/transcodes'; do
      if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
        [[ -d \"\${path}\" && ! -L \"\${path}\" ]] || {
          echo \"refusing unsafe Jellyfin runtime path: \${path}\" >&2
          exit 1
        }
      else
        install -d -m 0750 \"\${path}\"
      fi
      chown '${jellyfin_uid}:${jellyfin_gid}' \"\${path}\"
      chmod 0750 \"\${path}\"
    done

    '${RELEASE_ENV_REMOTE_TOOL}' \"\${release_env}\" '${jellyfin_uid}' '${jellyfin_gid}'
    printf 'ARBUZAS_JELLYFIN_SECRET_CREATED=%s\\n' \"\${secret_created}\"
  ")"; then
    return 1
  fi

  if grep -Fx 'ARBUZAS_JELLYFIN_SECRET_CREATED=1' <<< "${prepare_output}" >/dev/null; then
    JELLYFIN_SECRET_CREATED=1
    log "Jellyfin admin password created; refreshing the local-first host mirror"
    run_host_mirror pull
  fi
}

bootstrap_remote_jellyfin() {
  local release_id="${1:-${ARBUZAS_RELEASE_ID}}"
  local force_bootstrap="${2:-0}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${release_id}"

  if [[ "${force_bootstrap}" != "1" ]] && ! jellyfin_deployment_selected; then
    return 0
  fi

  remote_root_command "
    bootstrap='${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}'
    [[ -f \"\${bootstrap}\" && ! -L \"\${bootstrap}\" && -x \"\${bootstrap}\" ]] || { echo \"missing Jellyfin bootstrap helper: \${bootstrap}\" >&2; exit 1; }
    deadline=\$((SECONDS + 180))
    until curl -fsS --connect-timeout 2 --max-time 5 \
      'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}/health' | grep -Fx Healthy >/dev/null; do
      if (( SECONDS >= deadline )); then
        echo 'Jellyfin loopback health did not become ready before bootstrap' >&2
        exit 1
      fi
      sleep 5
    done
    \"\${bootstrap}\" bootstrap \
      --url 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \
      --admin-password-file '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'
    \"\${bootstrap}\" check \
      --url 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \
      --admin-password-file '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'
  "
}

publish_remote_qbittorrent_tailscale() {
  local preflight=""
  local existing_state=""
  local before_status_base64=""
  local serve_was_absent=0
  if ! qbittorrent_deployment_selected; then
    return 0
  fi

  if ! preflight="$(remote_inline_shell "
    snapshot=\$(mktemp)
    trap 'rm -f \"\${snapshot}\"' EXIT
    tailscale serve status --json > \"\${snapshot}\"
    state=\$('${TAILSCALE_ROUTE_REMOTE_TOOL}' classify '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' \"\${snapshot}\")
    printf '%s|' \"\${state}\"
    base64 < \"\${snapshot}\" | tr -d '\\n'
  " | tail -n 1 | tr -d '\r\n[:space:]')"; then
    return 1
  fi
  IFS='|' read -r existing_state before_status_base64 <<< "${preflight}"
  [[ "${before_status_base64}" =~ ^[A-Za-z0-9+/=]+$ ]] || {
    echo "Unable to snapshot existing Tailscale Serve state" >&2
    return 1
  }
  case "${existing_state}" in
    absent)
      serve_was_absent=1
      ;;
    exact)
      ;;
    *)
      echo "Refusing to overwrite existing Tailscale Serve :${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT} state: ${existing_state:-unknown}" >&2
      return 1
      ;;
  esac

  if ! remote_root_command "
    command -v tailscale >/dev/null 2>&1 || { echo 'tailscale is required for the private qBittorrent route' >&2; exit 1; }
    before=\$(mktemp)
    current=\$(mktemp)
    trap 'rm -f \"\${before}\" \"\${current}\"' EXIT
    printf '%s' '${before_status_base64}' | base64 -d > \"\${before}\"
    tailscale serve status --json > \"\${current}\"

    '${TAILSCALE_ROUTE_REMOTE_TOOL}' pre qbittorrent '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' \"\${before}\" \"\${current}\"

    panel_code=\$(curl -skS --connect-timeout 3 --max-time 8 -o /dev/null -w '%{http_code}' \
      'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:10000/' || true)
    [[ "\${panel_code}" != '000' ]] || { echo 'existing Tailscale Serve :10000 did not answer before qBittorrent publish' >&2; exit 1; }
    tailscale serve --bg --yes \
      --https '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' \
      'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}'
  "; then
    if (( serve_was_absent == 1 )) && remote_inline_shell "
      tailscale serve status --json | '${TAILSCALE_ROUTE_REMOTE_TOOL}' exact '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' -
    " >/dev/null 2>&1; then
      QBITTORRENT_SERVE_ADDED=1
    fi
    return 1
  fi

  # Mark ownership immediately after Serve succeeds, before post-checks.
  QBITTORRENT_SERVE_ADDED="${serve_was_absent}"

  if ! remote_root_command "
    before=\$(mktemp)
    after=\$(mktemp)
    trap 'rm -f \"\${before}\" \"\${after}\"' EXIT
    printf '%s' '${before_status_base64}' | base64 -d > \"\${before}\"
    tailscale serve status --json > \"\${after}\"

    '${TAILSCALE_ROUTE_REMOTE_TOOL}' post qbittorrent '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' \"\${before}\" \"\${after}\"
    panel_code=\$(curl -skS --connect-timeout 3 --max-time 8 -o /dev/null -w '%{http_code}' \
      'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:10000/' || true)
    [[ "\${panel_code}" != '000' ]] || { echo 'existing Tailscale Serve :10000 stopped answering after qBittorrent publish' >&2; exit 1; }
  "; then
    return 1
  fi
}

publish_remote_jellyfin_tailscale() {
  local preflight=""
  local existing_state=""
  local before_status_base64=""
  local serve_was_absent=0

  if ! jellyfin_deployment_selected; then
    return 0
  fi

  if ! preflight="$(remote_inline_shell "
    command -v tailscale >/dev/null 2>&1 || { echo 'tailscale is required for the private Jellyfin route' >&2; exit 1; }
    snapshot=\$(mktemp)
    trap 'rm -f \"\${snapshot}\"' EXIT
    tailscale serve status --json > \"\${snapshot}\"
    state=\$('${TAILSCALE_ROUTE_REMOTE_TOOL}' classify '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \"\${snapshot}\")
    printf '%s|' \"\${state}\"
    base64 < \"\${snapshot}\" | tr -d '\\n'
  " | tail -n 1 | tr -d '\r\n[:space:]')"; then
    return 1
  fi
  IFS='|' read -r existing_state before_status_base64 <<< "${preflight}"
  [[ "${before_status_base64}" =~ ^[A-Za-z0-9+/=]+$ ]] || {
    echo "Unable to snapshot existing Tailscale Serve state before Jellyfin publish" >&2
    return 1
  }
  case "${existing_state}" in
    absent)
      serve_was_absent=1
      ;;
    exact)
      ;;
    *)
      echo "Refusing to overwrite existing Tailscale Serve :${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT} state: ${existing_state:-unknown}" >&2
      return 1
      ;;
  esac

  if ! remote_root_command "
    command -v tailscale >/dev/null 2>&1 || { echo 'tailscale is required for the private Jellyfin route' >&2; exit 1; }
    before=\$(mktemp)
    current=\$(mktemp)
    trap 'rm -f \"\${before}\" \"\${current}\"' EXIT
    printf '%s' '${before_status_base64}' | base64 -d > \"\${before}\"
    tailscale serve status --json > \"\${current}\"
    '${TAILSCALE_ROUTE_REMOTE_TOOL}' pre jellyfin '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \"\${before}\" \"\${current}\"
    test \"\$(curl -fsS --connect-timeout 3 --max-time 8 \
      'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}/api/v2/app/version')\" = v5.2.3
    tailscale serve --bg --yes \
      --https '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' \
      'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}'
  "; then
    if (( serve_was_absent == 1 )) && remote_inline_shell "
      tailscale serve status --json | '${TAILSCALE_ROUTE_REMOTE_TOOL}' exact '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' -
    " >/dev/null 2>&1; then
      JELLYFIN_SERVE_ADDED=1
    fi
    return 1
  fi

  # Record route ownership as soon as Serve succeeds so an ensuing failed
  # post-check can remove only what this deployment added.
  JELLYFIN_SERVE_ADDED="${serve_was_absent}"

  remote_root_command "
    before=\$(mktemp)
    after=\$(mktemp)
    trap 'rm -f \"\${before}\" \"\${after}\"' EXIT
    printf '%s' '${before_status_base64}' | base64 -d > \"\${before}\"
    tailscale serve status --json > \"\${after}\"
    '${TAILSCALE_ROUTE_REMOTE_TOOL}' post jellyfin '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \"\${before}\" \"\${after}\"
    test \"\$(curl -fsS --connect-timeout 3 --max-time 8 \
      'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}/api/v2/app/version')\" = v5.2.3
    curl -fsS --connect-timeout 3 --max-time 8 \
      'https://${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}:${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}/health' \
      | grep -Fx Healthy >/dev/null
  "
}

previous_release_has_qbittorrent() {
  local release_id="$1"
  remote_inline_shell "
    compose_file='${REMOTE_RELEASES_ROOT}/${release_id}/infra/example.invalid/docker/compose.yml'
    [[ -f \"\${compose_file}\" ]] || exit 1
    grep -Eq '^  qbittorrent:' \"\${compose_file}\"
  " >/dev/null 2>&1
}

rollback_release_before_qbittorrent() {
  local release_id="$1"
  local cleanup_mode="${2:-owned-only}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${release_id}"
  local remove_managed_route=0

  case "${cleanup_mode}" in
    owned-only)
      remove_managed_route="${QBITTORRENT_SERVE_ADDED}"
      ;;
    force-managed)
      remove_managed_route=1
      ;;
    *)
      echo "unknown qBittorrent rollback cleanup mode: ${cleanup_mode}" >&2
      return 2
      ;;
  esac

  # Recover the prior application release before changing ingress. A route
  # cleanup failure must never prevent the known-good Compose stack from
  # coming back.
  remote_root_shell "
    [[ -f '${remote_release_dir}/release.env' ]] || { echo 'missing rollback release: ${remote_release_dir}' >&2; exit 1; }
    [[ -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml' ]] || { echo 'missing rollback compose file: ${remote_release_dir}' >&2; exit 1; }
    $(compose_image_admission_script)
    require_release_images '${remote_release_dir}' || exit \$?
    sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'
    cd '${REMOTE_CURRENT_LINK}'
    compose_args=(docker compose --project-name example.invalid \
      --env-file '${REMOTE_CURRENT_LINK}/release.env' \
      -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml')
    retired_service_args=()
    for retired_service in portainer chatgpt_broker chatgpt_bot subscription_bot subscription_tunnel; do
      if \"\${compose_args[@]}\" config --services | grep -Fxq \"\${retired_service}\"; then
        retired_service_args+=(--scale \"\${retired_service}=0\")
      fi
    done
    \"\${compose_args[@]}\" up -d --no-build --pull never --remove-orphans \"\${retired_service_args[@]}\"
  " || return 1
  stabilize_remote_declared_docker_no_swap_limits || return 1

  # Automatic recovery removes only a route added by this invocation. An
  # explicit manual rollback forces removal of the exact managed route. Both
  # modes tolerate absence; automatic recovery preserves all preexisting
  # state, while manual cleanup refuses a conflicting route.
  remote_root_command "
    command -v tailscale >/dev/null 2>&1 || { echo 'tailscale is required to clean up the qBittorrent route' >&2; exit 1; }
    before=\$(mktemp)
    after=\$(mktemp)
    trap 'rm -f \"\${before}\" \"\${after}\"' EXIT
    tailscale serve status --json > \"\${before}\"
    route_state=\$('${TAILSCALE_ROUTE_REMOTE_TOOL}' classify '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' \"\${before}\")
    if [[ '${remove_managed_route}' == '1' ]]; then
      case \"\${route_state}\" in
        absent)
          ;;
        exact)
          tailscale serve --yes --https='${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' off
          ;;
        *)
          echo 'refusing to remove conflicting Tailscale Serve :${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT} during rollback' >&2
          exit 1
          ;;
      esac
    fi
    tailscale serve status --json > \"\${after}\"
    '${TAILSCALE_ROUTE_REMOTE_TOOL}' remove qbittorrent '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' \"\${before}\" \"\${after}\" '${remove_managed_route}'
    panel_code=\$(curl -skS --connect-timeout 3 --max-time 8 -o /dev/null -w '%{http_code}' \
      'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:10000/' || true)
    [[ \"\${panel_code}\" != '000' ]] || { echo 'Tailscale Serve :10000 did not survive qBittorrent rollback' >&2; exit 1; }
  " || return 1
}

validate_release_before_qbittorrent_recovery() {
  local release_id="$1"
  local cleanup_mode="${2:-owned-only}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${release_id}"
  local require_route_absent=0

  if [[ "${cleanup_mode}" == "force-managed" || "${QBITTORRENT_SERVE_ADDED}" == "1" ]]; then
    require_route_absent=1
  fi

  validate_remote_root_probe "${remote_release_dir}" "pre-qBittorrent release recovered" \
    "test \"\$(readlink -f '${REMOTE_CURRENT_LINK}')\" = \"\$(readlink -f '${remote_release_dir}')\"
      cd '${remote_release_dir}'
      expected=\$(docker compose --project-name example.invalid --env-file release.env -f infra/example.invalid/docker/compose.yml config --services | grep -Ev '^(portainer|chatgpt_broker|chatgpt_bot|subscription_bot|subscription_tunnel)$')
      deadline=\$((SECONDS + 180))
      while (( SECONDS < deadline )); do
        running=\$(docker compose --project-name example.invalid --env-file release.env -f infra/example.invalid/docker/compose.yml ps --services --status running)
        missing=0
        while IFS= read -r service_name; do
          [[ -n \"\${service_name}\" ]] || continue
          grep -Fx \"\${service_name}\" <<< \"\${running}\" >/dev/null || missing=1
        done <<< \"\${expected}\"
        (( missing == 0 )) && break
        sleep 5
      done
      (( missing == 0 ))
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=qbittorrent')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=qbittorrent_housekeeper')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=portainer')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=chatgpt_broker')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=chatgpt_bot')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=subscription_bot')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=subscription_tunnel')\"
      if [[ '${require_route_absent}' == '1' ]]; then
        tailscale serve status --json | '${TAILSCALE_ROUTE_REMOTE_TOOL}' absent '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' -
      fi
      panel_code=\$(curl -skS --connect-timeout 3 --max-time 8 -o /dev/null -w '%{http_code}' \
        'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:10000/' || true)
      [[ \"\${panel_code}\" != '000' ]]"
}

previous_release_has_jellyfin() {
  local release_id="$1"
  remote_inline_shell "
    compose_file='${REMOTE_RELEASES_ROOT}/${release_id}/infra/example.invalid/docker/compose.yml'
    [[ -f \"\${compose_file}\" ]] || exit 1
    grep -Eq '^  jellyfin:' \"\${compose_file}\"
  " >/dev/null 2>&1
}

remove_remote_jellyfin_tailscale_route() {
  local cleanup_mode="${1:-owned-only}"
  local remove_managed_route=0

  case "${cleanup_mode}" in
    owned-only)
      remove_managed_route="${JELLYFIN_SERVE_ADDED}"
      ;;
    force-managed)
      remove_managed_route=1
      ;;
    *)
      echo "unknown Jellyfin rollback cleanup mode: ${cleanup_mode}" >&2
      return 2
      ;;
  esac

  remote_root_command "
    command -v tailscale >/dev/null 2>&1 || { echo 'tailscale is required to clean up the Jellyfin route' >&2; exit 1; }
    before=\$(mktemp)
    after=\$(mktemp)
    trap 'rm -f \"\${before}\" \"\${after}\"' EXIT
    tailscale serve status --json > \"\${before}\"
    route_state=\$('${TAILSCALE_ROUTE_REMOTE_TOOL}' classify '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \"\${before}\")
    if [[ '${remove_managed_route}' == '1' ]]; then
      case \"\${route_state}\" in
        absent)
          ;;
        exact)
          tailscale serve --yes --https='${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' off
          ;;
        *)
          echo 'refusing to remove conflicting Tailscale Serve :${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT} during Jellyfin rollback' >&2
          exit 1
          ;;
      esac
    fi
    tailscale serve status --json > \"\${after}\"
    '${TAILSCALE_ROUTE_REMOTE_TOOL}' remove jellyfin '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \"\${before}\" \"\${after}\" '${remove_managed_route}'
    test \"\$(curl -fsS --connect-timeout 3 --max-time 8 \
      'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}/api/v2/app/version')\" = v5.2.3
  "
}

rollback_release_before_jellyfin() {
  local release_id="$1"
  local cleanup_mode="${2:-owned-only}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${release_id}"

  if jellyfin_only_deployment_selected; then
    # A Jellyfin-only rollback to a pre-Jellyfin release must not recreate or
    # stop unrelated Compose services. Remove only Jellyfin, then restore the
    # release pointer; the already-running services retain their state.
    remote_root_shell "
      [[ -f '${remote_release_dir}/release.env' ]] || { echo 'missing rollback release: ${remote_release_dir}' >&2; exit 1; }
      [[ -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml' ]] || { echo 'missing rollback compose file: ${remote_release_dir}' >&2; exit 1; }
      $(compose_image_admission_script)
      require_release_images '${remote_release_dir}' || exit \$?
      while IFS= read -r container_id; do
        [[ -n \"\${container_id}\" ]] || continue
        docker rm -f \"\${container_id}\"
      done < <(docker ps -aq \
        --filter 'label=com.docker.compose.project=example.invalid' \
        --filter 'label=com.docker.compose.service=jellyfin')
      sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'
    " || return 1
  else
    # Full or multi-service rollback restores the complete known-good project.
    remote_root_shell "
      [[ -f '${remote_release_dir}/release.env' ]] || { echo 'missing rollback release: ${remote_release_dir}' >&2; exit 1; }
      [[ -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml' ]] || { echo 'missing rollback compose file: ${remote_release_dir}' >&2; exit 1; }
      $(compose_image_admission_script)
      require_release_images '${remote_release_dir}' || exit \$?
      sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'
      cd '${REMOTE_CURRENT_LINK}'
      compose_args=(docker compose --project-name example.invalid \
        --env-file '${REMOTE_CURRENT_LINK}/release.env' \
        -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml')
      retired_service_args=()
      for retired_service in portainer chatgpt_broker chatgpt_bot subscription_bot subscription_tunnel; do
        if \"\${compose_args[@]}\" config --services | grep -Fxq \"\${retired_service}\"; then
          retired_service_args+=(--scale \"\${retired_service}=0\")
        fi
      done
      \"\${compose_args[@]}\" up -d --no-build --pull never --remove-orphans \"\${retired_service_args[@]}\"
    " || return 1
  fi

  stabilize_remote_declared_docker_no_swap_limits || return 1
  remove_remote_jellyfin_tailscale_route "${cleanup_mode}"
}

validate_release_before_jellyfin_recovery() {
  local release_id="$1"
  local cleanup_mode="${2:-owned-only}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${release_id}"
  local require_route_absent=0

  if [[ "${cleanup_mode}" == "force-managed" || "${JELLYFIN_SERVE_ADDED}" == "1" ]]; then
    require_route_absent=1
  fi

  validate_remote_root_probe "${remote_release_dir}" "pre-Jellyfin release recovered" \
    "test \"\$(readlink -f '${REMOTE_CURRENT_LINK}')\" = \"\$(readlink -f '${remote_release_dir}')\"
      cd '${remote_release_dir}'
      expected=\$(docker compose --project-name example.invalid --env-file release.env -f infra/example.invalid/docker/compose.yml config --services | grep -Ev '^(portainer|chatgpt_broker|chatgpt_bot|subscription_bot|subscription_tunnel)$')
      deadline=\$((SECONDS + 180))
      while (( SECONDS < deadline )); do
        running=\$(docker compose --project-name example.invalid --env-file release.env -f infra/example.invalid/docker/compose.yml ps --services --status running)
        missing=0
        while IFS= read -r service_name; do
          [[ -n \"\${service_name}\" ]] || continue
          grep -Fx \"\${service_name}\" <<< \"\${running}\" >/dev/null || missing=1
        done <<< \"\${expected}\"
        (( missing == 0 )) && break
        sleep 5
      done
      (( missing == 0 ))
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=jellyfin')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=portainer')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=chatgpt_broker')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=chatgpt_bot')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=subscription_bot')\"
      test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=subscription_tunnel')\"
      if [[ '${require_route_absent}' == '1' ]]; then
        tailscale serve status --json | '${TAILSCALE_ROUTE_REMOTE_TOOL}' absent '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' -
      fi
      test \"\$(curl -fsS --connect-timeout 3 --max-time 8 \
        'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}/api/v2/app/version')\" = v5.2.3" \
    qbittorrent qbittorrent_housekeeper
}

harden_remote_release_env_permissions() {
  remote_shell "
    if [[ -d '${REMOTE_RELEASES_ROOT}' ]]; then
      remote_owner=\"\$(id -u):\$(id -g)\"
      sudo -n find '${REMOTE_RELEASES_ROOT}' \
        -mindepth 2 -maxdepth 2 -type f -name release.env \
        -exec chown \"\${remote_owner}\" {} + \
        -exec chmod 0600 {} +
    fi
  "
}

release_image_cache_script() {
  cat <<'REMOTE_IMAGE_CACHE'
  check_cached_release_images() {
    local receipt="$1" inspected="$2" release="$3" source="$4" candidate_lines candidate
    shift 4
    candidate_lines=$(python3 - "$receipt" <<'PY'
import json, re, sys
images = json.load(open(sys.argv[1]))['images']
ids = {entry[key] for entry in images.values() for key in ('config', 'manifest') if entry.get(key)}
if not ids or any(not re.fullmatch(r'sha256:[0-9a-f]{64}', value) for value in ids):
    raise SystemExit('invalid cached image identities')
print('\n'.join(sorted(ids)))
PY
    ) || return $?
    local -a candidates=() platform_args=()
    while IFS= read -r candidate; do candidates+=("$candidate"); done <<< "$candidate_lines"
    if docker image inspect --help | grep -Fq -- '--platform'; then platform_args=(--platform linux/amd64); fi
    docker image inspect ${platform_args[@]+"${platform_args[@]}"} "${candidates[@]}" > "$inspected" 2>/dev/null || true
    "$DEPLOYMENT_VALIDATE_REMOTE_TOOL" artifact-images-cache-check "$receipt" "$inspected" "$release" "$source" "$@"
  }
REMOTE_IMAGE_CACHE
}

tiny_release_reuse_script() {
  cat <<'REMOTE_TINY_REUSE'
  tiny_reuse_valid() {
    local release="$1" expected="$2" name mode size hash path
    [[ -n "$expected" && -d "$release" && ! -L "$release" && $(readlink -f "$release") == "$release" ]] || return 1
    [[ -d "$release/generated" && ! -L "$release/generated" && -d "$release/generated/native" && ! -L "$release/generated/native" ]] || return 1
    while read -r name mode size hash; do
      path="$release/generated/native/$name"
      [[ -f "$path" && ! -L "$path" && $(stat -c '%a' "$path") == "$mode" ]] || return 1
      [[ $("$DEPLOYMENT_VALIDATE_REMOTE_TOOL" upload-receipt "$path") == "$size $hash" ]] || return 1
    done <<< "$expected"
  }
REMOTE_TINY_REUSE
}

prepare_release_artifact_reuse() {
  RELEASE_REUSE_IMAGES=0 RELEASE_REUSE_TINY_BASE="" RELEASE_REUSE_TINY_RECEIPT=""
  local reference_lines reference reference_args="" image_receipt="" file mode expected_mode receipt decision key value
  local -a references=()
  reference_lines="$(release_image_references)" || return $?
  if [[ -n "${reference_lines}" ]]; then
    while IFS= read -r reference; do
      references+=("${reference}")
      reference_args+=" $(shell_quote "${reference}")"
    done <<< "${reference_lines}"
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-images-check "${ARBUZAS_RELEASE_DIR}/generated/artifacts/images.receipt" \
      "${ARBUZAS_RELEASE_DIR}/generated/artifacts/source-inspect.json" "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" \
      "${references[@]}" || return $?
    image_receipt="$(cat "${ARBUZAS_RELEASE_DIR}/generated/artifacts/images.receipt")" || return $?
  fi
  for file in tiny-vless-manager tiny-vless-host-policy tiny-vless-source.sha256 tiny-vless-binaries.sha256; do
    if [[ ! -f "${ARBUZAS_RELEASE_DIR}/generated/native/${file}" || -L "${ARBUZAS_RELEASE_DIR}/generated/native/${file}" ]]; then
      RELEASE_REUSE_TINY_RECEIPT=""
      break
    fi
    if [[ "$(uname -s)" == Darwin ]]; then mode="$(stat -f '%Lp' "${ARBUZAS_RELEASE_DIR}/generated/native/${file}")" || return $?
    else mode="$(stat -c '%a' "${ARBUZAS_RELEASE_DIR}/generated/native/${file}")" || return $?; fi
    expected_mode=755
    [[ "${file}" != *.sha256 ]] || expected_mode=644
    if [[ "${mode}" != "${expected_mode}" ]]; then RELEASE_REUSE_TINY_RECEIPT=""; break; fi
    receipt="$("${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" upload-receipt "${ARBUZAS_RELEASE_DIR}/generated/native/${file}")" || return $?
    RELEASE_REUSE_TINY_RECEIPT+="${file} ${mode} ${receipt}"$'\n'
  done
  RELEASE_REUSE_TINY_RECEIPT="${RELEASE_REUSE_TINY_RECEIPT%$'\n'}"
  decision="$(remote_root_shell "
    DEPLOYMENT_VALIDATE_REMOTE_TOOL=$(shell_quote "${DEPLOYMENT_VALIDATE_REMOTE_TOOL}")
    $(release_image_cache_script)
    $(tiny_release_reuse_script)
    umask 077
    tmp=\$(mktemp -d /tmp/arbuzas-artifact-reuse.XXXXXX)
    trap 'rm -rf -- \"\${tmp}\"' EXIT
    images=0
    if [[ -n $(shell_quote "${image_receipt}") ]]; then
      printf '%s' $(shell_quote "${image_receipt}") > \"\${tmp}/receipt\"
      if check_cached_release_images \"\${tmp}/receipt\" \"\${tmp}/inspect\" '${ARBUZAS_RELEASE_ID}' '${ARBUZAS_RELEASE_SOURCE_SHA256}'${reference_args} >/dev/null 2>&1; then images=1; fi
    fi
    printf 'images\\t%s\\n' \"\${images}\"
    base=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
    case \"\${base}\" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) base='' ;; esac
    child=\${base#'${REMOTE_RELEASES_ROOT}/'}
    if [[ -n \"\${base}\" && \"\${child}\" != */* && \"\${child}\" != . && \"\${child}\" != .. ]] && \
        tiny_reuse_valid \"\${base}\" $(shell_quote "${RELEASE_REUSE_TINY_RECEIPT}"); then
      printf 'tiny\\t%s\\n' \"\${base}\"
    else printf 'tiny\\t\\n'; fi
  ")" || return $?
  while IFS=$'\t' read -r key value; do
    case "${key}" in
      images) [[ "${value}" == 0 || "${value}" == 1 ]] || return 1; RELEASE_REUSE_IMAGES="${value}" ;;
      tiny)
        if [[ -n "${value}" ]]; then
          [[ "${value}" == "${REMOTE_RELEASES_ROOT}/"* && "${value#"${REMOTE_RELEASES_ROOT}/"}" =~ ^[A-Za-z0-9._-]+$ ]] || return 1
          [[ "${value##*/}" != . && "${value##*/}" != .. ]] || return 1
        fi
        RELEASE_REUSE_TINY_BASE="${value}"
        ;;
      *) echo 'invalid artifact reuse decision' >&2; return 1 ;;
    esac
  done <<< "${decision}"
  [[ "${RELEASE_REUSE_IMAGES}" == 0 ]] || log 'Reusing exact selected image artifacts already present on the server'
  [[ -z "${RELEASE_REUSE_TINY_BASE}" ]] || log 'Reusing the exact retained Tiny-VLESS programs and receipts'
}

clone_reused_tiny_release_artifacts() {
  [[ -n "${RELEASE_REUSE_TINY_BASE:-}" ]] || return 0
  printf '%s\n' "
    DEPLOYMENT_VALIDATE_REMOTE_TOOL=$(shell_quote "${DEPLOYMENT_VALIDATE_REMOTE_TOOL}")
    $(tiny_release_reuse_script)
    tiny_reuse_valid $(shell_quote "${RELEASE_REUSE_TINY_BASE}") $(shell_quote "${RELEASE_REUSE_TINY_RECEIPT}") || { echo 'retained Tiny-VLESS artifacts changed after packing' >&2; exit 1; }
    mkdir -p \"\${remote_tmp_dir}/generated/native\"
    for file in tiny-vless-manager tiny-vless-host-policy tiny-vless-source.sha256 tiny-vless-binaries.sha256; do
      sudo -n rm -f -- \"\${remote_tmp_dir}/generated/native/\${file}\"
      sudo -n cp -al -- $(shell_quote "${RELEASE_REUSE_TINY_BASE}/generated/native/")\"\${file}\" \"\${remote_tmp_dir}/generated/native/\${file}\"
    done
    tiny_reuse_valid \"\${remote_tmp_dir}\" $(shell_quote "${RELEASE_REUSE_TINY_RECEIPT}") || { echo 'cloned Tiny-VLESS artifacts differ before publication' >&2; exit 1; }
  "
}

clone_retained_component_artifacts() {
  local expected="" receipt="${RELEASE_REUSE_HOUSEKEEPER_MANIFEST:-}"
  if [[ -n "${RELEASE_REUSE_HOUSEKEEPER_BASE:-}" ]]; then
    expected=" $(shell_quote "${RELEASE_REUSE_HOUSEKEEPER_RELEASE}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  cat <<REMOTE_COMPONENT_RETAIN
    application="\${remote_tmp_dir}/generated/artifacts/qbittorrent_housekeeper"
    if [[ -n $(shell_quote "${RELEASE_REUSE_HOUSEKEEPER_BASE:-}") ]]; then
      retained=$(shell_quote "${RELEASE_REUSE_HOUSEKEEPER_BASE:-}")
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent_housekeeper "\${retained}/generated/artifacts/qbittorrent_housekeeper"${expected} || exit \$?
      [[ \$('${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' upload-receipt "\${retained}/generated/artifacts/qbittorrent_housekeeper/manifest.json") == $(shell_quote "${receipt}") ]] || { echo 'Retained housekeeper manifest changed after reuse decision' >&2; exit 1; }
      rm -rf -- "\${application}"
    fi
    if [[ ! -e "\${application}" ]]; then
      retained=$(shell_quote "${RELEASE_REUSE_HOUSEKEEPER_BASE:-}")
      [[ -n "\${retained}" ]] || retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
      case "\${retained}" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'No retained housekeeper artifact; select qbittorrent_housekeeper for the first deployment' >&2; exit 1 ;; esac
      retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
      [[ "\${retained_id}" =~ ^[A-Za-z0-9._-]+$ && "\${retained_id}" != . && "\${retained_id}" != .. ]] || { echo 'Invalid retained component release' >&2; exit 1; }
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent_housekeeper "\${retained}/generated/artifacts/qbittorrent_housekeeper" || exit \$?
      mkdir -p "\${remote_tmp_dir}/generated/artifacts"
      cp -al -- "\${retained}/generated/artifacts/qbittorrent_housekeeper" "\${application}" || exit \$?
    fi
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent_housekeeper "\${application}"${expected} || exit \$?
    if [[ -n $(shell_quote "${receipt}") ]]; then
      [[ \$('${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' upload-receipt "\${application}/manifest.json") == $(shell_quote "${receipt}") ]] || { echo 'Cloned housekeeper manifest differs before publication' >&2; exit 1; }
    fi
REMOTE_COMPONENT_RETAIN
  expected=""
  if array_contains qbittorrent ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  cat <<REMOTE_QBITTORRENT_RETAIN
    application="\${remote_tmp_dir}/generated/artifacts/qbittorrent"
    if [[ ! -e "\${application}" ]]; then
      retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
      case "\${retained}" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'No retained qBittorrent artifact; select qbittorrent for the first deployment' >&2; exit 1 ;; esac
      retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
      [[ "\${retained_id}" =~ ^[A-Za-z0-9._-]+$ && "\${retained_id}" != . && "\${retained_id}" != .. ]] || exit 1
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent "\${retained}/generated/artifacts/qbittorrent" || exit \$?
      mkdir -p "\${remote_tmp_dir}/generated/artifacts"
      cp -al -- "\${retained}/generated/artifacts/qbittorrent" "\${application}" || exit \$?
    fi
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent "\${application}"${expected} || exit \$?
REMOTE_QBITTORRENT_RETAIN
  expected=""
  if array_contains train_bot ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  cat <<REMOTE_TRAIN_RETAIN
    application="\${remote_tmp_dir}/generated/artifacts/train_bot"
    if [[ ! -e "\${application}" ]]; then
      retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
      case "\${retained}" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'No retained Train artifact; select train_bot for the first deployment' >&2; exit 1 ;; esac
      retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
      [[ "\${retained_id}" =~ ^[A-Za-z0-9._-]+$ && "\${retained_id}" != . && "\${retained_id}" != .. ]] || exit 1
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check train_bot "\${retained}/generated/artifacts/train_bot" || exit \$?
      mkdir -p "\${remote_tmp_dir}/generated/artifacts"
      cp -al -- "\${retained}/generated/artifacts/train_bot" "\${application}" || exit \$?
    fi
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check train_bot "\${application}"${expected} || exit \$?
REMOTE_TRAIN_RETAIN
  expected=""
  if array_contains satiksme_bot ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  cat <<REMOTE_SATIKSME_RETAIN
    application="\${remote_tmp_dir}/generated/artifacts/satiksme_bot"
    if [[ ! -e "\${application}" ]]; then
      retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
      case "\${retained}" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'No retained Satiksme artifact; select satiksme_bot for the first deployment' >&2; exit 1 ;; esac
      retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
      [[ "\${retained_id}" =~ ^[A-Za-z0-9._-]+$ && "\${retained_id}" != . && "\${retained_id}" != .. ]] || exit 1
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check satiksme_bot "\${retained}/generated/artifacts/satiksme_bot" || exit \$?
      mkdir -p "\${remote_tmp_dir}/generated/artifacts"
      cp -al -- "\${retained}/generated/artifacts/satiksme_bot" "\${application}" || exit \$?
    fi
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check satiksme_bot "\${application}"${expected} || exit \$?
REMOTE_SATIKSME_RETAIN
  expected=""
  if array_contains ticket_remote_spacetime_sidecar ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  cat <<REMOTE_TICKET_SIDECAR_RETAIN
    application="\${remote_tmp_dir}/generated/artifacts/ticket_remote_spacetime_sidecar"
    if [[ ! -e "\${application}" ]]; then
      retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
      case "\${retained}" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'No retained Ticket sidecar artifact; select ticket_remote_spacetime_sidecar for the first deployment' >&2; exit 1 ;; esac
      retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
      [[ "\${retained_id}" =~ ^[A-Za-z0-9._-]+$ && "\${retained_id}" != . && "\${retained_id}" != .. ]] || exit 1
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check ticket_remote_spacetime_sidecar "\${retained}/generated/artifacts/ticket_remote_spacetime_sidecar" || exit \$?
      mkdir -p "\${remote_tmp_dir}/generated/artifacts"
      cp -al -- "\${retained}/generated/artifacts/ticket_remote_spacetime_sidecar" "\${application}" || exit \$?
    fi
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check ticket_remote_spacetime_sidecar "\${application}"${expected} || exit \$?
REMOTE_TICKET_SIDECAR_RETAIN
  expected=""
  if array_contains ticket_remote ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  cat <<REMOTE_TICKET_PUBLIC_RETAIN
    application="\${remote_tmp_dir}/generated/artifacts/ticket_remote"
    if [[ ! -e "\${application}" ]]; then
      retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
      case "\${retained}" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'No retained Ticket public artifact; select ticket_remote for the first deployment' >&2; exit 1 ;; esac
      retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
      [[ "\${retained_id}" =~ ^[A-Za-z0-9._-]+$ && "\${retained_id}" != . && "\${retained_id}" != .. ]] || exit 1
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check ticket_remote "\${retained}/generated/artifacts/ticket_remote" || exit \$?
      mkdir -p "\${remote_tmp_dir}/generated/artifacts"
      cp -al -- "\${retained}/generated/artifacts/ticket_remote" "\${application}" || exit \$?
    fi
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check ticket_remote "\${application}"${expected} || exit \$?
REMOTE_TICKET_PUBLIC_RETAIN
  expected=""
  if array_contains tuvuma ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  cat <<REMOTE_TUVUMA_RETAIN
    application="\${remote_tmp_dir}/generated/artifacts/tuvuma"
    retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
    if [[ ! -e "\${application}" && -n "\${retained}" && -e "\${retained}/generated/artifacts/tuvuma" ]]; then
      case "\${retained}" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'Invalid retained Tuvuma release' >&2; exit 1 ;; esac
      retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
      [[ "\${retained_id}" =~ ^[A-Za-z0-9._-]+$ && "\${retained_id}" != . && "\${retained_id}" != .. ]] || exit 1
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check tuvuma "\${retained}/generated/artifacts/tuvuma" || exit \$?
      mkdir -p "\${remote_tmp_dir}/generated/artifacts"
      cp -al -- "\${retained}/generated/artifacts/tuvuma" "\${application}" || exit \$?
    fi
    if [[ -e "\${application}" || -n $(shell_quote "${expected}") ]]; then
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check tuvuma "\${application}"${expected} || exit \$?
    fi
REMOTE_TUVUMA_RETAIN
}

pack_runtime_release() {
  (
    cd "${ARBUZAS_RELEASE_DIR}" || exit $?
    local path
    local -a paths=(release.env) exclusions=(--exclude='generated/native/arbuzas-*' --exclude='tools/example.invalid/go/*_test.go')
    for path in infra generated tools/example.invalid/migrate_satiksme_analyzer_secrets.py \
      tools/example.invalid/go/go.mod tools/example.invalid/go/go.sum tools/example.invalid/go/Makefile \
      tools/example.invalid/go/cmd/tiny-vless-manager tools/example.invalid/go/cmd/tiny-vless-host-policy \
      tools/example.invalid/go/internal/configutil \
      workloads/train-bot/internal/web/static/app.js \
      workloads/train-bot/internal/web/static/app.css \
      workloads/train-bot/internal/web/static/external-feed.js \
      workloads/train-bot/internal/web/static/vendor/leaflet.js \
      workloads/train-bot/internal/web/static/vendor/leaflet.css \
      workloads/satiksme-bot/internal/web/static/app.js \
      workloads/satiksme-bot/internal/web/static/app.css \
      workloads/satiksme-bot/internal/web/static/leaflet/leaflet.js \
      workloads/satiksme-bot/internal/web/static/leaflet/leaflet.css \
      workloads/ticket-remote/internal/web/static/app.js; do
      [[ ! -e "${path}" ]] || paths+=("${path}")
    done
    [[ "${RELEASE_REUSE_IMAGES:-0}" != 1 ]] || exclusions+=(--exclude=generated/artifacts/images.tar.gz)
    [[ -z "${RELEASE_REUSE_HOUSEKEEPER_BASE:-}" ]] || exclusions+=(--exclude=generated/artifacts/qbittorrent_housekeeper)
    if [[ -n "${RELEASE_REUSE_TINY_BASE:-}" ]]; then
      for path in tiny-vless-manager tiny-vless-host-policy tiny-vless-source.sha256 tiny-vless-binaries.sha256; do
        exclusions+=("--exclude=generated/native/${path}")
      done
    fi
    # Operator programs use their install owners; exact retained artifacts need no second transfer.
    archive_tar "${exclusions[@]}" -cf - "${paths[@]}" | gzip -6 > "$1" || exit $?
    python3 - "$1" <<'PY' 2>/dev/null || true
import os, sys
print(f'Release archive bytes: {os.stat(sys.argv[1]).st_size}')
PY
  )
}

copy_release_to_remote() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  local remote_tmp_dir="${remote_release_dir}.uploading.$$"
  local remote_tarball="/tmp/arbuzas-${ARBUZAS_RELEASE_ID}.$$.tar.gz"
  local local_tarball=""

  local_tarball="$(mktemp "${TMPDIR:-/tmp}/arbuzas-${ARBUZAS_RELEASE_ID}.XXXXXX.tar.gz")" || return $?
  trap "rm -f '${local_tarball}'; trap - RETURN" RETURN

  log "Packing release bundle ${ARBUZAS_RELEASE_ID}"
  pack_runtime_release "${local_tarball}" || return $?

  harden_remote_release_env_permissions || return $?
  log "Uploading release bundle to ${ARBUZAS_HOST}:${remote_tarball}"
  upload_remote_file "${local_tarball}" "${remote_tarball}" || return $?

  remote_shell "
    rm -rf '${remote_tmp_dir}'
    sudo -n mkdir -p '${remote_tmp_dir}'
    sudo -n chown \"\$(id -u):\$(id -g)\" '${remote_tmp_dir}'
    tar --no-same-owner -C '${remote_tmp_dir}' -xzf '${remote_tarball}'
    sudo -n rm -f '${remote_tarball}'
    remote_tmp_dir='${remote_tmp_dir}'
    [[ -f '${remote_tmp_dir}/release.env' ]] || { echo 'incomplete upload: missing release.env in ${remote_tmp_dir}' >&2; exit 1; }
    sudo -n chown \"\$(id -u):\$(id -g)\" '${remote_tmp_dir}/release.env'
    sudo -n chmod 0600 '${remote_tmp_dir}/release.env'
    $(clone_reused_tiny_release_artifacts)
    $(clone_retained_component_artifacts)
    sudo -n rm -rf '${remote_release_dir}'
    sudo -n mv '${remote_tmp_dir}' '${remote_release_dir}'
  "
}

copy_fast_release_overlay_to_remote() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  local remote_tmp_dir="${remote_release_dir}.uploading.$$"
  local remote_tarball="/tmp/arbuzas-${ARBUZAS_RELEASE_ID}.$$.overlay.tar.gz"
  local local_tarball=""
  local overlay_path=""
  local overlay_path_args=""

  for overlay_path in ${FAST_RELEASE_OVERLAY_PATHS[@]+"${FAST_RELEASE_OVERLAY_PATHS[@]}"}; do
    overlay_path_args+=" $(shell_quote "${overlay_path}")"
  done
  if [[ -z "${overlay_path_args}" ]]; then
    echo "fast release overlay has no selected paths" >&2
    return 2
  fi

  local_tarball="$(mktemp "${TMPDIR:-/tmp}/arbuzas-${ARBUZAS_RELEASE_ID}.XXXXXX.overlay.tar.gz")" || return $?
  trap "rm -f '${local_tarball}'; trap - RETURN" RETURN

  log "Packing selected-service release overlay ${ARBUZAS_RELEASE_ID}"
  pack_runtime_release "${local_tarball}" || return $?

  harden_remote_release_env_permissions || return $?
  log "Uploading selected-service release overlay to ${ARBUZAS_HOST}:${remote_tarball}"
  upload_remote_file "${local_tarball}" "${remote_tarball}" || return $?

  remote_shell "
    current_target=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
    [[ -n \"\${current_target}\" && -f \"\${current_target}/release.env\" ]] || {
      echo 'fast profile requires a complete active release to seed the overlay' >&2
      exit 1
    }
    sudo -n rm -rf '${remote_tmp_dir}'
    sudo -n mkdir -p '${remote_tmp_dir}'
    sudo -n cp -al \"\${current_target}/.\" '${remote_tmp_dir}/'
    if [[ '${VALIDATE_TINY_VLESS}' == '0' && -z $(shell_quote "${RELEASE_REUSE_TINY_BASE:-}") && -d '${remote_tmp_dir}/generated/native' && ! -L '${remote_tmp_dir}/generated/native' ]]; then
      sudo -n find '${remote_tmp_dir}/generated/native' -mindepth 1 -maxdepth 1 \
        ! -name tiny-vless-manager ! -name tiny-vless-host-policy \
        ! -name tiny-vless-source.sha256 ! -name tiny-vless-binaries.sha256 \
        -exec rm -rf -- {} +
    else
      sudo -n rm -rf '${remote_tmp_dir}/generated/native'
    fi
    for overlay_path in${overlay_path_args}; do
      [[ \"\${overlay_path}\" != generated/native ]] || continue
      sudo -n rm -rf '${remote_tmp_dir}/'\"\${overlay_path}\"
    done
    if [[ -d '${remote_tmp_dir}/workloads/chatgpt-broker' ]]; then
      sudo -n find '${remote_tmp_dir}/workloads/chatgpt-broker' -depth -delete
    fi
    if [[ -d '${remote_tmp_dir}/workloads/subscription-bot' ]]; then
      sudo -n find '${remote_tmp_dir}/workloads/subscription-bot' -depth -delete
    fi
    sudo -n rm -f \
      '${remote_tmp_dir}/infra/example.invalid/docker/images/subscription-bot.Dockerfile' \
      '${remote_tmp_dir}/docs/runbooks/MODULE_SUBSCRIPTION_BOT.md' \
      '${remote_tmp_dir}/generated/cloudflared/subscription-bot.yml'
    # The seed directories are newly created; files may be retained hard links.
    # Change only directory ownership, then extract new files as the deploy user.
    sudo -n find '${remote_tmp_dir}' -type d -exec chown \"\$(id -u):\$(id -g)\" {} +
    tar --no-same-owner -C '${remote_tmp_dir}' -xzf '${remote_tarball}'
    sudo -n rm -f '${remote_tarball}'
    [[ -f '${remote_tmp_dir}/release.env' ]] || { echo 'incomplete fast overlay: missing release.env' >&2; exit 1; }
    sudo -n chown \"\$(id -u):\$(id -g)\" '${remote_tmp_dir}/release.env'
    sudo -n chmod 0600 '${remote_tmp_dir}/release.env'
    [[ -f '${remote_tmp_dir}/infra/example.invalid/docker/compose.yml' ]] || { echo 'incomplete fast overlay: missing compose.yml' >&2; exit 1; }
    for required_root in workloads/train-bot/internal/web/static workloads/satiksme-bot/internal/web/static workloads/ticket-remote/internal/web/static; do
      [[ -d '${remote_tmp_dir}/'\"\${required_root}\" ]] || {
        echo \"incomplete fast overlay: missing \${required_root}\" >&2
        exit 1
      }
    done
    remote_tmp_dir='${remote_tmp_dir}'
    $(clone_reused_tiny_release_artifacts)
    $(clone_retained_component_artifacts)
    sudo -n rm -rf '${remote_release_dir}'
    sudo -n mv '${remote_tmp_dir}' '${remote_release_dir}'
  "
}

fast_profile_requires_cloudflared_render() {
  local service_name

  for service_name in ${COMPOSE_TARGET_SERVICES[@]+"${COMPOSE_TARGET_SERVICES[@]}"}; do
    case "${service_name}" in
      train_tunnel|satiksme_tunnel|ticket_remote_tunnel)
        return 0
        ;;
    esac
  done
  return 1
}

prepare_deploy_release_payload() {
  if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then
    prepare_local_fast_release_overlay
  else
    prepare_local_release_bundle
  fi
}

copy_deploy_release_payload() {
  prepare_release_artifact_reuse || return $?
  if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then
    copy_fast_release_overlay_to_remote
  else
    copy_release_to_remote
  fi
}

meshcentral_certificate_restore_commands() {
  cat <<'REMOTE_MESH_RESTORE'
[[ "$backup_root" =~ ^/tmp/arbuzas-meshcentral-rollback\.[A-Za-z0-9]+$ && -d "$backup_root" && ! -L "$backup_root" ]] || return 1
[[ $(stat -c '%u:%g:%a' "$backup_root") == 0:0:700 ]] || return 1
if [[ -f "$backup_root/timer-stopped" ]]; then
certificate_changed=0
systemctl stop arbuzas-meshcentral-cert-renew.timer || return 1
if [[ -f "$backup_root/ready" ]]; then
  for path in /usr/local/libexec/arbuzas-meshcentral-renew-cert /etc/systemd/system/arbuzas-meshcentral-cert-renew.service /etc/systemd/system/arbuzas-meshcentral-cert-renew.timer /etc/example.invalid/secrets/meshcentral/webserver-cert-public.crt /etc/example.invalid/secrets/meshcentral/webserver-cert-private.key; do
    name=${path##*/}
    [[ ! -L "$path" && ( ! -e "$path" || -f "$path" ) ]] || return 1
    if [[ -f "$backup_root/$name" && ! -L "$backup_root/$name" ]]; then
      if cmp -s "$backup_root/$name" "$path" && [[ $(stat -c '%u:%g:%a' "$path") == $(stat -c '%u:%g:%a' "$backup_root/$name") ]]; then
        if [[ "$name" == arbuzas-meshcentral-renew-cert && $(stat -c '%a' "$path") != 755 ]]; then chmod 0755 "$path" || return 1; fi
        continue
      fi
      next=$(mktemp "${path}.restore.XXXXXX") || return 1
      cp --preserve=all -- "$backup_root/$name" "$next" || { rm -f -- "$next"; return 1; }
      if [[ "$name" == arbuzas-meshcentral-renew-cert ]]; then chmod 0755 "$next" || { rm -f -- "$next"; return 1; }; fi
      mv -fT -- "$next" "$path" || { rm -f -- "$next"; return 1; }
      [[ "$name" != webserver-cert-* ]] || certificate_changed=1
    elif [[ -f "$backup_root/$name.absent" ]]; then
      [[ "$name" != webserver-cert-* || ! -e "$path" ]] || certificate_changed=1
      rm -f -- "$path" || return 1
    else echo "incomplete MeshCentral rollback: $name" >&2; return 1; fi
  done
  systemctl daemon-reload || return 1
fi
case $(cat "$backup_root/timer-enabled") in
  enabled) systemctl enable arbuzas-meshcentral-cert-renew.timer >/dev/null || return 1 ;;
  disabled|not-found) systemctl disable arbuzas-meshcentral-cert-renew.timer >/dev/null 2>&1 || [[ ! -e /etc/systemd/system/arbuzas-meshcentral-cert-renew.timer ]] || return 1 ;;
  *) echo 'unsupported saved MeshCentral timer state' >&2; return 1 ;;
esac
if [[ $(cat "$backup_root/timer-active") == active ]]; then systemctl start arbuzas-meshcentral-cert-renew.timer || return 1; fi
if (( certificate_changed == 1 )); then
  compose=(docker compose -p example.invalid --env-file /etc/example.invalid/current/release.env -f /etc/example.invalid/current/infra/example.invalid/docker/compose.yml)
  if "${compose[@]}" config --services 2>/dev/null | grep -Fx meshcentral >/dev/null; then "${compose[@]}" restart meshcentral || return 1; fi
fi
fi
REMOTE_MESH_RESTORE
}

prepare_remote_meshcentral_certificate_rollback() {
  local backup_root="$1"
  local remote_script="backup_root=$(shell_quote "${backup_root}")"
  remote_script+=$'\n'
  remote_script+="$(cat <<'REMOTE_MESH_SNAPSHOT'
[[ "$backup_root" =~ ^/tmp/arbuzas-meshcentral-rollback\.[A-Za-z0-9]+$ && -d "$backup_root" && ! -L "$backup_root" ]] || exit 1
[[ $(stat -c '%u:%g:%a' "$backup_root") == 0:0:700 ]] || exit 1
[[ -z $(find "$backup_root" -mindepth 1 -print -quit) ]] || exit 1
umask 077
systemctl is-enabled arbuzas-meshcentral-cert-renew.timer > "$backup_root/timer-enabled" || true
systemctl is-active arbuzas-meshcentral-cert-renew.timer > "$backup_root/timer-active" || true
timer_enabled=$(cat "$backup_root/timer-enabled")
[[ "$timer_enabled" == enabled || "$timer_enabled" == disabled || "$timer_enabled" == not-found ]] || { echo 'unsupported MeshCentral timer enablement' >&2; exit 1; }
timer_active=$(cat "$backup_root/timer-active")
[[ "$timer_active" == active || "$timer_active" == inactive ]] || { echo 'MeshCentral timer is transitioning' >&2; exit 1; }
touch "$backup_root/timer-stopped"
systemctl stop arbuzas-meshcentral-cert-renew.timer
if systemctl is-active --quiet arbuzas-meshcentral-cert-renew.service; then echo 'MeshCentral certificate renewal is already running' >&2; exit 1; fi
for path in /usr/local/libexec/arbuzas-meshcentral-renew-cert /etc/systemd/system/arbuzas-meshcentral-cert-renew.service /etc/systemd/system/arbuzas-meshcentral-cert-renew.timer /etc/example.invalid/secrets/meshcentral/webserver-cert-public.crt /etc/example.invalid/secrets/meshcentral/webserver-cert-private.key; do
  [[ ! -L "$path" && ( ! -e "$path" || -f "$path" ) ]] || { echo "unsafe MeshCentral runtime path: $path" >&2; exit 1; }
  if [[ -f "$path" ]]; then cp --preserve=all -- "$path" "$backup_root/${path##*/}"; else touch "$backup_root/${path##*/}.absent"; fi
done
touch "$backup_root/ready"
REMOTE_MESH_SNAPSHOT
)"
  remote_root_command "${remote_script}" 1
}

restore_remote_meshcentral_certificate_rollback() {
  local remote_script="backup_root=$(shell_quote "$1")"
  remote_script+=$'\nrestore_runtime() {\n'
  remote_script+="$(meshcentral_certificate_restore_commands)"
  remote_script+=$'\n}\nrestore_runtime\n'
  remote_root_command "${remote_script}" 1
}

install_remote_meshcentral_certificate_runtime() {
  if (( TARGETED_MODE == 1 )) && ! targeted_service_selected meshcentral; then return 0; fi
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  local stage_root="" backup_root="" remote_script=""
  stage_root="$(stage_config_tools_to_remote arbuzas-deployment-validate arbuzas-meshcentral-renew-cert)" || return $?
  [[ "${stage_root}" =~ ^/tmp/arbuzas-config-tools\.[A-Za-z0-9]+$ ]] || return 1
  remote_script="stage_root=$(shell_quote "${stage_root}") release_root=$(shell_quote "${remote_release_dir}")"
  remote_script+=$'\n'
  remote_script+="$(cat <<'REMOTE_MESH_PREFLIGHT'
trap 'status=$?; (( status == 0 )) || rm -rf -- "$stage_root"' EXIT
[[ -d "$stage_root" && ! -L "$stage_root" && ! -L /usr/local/libexec ]] || exit 1
source="$stage_root/native/arbuzas-meshcentral-renew-cert"
[[ -f "$source" && ! -L "$source" && -x "$source" ]] || { echo 'missing staged native MeshCentral certificate runtime' >&2; exit 1; }
"$source" --help >/dev/null
for unit in arbuzas-meshcentral-cert-renew.service arbuzas-meshcentral-cert-renew.timer; do
  [[ -f "$release_root/infra/example.invalid/meshcentral/$unit" && ! -L "$release_root/infra/example.invalid/meshcentral/$unit" ]] || exit 1
done
REMOTE_MESH_PREFLIGHT
)"
  remote_root_command "${remote_script}" 1 || return $?
  backup_root="$(remote_root_command 'umask 077; mktemp -d /tmp/arbuzas-meshcentral-rollback.XXXXXX' 1)" || return $?
  if ! prepare_remote_meshcentral_certificate_rollback "${backup_root}"; then
    restore_remote_meshcentral_certificate_rollback "${backup_root}" || true
    remote_root_command "rm -rf -- $(shell_quote "${stage_root}")" 1 || true
    return 1
  fi
  remote_script="stage_root=$(shell_quote "${stage_root}") release_root=$(shell_quote "${remote_release_dir}") backup_root=$(shell_quote "${backup_root}")"
  remote_script+=$'\n'
  remote_script+=$'restore_runtime() {\n'
  remote_script+="$(meshcentral_certificate_restore_commands)"
  remote_script+=$'\n}\n'
  remote_script+="$(cat <<'REMOTE_MESH_INSTALL'
next=''
trap 'status=$?; trap - EXIT; rm -rf -- "$stage_root"; [[ -z "$next" ]] || rm -f -- "$next"; if (( status != 0 )); then restore_runtime || echo "MeshCentral rollback needs attention: $backup_root" >&2; fi; exit "$status"' EXIT
trap 'exit 143' TERM
trap 'exit 130' INT
next=$(mktemp /usr/local/libexec/.arbuzas-meshcentral-renew-cert.XXXXXX)
install -o root -g root -m 0755 "$stage_root/native/arbuzas-meshcentral-renew-cert" "$next"
[[ $(stat -c '%u:%g:%a' "$next") == 0:0:755 ]] || exit 1
mv -fT -- "$next" /usr/local/libexec/arbuzas-meshcentral-renew-cert
next=''
for unit in arbuzas-meshcentral-cert-renew.service arbuzas-meshcentral-cert-renew.timer; do
  next=$(mktemp "/etc/systemd/system/.${unit}.XXXXXX")
  install -o root -g root -m 0644 "$release_root/infra/example.invalid/meshcentral/$unit" "$next"
  mv -fT -- "$next" "/etc/systemd/system/$unit"
  next=''
done
systemctl daemon-reload
systemctl enable --now arbuzas-meshcentral-cert-renew.timer
systemctl start arbuzas-meshcentral-cert-renew.service
REMOTE_MESH_INSTALL
)"
  MESHCENTRAL_CERT_ROLLBACK_ROOT="${backup_root}"
  log "MeshCentral certificate runtime rollback retained at ${backup_root}"
  remote_root_command "${remote_script}" 1
}

render_deploy_cloudflared_configs() {
  if [[ "${VALIDATION_PROFILE}" == "fast" ]] && ! fast_profile_requires_cloudflared_render; then
    log "Tunnel config rendering skipped: fast profile did not select a tunnel"
    return 0
  fi
  render_remote_cloudflared_configs
}

render_remote_cloudflared_configs() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  remote_shell "
    [[ -f '${CLOUDFLARED_REMOTE_CONFIG_TOOL}' && ! -L '${CLOUDFLARED_REMOTE_CONFIG_TOOL}' && -x '${CLOUDFLARED_REMOTE_CONFIG_TOOL}' ]] || { echo 'missing native tunnel config tool; run install-config-tools first' >&2; exit 1; }
    '${CLOUDFLARED_REMOTE_CONFIG_TOOL}' --help >/dev/null
    sudo -n mkdir -p '${remote_release_dir}/generated/cloudflared'
    sudo -n '${CLOUDFLARED_REMOTE_CONFIG_TOOL}' \
      --credentials-file '/etc/example.invalid/cloudflared/train-bot.json' \
      --hostname '${ARBUZAS_TRAIN_BOT_HOSTNAME}' \
      --upstream 'http://train_bot:${ARBUZAS_TRAIN_BOT_PORT}' \
      --out '${remote_release_dir}/generated/cloudflared/train-bot.yml'
    sudo -n '${CLOUDFLARED_REMOTE_CONFIG_TOOL}' \
      --credentials-file '/etc/example.invalid/cloudflared/satiksme-bot.json' \
      --hostname '${ARBUZAS_SATIKSME_BOT_HOSTNAME}' \
      --upstream 'http://satiksme_bot:${ARBUZAS_SATIKSME_BOT_PORT}' \
      --out '${remote_release_dir}/generated/cloudflared/satiksme-bot.yml'
    sudo -n '${CLOUDFLARED_REMOTE_CONFIG_TOOL}' \
      --credentials-file '/etc/example.invalid/cloudflared/ticket-remote.json' \
      --hostname '${ARBUZAS_TICKET_REMOTE_HOSTNAME}' \
      --upstream 'http://ticket_remote:${ARBUZAS_TICKET_REMOTE_PORT}' \
      --out '${remote_release_dir}/generated/cloudflared/ticket-remote.yml'
  "
}

resolve_remote_current_release_id() {
  local output_variable="${1:-}"
  local resolved_release_id=""

  resolved_release_id="$(remote_inline_shell "
    current_target=\$(readlink '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
    if [[ -n \"\${current_target}\" ]]; then
      basename \"\${current_target}\"
    fi
  " 2>/dev/null | tail -n 1 | tr -d '\r\n[:space:]')"

  if [[ -n "${output_variable}" ]]; then
    printf -v "${output_variable}" '%s' "${resolved_release_id}"
  else
    printf '%s' "${resolved_release_id}"
  fi
}

prepare_remote_release_image_aliases() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  local non_tunnel_service_args=""
  non_tunnel_service_args="$(compose_target_service_args_without_tunnels)"
  [[ "${VALIDATION_PROFILE}" == "fast" && "${TARGETED_MODE}" == "1" ]] || return 0

  remote_shell "
    cd '${remote_release_dir}'
    for service_image in \
      train_bot=example.invalid/train-bot \
      satiksme_bot=example.invalid/satiksme-bot \
      ticket_phone_bridge=example.invalid/ticket-phone-bridge; do
      service_name=\${service_image%%=*}
      image_repository=\${service_image#*=}
      case ' ${non_tunnel_service_args} ' in
        *\" \${service_name} \"*) continue ;;
      esac
      new_image=\"\${image_repository}:${ARBUZAS_RELEASE_ID}\"
      docker image inspect \"\${new_image}\" >/dev/null 2>&1 && continue
      container_id=\$(docker ps -aq \
        --filter 'label=com.docker.compose.project=example.invalid' \
        --filter \"label=com.docker.compose.service=\${service_name}\" \
        | head -n 1)
      [[ -n \"\${container_id}\" ]] || continue
      image_id=\$(docker inspect --format '{{.Image}}' \"\${container_id}\")
      docker image tag \"\${image_id}\" \"\${new_image}\"
    done
  "
}

prepare_remote_release_rollback() {
  [[ -n "${previous_release_id}" ]] || return 0
  local -a services=()
  local service_name
  if (( TARGETED_MODE == 1 )); then
    services=(${COMPOSE_TARGET_SERVICES[@]+"${COMPOSE_TARGET_SERVICES[@]}"})
  else
    for service_name in $(compose_all_service_args) $(compose_all_tunnel_service_args); do
      services+=("${service_name}")
    done
  fi
  if (( TARGETED_MODE == 0 )) || targeted_service_selected ticket_remote; then
    append_unique services ticket_hdr_transformer
  fi
  (( ${#services[@]} > 0 )) || return 0
  require_cmd go || return $?
  MAKEFLAGS= MAKEFILES= MFLAGS= GNUMAKEFLAGS= make --silent --no-print-directory -C "${SCRIPT_DIR}/go" build-compose-rollback >&2 || return $?
  DEPLOY_ROLLBACK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-compose-rollback.XXXXXX")" || return $?
  # Reuse the canonical SSH/root transport; the native helper only owns the
  # snapshot and image/config comparison. Resolved secrets stay in mode 0600.
  (
    umask 077
    printf '%s\n' '#!/usr/bin/env bash' 'set -euo pipefail'
    declare -p ARBUZAS_HOST ARBUZAS_USER ARBUZAS_SSH_PORT ARBUZAS_SSH_KNOWN_HOSTS_FILE ROOT_FALLBACK_IMAGE
    declare -f remote_target run_ssh remote_root_dispatch remote_root_shell
    printf '%s\n' 'remote_root_shell "$(cat)"'
  ) > "${DEPLOY_ROLLBACK_DIR}/transport.sh" || return $?
  trap 'deployment_timing_on_exit "$?"' EXIT
  trap 'deployment_timing_on_signal INT' INT
  trap 'deployment_timing_on_signal TERM' TERM
  "${SCRIPT_DIR}/go/bin/arbuzas-compose-rollback-native" capture \
    "${DEPLOY_ROLLBACK_DIR}/transport.sh" "${DEPLOY_ROLLBACK_DIR}/state.json" \
    "${REMOTE_RELEASES_ROOT}" "${REMOTE_CURRENT_LINK}" "${services[@]}"
}

validate_and_prepare_remote_release_compose() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  local pull_image_args=""
  local pull_service_args=""
  pull_service_args="$(compose_pull_service_args)"
  pull_image_args+=" $(shell_quote "jellyfin=jellyfin/jellyfin:12.1@sha256:78d3ea1207d1322471fcac39a614f004f2ccf7e878f95ab2977d752f07e4dd7e")"
  pull_image_args+=" $(shell_quote "meshcentral=${ARBUZAS_MESHCENTRAL_IMAGE}")"
  pull_image_args+=" $(shell_quote "train_tunnel=${ARBUZAS_CLOUDFLARED_IMAGE}")"
  pull_image_args+=" $(shell_quote "satiksme_tunnel=${ARBUZAS_CLOUDFLARED_IMAGE}")"
  pull_image_args+=" $(shell_quote "ticket_remote_tunnel=${ARBUZAS_TICKET_CLOUDFLARED_IMAGE}")"
  pull_image_args+=" $(shell_quote "tuvuma_tunnel=${ARBUZAS_CLOUDFLARED_IMAGE}")"
  pull_image_args+=" $(shell_quote "qbittorrent_housekeeper=alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce")"
  pull_image_args+=" $(shell_quote "qbittorrent=lscr.io/linuxserver/qbittorrent:5.2.3@sha256:1a4641fa759dee784708ed277ece10adbbc5810ebb8bb9fdfe1cf00031f5ab2b")"
  pull_image_args+=" $(shell_quote "train_bot=alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce")"
  pull_image_args+=" $(shell_quote "satiksme_bot=alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce")"
  pull_image_args+=" $(shell_quote "satiksme_analyzer=alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce")"
  if (( TARGETED_MODE == 0 )) || targeted_service_selected satiksme_bot || targeted_service_selected satiksme_analyzer; then
    pull_service_args+=' satiksme_bot satiksme_analyzer'
  fi
  pull_image_args+=" $(shell_quote "ticket_remote_spacetime_sidecar=node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212")"
  pull_image_args+=" $(shell_quote "ticket_remote=alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce")"
  pull_image_args+=" $(shell_quote "tuvuma=node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212")"
  if targeted_service_selected tuvuma; then
    pull_service_args+=' tuvuma'
  fi
  if (( TARGETED_MODE == 0 )) || targeted_service_selected ticket_remote_spacetime_sidecar; then
    pull_service_args+=' ticket_remote_spacetime_sidecar'
  fi
  if (( TARGETED_MODE == 0 )) || targeted_service_selected ticket_remote; then
    pull_service_args+=' ticket_remote'
  fi
  if (( TARGETED_MODE == 0 )) || targeted_service_selected qbittorrent_housekeeper || targeted_service_selected qbittorrent; then
    pull_service_args+=' qbittorrent_housekeeper qbittorrent'
  fi

  remote_root_shell "
    cd '${remote_release_dir}'
    compose_args=(docker compose --project-name example.invalid --env-file '${remote_release_dir}/release.env' -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml')
    \"\${compose_args[@]}\" config >/dev/null
    if [[ -n '${pull_service_args}' ]]; then
      for service_image in${pull_image_args}; do
        service_name=\${service_image%%=*}
        image_ref=\${service_image#*=}
        case ' ${pull_service_args} ' in
          *\" \${service_name} \"*) ;;
          *) continue ;;
        esac
        docker image inspect \"\${image_ref}\" >/dev/null 2>&1 || \"\${compose_args[@]}\" pull \"\${service_name}\"
      done
    fi
  "
}

release_image_recipe() {
  case "$1" in
    train_bot) printf 'example.invalid/train-bot infra/example.invalid/docker/images/train-bot.Dockerfile .\n' ;;
    satiksme_bot) printf 'example.invalid/satiksme-bot infra/example.invalid/docker/images/satiksme-bot.Dockerfile .\n' ;;
    ticket_phone_bridge) printf 'example.invalid/ticket-phone-bridge infra/example.invalid/docker/images/ticket-phone-bridge.Dockerfile .\n' ;;
    qbittorrent_housekeeper) printf 'example.invalid/qbittorrent-housekeeper workloads/qbittorrent-housekeeper/Dockerfile workloads/qbittorrent-housekeeper\n' ;;
    tuvuma) printf 'example.invalid/tuvuma workloads/tuvuma/Dockerfile workloads/tuvuma\n' ;;
    *) echo 'Unsupported release image build recipe' >&2; return 2 ;;
  esac
}

release_image_references() {
  local service recipe repository dockerfile context
  for service in ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; do
    [[ "${service}" != qbittorrent && "${service}" != qbittorrent_housekeeper && "${service}" != train_bot && "${service}" != satiksme_bot && "${service}" != ticket_remote_spacetime_sidecar && "${service}" != ticket_remote && "${service}" != tuvuma ]] || continue
    recipe="$(release_image_recipe "${service}")" || return $?
    read -r repository dockerfile context <<< "${recipe}"
    printf '%s:%s\n' "${repository}" "${ARBUZAS_RELEASE_ID}"
  done
}

inspect_saved_image_archive() {
  python3 - "$@" <<'PY'
import hashlib, json, posixpath, re, sys, tarfile
filename, *references = sys.argv[1:]
def fail():
    raise SystemExit('Docker artifact archive identity or selected image scope differs')
facts = {}
def blob(descriptor, parse=False):
    digest = descriptor.get('digest', '')
    if not re.fullmatch(r'sha256:[0-9a-f]{64}', digest): fail()
    path = 'blobs/sha256/' + digest[7:]
    size, actual, metadata = facts.get(path, (None, None, None))
    if size != descriptor.get('size') or actual != digest: fail()
    if parse and metadata is None: fail()
    return metadata if parse else path
# Hash each stream exactly once. Random seeks in a compressed image archive
# repeatedly inflate large layers and make transfer verification needlessly slow.
with tarfile.open(filename, mode='r|*') as tar:
    for member in tar:
        name = member.name.rstrip('/') if member.isdir() else member.name
        if name.startswith('/') or posixpath.normpath(name) != name or name in ('', '.', '..'): fail()
        if name in facts: fail()
        if member.isdir(): facts[name] = (None, None, None); continue
        if not member.isfile(): fail()
        checksum, chunks = hashlib.sha256(), []
        with tar.extractfile(member) as stream:
            for chunk in iter(lambda: stream.read(1024 * 1024), b''):
                checksum.update(chunk)
                if member.size <= 8 * 1024 * 1024: chunks.append(chunk)
        metadata = None
        if chunks:
            try: metadata = json.loads(b''.join(chunks))
            except (ValueError, UnicodeError): pass
        facts[name] = (member.size, 'sha256:' + checksum.hexdigest(), metadata)
    saved = facts.get('manifest.json', (None, None, None))[2]
    if not isinstance(saved, list): fail()
    tags = [tag for image in saved for tag in image.get('RepoTags') or []]
    if len(saved) != len(references) or sorted(tags) != sorted(references): fail()
    index = facts.get('index.json', (None, None, None))[2]
    if ('index.json' in facts) != ('oci-layout' in facts): fail()
    if 'index.json' in facts:
        if not isinstance(index, dict) or index.get('schemaVersion') != 2 or not isinstance(index.get('manifests'), list): fail()
        if facts['oci-layout'][2] != {'imageLayoutVersion': '1.0.0'} or len(index['manifests']) != len(references): fail()
    output = []
    for image in saved:
        _, config_id, config = facts.get(image['Config'], (None, None, None))
        if not config_id or not isinstance(config, dict): fail()
        if image['Config'] not in (config_id[7:] + '.json', 'blobs/sha256/' + config_id[7:]): fail()
        if (config.get('os'), config.get('architecture')) != ('linux', 'amd64'): fail()
        manifest_id = None
        if index:
            tag = image['RepoTags'][0]
            descriptors = []
            for descriptor in index['manifests']:
                annotations = descriptor.get('annotations', {})
                name = annotations.get('io.containerd.image.name', annotations.get('org.opencontainers.image.ref.name', ''))
                if name.removeprefix('docker.io/') == tag: descriptors.append(descriptor)
            if len(descriptors) != 1: fail()
            descriptor = descriptors[0]
            manifest = blob(descriptor, True)
            if 'manifests' in manifest: fail()
            if manifest.get('config', {}).get('digest') != config_id or blob(manifest['config'], True) != config: fail()
            platform = descriptor.get('platform', {})
            if platform and (platform.get('os'), platform.get('architecture')) != ('linux', 'amd64'): fail()
            layers = [blob(row) for row in manifest.get('layers', [])]
            if image.get('Layers') != layers or len(layers) != len(config.get('rootfs', {}).get('diff_ids', [])): fail()
            manifest_id = descriptor['digest']
        else:
            # Classic exports contain the uncompressed layer tar streams.
            layers = image.get('Layers', [])
            diff_ids = config.get('rootfs', {}).get('diff_ids', [])
            if len(layers) != len(diff_ids): fail()
            for path, expected in zip(layers, diff_ids):
                if facts.get(path, (None, None, None))[1] != expected: fail()
        output.append({'RepoTags': image['RepoTags'], 'ConfigId': config_id, 'ManifestId': manifest_id, 'Platform': 'linux/amd64'})
    print(json.dumps(output, separators=(',', ':')))
PY
}

build_local_release_images() {
  (
    local context="" context_q="" service recipe repository dockerfile subtree reference_lines program
    local artifact_root="${ARBUZAS_RELEASE_DIR}/generated/artifacts"
    local -a references=()
    reference_lines="$(release_image_references)" || exit $?
    if [[ -n "${reference_lines}" ]]; then
      while IFS= read -r reference; do references+=("${reference}"); done <<< "${reference_lines}"
    fi
    (( ${#references[@]} > 0 )) || exit 0
    check_local_build || exit $?
    context="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-public-build.XXXXXX")" || exit $?
    printf -v context_q '%q' "${context}"
    trap "rm -rf -- ${context_q}" EXIT
    # The staged source is finite; private release metadata and outputs never enter a build snapshot.
    archive_tar -C "${ARBUZAS_RELEASE_DIR}" --exclude=./release.env --exclude=./generated -cf - . | tar -xf - -C "${context}" || exit $?
    mkdir -p "${artifact_root}/build" || exit $?
    for service in ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; do
      [[ "${service}" != qbittorrent && "${service}" != qbittorrent_housekeeper && "${service}" != train_bot && "${service}" != satiksme_bot && "${service}" != ticket_remote_spacetime_sidecar && "${service}" != ticket_remote && "${service}" != tuvuma ]] || continue
      recipe="$(release_image_recipe "${service}")" || exit $?
      read -r repository dockerfile subtree <<< "${recipe}"
      case "${service}" in
        ticket_phone_bridge) program=arbuzas-ticket-phone-bridge ;;
        *) program="" ;;
      esac
      if [[ -n "${program}" ]]; then
        build_local_native_tools "${context}/tools/example.invalid/go" "${context}/tools/example.invalid/go/bin" "${program}" || exit $?
      fi
      local_docker buildx build --builder default --platform linux/amd64 --load --provenance=false \
        --metadata-file "${artifact_root}/build/${service}.json" \
        --build-arg "ARBUZAS_RELEASE_ID=${ARBUZAS_RELEASE_ID}" \
        --build-arg "ARBUZAS_RELEASE_SOURCE_COMMIT=${ARBUZAS_RELEASE_SOURCE_COMMIT}" \
        --build-arg "ARBUZAS_RELEASE_SOURCE_DIRTY=${ARBUZAS_RELEASE_SOURCE_DIRTY}" \
        --build-arg "ARBUZAS_RELEASE_SOURCE_SHA256=${ARBUZAS_RELEASE_SOURCE_SHA256}" \
        -t "${repository}:${ARBUZAS_RELEASE_ID}" -f "${context}/${dockerfile}" "${context}/${subtree}" >&2 || exit $?
    done
    local_docker image save --platform linux/amd64 "${references[@]}" | gzip -1 > "${artifact_root}/images.tar.gz" || exit $?
    inspect_saved_image_archive "${artifact_root}/images.tar.gz" "${references[@]}" > "${artifact_root}/archive.json" || exit $?
    local_image_inspect "${references[@]}" > "${artifact_root}/source-inspect.json" || exit $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-images-receipt "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" \
      "${artifact_root}/source-inspect.json" "${artifact_root}/archive.json" "${references[@]}" > "${artifact_root}/images.receipt" || exit $?
    for service in ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; do
      [[ "${service}" != qbittorrent && "${service}" != qbittorrent_housekeeper && "${service}" != train_bot && "${service}" != satiksme_bot && "${service}" != ticket_remote_spacetime_sidecar && "${service}" != ticket_remote && "${service}" != tuvuma ]] || continue
      recipe="$(release_image_recipe "${service}")" || exit $?
      read -r repository dockerfile subtree <<< "${recipe}"
      "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-build-check "${artifact_root}/build/${service}.json" \
        "${artifact_root}/source-inspect.json" "${repository}:${ARBUZAS_RELEASE_ID}" || exit $?
    done
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" upload-receipt "${artifact_root}/images.tar.gz" > "${artifact_root}/images.upload-receipt" || exit $?
  )
}

prepare_housekeeper_artifact_reuse() {
  RELEASE_REUSE_HOUSEKEEPER_BASE="" RELEASE_REUSE_HOUSEKEEPER_RELEASE="" RELEASE_REUSE_HOUSEKEEPER_MANIFEST=""
  array_contains qbittorrent_housekeeper ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"} || return 0
  local decision
  decision="$(remote_root_shell "
    retained=\$(readlink -f '${REMOTE_CURRENT_LINK}' 2>/dev/null || true)
    [[ -n \"\${retained}\" ]] || exit 0
    case \"\${retained}\" in '${REMOTE_RELEASES_ROOT}/'*) ;; *) echo 'Invalid retained housekeeper release' >&2; exit 1 ;; esac
    retained_id=\${retained#'${REMOTE_RELEASES_ROOT}/'}
    [[ \"\${retained_id}\" =~ ^[A-Za-z0-9._-]+$ && \"\${retained_id}\" != . && \"\${retained_id}\" != .. ]] || exit 1
    application=\"\${retained}/generated/artifacts/qbittorrent_housekeeper\"
    [[ -e \"\${application}\" || -L \"\${application}\" ]] || exit 0
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent_housekeeper \"\${application}\" || exit \$?
    original=\$(python3 - \"\${application}/manifest.json\" '${ARBUZAS_RELEASE_SOURCE_SHA256}' <<'PY'
import json, sys
manifest = json.load(open(sys.argv[1]))
if manifest['source'] == sys.argv[2]: print(manifest['release'])
PY
    ) || exit \$?
    [[ -n \"\${original}\" ]] || exit 0
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent_housekeeper \"\${application}\" \"\${original}\" '${ARBUZAS_RELEASE_SOURCE_SHA256}' || exit \$?
    receipt=\$('${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' upload-receipt \"\${application}/manifest.json\") || exit \$?
    printf '%s\\t%s\\t%s\\n' \"\${retained}\" \"\${original}\" \"\${receipt}\"
  ")" || return $?
  [[ -n "${decision}" ]] || return 0
  IFS=$'\t' read -r RELEASE_REUSE_HOUSEKEEPER_BASE RELEASE_REUSE_HOUSEKEEPER_RELEASE RELEASE_REUSE_HOUSEKEEPER_MANIFEST <<< "${decision}"
  [[ "${RELEASE_REUSE_HOUSEKEEPER_BASE}" == "${REMOTE_RELEASES_ROOT}/"* && "${RELEASE_REUSE_HOUSEKEEPER_BASE#"${REMOTE_RELEASES_ROOT}/"}" =~ ^[A-Za-z0-9._-]+$ && "${RELEASE_REUSE_HOUSEKEEPER_BASE##*/}" != . && "${RELEASE_REUSE_HOUSEKEEPER_BASE##*/}" != .. ]] || return 1
  [[ "${RELEASE_REUSE_HOUSEKEEPER_RELEASE}" =~ ^[A-Za-z0-9._-]+$ && "${RELEASE_REUSE_HOUSEKEEPER_RELEASE}" != . && "${RELEASE_REUSE_HOUSEKEEPER_RELEASE}" != .. && "${RELEASE_REUSE_HOUSEKEEPER_MANIFEST}" =~ ^[1-9][0-9]*\ [0-9a-f]{64}$ ]] || return 1
  log 'Reusing the verified housekeeper package for the exact public source'
}

build_local_component_artifacts() {
  prepare_housekeeper_artifact_reuse || return $?
  if array_contains qbittorrent_housekeeper ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"} && [[ -z "${RELEASE_REUSE_HOUSEKEEPER_BASE}" ]]; then
  local application="${ARBUZAS_RELEASE_DIR}/generated/artifacts/qbittorrent_housekeeper"
  check_local_build || return $?
  mkdir -p "${application}" || return $?
  require_cmd go || return $?
  (cd "${ARBUZAS_RELEASE_DIR}/workloads/qbittorrent-housekeeper" && \
    GOTOOLCHAIN=go1.26.7 GOENV=off GOFLAGS='' GOWORK=off CGO_ENABLED=0 GOOS=linux GOARCH=amd64 GOAMD64=v1 go build -buildvcs=false -trimpath -ldflags='-s -w' \
      -o "${application}/qbittorrent-housekeeper" .) || return $?
  local_docker buildx build --builder default --platform linux/amd64 --target artifact \
    --output "type=local,dest=${application}" \
    "${ARBUZAS_RELEASE_DIR}/workloads/qbittorrent-housekeeper" >&2 || return $?
  chmod 0755 "${application%/*/*}" "${application%/*}" "${application}" "${application}/qbittorrent-housekeeper" || return $?
  chmod 0644 "${application}/ca-certificates.crt" || return $?
  "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-receipt qbittorrent_housekeeper "${application}" \
    "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" > "${application}/manifest.json" || return $?
  chmod 0644 "${application}/manifest.json" || return $?
  "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-check qbittorrent_housekeeper "${application}" \
    "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" || return $?
  fi
  if array_contains qbittorrent ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    local application="${ARBUZAS_RELEASE_DIR}/generated/artifacts/qbittorrent"
    check_local_build || return $?
    (
      context="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-qbittorrent-build.XXXXXX")" || exit $?
      trap 'rm -rf -- "$context"' EXIT
      mkdir -p "${context}/infra/example.invalid/docker/images" || exit $?
      cp -a "${ARBUZAS_RELEASE_DIR}/infra/example.invalid/docker/images/vuetorrent-2.34.1-overlay" "${context}/infra/example.invalid/docker/images/" || exit $?
      cp "${ARBUZAS_RELEASE_DIR}/infra/example.invalid/docker/images/"{qbittorrent.Dockerfile,qbittorrent-entrypoint.sh,qbittorrent-memory-health.sh} \
        "${context}/infra/example.invalid/docker/images/" || exit $?
      build_local_native_tools "${ARBUZAS_RELEASE_DIR}/tools/example.invalid/go" "${context}/tools/example.invalid/go/bin" arbuzas-qbittorrent-runtime || exit $?
      local_docker buildx build --builder default --platform linux/amd64 --target artifact \
        --output "type=local,dest=${application}" \
        -f "${context}/infra/example.invalid/docker/images/qbittorrent.Dockerfile" "${context}" >&2 || exit $?
    ) || return $?
    find "${application}/vuetorrent" -type f -exec chmod 0444 {} + || return $?
    chmod 0755 "${application%/*/*}" "${application%/*}" "${application}" "${application}/vuetorrent" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-receipt qbittorrent "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" > "${application}/manifest.json" || return $?
    chmod 0644 "${application}/manifest.json" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-check qbittorrent "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" || return $?
  fi
  if array_contains train_bot ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    local application="${ARBUZAS_RELEASE_DIR}/generated/artifacts/train_bot"
    check_local_build || return $?
    require_cmd go || return $?
    ARBUZAS_RELEASE_ID="${ARBUZAS_RELEASE_ID}" \
    ARBUZAS_RELEASE_SOURCE_COMMIT="${ARBUZAS_RELEASE_SOURCE_COMMIT}" \
    ARBUZAS_RELEASE_SOURCE_DIRTY="${ARBUZAS_RELEASE_SOURCE_DIRTY}" \
    ARBUZAS_RELEASE_SOURCE_SHA256="${ARBUZAS_RELEASE_SOURCE_SHA256}" \
      "${ARBUZAS_RELEASE_DIR}/workloads/train-bot/scripts/build.sh" linux "${application}" || return $?
    local_docker buildx build --builder default --platform linux/amd64 --target artifact \
      --output "type=local,dest=${application}" \
      "${ARBUZAS_RELEASE_DIR}/workloads/qbittorrent-housekeeper" >&2 || return $?
    chmod 0755 "${application%/*/*}" "${application%/*}" "${application}" "${application}/train-bot" "${application}/train-scrape" "${application}/train-bundle" || return $?
    chmod 0644 "${application}/ca-certificates.crt" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-receipt train_bot "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" > "${application}/manifest.json" || return $?
    chmod 0644 "${application}/manifest.json" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-check train_bot "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" || return $?
  fi
  if array_contains ticket_remote ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    local application="${ARBUZAS_RELEASE_DIR}/generated/artifacts/ticket_remote"
    local package=github.com/ropepop/ops/workloads/ticket-remote/internal/version built flags
    check_local_build || return $?
    require_cmd go || return $?
    [[ "${ARBUZAS_RELEASE_ID}" =~ ^[A-Za-z0-9._-]+$ && "${ARBUZAS_RELEASE_SOURCE_COMMIT}" =~ ^[A-Za-z0-9._-]+$ && \
       "${ARBUZAS_RELEASE_SOURCE_DIRTY}" =~ ^(clean|dirty|unknown)$ && "${ARBUZAS_RELEASE_SOURCE_SHA256}" =~ ^[0-9a-f]{64}$ ]] || { echo 'Invalid Ticket public build metadata' >&2; return 1; }
    built="$(date -u +%Y-%m-%dT%H:%M:%SZ)" || return $?
    flags="-s -w -X ${package}.Commit=${ARBUZAS_RELEASE_SOURCE_COMMIT} -X ${package}.BuildTime=${built} -X ${package}.Dirty=${ARBUZAS_RELEASE_SOURCE_DIRTY} -X ${package}.ReleaseID=${ARBUZAS_RELEASE_ID} -X ${package}.SourceSHA256=${ARBUZAS_RELEASE_SOURCE_SHA256}"
    mkdir -p "${application}" || return $?
    (cd "${ARBUZAS_RELEASE_DIR}/workloads/ticket-remote" && \
      GOTOOLCHAIN=go1.26.7 GOENV=off GOFLAGS='' GOWORK=off GOMAXPROCS=2 CGO_ENABLED=0 GOOS=linux GOARCH=amd64 GOAMD64=v1 \
      go build -mod=readonly -p=1 -buildvcs=false -trimpath -ldflags "${flags}" \
        -o "${application}/ticket-remote" ./cmd/ticket-remote) || return $?
    local_docker buildx build --builder default --platform linux/amd64 --target artifact \
      --output "type=local,dest=${application}" \
      "${ARBUZAS_RELEASE_DIR}/workloads/qbittorrent-housekeeper" >&2 || return $?
    chmod 0755 "${application%/*/*}" "${application%/*}" "${application}" "${application}/ticket-remote" || return $?
    chmod 0644 "${application}/ca-certificates.crt" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-receipt ticket_remote "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" > "${application}/manifest.json" || return $?
    chmod 0644 "${application}/manifest.json" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-check ticket_remote "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" || return $?
  fi
  if array_contains satiksme_bot ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    local application="${ARBUZAS_RELEASE_DIR}/generated/artifacts/satiksme_bot"
    check_local_build || return $?
    require_cmd go || return $?
    ARBUZAS_RELEASE_ID="${ARBUZAS_RELEASE_ID}" \
    ARBUZAS_RELEASE_SOURCE_COMMIT="${ARBUZAS_RELEASE_SOURCE_COMMIT}" \
    ARBUZAS_RELEASE_SOURCE_DIRTY="${ARBUZAS_RELEASE_SOURCE_DIRTY}" \
    ARBUZAS_RELEASE_SOURCE_SHA256="${ARBUZAS_RELEASE_SOURCE_SHA256}" \
      "${ARBUZAS_RELEASE_DIR}/workloads/satiksme-bot/scripts/build.sh" linux "${application}" || return $?
    local_docker buildx build --builder default --platform linux/amd64 --target artifact \
      --output "type=local,dest=${application}" \
      "${ARBUZAS_RELEASE_DIR}/workloads/qbittorrent-housekeeper" >&2 || return $?
    chmod 0755 "${application%/*/*}" "${application%/*}" "${application}" "${application}/satiksme-server" "${application}/satiksme-catalog" "${application}/satiksme-live" "${application}/satiksme-analyzer" "${application}/satiksme-mtproto" "${application}/satiksme-chat-analyzer-session" || return $?
    chmod 0644 "${application}/ca-certificates.crt" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-receipt satiksme_bot "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" > "${application}/manifest.json" || return $?
    chmod 0644 "${application}/manifest.json" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-check satiksme_bot "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" || return $?
  fi
  if array_contains ticket_remote_spacetime_sidecar ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    local application="${ARBUZAS_RELEASE_DIR}/generated/artifacts/ticket_remote_spacetime_sidecar"
    require_cmd node || return $?
    require_cmd npm || return $?
    [[ "$(node --version)" == v26.9.0 ]] || { echo 'Ticket sidecar producer requires Node26.9.0' >&2; return 1; }
    (
      umask 077
      stage="$(mktemp -d "${TMPDIR:-/tmp}/ticket-sidecar-source.XXXXXX")" || exit $?
      trap 'rm -rf -- "$stage"' EXIT
      archive_tar -C "${ARBUZAS_RELEASE_DIR}/workloads/ticket-remote/spacetime-sidecar" -cf - \
        package.json package-lock.json tsconfig.json build.mjs src | tar -C "$stage" -xf - || exit $?
      cd "$stage" || exit $?
      npm ci --ignore-scripts --no-audit --no-fund >&2 && npm run check >&2 && npm run build >&2 || exit $?
      node --check dist/ticket-remote-spacetime-sidecar || exit $?
      mkdir -p "${application}" || exit $?
      cp dist/ticket-remote-spacetime-sidecar "${application}/ticket-remote-spacetime-sidecar" || exit $?
    ) || return $?
    chmod 0755 "${application%/*/*}" "${application%/*}" "${application}" "${application}/ticket-remote-spacetime-sidecar" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-receipt ticket_remote_spacetime_sidecar "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" > "${application}/manifest.json" || return $?
    chmod 0644 "${application}/manifest.json" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-check ticket_remote_spacetime_sidecar "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" || return $?
  fi
  if array_contains tuvuma ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    local application="${ARBUZAS_RELEASE_DIR}/generated/artifacts/tuvuma"
    check_local_build || return $?
    local_docker buildx build --builder default --platform linux/amd64 --target artifact \
      --output "type=local,dest=${application}" \
      "${ARBUZAS_RELEASE_DIR}/workloads/tuvuma" >&2 || return $?
    chmod 0755 "${application%/*/*}" "${application%/*}" "${application}" "${application}/server/dist/tuvuma-server" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-receipt tuvuma "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" > "${application}/manifest.json" || return $?
    chmod 0644 "${application}/manifest.json" || return $?
    "${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" artifact-component-check tuvuma "${application}" \
      "${ARBUZAS_RELEASE_ID}" "${ARBUZAS_RELEASE_SOURCE_SHA256}" || return $?
  fi
}

prepare_local_release_artifacts() {
  LOCAL_NATIVE_ARTIFACT_DIR="${ARBUZAS_RELEASE_DIR}/generated/native"
  local -a programs=()
  while IFS= read -r program; do programs+=("${program}"); done < <(config_tools_names)
  [[ "${VALIDATION_PROFILE}" == fast ]] || programs+=(arbuzas-docker-gc)
  if (( TARGETED_MODE == 0 )) || targeted_service_selected meshcentral; then programs+=(arbuzas-meshcentral-renew-cert); fi
  build_local_native_tools "${ARBUZAS_RELEASE_DIR}/tools/example.invalid/go" "${LOCAL_NATIVE_ARTIFACT_DIR}" "${programs[@]}" || return $?
  if [[ -f "${ARBUZAS_RELEASE_DIR}/tools/example.invalid/go/cmd/tiny-vless-manager/main.go" ]]; then
    build_local_native_tools "${ARBUZAS_RELEASE_DIR}/tools/example.invalid/go" "${LOCAL_NATIVE_ARTIFACT_DIR}" tiny-vless-manager tiny-vless-host-policy || return $?
  fi
  build_local_release_images || return $?
  build_local_component_artifacts || return $?
  if [[ "${VALIDATION_PROFILE}" == fast ]]; then
    append_unique FAST_RELEASE_OVERLAY_PATHS generated/native
    local artifact
    for artifact in "${ARBUZAS_RELEASE_DIR}/generated/artifacts/"*; do
      [[ ! -e "${artifact}" ]] || append_unique FAST_RELEASE_OVERLAY_PATHS "generated/artifacts/${artifact##*/}"
    done
  fi
}

load_remote_component_artifacts() {
  local application="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/generated/artifacts/qbittorrent_housekeeper" expected="" admission_script=""
  if array_contains qbittorrent_housekeeper ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    expected=" $(shell_quote "${RELEASE_REUSE_HOUSEKEEPER_RELEASE:-${ARBUZAS_RELEASE_ID}}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  admission_script="(
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent_housekeeper $(shell_quote "${application}")${expected} || exit \$?
    if [[ -n $(shell_quote "${RELEASE_REUSE_HOUSEKEEPER_MANIFEST:-}") ]]; then
      [[ \$('${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' upload-receipt $(shell_quote "${application}/manifest.json")) == $(shell_quote "${RELEASE_REUSE_HOUSEKEEPER_MANIFEST:-}") ]] || { echo 'Reused housekeeper manifest changed before admission' >&2; exit 1; }
    fi
    tmp=\$(mktemp -d /tmp/arbuzas-component-check.XXXXXX)
    trap 'rm -rf -- \"\${tmp}\"' EXIT
    runtime='alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce'
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 64m --memory-swap 64m --user '${ARBUZAS_QBITTORRENT_PUID}:${ARBUZAS_QBITTORRENT_PGID}' \
      --mount $(shell_quote "type=bind,source=${application}/ca-certificates.crt,target=/etc/ssl/certs/ca-certificates.crt,readonly") \
      --entrypoint /bin/sh \"\${runtime}\" -c 'test -s /etc/ssl/certs/ca-certificates.crt && command -v wget >/dev/null' || exit \$?
    status=0
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 64m --memory-swap 64m --user '${ARBUZAS_QBITTORRENT_PUID}:${ARBUZAS_QBITTORRENT_PGID}' \
      --mount $(shell_quote "type=bind,source=${application},target=/app,readonly") --env SOFT_CAP_BYTES=invalid \
      --mount $(shell_quote "type=bind,source=${application}/ca-certificates.crt,target=/etc/ssl/certs/ca-certificates.crt,readonly") \
      --entrypoint /app/qbittorrent-housekeeper \"\${runtime}\" > \"\${tmp}/program\" 2>&1 || status=\$?
    [[ \"\${status}\" == 1 ]] && grep -Fq 'parse SOFT_CAP_BYTES' \"\${tmp}/program\" || { echo 'Component executable did not run under the pinned runtime' >&2; exit 1; }
  )"
  local qbittorrent_application="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/generated/artifacts/qbittorrent" qbittorrent_expected=""
  if array_contains qbittorrent ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    qbittorrent_expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  admission_script+="
  (
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check qbittorrent $(shell_quote "${qbittorrent_application}")${qbittorrent_expected} || exit \$?
    runtime='lscr.io/linuxserver/qbittorrent:5.2.3@sha256:1a4641fa759dee784708ed277ece10adbbc5810ebb8bb9fdfe1cf00031f5ab2b'
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 64m --memory-swap 64m --user 0:0 --tmpfs /tmp:rw,noexec,nosuid,nodev,size=8m,mode=1777 \
      --mount $(shell_quote "type=bind,source=${qbittorrent_application}/vuetorrent,target=/vuetorrent,readonly") \
      --mount $(shell_quote "type=bind,source=${qbittorrent_application}/arbuzas-qbittorrent-runtime,target=/usr/local/bin/arbuzas-qbittorrent-runtime,readonly") \
      --mount $(shell_quote "type=bind,source=${qbittorrent_application}/qbittorrent-entrypoint,target=/usr/local/bin/qbittorrent-entrypoint,readonly") \
      --mount $(shell_quote "type=bind,source=${qbittorrent_application}/qbittorrent-memory-health,target=/usr/local/bin/qbittorrent-memory-health,readonly") \
      --entrypoint /bin/sh \"\${runtime}\" -c '
        set -eu
        test -x /init
        test -s /vuetorrent/public/index.html
        sh -n /usr/local/bin/qbittorrent-entrypoint
        sh -n /usr/local/bin/qbittorrent-memory-health
        status=0
        /usr/local/bin/qbittorrent-entrypoint >/tmp/qbittorrent-admission 2>&1 || status=\$?
        test \"\$status\" = 78
        grep -Fq \"the capped /downloads volume marker is missing or invalid\" /tmp/qbittorrent-admission
        status=0
        /usr/local/bin/qbittorrent-memory-health /tmp/no-such-cgroup >/tmp/qbittorrent-memory-admission 2>&1 || status=\$?
        test \"\$status\" = 1
        grep -Fq \"qBittorrent memory health:\" /tmp/qbittorrent-memory-admission
      ' || exit \$?
  )"
  local train_application="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/generated/artifacts/train_bot" train_expected=""
  if array_contains train_bot ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    train_expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  admission_script+="
  (
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check train_bot $(shell_quote "${train_application}")${train_expected} || exit \$?
    runtime='alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce'
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 64m --memory-swap 64m --user 1001:1001 --tmpfs /tmp:rw,noexec,nosuid,nodev,size=8m,mode=1777 \
      --mount $(shell_quote "type=bind,source=${train_application},target=/usr/local/bin,readonly") \
      --mount $(shell_quote "type=bind,source=${train_application}/ca-certificates.crt,target=/etc/ssl/certs/ca-certificates.crt,readonly") \
      --entrypoint /bin/sh \"\${runtime}\" -c '
        set -eu
        test -s /etc/ssl/certs/ca-certificates.crt
        command -v wget >/dev/null
        command -v nslookup >/dev/null
        train-bot spacetime-sync -help >/dev/null 2>&1
        train-scrape -help >/dev/null 2>&1
        status=0
        train-bundle >/tmp/train-bundle-admission 2>&1 || status=\$?
        test \"\$status\" = 1
        grep -Fq \"usage: train-bundle\" /tmp/train-bundle-admission
      ' || exit \$?
  )"
  local satiksme_application="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/generated/artifacts/satiksme_bot" satiksme_expected=""
  if array_contains satiksme_bot ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    satiksme_expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  admission_script+="
  (
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check satiksme_bot $(shell_quote "${satiksme_application}")${satiksme_expected} || exit \$?
    runtime='alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce'
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 64m --memory-swap 64m --user 1001:1001 --tmpfs /tmp:rw,noexec,nosuid,nodev,size=8m,mode=1777 \
      --mount $(shell_quote "type=bind,source=${satiksme_application},target=/usr/local/bin,readonly") \
      --mount $(shell_quote "type=bind,source=${satiksme_application}/ca-certificates.crt,target=/etc/ssl/certs/ca-certificates.crt,readonly") \
      --entrypoint /bin/sh \"\${runtime}\" -c '
        set -eu
        test -s /etc/ssl/certs/ca-certificates.crt
        command -v wget >/dev/null
        command -v nslookup >/dev/null
        satiksme-server --help >/dev/null
        satiksme-analyzer --help >/dev/null
        satiksme-chat-analyzer-session -help >/dev/null 2>&1
        satiksme-mtproto </dev/null
        status=0
        satiksme-catalog >/tmp/satiksme-catalog-admission 2>&1 || status=\$?
        test \"\$status\" = 1
        grep -Fq \"usage: satiksme-catalog\" /tmp/satiksme-catalog-admission
        status=0
        satiksme-live </dev/null >/tmp/satiksme-live-admission 2>&1 || status=\$?
        test \"\$status\" = 1
        grep -Fq \"decode live request\" /tmp/satiksme-live-admission
      ' || exit \$?
  )"
  local ticket_application="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/generated/artifacts/ticket_remote_spacetime_sidecar" ticket_expected=""
  if array_contains ticket_remote_spacetime_sidecar ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    ticket_expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  admission_script+="
  (
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check ticket_remote_spacetime_sidecar $(shell_quote "${ticket_application}")${ticket_expected} || exit \$?
    tmp=\$(mktemp -d /tmp/arbuzas-ticket-sidecar-check.XXXXXX)
    trap 'rm -rf -- \"\${tmp}\"' EXIT
    runtime='node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212'
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 128m --memory-swap 128m --user 1001:1001 \
      --mount $(shell_quote "type=bind,source=${ticket_application}/ticket-remote-spacetime-sidecar,target=/usr/local/bin/ticket-remote-spacetime-sidecar,readonly") \
      --entrypoint node \"\${runtime}\" --check /usr/local/bin/ticket-remote-spacetime-sidecar || exit \$?
    status=0
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 128m --memory-swap 128m --user 1001:1001 \
      --mount $(shell_quote "type=bind,source=${ticket_application}/ticket-remote-spacetime-sidecar,target=/usr/local/bin/ticket-remote-spacetime-sidecar,readonly") \
      --entrypoint node \"\${runtime}\" /usr/local/bin/ticket-remote-spacetime-sidecar > \"\${tmp}/program\" 2>&1 || status=\$?
    [[ \"\${status}\" == 2 ]] && grep -Fxq 'ticket_remote_spacetime_sidecar config error: TICKET_REMOTE_SPACETIME_DATABASE is required' \"\${tmp}/program\" || { echo 'Ticket sidecar did not run under the pinned runtime' >&2; exit 1; }
  )"
  local ticket_public_application="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/generated/artifacts/ticket_remote" ticket_public_expected=""
  if array_contains ticket_remote ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    ticket_public_expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  admission_script+="
  (
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check ticket_remote $(shell_quote "${ticket_public_application}")${ticket_public_expected} || exit \$?
    runtime='alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce'
    timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
      --pids-limit 32 --memory 64m --memory-swap 64m --user 1001:1001 --tmpfs /tmp:rw,noexec,nosuid,nodev,size=8m,mode=1777 \
      --mount $(shell_quote "type=bind,source=${ticket_public_application},target=/usr/local/bin,readonly") \
      --mount $(shell_quote "type=bind,source=${ticket_public_application}/ca-certificates.crt,target=/etc/ssl/certs/ca-certificates.crt,readonly") \
      --env TICKET_REMOTE_PORT=0 --entrypoint /bin/sh \"\${runtime}\" -c '
        set -eu
        test -s /etc/ssl/certs/ca-certificates.crt
        command -v wget >/dev/null
        command -v nslookup >/dev/null
        status=0
        ticket-remote >/tmp/ticket-public-admission 2>&1 || status=\$?
        test \"\$status\" = 1
        grep -Fxq \"ticket-remote: load config: TICKET_REMOTE_PORT out of range: 0\" /tmp/ticket-public-admission
      ' || exit \$?
  )"

  local tuvuma_application="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/generated/artifacts/tuvuma" tuvuma_expected=""
  if array_contains tuvuma ${COMPOSE_BUILD_SERVICES[@]+"${COMPOSE_BUILD_SERVICES[@]}"}; then
    tuvuma_expected=" $(shell_quote "${ARBUZAS_RELEASE_ID}") $(shell_quote "${ARBUZAS_RELEASE_SOURCE_SHA256}")"
  fi
  admission_script+="
  (
    if [[ -e $(shell_quote "${tuvuma_application}") || -n $(shell_quote "${tuvuma_expected}") ]]; then
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-component-check tuvuma $(shell_quote "${tuvuma_application}")${tuvuma_expected} || exit \$?
      runtime='node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212'
      timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
        --pids-limit 128 --memory 512m --memory-swap 512m --user 1000:1000 --workdir /app/server \
        --mount $(shell_quote "type=bind,source=${tuvuma_application},target=/app,readonly") \
        --entrypoint node \"\${runtime}\" --input-type=module -e '
          import sharp from \"sharp\";
          await sharp({create:{width:1,height:1,channels:3,background:\"black\"}}).webp().toBuffer();
        ' || exit \$?
      timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
        --pids-limit 128 --memory 512m --memory-swap 512m --user 1000:1000 \
        --mount $(shell_quote "type=bind,source=${tuvuma_application},target=/app,readonly") \
        --entrypoint node \"\${runtime}\" --check /app/server/dist/tuvuma-server || exit \$?
    fi
  )"
  remote_root_shell "${admission_script}"
}

load_remote_release_images() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}" reference_args="" reference reference_lines
  reference_lines="$(release_image_references)" || return $?
  if [[ -n "${reference_lines}" ]]; then
    while IFS= read -r reference; do reference_args+=" $(shell_quote "${reference}")"; done <<< "${reference_lines}"
  fi
  [[ -n "${reference_args}" ]] || return 0
  remote_root_shell "
    DEPLOYMENT_VALIDATE_REMOTE_TOOL=$(shell_quote "${DEPLOYMENT_VALIDATE_REMOTE_TOOL}")
    $(release_image_cache_script)
    artifacts='${remote_release_dir}/generated/artifacts'
    tmp=\$(mktemp -d /tmp/arbuzas-image-load.XXXXXX)
    trap 'rm -rf -- \"\${tmp}\"' EXIT
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-images-check \"\${artifacts}/images.receipt\" \"\${artifacts}/source-inspect.json\" '${ARBUZAS_RELEASE_ID}' '${ARBUZAS_RELEASE_SOURCE_SHA256}'${reference_args}
    if [[ -f \"\${artifacts}/images.tar.gz\" ]]; then
      test \"\$('${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' upload-receipt \"\${artifacts}/images.tar.gz\")\" = \"\$(cat \"\${artifacts}/images.upload-receipt\")\"
      docker image load --quiet --input \"\${artifacts}/images.tar.gz\" > \"\${tmp}/load\" 2>&1 || { echo 'Release image artifact load failed' >&2; exit 1; }
      if grep -Ei '(^|[[:space:]])(error|failed)(:|[[:space:]])|error processing|unpack.*failed' \"\${tmp}/load\" >/dev/null; then echo 'Release image artifact unpack failed' >&2; exit 1; fi
    else
      check_cached_release_images \"\${artifacts}/images.receipt\" \"\${tmp}/cached-inspect\" '${ARBUZAS_RELEASE_ID}' '${ARBUZAS_RELEASE_SOURCE_SHA256}'${reference_args} > \"\${tmp}/aliases\" || { echo 'Release image artifact cache changed after packing' >&2; exit 1; }
      while IFS=\$'\\t' read -r image reference; do docker image tag \"\${image}\" \"\${reference}\" || exit \$?; done < \"\${tmp}/aliases\"
    fi
    platform_args=()
    if docker image inspect --help | grep -Fq -- '--platform'; then platform_args=(--platform linux/amd64); fi
    docker image inspect \${platform_args[@]+\"\${platform_args[@]}\"}${reference_args} > \"\${tmp}/inspect\" || exit \$?
    '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' artifact-images-check \"\${artifacts}/images.receipt\" \"\${tmp}/inspect\" '${ARBUZAS_RELEASE_ID}' '${ARBUZAS_RELEASE_SOURCE_SHA256}'${reference_args}
    for image in${reference_args}; do
      timeout 30 docker run --rm --pull never --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true --pids-limit 32 --memory 64m --memory-swap 64m --entrypoint /bin/true \"\${image}\" || exit \$?
    done
  "
}

activate_remote_release_services() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  local non_tunnel_service_args=""
  local all_service_args=""
  local tunnel_service_args=""
  local retire_ticket_hdr=0
  non_tunnel_service_args="$(compose_target_service_args_without_tunnels)"
  all_service_args="$(compose_all_service_args)"
  if (( TARGETED_MODE == 1 )); then
    tunnel_service_args="$(compose_target_tunnel_service_args)"
    if targeted_service_selected ticket_remote; then
      retire_ticket_hdr=1
    fi
  else
    tunnel_service_args="$(compose_all_tunnel_service_args)"
  fi

  if (( TARGETED_MODE == 1 )); then
    remote_root_shell "
      $(compose_image_admission_script)
      if [[ -n '${non_tunnel_service_args}${tunnel_service_args}' ]]; then
        require_release_images '${remote_release_dir}'${non_tunnel_service_args}${tunnel_service_args} || exit \$?
      fi
      sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'
      cd '${REMOTE_CURRENT_LINK}'
      if [[ -n '${non_tunnel_service_args}' ]]; then
        docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' up -d --no-build --pull never --force-recreate --no-deps${non_tunnel_service_args}
      fi
      if [[ -n '${tunnel_service_args}' ]]; then
        docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' up -d --no-build --pull never --force-recreate --no-deps${tunnel_service_args}
      fi
      if [[ '${retire_ticket_hdr}' == '1' ]] && ! docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' config --services | grep -Fxq ticket_hdr_transformer; then
        docker ps -aq \
          --filter 'label=com.docker.compose.project=example.invalid' \
          --filter 'label=com.docker.compose.service=ticket_hdr_transformer' | xargs -r docker rm -f
        if docker network inspect arbuzas_ticket_hdr >/dev/null 2>&1; then
          docker network ls -q --filter 'name=^arbuzas_ticket_hdr$' --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.network=ticket_hdr' | grep -q . || { echo 'refusing to remove unexpected Ticket HDR network' >&2; exit 1; }
          docker network inspect --format '{{len .Containers}}' arbuzas_ticket_hdr | grep -Fxq 0 || { echo 'refusing to remove active Ticket HDR network' >&2; exit 1; }
          docker network rm arbuzas_ticket_hdr >/dev/null
        fi
      fi
    "
    return
  fi

  remote_root_shell "
    $(compose_image_admission_script)
    require_release_images '${remote_release_dir}'${all_service_args}${tunnel_service_args} || exit \$?
    sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'
    cd '${REMOTE_CURRENT_LINK}'
    docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' up -d --no-build --pull never --force-recreate --remove-orphans${all_service_args}
    if [[ -n '${tunnel_service_args}' ]]; then
      docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' up -d --no-build --pull never --force-recreate --no-deps${tunnel_service_args}
    fi
    if ! docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' config --services | grep -Fxq ticket_hdr_transformer && docker network inspect arbuzas_ticket_hdr >/dev/null 2>&1; then
      docker network ls -q --filter 'name=^arbuzas_ticket_hdr$' --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.network=ticket_hdr' | grep -q . || { echo 'refusing to remove unexpected Ticket HDR network' >&2; exit 1; }
      docker network inspect --format '{{len .Containers}}' arbuzas_ticket_hdr | grep -Fxq 0 || { echo 'refusing to remove active Ticket HDR network' >&2; exit 1; }
      docker network rm arbuzas_ticket_hdr >/dev/null
    fi
  "
}

cleanup_remote_public_bundle_versions() {
  local bundle_targets=""

  if targeted_service_selected train_bot; then
    bundle_targets+=" train '/srv/example.invalid/train-bot/data/public-bundles'"
  fi
  if targeted_service_selected satiksme_bot; then
    bundle_targets+=" satiksme '/srv/example.invalid/satiksme-bot/data/public-bundles'"
  fi
  [[ -n "${bundle_targets}" ]] || return 0

  remote_shell "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' bundle-cleanup${bundle_targets}"
}

validate_remote_running_services() {
  local remote_release_dir="$1"
  local label="$2"
  shift 2
  local services=("$@")
  local expected_services_args=""
  local service_name

  for service_name in ${services[@]+"${services[@]}"}; do
    expected_services_args+=" ${service_name}"
  done

  validate_remote_probe "${remote_release_dir}" \
    "${label}" \
    "
      expected_services=(${expected_services_args})
      deadline=\$((SECONDS + 180))
      while (( SECONDS < deadline )); do
        running=\$(compose ps --services --status running | tr '\n' ' ')
        pending=0
        for service_name in \"\${expected_services[@]}\"; do
          case \" \${running} \" in
            *\" \${service_name} \"*) ;;
            *) pending=1 ;;
          esac
        done
        if (( pending == 0 )); then
          break
        fi
        sleep 5
      done

      running=\$(compose ps --services --status running | tr '\n' ' ')
      for service_name in \"\${expected_services[@]}\"; do
        case \" \${running} \" in
          *\" \${service_name} \"*) ;;
          *)
            echo \"service failed to reach running state: \${service_name}\" >&2
            exit 1
            ;;
        esac
      done
    " \
    "${services[@]}"
}

validate_remote_train_public_hardening() {
  local remote_release_dir="$1"

  validate_remote_probe "${remote_release_dir}" "train public web hardening" \
    "[[ -x '${PUBLIC_VALIDATE_REMOTE_TOOL}' ]] || { echo 'missing native public validator' >&2; exit 1; }
'${PUBLIC_VALIDATE_REMOTE_TOOL}' hardening train 'https://${ARBUZAS_TRAIN_BOT_HOSTNAME}' '${remote_release_dir}'" \
    train_bot train_tunnel
}

validate_remote_train_anonymous_data_denial() {
  local remote_release_dir="$1"

  validate_remote_probe "${remote_release_dir}" "train anonymous direct data access is denied" \
    "[[ -x '${PUBLIC_VALIDATE_REMOTE_TOOL}' ]] || { echo 'missing native public validator' >&2; exit 1; }
html_tmp=\$(mktemp)
config_tmp=\$(mktemp)
trap 'rm -f \"\${html_tmp}\" \"\${config_tmp}\"' EXIT
wait_until_ok compose exec -T train_bot sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_TRAIN_BOT_PORT}/; else wget -q -T 8 -O - http://127.0.0.1:${ARBUZAS_TRAIN_BOT_PORT}/; fi' > \"\${html_tmp}\"
wait_until_ok compose exec -T train_bot sh -lc 'printf \"%s\n%s\n\" \"\${TRAIN_WEB_SPACETIME_HOST}\" \"\${TRAIN_WEB_SPACETIME_DATABASE}\"' > \"\${config_tmp}\"
wait_until_ok_for 240 '${PUBLIC_VALIDATE_REMOTE_TOOL}' anonymous train \"\${html_tmp}\" \"\${config_tmp}\"" \
    train_bot train_tunnel
}

validate_remote_satiksme_public_hardening() {
  local remote_release_dir="$1"

  validate_remote_probe "${remote_release_dir}" "satiksme public web hardening" \
    "[[ -x '${PUBLIC_VALIDATE_REMOTE_TOOL}' ]] || { echo 'missing native public validator' >&2; exit 1; }
'${PUBLIC_VALIDATE_REMOTE_TOOL}' hardening satiksme 'https://${ARBUZAS_SATIKSME_BOT_HOSTNAME}' '${remote_release_dir}'" \
    satiksme_bot satiksme_tunnel
}

validate_remote_satiksme_anonymous_data_denial() {
  local remote_release_dir="$1"

  validate_remote_probe "${remote_release_dir}" "satiksme anonymous private live tables are denied" \
    "[[ -x '${PUBLIC_VALIDATE_REMOTE_TOOL}' ]] || { echo 'missing native public validator' >&2; exit 1; }
config_tmp=\$(mktemp)
trap 'rm -f \"\${config_tmp}\"' EXIT
wait_until_ok compose exec -T satiksme_bot sh -lc 'printf \"%s\n%s\n\" \"\${SATIKSME_RUNTIME_SPACETIME_HOST:-\${SATIKSME_WEB_SPACETIME_HOST}}\" \"\${SATIKSME_RUNTIME_SPACETIME_DATABASE:-\${SATIKSME_WEB_SPACETIME_DATABASE}}\"' > \"\${config_tmp}\"
wait_until_ok_for 240 '${PUBLIC_VALIDATE_REMOTE_TOOL}' anonymous satiksme \"\${config_tmp}\"" \
    satiksme_bot satiksme_tunnel
}

validate_remote_public_tls_dns_hardening() {
  local remote_release_dir="$1"

  validate_remote_probe "${remote_release_dir}" "public TLS and DNS hardening" \
    "wait_until_ok sh -lc '
      set -e
      for host in \"${ARBUZAS_TRAIN_BOT_HOSTNAME}\" \"${ARBUZAS_SATIKSME_BOT_HOSTNAME}\"; do
        for path in / /app /incidents; do
          result=\$(curl -sS -o /dev/null -w \"%{http_code} %{redirect_url}\" \"http://\${host}\${path}\" 2>/dev/null || true)
          case \"\${result}\" in
            \"301 https://\${host}\${path}\"*|\"308 https://\${host}\${path}\"*) ;;
            *) echo \"HTTP did not redirect to HTTPS for \${host}\${path}: \${result}\" >&2; exit 1 ;;
          esac
        done
        if printf \"\" | timeout 10 openssl s_client -tls1 -servername \"\${host}\" -connect \"\${host}:443\" >/dev/null 2>&1; then
          echo \"TLS 1.0 unexpectedly accepted for \${host}\" >&2
          exit 1
        fi
        if printf \"\" | timeout 10 openssl s_client -tls1_1 -servername \"\${host}\" -connect \"\${host}:443\" >/dev/null 2>&1; then
          echo \"TLS 1.1 unexpectedly accepted for \${host}\" >&2
          exit 1
        fi
        printf \"\" | timeout 10 openssl s_client -tls1_2 -servername \"\${host}\" -connect \"\${host}:443\" >/dev/null 2>&1
        printf \"\" | timeout 10 openssl s_client -tls1_3 -servername \"\${host}\" -connect \"\${host}:443\" >/dev/null 2>&1
        curl -fsS -D - -o /dev/null \"https://\${host}/api/v1/health\" | tr -d \"\\r\" | grep -Fi \"strict-transport-security:\" >/dev/null
      done
      dig +short CAA kontrole.info | grep -E \".+\" >/dev/null
    '" \
    train_bot train_tunnel satiksme_bot satiksme_tunnel
}

validate_remote_public_app_container_boundary() {
  local remote_release_dir="$1"
  local service_name="$2"
  local tunnel_name="$3"
  local network_name="$4"

  validate_remote_probe "${remote_release_dir}" "${service_name} container boundary" \
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' public-state '${service_name}'
      inspect_json=\$(mktemp)
      trap 'rm -f \"\${inspect_json}\"' EXIT
      analyzer_id=''
      if [[ '${service_name}' == 'satiksme_bot' ]] && compose config --services | grep -Fxq satiksme_analyzer; then
        analyzer_id=\$(compose ps -q satiksme_analyzer)
        test -n \"\${analyzer_id}\"
      fi
      docker inspect \"\$(compose ps -q '${service_name}')\" \"\$(compose ps -q '${tunnel_name}')\" \${analyzer_id:+\"\${analyzer_id}\"} > \"\${inspect_json}\"
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' public-container \"\${inspect_json}\" '${service_name}' '${tunnel_name}' 'arbuzas_${network_name}'" \
    "${service_name}" "${tunnel_name}"
}

validate_remote_train_workload_health() {
  local remote_release_dir="$1"

  validate_remote_running_services "${remote_release_dir}" "expected services running" train_bot train_tunnel
  validate_remote_public_app_container_boundary "${remote_release_dir}" train_bot train_tunnel train_ingress
  validate_remote_probe "${remote_release_dir}" "train local health" \
    "wait_until_ok compose exec -T train_bot sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_TRAIN_BOT_PORT}/api/v1/health; else wget -q -T 8 -O - http://127.0.0.1:${ARBUZAS_TRAIN_BOT_PORT}/api/v1/health; fi >/dev/null 2>/dev/null'" \
    train_bot train_tunnel
  validate_remote_release_identity "${remote_release_dir}" train_bot "${ARBUZAS_TRAIN_BOT_PORT}"
  validate_remote_train_dependency_dns "${remote_release_dir}"
  validate_remote_probe "${remote_release_dir}" "train public health" \
    "wait_until_ok sh -lc 'curl -fsS https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/api/v1/health >/dev/null 2>/dev/null'" \
    train_bot train_tunnel
  validate_remote_probe "${remote_release_dir}" "train current timetable is ready" \
    "wait_until_ok sh -lc 'curl -fsS https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/api/v1/ready >/dev/null 2>/dev/null'" \
    train_bot train_tunnel
  validate_remote_probe "${remote_release_dir}" "train Telegram Mini App embeds in Telegram Web" \
    "wait_until_ok sh -lc 'headers=\$(curl -fsSI https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/app | tr -d \"\\r\"); printf \"%s\\n\" \"\${headers}\" | grep -Fi \"content-security-policy:\" | grep -F \"frame-ancestors https://web.telegram.org\" >/dev/null && ! printf \"%s\\n\" \"\${headers}\" | grep -Fi \"x-frame-options:\" >/dev/null'" \
    train_bot train_tunnel
  validate_remote_probe "${remote_release_dir}" "train public OIDC metadata" \
    "wait_until_ok sh -lc 'body=\$(curl -fsS https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/oidc/.well-known/openid-configuration) && printf %s \"\${body}\" | grep -F \"\\\"issuer\\\":\\\"https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/oidc\\\"\" >/dev/null && printf %s \"\${body}\" | grep -F \"\\\"jwks_uri\\\":\\\"https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/oidc/jwks.json\\\"\" >/dev/null'" \
    train_bot train_tunnel
  validate_remote_probe "${remote_release_dir}" "train public dashboard feed" \
    "wait_until_ok sh -lc 'curl -fsS https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/api/v1/public/dashboard?limit=3 >/dev/null 2>/dev/null'" \
    train_bot train_tunnel
  validate_remote_train_public_hardening "${remote_release_dir}"
  validate_remote_train_anonymous_data_denial "${remote_release_dir}"
  validate_remote_public_tls_dns_hardening "${remote_release_dir}"
}

validate_remote_train_dependency_dns() {
  local remote_release_dir="$1"

  log "Validate: train dependency DNS"
  if remote_compose_shell "${remote_release_dir}" "
    deadline=\$((SECONDS + 120))
    while (( SECONDS < deadline )); do
      if compose exec -T train_bot sh -lc '
        if command -v getent >/dev/null; then
          getent hosts maincloud.spacetimedb.com >/dev/null 2>/dev/null && getent hosts api.telegram.org >/dev/null 2>/dev/null
        else
          nslookup maincloud.spacetimedb.com >/dev/null 2>/dev/null && nslookup api.telegram.org >/dev/null 2>/dev/null
        fi
      '; then
        exit 0
      fi
      sleep 5
    done
    exit 1
  "; then
    return 0
  fi

  log "Validation failed: train dependency DNS"
  remote_compose_shell "${remote_release_dir}" "
    cid=\$(compose ps -q train_bot 2>/dev/null || true)
    if [[ -z \"\${cid}\" ]]; then
      echo 'train_bot container not found for DNS diagnostics' >&2
      exit 0
    fi

    echo '--- train_bot /etc/resolv.conf ---' >&2
    docker exec \"\${cid}\" cat /etc/resolv.conf >&2 || true

    echo '--- train_bot docker networks ---' >&2
    docker inspect --format '{{range \$name, \$network := .NetworkSettings.Networks}}{{printf \"%s\\n\" \$name}}{{end}}' \"\${cid}\" >&2 || true

    echo '--- train_bot DNS lookup: maincloud.spacetimedb.com ---' >&2
    docker exec \"\${cid}\" sh -lc 'if command -v getent >/dev/null; then getent hosts maincloud.spacetimedb.com; else nslookup maincloud.spacetimedb.com; fi' >&2 || true

    echo '--- train_bot DNS lookup: api.telegram.org ---' >&2
    docker exec \"\${cid}\" sh -lc 'if command -v getent >/dev/null; then getent hosts api.telegram.org; else nslookup api.telegram.org; fi' >&2 || true
  " || true
  collect_remote_validation_diagnostics "${remote_release_dir}" train_bot train_tunnel
  exit 1
}

validate_remote_release_identity() {
  local remote_release_dir="$1"
  local service_name="$2"
  local service_port="$3"
  local script health_get="curl -fsS"
  if [[ "${service_name}" == train_bot || "${service_name}" == satiksme_bot ]]; then health_get="wget -q -T 8 -O -"; fi

  read -r -d '' script <<REMOTE || true
    set -euo pipefail
    # shellcheck disable=SC1091
    . '${remote_release_dir}/release.env'
    if [[ -z "\${ARBUZAS_RELEASE_SOURCE_COMMIT:-}" ||
          -z "\${ARBUZAS_RELEASE_SOURCE_DIRTY:-}" ||
          -z "\${ARBUZAS_RELEASE_SOURCE_SHA256:-}" ]]; then
      echo 'legacy release identity proof skipped for ${service_name}: release.env has no source identity fields'
      exit 0
    fi
    if [[ '${VALIDATION_PROFILE}' == 'full' && "\${ARBUZAS_RELEASE_SOURCE_DIRTY}" != 'clean' ]]; then
      echo 'full validation refuses a dirty or unknown release snapshot' >&2
      exit 1
    fi

    tmp=\$(mktemp)
    trap 'rm -f "\${tmp}"' EXIT
    deadline=\$((SECONDS + 90))
    while :; do
      if compose exec -T ${service_name} sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${service_port}/api/v1/internal/health; else ${health_get} http://127.0.0.1:${service_port}/api/v1/internal/health; fi' >"\${tmp}" 2>/dev/null; then
        break
      fi
      if (( SECONDS >= deadline )); then
        echo 'unable to read ${service_name} local internal health for release identity proof' >&2
        exit 1
      fi
      sleep 5
    done

    EXPECTED_RELEASE_ID="\${ARBUZAS_RELEASE_ID}" \
    EXPECTED_RELEASE_SOURCE_COMMIT="\${ARBUZAS_RELEASE_SOURCE_COMMIT}" \
    EXPECTED_RELEASE_SOURCE_DIRTY="\${ARBUZAS_RELEASE_SOURCE_DIRTY}" \
    EXPECTED_RELEASE_SOURCE_SHA256="\${ARBUZAS_RELEASE_SOURCE_SHA256}" \
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' release-identity "\${tmp}"
REMOTE
  validate_remote_probe "${remote_release_dir}" "${service_name} release identity proof" "${script}" "${service_name}"
}

validate_remote_satiksme_workload_health() {
  local remote_release_dir="$1"

  validate_remote_running_services "${remote_release_dir}" "expected services running" satiksme_bot satiksme_tunnel
  validate_remote_probe "${remote_release_dir}" "private Satiksme analyzer session health" \
    "if compose config --services | grep -Fxq satiksme_analyzer; then wait_until_ok compose exec -T satiksme_analyzer sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:9319/health; else wget -q -T 8 -O - http://127.0.0.1:9319/health; fi >/dev/null'; fi" \
    satiksme_analyzer
  validate_remote_public_app_container_boundary "${remote_release_dir}" satiksme_bot satiksme_tunnel satiksme_ingress
  validate_remote_probe "${remote_release_dir}" "satiksme local health" \
    "wait_until_ok compose exec -T satiksme_bot sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_SATIKSME_BOT_PORT}/api/v1/health; else wget -q -T 8 -O - http://127.0.0.1:${ARBUZAS_SATIKSME_BOT_PORT}/api/v1/health; fi >/dev/null 2>/dev/null'" \
    satiksme_bot satiksme_tunnel
  validate_remote_release_identity "${remote_release_dir}" satiksme_bot "${ARBUZAS_SATIKSME_BOT_PORT}"
  validate_remote_satiksme_dependency_dns "${remote_release_dir}"
  validate_remote_probe "${remote_release_dir}" "satiksme public health" \
    "wait_until_ok sh -lc 'curl -fsS https://${ARBUZAS_SATIKSME_BOT_HOSTNAME}/api/v1/health >/dev/null 2>/dev/null'" \
    satiksme_bot satiksme_tunnel
  validate_remote_probe "${remote_release_dir}" "satiksme Telegram Mini App embeds in Telegram Web" \
    "wait_until_ok sh -lc 'headers=\$(curl -fsSI https://${ARBUZAS_SATIKSME_BOT_HOSTNAME}/app | tr -d \"\\r\"); printf \"%s\\n\" \"\${headers}\" | grep -Fi \"content-security-policy:\" | grep -F \"frame-ancestors https://web.telegram.org\" >/dev/null && ! printf \"%s\\n\" \"\${headers}\" | grep -Fi \"x-frame-options:\" >/dev/null'" \
    satiksme_bot satiksme_tunnel
  validate_remote_probe "${remote_release_dir}" "satiksme local internal health is detailed" \
    "wait_until_ok compose exec -T satiksme_bot sh -lc 'body=\$(if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_SATIKSME_BOT_PORT}/api/v1/internal/health; else wget -q -T 8 -O - http://127.0.0.1:${ARBUZAS_SATIKSME_BOT_PORT}/api/v1/internal/health; fi) && printf %s \"\${body}\" | grep -F runtime >/dev/null && printf %s \"\${body}\" | grep -F assets >/dev/null && printf %s \"\${body}\" | grep -F catalog >/dev/null'" \
    satiksme_bot satiksme_tunnel
  validate_remote_probe "${remote_release_dir}" "satiksme public health is minimal" \
    "wait_until_ok sh -lc 'root=https://${ARBUZAS_SATIKSME_BOT_HOSTNAME}; body=\$(curl -fsS \"\${root}/api/v1/health\") && printf %s \"\${body}\" | grep -F ok >/dev/null && for needle in runtime assets catalog telegram reportDump db web bundle liveSnapshot version catalogStops; do if printf %s \"\${body}\" | grep -F \"\${needle}\" >/dev/null; then exit 1; fi; done && livez=\$(curl -fsS \"\${root}/api/v1/livez\") && printf %s \"\${livez}\" | grep -F ok >/dev/null && for needle in runtime assets catalog telegram reportDump db web bundle liveSnapshot version; do if printf %s \"\${livez}\" | grep -F \"\${needle}\" >/dev/null; then exit 1; fi; done && code=\$(curl -sS -o /dev/null -w \"%{http_code}\" \"\${root}/api/v1/internal/health\") && test \"\${code}\" = 404'" \
    satiksme_bot satiksme_tunnel
  validate_remote_probe "${remote_release_dir}" "satiksme public security headers and shell assets" \
    "wait_until_ok sh -lc 'root=https://${ARBUZAS_SATIKSME_BOT_HOSTNAME}; tmp=\$(mktemp -d); trap \"rm -rf \\\"\${tmp}\\\"\" EXIT; curl -fsS -D \"\${tmp}/root.headers\" -o \"\${tmp}/root.html\" \"\${root}/\" && grep -Fi \"strict-transport-security: max-age=31536000\" \"\${tmp}/root.headers\" >/dev/null && grep -Fi \"x-frame-options: DENY\" \"\${tmp}/root.headers\" >/dev/null && grep -Fi \"x-content-type-options: nosniff\" \"\${tmp}/root.headers\" >/dev/null && grep -Fi \"referrer-policy: strict-origin-when-cross-origin\" \"\${tmp}/root.headers\" >/dev/null && grep -Fi \"content-security-policy:\" \"\${tmp}/root.headers\" >/dev/null && ! grep -Fi \"x-satiksme-bot-\" \"\${tmp}/root.headers\" >/dev/null && grep -F \"/assets/leaflet/leaflet.js\" \"\${tmp}/root.html\" >/dev/null && ! grep -F \"unpkg.com/leaflet\" \"\${tmp}/root.html\" >/dev/null && ! grep -F \"telegram-web-app\" \"\${tmp}/root.html\" >/dev/null && ! grep -F \"\\\"telegramMiniApp\\\"\" \"\${tmp}/root.html\" >/dev/null && app=\$(curl -fsS \"\${root}/app\") && printf %s \"\${app}\" | grep -F \"\\\"mode\\\":\\\"public\\\"\" >/dev/null && printf %s \"\${app}\" | grep -F \"\\\"telegramMiniApp\\\":true\" >/dev/null && printf %s \"\${app}\" | grep -F \"telegram-web-app.js\" >/dev/null && printf %s \"\${app}\" | grep -F \"/assets/leaflet/leaflet.js\" >/dev/null && ! printf %s \"\${app}\" | grep -F \"telegram-login\" >/dev/null && incidents=\$(curl -fsS \"\${root}/incidents\") && printf %s \"\${incidents}\" | grep -F \"\\\"mode\\\":\\\"public-incidents\\\"\" >/dev/null && ! printf %s \"\${incidents}\" | grep -F \"\\\"telegramMiniApp\\\"\" >/dev/null && ! printf %s \"\${incidents}\" | grep -F \"unpkg.com/leaflet\" >/dev/null && ! printf %s \"\${incidents}\" | grep -F \"/assets/leaflet/leaflet.js\" >/dev/null && ! printf %s \"\${incidents}\" | grep -F \"telegram-login\" >/dev/null && ! printf %s \"\${incidents}\" | grep -F \"telegram-web-app\" >/dev/null'" \
    satiksme_bot satiksme_tunnel
  validate_remote_probe "${remote_release_dir}" "satiksme live snapshots are uncacheable and query-safe" \
    "wait_until_ok sh -lc 'root=https://${ARBUZAS_SATIKSME_BOT_HOSTNAME}; tmp=\$(mktemp -d); trap \"rm -rf \\\"\${tmp}\\\"\" EXIT; curl -fsS -D \"\${tmp}/active.headers\" -o \"\${tmp}/active.json\" \"\${root}/transport/live/active.json\" && grep -Fi \"cache-control: no-store\" \"\${tmp}/active.headers\" >/dev/null && grep -Fi \"x-robots-tag: noindex\" \"\${tmp}/active.headers\" >/dev/null && path=\$(sed -n \"s/.*\\\"path\\\"[[:space:]]*:[[:space:]]*\\\"\\([^\\\"]*\\)\\\".*/\\1/p\" \"\${tmp}/active.json\" | head -1) && test -n \"\${path}\" && case \"\${path}\" in transport/live/*) ;; *) exit 1 ;; esac && curl -fsS -D \"\${tmp}/snapshot.headers\" -o /dev/null \"\${root}/\${path}\" && grep -Fi \"cache-control: no-store\" \"\${tmp}/snapshot.headers\" >/dev/null && grep -Fi \"x-robots-tag: noindex\" \"\${tmp}/snapshot.headers\" >/dev/null && code=\$(curl -sS -o /dev/null -w \"%{http_code}\" \"\${root}/\${path}?cache=split\") && test \"\${code}\" = 404'" \
    satiksme_bot satiksme_tunnel
  validate_remote_satiksme_public_hardening "${remote_release_dir}"
  validate_remote_satiksme_anonymous_data_denial "${remote_release_dir}"
  validate_remote_public_tls_dns_hardening "${remote_release_dir}"
}

validate_remote_satiksme_dependency_dns() {
  local remote_release_dir="$1"

  log "Validate: satiksme dependency DNS"
  if remote_compose_shell "${remote_release_dir}" "
    deadline=\$((SECONDS + 120))
    while (( SECONDS < deadline )); do
      if compose exec -T satiksme_bot sh -lc '
        if command -v getent >/dev/null; then
          getent hosts maincloud.spacetimedb.com >/dev/null 2>/dev/null && getent hosts api.telegram.org >/dev/null 2>/dev/null && getent hosts saraksti.rigassatiksme.lv >/dev/null 2>/dev/null
        else
          nslookup maincloud.spacetimedb.com >/dev/null 2>/dev/null && nslookup api.telegram.org >/dev/null 2>/dev/null && nslookup saraksti.rigassatiksme.lv >/dev/null 2>/dev/null
        fi
      '; then
        exit 0
      fi
      sleep 5
    done
    exit 1
  "; then
    return 0
  fi

  log "Validation failed: satiksme dependency DNS"
  remote_compose_shell "${remote_release_dir}" "
    cid=\$(compose ps -q satiksme_bot 2>/dev/null || true)
    if [[ -z \"\${cid}\" ]]; then
      echo 'satiksme_bot container not found for DNS diagnostics' >&2
      exit 0
    fi

    echo '--- satiksme_bot /etc/resolv.conf ---' >&2
    docker exec \"\${cid}\" cat /etc/resolv.conf >&2 || true

    echo '--- satiksme_bot docker networks ---' >&2
    docker inspect --format '{{range \$name, \$network := .NetworkSettings.Networks}}{{printf \"%s\\n\" \$name}}{{end}}' \"\${cid}\" >&2 || true

    echo '--- satiksme_bot DNS lookup: maincloud.spacetimedb.com ---' >&2
    docker exec \"\${cid}\" sh -lc 'if command -v getent >/dev/null; then getent hosts maincloud.spacetimedb.com; else nslookup maincloud.spacetimedb.com; fi' >&2 || true

    echo '--- satiksme_bot DNS lookup: api.telegram.org ---' >&2
    docker exec \"\${cid}\" sh -lc 'if command -v getent >/dev/null; then getent hosts api.telegram.org; else nslookup api.telegram.org; fi' >&2 || true

    echo '--- satiksme_bot DNS lookup: saraksti.rigassatiksme.lv ---' >&2
    docker exec \"\${cid}\" sh -lc 'if command -v getent >/dev/null; then getent hosts saraksti.rigassatiksme.lv; else nslookup saraksti.rigassatiksme.lv; fi' >&2 || true
  " || true
  collect_remote_validation_diagnostics "${remote_release_dir}" satiksme_bot satiksme_tunnel
  exit 1
}

validate_remote_ticket_phone_bridge_workload_health() {
  local remote_release_dir="$1"

  validate_remote_running_services "${remote_release_dir}" "expected services running" ticket_phone_bridge
  validate_remote_probe "${remote_release_dir}" "ticket-phone-bridge local health" \
    "wait_until_ok compose exec -T ticket_phone_bridge sh -lc '/usr/local/bin/ticket-phone-bridge-health >/dev/null 2>/dev/null'" \
    ticket_phone_bridge
}

validate_remote_qbittorrent_workload_health() {
  local remote_release_dir="$1"

  validate_remote_running_services "${remote_release_dir}" "expected services running" qbittorrent qbittorrent_housekeeper
  validate_remote_probe "${remote_release_dir}" "qBittorrent containers are healthy" \
    "deadline=\$((SECONDS + 180))
      all_healthy=0
      while (( SECONDS < deadline )); do
        all_healthy=1
        for service_name in qbittorrent qbittorrent_housekeeper; do
          container_id=\$(compose ps -q \"\${service_name}\" 2>/dev/null || true)
          health_status=''
          if [[ -n \"\${container_id}\" ]]; then
            health_status=\$(docker inspect --format \"{{.State.Health.Status}}\" \"\${container_id}\" 2>/dev/null || true)
          fi
          if [[ \"\${health_status}\" != healthy ]]; then
            all_healthy=0
            break
          fi
        done
        (( all_healthy == 1 )) && break
        sleep 5
      done
      (( all_healthy == 1 ))" \
    qbittorrent qbittorrent_housekeeper
  validate_remote_host_probe "${remote_release_dir}" "qBittorrent capped storage and managed preferences" \
    "set -a
      . '${remote_release_dir}/release.env'
      set +a
      test \"\${ARBUZAS_QBITTORRENT_PUID}\" = \"\$(id -u)\"
      test \"\${ARBUZAS_QBITTORRENT_PGID}\" = \"\$(id -g)\"
      sudo -n bash '${remote_release_dir}/infra/example.invalid/qbittorrent/install-storage.sh' check
      sudo -n '${QBITTORRENT_REMOTE_CONFIG_TOOL}' \
        --path '${QBITTORRENT_REMOTE_CONFIG_FILE}' \
        --uid \"\${ARBUZAS_QBITTORRENT_PUID}\" \
        --gid \"\${ARBUZAS_QBITTORRENT_PGID}\" \
        --check" \
    qbittorrent qbittorrent_housekeeper
  validate_remote_probe "${remote_release_dir}" "qBittorrent loopback WebUI and public peer bindings" \
    "inspect_json=\$(mktemp)
      housekeeper_inspect_json=\$(mktemp)
      trap 'rm -f \"\${inspect_json}\" \"\${housekeeper_inspect_json}\"' EXIT
      container_id=\$(compose ps -q qbittorrent)
      housekeeper_container_id=\$(compose ps -q qbittorrent_housekeeper)
      docker inspect \"\${container_id}\" > \"\${inspect_json}\"
      docker inspect \"\${housekeeper_container_id}\" > \"\${housekeeper_inspect_json}\"
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' qbittorrent-inspect \"\${inspect_json}\" \"\${housekeeper_inspect_json}\" '${ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT}' '${ARBUZAS_QBITTORRENT_WEBUI_PORT}' '${ARBUZAS_QBITTORRENT_PEER_PORT}'
      docker exec \"\${container_id}\" /usr/local/bin/qbittorrent-memory-health
      docker exec \"\${housekeeper_container_id}\" grep -Fx '134217728' /sys/fs/cgroup/memory.max >/dev/null
      docker exec \"\${housekeeper_container_id}\" grep -Fx '0' /sys/fs/cgroup/memory.swap.max >/dev/null
      docker exec \"\${housekeeper_container_id}\" grep -Fx 'oom 0' /sys/fs/cgroup/memory.events >/dev/null
      docker exec \"\${housekeeper_container_id}\" grep -Fx 'oom_kill 0' /sys/fs/cgroup/memory.events >/dev/null
      network_json=\$(docker network inspect arbuzas_qbittorrent_private)
      printf '%s' \"\${network_json}\" | '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' qbittorrent-network -
      wait_until_ok curl -fsS \
        -H 'Host: ${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT}' \
        'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}/api/v2/app/version' \
        | grep -Fx 'v5.2.3' >/dev/null" \
    qbittorrent qbittorrent_housekeeper
  validate_remote_probe "${remote_release_dir}" "qBittorrent private Tailscale VueTorrent page needs no login" \
    "root='https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}'
      wait_until_ok sh -lc 'test \"\$(curl -fsS https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}/api/v2/app/version)\" = v5.2.3'
      tmpdir=\$(mktemp -d)
      trap 'rm -rf \"\${tmpdir}\"' EXIT
      curl -fsS \"\${root}/api/v2/app/preferences\" > \"\${tmpdir}/preferences.json\"
      curl -fsS \"\${root}/api/v2/app/buildInfo\" > \"\${tmpdir}/build-info.json\"
      curl -fsS \"\${root}/\" > \"\${tmpdir}/index.html\"
      headers=\$(curl -fsSI \"\${root}/\" | tr -d \"\\r\")
      printf '%s\\n' \"\${headers}\" | grep -Fi 'x-frame-options:' >/dev/null
      printf '%s\\n' \"\${headers}\" | grep -Fi 'content-security-policy:' >/dev/null
      grep -Fi 'VueTorrent' \"\${tmpdir}/index.html\" >/dev/null
      compose exec -T qbittorrent_housekeeper wget -q -T 3 -O - http://127.0.0.1:9091/status > \"\${tmpdir}/housekeeper-status.json\"
      compose exec -T qbittorrent_housekeeper env > \"\${tmpdir}/housekeeper.env\"
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' qbittorrent-policy \"\${tmpdir}/preferences.json\" \"\${tmpdir}/housekeeper-status.json\" \"\${tmpdir}/housekeeper.env\" \"\${tmpdir}/build-info.json\" '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' '${ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT}' '${ARBUZAS_QBITTORRENT_PEER_PORT}'" \
    qbittorrent qbittorrent_housekeeper
  validate_remote_host_probe "${remote_release_dir}" "qBittorrent Tailscale route preserves HTTPS :10000" \
    "tmp=\$(mktemp)
      trap 'rm -f \"\${tmp}\"' EXIT
      tailscale serve status --json > \"\${tmp}\"
      '${TAILSCALE_ROUTE_REMOTE_TOOL}' validate qbittorrent '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}' \"\${tmp}\" '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}'" \
    qbittorrent qbittorrent_housekeeper
}

validate_remote_jellyfin_workload_health() {
  local remote_release_dir="$1"

  validate_remote_running_services "${remote_release_dir}" "expected services running" jellyfin
  validate_remote_probe "${remote_release_dir}" "Jellyfin container is healthy" \
    "deadline=\$((SECONDS + 180))
      healthy=0
      while (( SECONDS < deadline )); do
        container_id=\$(compose ps -q jellyfin 2>/dev/null || true)
        if [[ -n \"\${container_id}\" ]] &&
           [[ \"\$(docker inspect --format '{{.State.Health.Status}}' \"\${container_id}\" 2>/dev/null || true)\" == healthy ]]; then
          healthy=1
          break
        fi
        sleep 5
      done
      (( healthy == 1 ))" \
    jellyfin

  validate_remote_host_probe "${remote_release_dir}" "Jellyfin state, media, and admin secret are safe" \
    "set -a
      . '${remote_release_dir}/release.env'
      set +a
      test \"\${ARBUZAS_JELLYFIN_PUID}\" = \"\$(id -u)\"
      test \"\${ARBUZAS_JELLYFIN_PGID}\" = \"\$(id -g)\"
      sudo -n bash '${remote_release_dir}/infra/example.invalid/qbittorrent/install-storage.sh' check
      for path in \
        '${JELLYFIN_REMOTE_ROOT}' \
        '${JELLYFIN_REMOTE_ROOT}/config' \
        '${JELLYFIN_REMOTE_ROOT}/cache' \
        '${JELLYFIN_REMOTE_ROOT}/tmp' \
        '${JELLYFIN_REMOTE_ROOT}/transcodes'; do
        test -d \"\${path}\"
        test ! -L \"\${path}\"
        test \"\$(stat -c '%u:%g:%a' \"\${path}\")\" = \"\${ARBUZAS_JELLYFIN_PUID}:\${ARBUZAS_JELLYFIN_PGID}:750\"
      done
      sudo -n test -f '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'
      sudo -n test ! -L '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'
      test \"\$(sudo -n stat -c '%u:%g:%a' '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}')\" = '0:0:600'
      sudo -n '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' jellyfin-password '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'" \
    jellyfin

  validate_remote_probe "${remote_release_dir}" "Jellyfin limits and loopback-only read-only media mount" \
    "inspect_json=\$(mktemp)
      trap 'rm -f \"\${inspect_json}\"' EXIT
      container_id=\$(compose ps -q jellyfin)
      docker inspect \"\${container_id}\" > \"\${inspect_json}\"
      set -a
      . '${remote_release_dir}/release.env'
      set +a
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' jellyfin-inspect \"\${inspect_json}\" \"\${ARBUZAS_JELLYFIN_PUID}:\${ARBUZAS_JELLYFIN_PGID}\" '${ARBUZAS_JELLYFIN_INTERNAL_PORT}' '${ARBUZAS_JELLYFIN_HOST_PORT}'
      grep -Fx '536870912' /sys/fs/cgroup/system.slice/docker-\${container_id}.scope/memory.max >/dev/null 2>&1 || \
        docker exec \"\${container_id}\" grep -Fx '536870912' /sys/fs/cgroup/memory.max >/dev/null
      docker exec \"\${container_id}\" grep -Fx '0' /sys/fs/cgroup/memory.swap.max >/dev/null
      docker exec \"\${container_id}\" grep -Fx 'oom 0' /sys/fs/cgroup/memory.events >/dev/null
      docker exec \"\${container_id}\" grep -Fx 'oom_kill 0' /sys/fs/cgroup/memory.events >/dev/null
      network_json=\$(docker network inspect arbuzas_jellyfin_private)
      printf '%s' \"\${network_json}\" | '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' jellyfin-network -
      curl -fsS --connect-timeout 2 --max-time 5 \
        'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}/health' | grep -Fx Healthy >/dev/null" \
    jellyfin

  validate_remote_host_probe "${remote_release_dir}" "Jellyfin passwordless profile, library, and direct-play policy" \
    "sudo -n '${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' check \
      --url 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \
      --admin-password-file '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'" \
    jellyfin

  validate_remote_probe "${remote_release_dir}" "Jellyfin private Tailscale interface" \
    "root='https://${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}:${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}'
      wait_until_ok sh -lc 'curl -fsS https://${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}:${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}/health | grep -Fx Healthy >/dev/null'
      curl -fsSL \"\${root}/web/\" | grep -Fi Jellyfin >/dev/null
      test \"\$(curl -fsS --connect-timeout 3 --max-time 8 \
        'https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}/api/v2/app/version')\" = v5.2.3
      panel_code=\$(curl -skS --connect-timeout 3 --max-time 8 -o /dev/null -w '%{http_code}' \
        'https://${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}:10000/' || true)
      [[ \"\${panel_code}\" != 000 ]]" \
    jellyfin

  validate_remote_host_probe "${remote_release_dir}" "Jellyfin exact Tailscale route and existing routes" \
    "tmp=\$(mktemp)
      trap 'rm -f \"\${tmp}\"' EXIT
      tailscale serve status --json > \"\${tmp}\"
      '${TAILSCALE_ROUTE_REMOTE_TOOL}' validate jellyfin '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' '${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}' 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \"\${tmp}\" '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}'" \
    jellyfin
}

validate_remote_meshcentral_workload_health() {
  local remote_release_dir="$1"

  validate_remote_running_services "${remote_release_dir}" "MeshCentral container is running" meshcentral
  validate_remote_probe "${remote_release_dir}" "MeshCentral container health" \
    "wait_until_ok compose ps --status running meshcentral >/dev/null" \
    meshcentral
  validate_remote_host_probe "${remote_release_dir}" "MeshCentral direct HTTPS endpoint" \
    "deadline=\$((SECONDS + 120))
      reachable=0
      while (( SECONDS < deadline )); do
        if curl -fsS --connect-timeout 10 \"https://${ARBUZAS_MESHCENTRAL_HOSTNAME}:${ARBUZAS_MESHCENTRAL_HOST_PORT}/\" >/dev/null 2>&1; then
          reachable=1
          break
        fi
        sleep 2
      done
      (( reachable == 1 ))" \
    meshcentral
  validate_remote_root_probe "${remote_release_dir}" "MeshCentral private state and policy" \
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' meshcentral-state" \
    meshcentral
  validate_remote_probe "${remote_release_dir}" "MeshCentral container boundary" \
    "inspect_json=\$(mktemp)
      trap 'rm -f \"\${inspect_json}\"' EXIT
      container_id=\$(compose ps -q meshcentral)
      process_umask=\$(docker exec \"\${container_id}\" /bin/sh -lc \"awk '/^Umask:/{print \\\$2}' /proc/1/status\")
      if [[ \"\${process_umask}\" != '0077' ]]; then
        echo \"MeshCentral process umask is \${process_umask:-missing}, expected 0077\" >&2
        exit 1
      fi
      docker inspect \"\${container_id}\" > \"\${inspect_json}\"
      '${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' meshcentral-inspect \"\${inspect_json}\" '${ARBUZAS_MESHCENTRAL_HOST_PORT}'" \
    meshcentral
}

validate_remote_tuvuma_workload_health() {
  local remote_release_dir="$1"
  validate_remote_running_services "${remote_release_dir}" "Tuvuma preview services running" tuvuma tuvuma_tunnel
  validate_remote_probe "${remote_release_dir}" "Tuvuma health, private ingress, and current Quick Tunnel address" "
    app_id=\$(compose ps -q tuvuma)
    test -n \"\${app_id}\"
    test \"\$(docker inspect --format '{{json .HostConfig.PortBindings}}' \"\${app_id}\")\" = '{}'
    deadline=\$((SECONDS + 45))
    until [[ \"\$(docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}missing{{end}}' \"\${app_id}\")\" == healthy ]]; do
      (( SECONDS < deadline )) || exit 1
      sleep 2
    done
    tunnel_url=\$(compose exec -T tuvuma sh -c 'printf %s \"\${PUBLIC_ORIGIN:-}\"')
    if [[ -z \"\${tunnel_url}\" ]]; then
      tunnel_url=\$(compose logs --no-color --tail=200 tuvuma_tunnel 2>&1 | grep -Eo 'https://[a-z0-9-]+\\.trycloudflare\\.com' | tail -n 1)
    fi
    [[ \"\${tunnel_url}\" =~ ^https://[a-z0-9-]+\\.trycloudflare\\.com$ ]]
    test -n \"\${tunnel_url}\"
    curl -fsS --retry 5 --retry-all-errors --retry-delay 2 --connect-timeout 3 --max-time 8 \"\${tunnel_url}/healthz\" >/dev/null
    printf 'Tuvuma preview: %s\\n' \"\${tunnel_url}\"
  " tuvuma tuvuma_tunnel
}

validate_remote_ticket_remote_workload_health() {
  local remote_release_dir="$1"
  local ticket_hdr_declared=0
  local ticket_declared_services=''
  local ticket_sidecar_health="if command -v node >/dev/null; then node -e 'fetch(\"http://127.0.0.1:9346/healthz\",{signal:AbortSignal.timeout(8000),redirect:\"manual\"}).then(r=>{if(!r.ok)throw Error();return r.json()}).then(b=>{if(b.status!==\"ok\")throw Error()}).catch(()=>process.exit(1))'; else curl -fsS http://127.0.0.1:9346/healthz | grep -F '\"status\":\"ok\"' >/dev/null; fi"
  local ticket_required_services=(ticket_phone_bridge ticket_remote_spacetime_sidecar ticket_remote ticket_remote_tunnel)

  if ! ticket_declared_services="$(remote_root_shell "
    docker compose --project-name example.invalid \
      --env-file '${remote_release_dir}/release.env' \
      -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml' \
      config --services
  ")"; then
    log "Validation failed: Ticket Compose service discovery"
    mark_remote_validation_failed
    collect_remote_validation_diagnostics "${remote_release_dir}" ticket_remote
    return 1
  fi
  if printf '%s\n' "${ticket_declared_services}" | grep -Fxq ticket_hdr_transformer; then
    ticket_hdr_declared=1
    ticket_required_services+=(ticket_hdr_transformer)
  fi

  validate_remote_running_services "${remote_release_dir}" "expected services running" "${ticket_required_services[@]}"
  validate_remote_probe "${remote_release_dir}" "ticket-phone-bridge local health" \
    "wait_until_ok compose exec -T ticket_phone_bridge sh -lc '/usr/local/bin/ticket-phone-bridge-health >/dev/null 2>/dev/null'" \
    "${ticket_required_services[@]}"
  validate_remote_probe "${remote_release_dir}" "ticket-remote direct bridge health" \
    "wait_until_ok compose exec -T ticket_remote sh -lc 'if command -v curl >/dev/null; then curl -fsS http://ticket_phone_bridge:9388/api/v1/health >/dev/null; else wget -q -T 8 -O /dev/null http://ticket_phone_bridge:9388/api/v1/health; fi'" \
    ticket_phone_bridge ticket_remote
  validate_remote_probe "${remote_release_dir}" "ticket-remote Spacetime sidecar health" \
    "wait_until_ok compose exec -T ticket_remote_spacetime_sidecar sh -lc $(shell_quote "${ticket_sidecar_health}")" \
    ticket_remote_spacetime_sidecar ticket_remote
  if (( ticket_hdr_declared == 1 )); then
    validate_remote_probe "${remote_release_dir}" "ticket HDR transformer health" \
      "wait_until_ok compose exec -T ticket_hdr_transformer sh -lc 'curl -fsS http://127.0.0.1:9352/healthz | grep -F \"\\\"output\\\":\\\"jpeg-iso-21496-gainmap\\\"\" >/dev/null'" \
      ticket_hdr_transformer ticket_remote
  else
    validate_remote_host_probe "${remote_release_dir}" "retired Ticket HDR transformer is absent" \
      "test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=ticket_hdr_transformer')\"" \
      ticket_remote
  fi
  validate_remote_probe "${remote_release_dir}" "ticket-remote local health" \
    "wait_until_ok compose exec -T ticket_remote sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_TICKET_REMOTE_PORT}/api/v1/livez >/dev/null; else wget -q -T 8 -O /dev/null http://127.0.0.1:${ARBUZAS_TICKET_REMOTE_PORT}/api/v1/livez; fi'" \
    "${ticket_required_services[@]}"
  validate_remote_probe "${remote_release_dir}" "ticket-remote production state backend" \
    "ticket_state_backend_ok() {
      file_backend=\$(sed -n 's/^TICKET_REMOTE_STATE_BACKEND=//p' /etc/example.invalid/env/ticket-remote.env | tail -1)
      case \"\${file_backend}\" in ''|spacetime|spacetimedb) ;; *) return 1 ;; esac
      compose exec -T ticket_remote sh -lc 'test \"\${TICKET_REMOTE_PRODUCTION}\" = true && case \"\${TICKET_REMOTE_STATE_BACKEND}\" in spacetime|spacetimedb) exit 0 ;; *) exit 1 ;; esac'
    }; wait_until_ok ticket_state_backend_ok" \
    ticket_remote
  validate_remote_probe "${remote_release_dir}" "ticket-remote public container secrets scoped" \
    "wait_until_ok compose exec -T ticket_remote sh -lc 'test ! -e /root/.android/adbkey && test ! -e /root/.android/adbkey.pub && test ! -e /root/.android/adb_known_hosts.pb && test ! -d /etc/example.invalid/secrets && test -d /run/secrets/ticket-remote'" \
    ticket_remote
  validate_remote_probe "${remote_release_dir}" "ticket-remote active configured backend" \
    "active_configured_backend_ok() {
      active=\$(sed -n 's/.*\"backendId\"[[:space:]]*:[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p' /srv/example.invalid/ticket-remote/state/active-phone-backend.json 2>/dev/null | head -1)
      if [[ -z \"\${active}\" ]]; then
        active=pixel
      fi
      [[ \"\${active}\" = pixel ]] || return 1
      compose exec -T ticket_remote sh -lc 'test \"\${TICKET_REMOTE_PHONE_BACKEND_ID}\" = pixel && test \"\${TICKET_REMOTE_PHONE_BASE_URL}\" = \"http://ticket_phone_bridge:9388\" && { if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_TICKET_REMOTE_PORT}/api/v1/livez >/dev/null; else wget -q -T 8 -O /dev/null http://127.0.0.1:${ARBUZAS_TICKET_REMOTE_PORT}/api/v1/livez; fi; }'
    }
    wait_until_ok active_configured_backend_ok" \
    "${ticket_required_services[@]}"
  validate_remote_probe "${remote_release_dir}" "ticket-remote public login shell" \
    "wait_until_ok sh -lc 'code=\$(curl -sS -o /dev/null -w \"%{http_code}\" https://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/ 2>/dev/null || true); case \"\${code}\" in 200|302) exit 0 ;; *) exit 1 ;; esac'" \
    "${ticket_required_services[@]}"
  validate_remote_probe "${remote_release_dir}" "ticket-remote public HTTP redirects to HTTPS" \
    "wait_until_ok sh -lc 'result=\$(curl -sS -o /dev/null -w \"%{http_code} %{redirect_url}\" http://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/ 2>/dev/null || true); case \"\${result}\" in \"301 https://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/\"*|\"308 https://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/\"*) exit 0 ;; *) printf \"%s\\n\" \"\${result}\" >&2; exit 1 ;; esac'" \
    ticket_remote ticket_remote_tunnel
  validate_remote_probe "${remote_release_dir}" "ticket-remote public safety headers" \
    "wait_until_ok sh -lc 'headers=\$(curl -fsSI https://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/ 2>/dev/null | tr -d \"\\r\"); printf \"%s\\n\" \"\${headers}\" | grep -Fi \"strict-transport-security:\" >/dev/null && printf \"%s\\n\" \"\${headers}\" | grep -Fi \"content-security-policy:\" >/dev/null && printf \"%s\\n\" \"\${headers}\" | grep -Fi \"x-frame-options:\" >/dev/null && printf \"%s\\n\" \"\${headers}\" | grep -Fi \"x-content-type-options:\" >/dev/null'" \
    ticket_remote ticket_remote_tunnel
  validate_remote_probe "${remote_release_dir}" "ticket-remote auth configured" \
    "auth_configured_ok() { mode=\$(sed -n 's/^TICKET_REMOTE_AUTH_MODE=//p' /etc/example.invalid/env/ticket-remote.env | tail -1); case \"\${mode}\" in ''|spacetime|spacetimeauth|oidc) grep -Eq '^TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID=.+' /etc/example.invalid/env/ticket-remote.env && grep -Eq '^TICKET_REMOTE_SESSION_SIGNING_KEY=.+' /etc/example.invalid/env/ticket-remote.env ;; cloudflare|cloudflare-access|cf-access) grep -Eq '^TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN=.+' /etc/example.invalid/env/ticket-remote.env && grep -Eq '^TICKET_REMOTE_CF_ACCESS_AUDIENCE=.+' /etc/example.invalid/env/ticket-remote.env ;; dev|development|none) return 1 ;; *) return 1 ;; esac; }; wait_until_ok auth_configured_ok" \
    ticket_remote
  validate_remote_probe "${remote_release_dir}" "ticket-remote runtime OIDC issuer" \
    "runtime_oidc_ok() {
      backend=\$(sed -n 's/^TICKET_REMOTE_STATE_BACKEND=//p' /etc/example.invalid/env/ticket-remote.env | tail -1)
      case \"\${backend}\" in
        ''|spacetime) ;;
        *) return 0 ;;
      esac
      expected='https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/oidc'
      issuer=\$(sed -n 's/^TICKET_REMOTE_SPACETIME_OIDC_ISSUER=//p' /etc/example.invalid/env/ticket-remote.env | tail -1)
      [[ \"\${issuer}\" = \"\${expected}\" ]] || return 1
      body=\$(curl -fsS \"\${issuer}/.well-known/openid-configuration\") || return 1
      printf %s \"\${body}\" | grep -F \"\\\"issuer\\\":\\\"\${expected}\\\"\" >/dev/null || return 1
      printf %s \"\${body}\" | grep -F \"\\\"jwks_uri\\\":\\\"\${expected}/jwks.json\\\"\" >/dev/null || return 1
      jwks=\$(curl -fsS \"\${expected}/jwks.json\") || return 1
      printf %s \"\${jwks}\" | grep -F '\"keys\"' >/dev/null
    }; wait_until_ok runtime_oidc_ok" \
    ticket_remote
  # Local UI preferences are allowed; retired auth-token keys remain forbidden.
  validate_remote_probe "${remote_release_dir}" "ticket-remote stale viewer code absent" \
    "compose exec -T ticket_remote sh -lc 'set -e
      binary=/usr/local/bin/ticket-remote
      app_js=\$(mktemp)
      trap \"rm -f \\\"\${app_js}\\\"\" EXIT
      cat > \"\${app_js}\"
      test -s \"\${app_js}\"
      grep -aE -e \"claim-dialog|confirmClaim\" -e \"mozBrightness|AmbientLightSensor|screen\\\\.brightness|setBrightness\" -e \"ticket_remote_spacetime_token|ticket_remote_pkce\" \"\${binary}\" >/dev/null && exit 1
      grep -aF -e \"send({ type: '\\''tap'\\'', x: options.tap.x\" -e \"snapTarget: '\\''control_code_button'\\''\" -e \"type: '\\''quick_claim_tap'\\''\" -e \"runControlMutation\" -e \"claimControl()\" -e \"releaseControl(\" -e \"revokeControl(\" -e \"inputQueueLimit = 30\" -e \"inputDrainDelayMs = 35\" \"\${binary}\" >/dev/null && exit 1
      grep -aF -e \"RTCPeerConnection\" -e \"webrtc_ice_config\" -e \"webrtcVideo\" -e \"iceTransportPolicy\" -e \"Savieno WebRTC video\" -e \"TURN\" -e \"legacy_frame_in_tsf2_stream\" -e \"version: '\\''legacy'\\''\" -e \"configuredFrameEnvelope\" -e \"|| '\\''legacy'\\''\" \"\${app_js}\" >/dev/null && exit 1
      # Rust may lower these literal comparisons into machine instructions.
      # Prove the retired HTTP contract instead of searching executable bytes.
      for retired_route in request close; do
        if command -v curl >/dev/null; then
          status=\$(curl -sS -o /dev/null -w \"%{http_code}\" -X POST \"http://127.0.0.1:9338/api/v1/control-code/\${retired_route}\")
        else
          headers=\$(wget -S -O /dev/null --post-data=\"\" \"http://127.0.0.1:9338/api/v1/control-code/\${retired_route}\" 2>&1) || true
          status=\$(printf \"%s\\n\" \"\${headers}\" | sed -n \"s/^[[:space:]]*HTTP\\/[^ ]*[[:space:]]\\([0-9][0-9][0-9]\\).*/\\1/p\" | tail -1)
        fi
        test \"\${status}\" = 410
      done
      grep -aF \"control_code_request\" \"\${binary}\" >/dev/null
      grep -aF \"generate_control_code\" \"\${binary}\" >/dev/null && exit 1
      grep -aF \"requestControlCode\" \"\${binary}\" >/dev/null
      grep -aF -e \"navigator.wakeLock.request\" -e \"requestFullscreen\" -e \"toolbarCollapseAnchorPx\" \"\${binary}\" >/dev/null && exit 1
      grep -aF -- \"--ticket-viewport-height\" \"\${binary}\" >/dev/null
      grep -aF -e \"gesturechange\" -e \"dblclick\" \"\${binary}\" >/dev/null && exit 1
      grep -aF \"touch-action: pan-y\" \"\${binary}\" >/dev/null
      grep -aF \"VideoDecoder\" \"\${binary}\" >/dev/null
      grep -aF \"EncodedVideoChunk\" \"\${binary}\" >/dev/null
      grep -aF \"tsf3\" \"\${binary}\" >/dev/null
    ' < '${remote_release_dir}/workloads/ticket-remote/internal/web/static/app.js'" \
    ticket_remote
}

validate_remote_selected_smoke_health() {
  local remote_release_dir="$1"
  local require_current_link="${2:-0}"
  local selected_service_args=""
  local diagnostics_services=()
  local ticket_sidecar_health="if command -v node >/dev/null; then node -e 'fetch(\"http://127.0.0.1:9346/healthz\",{signal:AbortSignal.timeout(8000),redirect:\"manual\"}).then(r=>{if(!r.ok)throw Error();return r.json()}).then(b=>{if(!Object.hasOwn(b,\"status\"))throw Error()}).catch(()=>process.exit(1))'; else curl -fsS http://127.0.0.1:9346/healthz | grep -F '\"status\"' >/dev/null; fi"

  if ! [[ "${ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS}" =~ ^[1-9][0-9]*$ ]]; then
    echo "ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS must be a positive integer" >&2
    return 2
  fi

  selected_service_args="$(compose_target_service_args)"
  populate_current_diagnostic_services diagnostics_services
  validate_remote_probe "${remote_release_dir}" "batched selected-service smoke readiness" "
    ticket_smoke_probe_pids=()
    ticket_smoke_probe_labels=()
    ticket_smoke_probe_logs=()

    cleanup_ticket_smoke_probes() {
      local probe_pid=''
      local probe_log=''

      for probe_pid in \"\${ticket_smoke_probe_pids[@]}\"; do
        kill -TERM -- \"-\${probe_pid}\" >/dev/null 2>&1 || true
      done
      for probe_pid in \"\${ticket_smoke_probe_pids[@]}\"; do
        wait \"\${probe_pid}\" >/dev/null 2>&1 || true
      done
      for probe_log in \"\${ticket_smoke_probe_logs[@]}\"; do
        rm -f \"\${probe_log}\"
      done
      ticket_smoke_probe_pids=()
      ticket_smoke_probe_labels=()
      ticket_smoke_probe_logs=()
    }

    trap 'cleanup_ticket_smoke_probes; exit 130' INT
    trap 'cleanup_ticket_smoke_probes; exit 143' TERM
    trap cleanup_ticket_smoke_probes EXIT

    start_ticket_smoke_probe() {
      local probe_label=\"\$1\"
      local probe_command=\"\$2\"
      local probe_log=''

      probe_log=\$(mktemp /tmp/arbuzas-ticket-smoke.XXXXXX) || return 1
      ticket_smoke_probe_labels+=(\"\${probe_label}\")
      ticket_smoke_probe_logs+=(\"\${probe_log}\")
      export -f compose
      setsid timeout --kill-after=1s 2s bash -c \"\${probe_command}\" >\"\${probe_log}\" 2>&1 &
      ticket_smoke_probe_pids+=(\"\$!\")
    }

    collect_ticket_smoke_probe_status() {
      local probe_index=0
      local probe_pid=''
      local failed=0

      for probe_pid in \"\${ticket_smoke_probe_pids[@]}\"; do
        if ! wait \"\${probe_pid}\"; then
          printf 'Ticket smoke probe failed: %s\\n' \"\${ticket_smoke_probe_labels[probe_index]}\" >&2
          sed 's/^/  /' \"\${ticket_smoke_probe_logs[probe_index]}\" >&2 || true
          failed=1
        fi
        ((probe_index += 1))
      done

      for probe_index in \"\${!ticket_smoke_probe_logs[@]}\"; do
        rm -f \"\${ticket_smoke_probe_logs[probe_index]}\"
      done
      ticket_smoke_probe_pids=()
      ticket_smoke_probe_labels=()
      ticket_smoke_probe_logs=()
      (( failed == 0 ))
    }

    smoke_ready() {
      local declared_services=''
      local running=''
      local service_name=''

      [[ -f '${remote_release_dir}/release.env' ]] || return 1
      [[ -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml' ]] || return 1
      if [[ '${require_current_link}' == '1' ]]; then
        [[ \"\$(readlink -f '${REMOTE_CURRENT_LINK}')\" == \"\$(readlink -f '${remote_release_dir}')\" ]] || return 1
      fi

      declared_services=\$(compose config --services) || return 1
      running=\$(compose ps --services --status running | tr '\n' ' ') || return 1
      for service_name in${selected_service_args}; do
        if ! printf '%s\\n' \"\${declared_services}\" | grep -Fxq \"\${service_name}\"; then
          if [[ \"\${service_name}\" == ticket_hdr_transformer || \"\${service_name}\" == satiksme_analyzer ]]; then
            test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter \"label=com.docker.compose.service=\${service_name}\")\" || return 1
            continue
          fi
          return 1
        fi
        case \" \${running} \" in
          *\" \${service_name} \"*) ;;
          *) return 1 ;;
        esac
      done

      if [[ '${VALIDATE_TRAIN}' == '1' ]]; then
        compose exec -T train_bot sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_TRAIN_BOT_PORT}/api/v1/health; else wget -q -T 4 -O - http://127.0.0.1:${ARBUZAS_TRAIN_BOT_PORT}/api/v1/health; fi >/dev/null' >/dev/null 2>&1 || return 1
        curl -fsS --connect-timeout 2 --max-time 4 https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/api/v1/health >/dev/null 2>&1 || return 1
      fi
      if [[ '${VALIDATE_SATIKSME}' == '1' ]]; then
        compose exec -T satiksme_bot sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_SATIKSME_BOT_PORT}/api/v1/health; else wget -q -T 8 -O - http://127.0.0.1:${ARBUZAS_SATIKSME_BOT_PORT}/api/v1/health; fi >/dev/null' >/dev/null 2>&1 || return 1
        curl -fsS --connect-timeout 2 --max-time 4 https://${ARBUZAS_SATIKSME_BOT_HOSTNAME}/api/v1/health >/dev/null 2>&1 || return 1
      fi
      if [[ '${VALIDATE_TICKET_PHONE_BRIDGE}' == '1' ]]; then
        case \" \${running} \" in *' ticket_phone_bridge '*) ;; *) return 1 ;; esac
        compose exec -T ticket_phone_bridge sh -lc '/usr/local/bin/ticket-phone-bridge-health >/dev/null' >/dev/null 2>&1 || return 1
      fi
      if [[ '${VALIDATE_QBITTORRENT}' == '1' ]]; then
        for service_name in qbittorrent qbittorrent_housekeeper; do
          case \" \${running} \" in *\" \${service_name} \"*) ;; *) return 1 ;; esac
          container_id=\$(compose ps -q \"\${service_name}\")
          [[ \"\$(docker inspect --format '{{.State.Health.Status}}' \"\${container_id}\")\" == healthy ]] || return 1
        done
        curl -fsS --connect-timeout 2 --max-time 4 \
          -H 'Host: ${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT}' \
          http://127.0.0.1:${ARBUZAS_QBITTORRENT_WEBUI_PORT}/api/v2/app/version \
          | grep -Fx v5.2.3 >/dev/null || return 1
      fi
      if [[ '${VALIDATE_JELLYFIN}' == '1' ]]; then
        case \" \${running} \" in *' jellyfin '*) ;; *) return 1 ;; esac
        container_id=\$(compose ps -q jellyfin)
        [[ -n \"\${container_id}\" ]] || return 1
        health_status=\$(docker inspect --format '{{.State.Health.Status}}' \"\${container_id}\" 2>/dev/null || true)
        [[ \"\${health_status}\" == healthy ]] || return 1
        curl -fsS --connect-timeout 2 --max-time 4 \
          'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}/health' \
          | grep -Fx Healthy >/dev/null || return 1
        sudo -n '${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' check \
          --url 'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}' \
          --admin-password-file '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}' >/dev/null || return 1
      fi
      if [[ '${VALIDATE_TICKET_REMOTE}' == '1' ]]; then
        for service_name in ticket_phone_bridge ticket_remote_spacetime_sidecar ticket_remote ticket_remote_tunnel; do
          case \" \${running} \" in
            *\" \${service_name} \"*) ;;
            *) return 1 ;;
          esac
        done
        if printf '%s\\n' \"\${declared_services}\" | grep -Fxq ticket_hdr_transformer; then
          case \" \${running} \" in *' ticket_hdr_transformer '*) ;; *) return 1 ;; esac
        else
          test -z \"\$(docker ps -aq --filter 'label=com.docker.compose.project=example.invalid' --filter 'label=com.docker.compose.service=ticket_hdr_transformer')\" || return 1
        fi
        start_ticket_smoke_probe 'ticket phone bridge local health' \"compose exec -T ticket_phone_bridge sh -lc '/usr/local/bin/ticket-phone-bridge-health >/dev/null'\" || return 1
        start_ticket_smoke_probe 'Ticket Remote direct bridge health' \"compose exec -T ticket_remote sh -lc 'if command -v curl >/dev/null; then curl -fsS http://ticket_phone_bridge:9388/api/v1/health >/dev/null; else wget -q -T 8 -O /dev/null http://ticket_phone_bridge:9388/api/v1/health; fi'\" || return 1
        start_ticket_smoke_probe 'Ticket Remote Spacetime sidecar health' $(shell_quote "compose exec -T ticket_remote_spacetime_sidecar sh -lc $(shell_quote "${ticket_sidecar_health}")") || return 1
        if printf '%s\\n' \"\${declared_services}\" | grep -Fxq ticket_hdr_transformer; then
          start_ticket_smoke_probe 'Ticket HDR transformer health' \"compose exec -T ticket_hdr_transformer sh -lc 'curl -fsS http://127.0.0.1:9352/healthz | grep -F \\\"jpeg-iso-21496-gainmap\\\" >/dev/null'\" || return 1
        fi
        start_ticket_smoke_probe 'Ticket Remote livez' \"compose exec -T ticket_remote sh -lc 'if command -v curl >/dev/null; then curl -fsS http://127.0.0.1:${ARBUZAS_TICKET_REMOTE_PORT}/api/v1/livez >/dev/null; else wget -q -T 8 -O /dev/null http://127.0.0.1:${ARBUZAS_TICKET_REMOTE_PORT}/api/v1/livez; fi'\" || return 1
        start_ticket_smoke_probe 'Ticket Remote public page' 'public_code=\$(curl -sS --connect-timeout 2 --max-time 4 -o /dev/null -w \"%{http_code}\" https://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/ 2>/dev/null || true); case \"\${public_code}\" in 200|302) ;; *) echo \"expected Ticket Remote public page status 200 or 302, got \${public_code}\" >&2; exit 1 ;; esac' || return 1
        start_ticket_smoke_probe 'Ticket Remote public health authorization' 'public_code=\$(curl -sS --connect-timeout 2 --max-time 4 -o /dev/null -w \"%{http_code}\" https://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/api/v1/health 2>/dev/null || true); [[ \"\${public_code}\" == 401 ]] || { echo \"expected Ticket Remote health status 401, got \${public_code}\" >&2; exit 1; }' || return 1
        collect_ticket_smoke_probe_status || return 1
      fi
    }

    deadline=\$((SECONDS + ${ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS}))
    until smoke_ready; do
      if (( SECONDS >= deadline )); then
        echo 'selected services did not pass batched smoke readiness before timeout' >&2
        compose ps >&2 || true
        exit 1
      fi
      sleep 1
    done
  " ${diagnostics_services[@]+"${diagnostics_services[@]}"} || return $?
  if (( VALIDATE_TRAIN == 1 )); then
    validate_remote_release_identity "${remote_release_dir}" train_bot "${ARBUZAS_TRAIN_BOT_PORT}" || return $?
  fi
}

validate_remote_workload_health() {
  local remote_release_dir="$1"

  validate_remote_train_workload_health "${remote_release_dir}"
  validate_remote_satiksme_workload_health "${remote_release_dir}"
  validate_remote_ticket_phone_bridge_workload_health "${remote_release_dir}"
  validate_remote_qbittorrent_workload_health "${remote_release_dir}"
  validate_remote_jellyfin_workload_health "${remote_release_dir}"
  validate_remote_meshcentral_workload_health "${remote_release_dir}"
  validate_remote_ticket_remote_workload_health "${remote_release_dir}"
  validate_remote_tiny_vless_workload_health "${remote_release_dir}" "${VALIDATION_PROFILE}"
}

validate_remote_selected_workload_health() {
  local remote_release_dir="$1"

  if (( VALIDATE_TRAIN == 1 )); then
    validate_remote_train_workload_health "${remote_release_dir}"
  fi
  if (( VALIDATE_SATIKSME == 1 )); then
    validate_remote_satiksme_workload_health "${remote_release_dir}"
  fi
  if (( VALIDATE_TICKET_PHONE_BRIDGE == 1 )); then
    validate_remote_ticket_phone_bridge_workload_health "${remote_release_dir}"
  fi
  if (( VALIDATE_QBITTORRENT == 1 )); then
    validate_remote_qbittorrent_workload_health "${remote_release_dir}"
  fi
  if (( VALIDATE_JELLYFIN == 1 )); then
    validate_remote_jellyfin_workload_health "${remote_release_dir}"
  fi
  if (( VALIDATE_MESHCENTRAL == 1 )); then
    validate_remote_meshcentral_workload_health "${remote_release_dir}"
  fi
  if (( VALIDATE_TICKET_REMOTE == 1 )); then
    validate_remote_ticket_remote_workload_health "${remote_release_dir}"
  fi
  if (( VALIDATE_TINY_VLESS == 1 )); then
    validate_remote_tiny_vless_workload_health "${remote_release_dir}" "${VALIDATION_PROFILE}"
  fi
  if (( VALIDATE_TUVUMA == 1 )); then
    validate_remote_tuvuma_workload_health "${remote_release_dir}"
  fi
}

validate_remote_current_release_link() {
  local remote_release_dir="$1"
  local diagnostics_services=()

  populate_current_diagnostic_services diagnostics_services

  validate_remote_host_probe "${remote_release_dir}" \
    "current release link updated" \
    "
      current_target=\$(readlink '${REMOTE_CURRENT_LINK}')
      [[ \"\${current_target}\" == '${remote_release_dir}' ]] || {
        echo \"${REMOTE_CURRENT_LINK} points to \${current_target}, expected ${remote_release_dir}\" >&2
        exit 1
      }
    " \
    ${diagnostics_services[@]+"${diagnostics_services[@]}"}
}

validate_remote_swarm_baseline() {
  local remote_release_dir="$1"
  local diagnostics_services=()

  populate_current_diagnostic_services diagnostics_services

  validate_remote_host_probe "${remote_release_dir}" \
    "swarm inactive" \
    "
      swarm_state=\$(docker info --format '{{.Swarm.LocalNodeState}}')
      if [[ \"\${swarm_state}\" != 'inactive' ]]; then
        echo \"docker swarm must be inactive (found: \${swarm_state})\" >&2
        exit 1
      fi
    " \
    ${diagnostics_services[@]+"${diagnostics_services[@]}"}

  validate_remote_host_probe "${remote_release_dir}" \
    "swarm service and stack lists empty" \
    "
      services=\$(docker service ls --format '{{.Name}}' 2>/dev/null || true)
      stacks=\$(docker stack ls --format '{{.Name}}' 2>/dev/null || true)
      if [[ -n \"\$(printf '%s' \"\${services}\" | awk 'NF')\" ]]; then
        echo \"active Docker Swarm services detected: \${services}\" >&2
        exit 1
      fi
      if [[ -n \"\$(printf '%s' \"\${stacks}\" | awk 'NF')\" ]]; then
        echo \"active Docker Swarm stacks detected: \${stacks}\" >&2
        exit 1
      fi
    " \
    ${diagnostics_services[@]+"${diagnostics_services[@]}"}
}

validate_remote_host_baseline() {
  local remote_release_dir="$1"

  validate_remote_private_configuration_permissions "${remote_release_dir}"
  validate_remote_swarm_baseline "${remote_release_dir}"
  validate_remote_retired_portainer_absence "${remote_release_dir}"
  validate_remote_retired_chatgpt_absence "${remote_release_dir}"
  validate_remote_retired_subscription_absence "${remote_release_dir}"
}

validate_remote_private_configuration_permissions() {
  local remote_release_dir="$1"
  local scope="${2:-all}"
  local diagnostics_services=()

  case "${scope}" in
    all|satiksme)
      ;;
    *)
      echo "unsupported private configuration validation scope: ${scope}" >&2
      return 1
      ;;
  esac

  populate_current_diagnostic_services diagnostics_services
  validate_remote_root_probe "${remote_release_dir}" \
    "private deployment configuration permissions" \
    "
      assert_private_file() {
        local path=\"\$1\"
        local expected=\"\$2\"
        [[ -f \"\${path}\" && ! -L \"\${path}\" ]] || {
          echo \"missing or unsafe private deployment file: \${path}\" >&2
          return 1
        }
        [[ \"\$(stat -c '%u:%g:%a' \"\${path}\")\" == \"\${expected}\" ]] || {
          echo \"private deployment file has unsafe ownership or mode: \${path}\" >&2
          return 1
        }
      }

      assert_private_file '/etc/example.invalid/env/satiksme-bot.env' '1001:1001:600'
      assert_private_file '/etc/example.invalid/secrets/satiksme-bot-spacetime.key' '1001:1001:600'
      assert_private_file '/etc/example.invalid/secrets/satiksme-bot-web-session-secret' '1001:1001:600'
      assert_private_file '/etc/example.invalid/secrets/satiksme-telegram-client.secret' '1001:1001:600'
      assert_private_file '/etc/example.invalid/cloudflared/satiksme-bot.json' '501:50:600'
      if [[ '${scope}' == 'all' ]]; then
        assert_private_file '/etc/example.invalid/env/train-bot.env' '1001:1001:600'
        assert_private_file '/etc/example.invalid/secrets/train-bot-spacetime.key' '1001:1001:600'
        assert_private_file '/etc/example.invalid/secrets/train-bot-web-session-secret' '1001:1001:600'
        assert_private_file '/etc/example.invalid/cloudflared/train-bot.json' '501:50:600'
        assert_private_file '/etc/example.invalid/env/ticket-remote.env' '1001:1001:600'
        assert_private_file '/etc/example.invalid/env/meshcentral.env' '0:0:600'
        assert_private_file '/etc/example.invalid/env/meshcentral-config.json' '0:0:600'
      fi

      if grep -Eq '^SATIKSME_CHAT_ANALYZER_(PHONE|PASSWORD|API_ID|API_HASH|GOOGLE_API_KEY|MODEL_API_KEY)=.+' \
          '/etc/example.invalid/env/satiksme-bot.env'; then
        echo 'Satiksme analyzer credentials remain inline in the host env' >&2
        exit 1
      fi
      if grep -Eq '^SATIKSME_CHAT_ANALYZER_MODEL_API_KEY(_FILE)?=' \
          '/etc/example.invalid/env/satiksme-bot.env'; then
        echo 'retired Satiksme analyzer model-key setting remains in the host env' >&2
        exit 1
      fi

      if ! grep -Eq '^SATIKSME_CHAT_ANALYZER_ENABLED=false$' \
          '/etc/example.invalid/env/satiksme-bot.env'; then
        echo 'SATIKSME_CHAT_ANALYZER_ENABLED must remain false in the public container' >&2
        exit 1
      fi

      if grep -Eq '^  satiksme_analyzer:' '${remote_release_dir}/infra/example.invalid/docker/compose.yml'; then
        assert_private_file '/etc/example.invalid/env/satiksme-chat-analyzer.env' '0:0:600'
        grep -Eq '^SATIKSME_CHAT_ANALYZER_ENABLED=true$' '/etc/example.invalid/env/satiksme-chat-analyzer.env'
        if grep -Eq '^(BOT_TOKEN|SATIKSME_CHAT_ANALYZER_(PHONE|PASSWORD|API_ID|API_HASH|GOOGLE_API_KEY|MODEL_API_KEY))=.+' '/etc/example.invalid/env/satiksme-chat-analyzer.env'; then
          echo 'private analyzer env contains inline credentials or a bot delivery credential' >&2
          exit 1
        fi
      fi

      old_analyzer_session='/srv/example.invalid/satiksme-bot/state/chat-analyzer.session'
      analyzer_session='/srv/example.invalid/satiksme-chat-analyzer/state/chat-analyzer.session'
      if [[ -e \"\${old_analyzer_session}\" || -L \"\${old_analyzer_session}\" ]]; then
        echo 'Satiksme analyzer session remains exposed inside public application state' >&2
        exit 1
      fi
      assert_private_file \"\${analyzer_session}\" '0:0:600'
      [[ -s \"\${analyzer_session}\" ]] || {
        echo 'restricted Satiksme analyzer session is empty' >&2
        exit 1
      }
      [[ \"\$(stat -c '%u:%g:%a' '/srv/example.invalid/satiksme-chat-analyzer')\" == '0:0:700' ]] || {
        echo 'Satiksme analyzer private root has unsafe ownership or mode' >&2
        exit 1
      }
      [[ \"\$(stat -c '%u:%g:%a' '/srv/example.invalid/satiksme-chat-analyzer/state')\" == '0:0:700' ]] || {
        echo 'Satiksme analyzer state directory has unsafe ownership or mode' >&2
        exit 1
      }
      for path in \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer/telegram-api-id.secret' \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer/telegram-api-hash.secret' \
        '/etc/example.invalid/secrets/satiksme-chat-analyzer/google-api-key.secret'; do
        if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then
          assert_private_file \"\${path}\" '0:0:600'
          [[ -s \"\${path}\" ]] || {
            echo \"restricted Satiksme analyzer credential is empty: \${path}\" >&2
            exit 1
          }
        fi
      done

      if [[ '${scope}' == 'all' ]]; then
        history_match=\$(find '/etc/example.invalid/env' -mindepth 1 -maxdepth 1 \
          \( -name '*.bak*' -o -name '*.before-*' -o -name '*.retired-*' -o -name '*~' \) \
          -print -quit)
      else
        history_match=\$(find '/etc/example.invalid/env' -mindepth 1 -maxdepth 1 \
          \( -name 'satiksme-bot.env.bak*' -o -name 'satiksme-bot.env.before-*' \
             -o -name 'satiksme-bot.env.retired-*' -o -name 'satiksme-bot.env~' \) \
          -print -quit)
      fi
      if [[ -n \"\${history_match}\" ]]; then
        echo 'unmanaged host environment history remains under /etc/example.invalid/env' >&2
        exit 1
      fi
    " \
    ${diagnostics_services[@]+"${diagnostics_services[@]}"}
}

preflight_remote_satiksme_private_configuration() {
  local remote_release_dir="${1:-${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}}"
  local REMOTE_VALIDATION_FAILED=0

  validate_remote_private_configuration_permissions "${remote_release_dir}" satiksme
}

validate_remote_retired_portainer_absence() {
  local remote_release_dir="$1"
  local diagnostics_services=()

  populate_current_diagnostic_services diagnostics_services

  validate_remote_host_probe "${remote_release_dir}" \
    "retired Portainer container and port stay absent" \
    "
      container_ids=\$(docker ps -aq \
        --filter 'label=com.docker.compose.project=example.invalid' \
        --filter 'label=com.docker.compose.service=portainer')
      [[ -z \"\${container_ids}\" ]] || {
        echo \"retired Portainer containers remain: \${container_ids}\" >&2
        exit 1
      }
      listeners=\$(ss -ltnH 'sport = :9443' || true)
      [[ -z \"\${listeners}\" ]] || {
        echo \"retired Portainer port 9443 is still listening: \${listeners}\" >&2
        exit 1
      }
    " \
    ${diagnostics_services[@]+"${diagnostics_services[@]}"}
}

validate_remote_retired_chatgpt_absence() {
  local remote_release_dir="$1"
  local diagnostics_services=()

  populate_current_diagnostic_services diagnostics_services

  validate_remote_host_probe "${remote_release_dir}" \
    "retired ChatGPT containers and broker port stay absent" \
    "
      for service_name in chatgpt_broker chatgpt_bot; do
        container_ids=\$(docker ps -aq \\
          --filter 'label=com.docker.compose.project=example.invalid' \\
          --filter \"label=com.docker.compose.service=\${service_name}\")
        [[ -z \"\${container_ids}\" ]] || {
          echo \"retired ChatGPT containers remain for \${service_name}: \${container_ids}\" >&2
          exit 1
        }
      done
      listeners=\$(ss -ltnH 'sport = :9348' || true)
      [[ -z \"\${listeners}\" ]] || {
        echo \"retired ChatGPT broker port 9348 is still listening: \${listeners}\" >&2
        exit 1
      }
    " \
    ${diagnostics_services[@]+"${diagnostics_services[@]}"}
}

validate_remote_retired_subscription_absence() {
  local remote_release_dir="$1"
  local diagnostics_services=()

  populate_current_diagnostic_services diagnostics_services

  validate_remote_host_probe "${remote_release_dir}" \
    "retired Subscription containers, configuration, listener, and public app stay absent" \
    "
      for service_name in subscription_bot subscription_tunnel; do
        container_ids=\$(docker ps -aq \\
          --filter 'label=com.docker.compose.project=example.invalid' \\
          --filter \"label=com.docker.compose.service=\${service_name}\")
        [[ -z \"\${container_ids}\" ]] || {
          echo \"retired Subscription containers remain for \${service_name}: \${container_ids}\" >&2
          exit 1
        }
      done
      for path in \
        '/etc/example.invalid/env/subscription-bot.env' \
        '/etc/example.invalid/cloudflared/subscription-bot.json' \
        '/etc/example.invalid/cloudflared/subscription-bot.yml' \
        '/srv/example.invalid/subscription-bot'; do
        [[ ! -e \"\${path}\" ]] || {
          echo \"retired Subscription active configuration remains: \${path}\" >&2
          exit 1
        }
      done
      listeners=\$(ss -ltnH 'sport = :9320' || true)
      [[ -z \"\${listeners}\" ]] || {
        echo \"retired Subscription port 9320 is still listening: \${listeners}\" >&2
        exit 1
      }
      public_code=\$(curl -sS --connect-timeout 3 --max-time 8 -o /dev/null -w '%{http_code}' \
        'https://example.invalid/pixel-stack/subscription/api/v1/health' || true)
      case \"\${public_code}\" in
        2??|3??)
          echo \"retired Subscription public app still responds with HTTP \${public_code}\" >&2
          exit 1
          ;;
      esac
    " \
    ${diagnostics_services[@]+"${diagnostics_services[@]}"}
}

validate_remote_release() {
  local target_release_id="${1:-${requested_release_id}}"
  local remote_release_dir
  local diagnostics_services=()
  local REMOTE_VALIDATION_FAILED=0
  remote_release_dir="$(resolve_remote_release_dir "${target_release_id}")" || return $?
  populate_current_diagnostic_services diagnostics_services

  if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then
    validate_remote_selected_smoke_health "${remote_release_dir}" 0
    if (( VALIDATE_TUVUMA == 1 )); then
      validate_remote_tuvuma_workload_health "${remote_release_dir}"
    fi
    if (( VALIDATE_TINY_VLESS == 1 )); then
      validate_remote_tiny_vless_workload_health "${remote_release_dir}" fast
    fi
    return_remote_validation_status
    return
  fi

  if [[ "${2:-0}" == 1 ]]; then
    validate_remote_probe "${remote_release_dir}" \
      "current release link updated and release bundle exists" \
      "
        current_target=\$(readlink '${REMOTE_CURRENT_LINK}')
        [[ \"\${current_target}\" == '${remote_release_dir}' ]] || {
          echo \"${REMOTE_CURRENT_LINK} points to \${current_target}, expected ${remote_release_dir}\" >&2
          exit 1
        }
        [[ -f '${remote_release_dir}/release.env' ]]
      " \
      ${diagnostics_services[@]+"${diagnostics_services[@]}"} || return $?
  else
    validate_remote_probe "${remote_release_dir}" \
      "release bundle exists" \
      "[[ -f '${remote_release_dir}/release.env' ]]" \
      ${diagnostics_services[@]+"${diagnostics_services[@]}"}
  fi

  if (( TARGETED_MODE == 1 )); then
    validate_remote_selected_workload_health "${remote_release_dir}"
    if [[ "${VALIDATION_PROFILE}" == "full" ]]; then
      validate_remote_host_baseline "${remote_release_dir}"
    fi
    return_remote_validation_status
    return
  fi

  validate_remote_workload_health "${remote_release_dir}"
  validate_remote_host_baseline "${remote_release_dir}"
  return_remote_validation_status
}

validate_deployed_release() {
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"

  if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then
    validate_remote_selected_smoke_health "${remote_release_dir}" 1 || return $?
    if (( VALIDATE_TUVUMA == 1 )); then
      validate_remote_tuvuma_workload_health "${remote_release_dir}" || return $?
    fi
    if (( VALIDATE_TINY_VLESS == 1 )); then
      validate_remote_tiny_vless_workload_health "${remote_release_dir}" fast
    fi
    return
  fi
  validate_remote_release "${ARBUZAS_RELEASE_ID}" 1
}

run_post_deploy_maintenance() {
  local protect_release_id="${1:-${ARBUZAS_RELEASE_ID}}"

  if ! run_local_release_cleanup "${protect_release_id}"; then
    log "Cleanup warning: local release cleanup failed, but the validated release remains successful"
  fi
  if [[ "${action}" == "rollback" ]]; then
    log "Remote cleanup skipped after rollback; local expired release cleanup still completed"
    return 0
  fi
  if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then
    log "Remote cleanup deferred by fast profile; local expired release cleanup still completed"
    return 0
  fi
  if [[ "${VALIDATION_PROFILE}" == "full" ]]; then
    cleanup_remote_public_bundle_versions || return $?
  fi
  run_automatic_remote_docker_gc
}

rollback_remote_release() {
  if [[ -z "${requested_release_id}" ]]; then
    echo "--release-id is required for rollback" >&2
    exit 2
  fi
  if [[ -n "${DEPLOY_ROLLBACK_DIR}" && -f "${DEPLOY_ROLLBACK_DIR}/state.json" ]]; then
    "${SCRIPT_DIR}/go/bin/arbuzas-compose-rollback-native" restore \
      "${DEPLOY_ROLLBACK_DIR}/transport.sh" "${DEPLOY_ROLLBACK_DIR}/state.json" || return $?
    DEPLOY_ROLLBACK_KEEP=0
    ARBUZAS_RELEASE_ID="${requested_release_id}"
    return 0
  fi
  ARBUZAS_RELEASE_ID="${requested_release_id}"
  local remote_release_dir="${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
  local rollback_service_args=""
  local rollback_tunnel_service_args=""
  if (( TARGETED_MODE == 1 )); then
    rollback_service_args="$(compose_target_service_args_without_tunnels)"
    rollback_tunnel_service_args="$(compose_target_tunnel_service_args)"
  else
    rollback_service_args="$(compose_all_service_args)"
  fi
  remote_root_shell "
    [[ -f '${remote_release_dir}/release.env' ]] || { echo 'missing release bundle: ${remote_release_dir}' >&2; exit 1; }
    [[ -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml' ]] || { echo 'missing rollback Compose file: ${remote_release_dir}' >&2; exit 1; }
    if [[ -z '${rollback_service_args}${rollback_tunnel_service_args}' ]]; then
      sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'
      exit 0
    fi
    if [[ '${VALIDATE_TUVUMA}' == '1' ]]; then export COMPOSE_PROFILES=tuvuma-preview; fi
    target_compose_args=(docker compose --project-name example.invalid --env-file '${remote_release_dir}/release.env' -f '${remote_release_dir}/infra/example.invalid/docker/compose.yml')
    declared_services=\$("\${target_compose_args[@]}" config --services)
    rollback_services=()
    rollback_tunnel_services=()
    absent_rollback_services=()
    for rollback_service in${rollback_service_args}; do
      if printf '%s\\n' \"\${declared_services}\" | grep -Fxq \"\${rollback_service}\"; then
        rollback_services+=(\"\${rollback_service}\")
      else
        case \"\${rollback_service}\" in
          ticket_hdr_transformer) absent_rollback_services+=(\"\${rollback_service}\") ;;
          tuvuma|satiksme_analyzer) absent_rollback_services+=(\"\${rollback_service}\") ;;
          *) echo \"rollback release is missing required selected service: \${rollback_service}\" >&2; exit 1 ;;
        esac
      fi
    done
    if [[ '${TARGETED_MODE}' == '1' ]]; then
      case ' ${rollback_service_args} ' in
        *' ticket_remote '*)
          if printf '%s\n' "\${declared_services}" | grep -Fxq ticket_hdr_transformer; then
            rollback_services+=(ticket_hdr_transformer)
          fi
          ;;
      esac
    fi
    for rollback_service in${rollback_tunnel_service_args}; do
      if printf '%s\\n' \"\${declared_services}\" | grep -Fxq \"\${rollback_service}\"; then
        rollback_tunnel_services+=(\"\${rollback_service}\")
      else
        case \"\${rollback_service}\" in
          tuvuma_tunnel) absent_rollback_services+=(\"\${rollback_service}\") ;;
          *) echo \"rollback release is missing required selected tunnel: \${rollback_service}\" >&2; exit 1 ;;
        esac
      fi
    done
    $(compose_image_admission_script)
    require_release_images '${remote_release_dir}' \${rollback_services[@]+\"\${rollback_services[@]}\"} \${rollback_tunnel_services[@]+\"\${rollback_tunnel_services[@]}\"} || exit \$?
    sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'
    cd '${REMOTE_CURRENT_LINK}'
    compose_args=(docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml')
    for retired_service in portainer chatgpt_broker chatgpt_bot subscription_bot subscription_tunnel; do
      retired_container_ids=\$(docker ps -aq \
        --filter 'label=com.docker.compose.project=example.invalid' \
        --filter \"label=com.docker.compose.service=\${retired_service}\")
      if [[ -n \"\${retired_container_ids}\" ]]; then
        if \"\${compose_args[@]}\" config --services | grep -Fxq \"\${retired_service}\"; then
          \"\${compose_args[@]}\" rm -s -f \"\${retired_service}\"
        else
          docker rm -f \${retired_container_ids}
        fi
      fi
    done
    if [[ '${TARGETED_MODE}' == '1' ]]; then
      if (( \${#rollback_services[@]} > 0 )); then
        \"\${compose_args[@]}\" up -d --no-build --pull never --force-recreate --no-deps \"\${rollback_services[@]}\"
      fi
      if (( \${#rollback_tunnel_services[@]} > 0 )); then
        \"\${compose_args[@]}\" up -d --no-build --pull never --force-recreate --no-deps \"\${rollback_tunnel_services[@]}\"
      fi
      for absent_service in \${absent_rollback_services[@]+\"\${absent_rollback_services[@]}\"}; do
        absent_container_ids=\$(docker ps -aq \
          --filter 'label=com.docker.compose.project=example.invalid' \
          --filter \"label=com.docker.compose.service=\${absent_service}\")
        if [[ -n \"\${absent_container_ids}\" ]]; then
          echo \"removing selected service absent from rollback release: \${absent_service}\" >&2
          docker rm -f \${absent_container_ids}
        fi
      done
    else
      \"\${compose_args[@]}\" up -d --no-build --pull never --remove-orphans \"\${rollback_services[@]}\"
    fi
  " || return $?
  stabilize_remote_declared_docker_no_swap_limits
}

run_host_mirror() {
  local mirror_action="$1"
  shift || true
  local args=()
  args=("${HOST_MIRROR_SCRIPT}" "${mirror_action}" --profile "${HOST_MIRROR_PROFILE}" --mirror-root "${HOST_MIRROR_ROOT}" --ssh-target "$(remote_target)")
  if [[ -n "${ARBUZAS_SSH_PORT}" ]]; then
    args+=(--ssh-port "${ARBUZAS_SSH_PORT}")
  fi
  if [[ -n "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}" ]]; then
    args+=(--ssh-known-hosts-file "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}")
  fi
  ARBUZAS_HOST_MIRROR_PRIVILEGED="${ARBUZAS_HOST_MIRROR_PRIVILEGED:-1}" \
    "${args[@]}" "$@"
}

run_host_mirror_push() {
  local changed_paths_file="$1"
  local args=()
  args=("${HOST_MIRROR_SCRIPT}" push --profile "${HOST_MIRROR_PROFILE}" --mirror-root "${HOST_MIRROR_ROOT}" --ssh-target "$(remote_target)" --changed-paths-file "${changed_paths_file}")
  if [[ -n "${ARBUZAS_SSH_PORT}" ]]; then
    args+=(--ssh-port "${ARBUZAS_SSH_PORT}")
  fi
  if [[ -n "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}" ]]; then
    args+=(--ssh-known-hosts-file "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}")
  fi
  ARBUZAS_HOST_MIRROR_PRIVILEGED="${ARBUZAS_HOST_MIRROR_PRIVILEGED:-1}" \
    "${args[@]}"
}

host_mirror_affected_services() {
  local changed_paths_file="$1"
  ARBUZAS_HOST_MIRROR_PRIVILEGED="${ARBUZAS_HOST_MIRROR_PRIVILEGED:-1}" \
    "${HOST_MIRROR_SCRIPT}" affected --profile "${HOST_MIRROR_PROFILE}" --changed-paths-file "${changed_paths_file}"
}

csv_join_services() {
  local joined=""
  local service_name
  for service_name in "$@"; do
    if [[ -z "${joined}" ]]; then
      joined="${service_name}"
    else
      joined="${joined},${service_name}"
    fi
  done
  printf '%s' "${joined}"
}

prepare_remote_tiny_vless_config_rollback() {
  local output_variable="$1"
  local backup_root=""
  backup_root="$(remote_root_command "
    base='/srv/example.invalid/tiny-vless/config-rollbacks'
    mkdir -p \"\${base}\"
    chown root:root \"\${base}\"
    chmod 0700 \"\${base}\"
    rollback_dir=\$(mktemp -d \"\${base}/pending.XXXXXX\")
    chmod 0700 \"\${rollback_dir}\"
    if [[ -f /etc/example.invalid/env/tiny-vless.env && ! -L /etc/example.invalid/env/tiny-vless.env ]]; then
      cp -a /etc/example.invalid/env/tiny-vless.env \"\${rollback_dir}/environment\"
      touch \"\${rollback_dir}/environment.present\"
    fi
    if [[ -d /etc/example.invalid/secrets/tiny-vless && ! -L /etc/example.invalid/secrets/tiny-vless ]]; then
      cp -a /etc/example.invalid/secrets/tiny-vless \"\${rollback_dir}/secrets\"
      touch \"\${rollback_dir}/secrets.present\"
    fi
    printf '%s\n' \"\${rollback_dir}\"
  " 1 | tail -n 1 | tr -d '\r\n')" || return $?
  [[ "${backup_root}" =~ ^/srv/example.invalid/tiny-vless/config-rollbacks/pending\.[A-Za-z0-9]+$ ]] || {
    echo "invalid tiny-vless config rollback path" >&2
    return 1
  }
  printf -v "${output_variable}" '%s' "${backup_root}"
}

restore_remote_tiny_vless_config_rollback() {
  local backup_root="$1"
  [[ "${backup_root}" =~ ^/srv/example.invalid/tiny-vless/config-rollbacks/pending\.[A-Za-z0-9]+$ ]] || {
    echo "refusing unsafe tiny-vless config rollback path" >&2
    return 1
  }
  remote_root_command "
    rollback_dir=$(shell_quote "${backup_root}")
    [[ -d \"\${rollback_dir}\" && ! -L \"\${rollback_dir}\" ]] || {
      echo 'missing tiny-vless config rollback snapshot' >&2
      exit 1
    }
    rm -f /etc/example.invalid/env/tiny-vless.env
    rm -rf /etc/example.invalid/secrets/tiny-vless
    if [[ -f \"\${rollback_dir}/environment.present\" ]]; then
      cp -a \"\${rollback_dir}/environment\" /etc/example.invalid/env/tiny-vless.env
    fi
    if [[ -f \"\${rollback_dir}/secrets.present\" ]]; then
      cp -a \"\${rollback_dir}/secrets\" /etc/example.invalid/secrets/tiny-vless
    fi
  " 1
}

cleanup_remote_tiny_vless_config_rollback() {
  local backup_root="$1"
  [[ -z "${backup_root}" ]] && return 0
  [[ "${backup_root}" =~ ^/srv/example.invalid/tiny-vless/config-rollbacks/pending\.[A-Za-z0-9]+$ ]] || return 1
  remote_root_command "rm -rf -- $(shell_quote "${backup_root}")" 1
}

deploy_config_from_mirror() {
  local changed_paths_file
  local affected_output=""
  local -a affected_services=()
  local -a compose_services=()
  local service_name=""
  local service_args=""
  local satiksme_changed=0
  local tiny_vless_changed=0
  local tiny_vless_config_rollback=""
  changed_paths_file="$(mktemp "${TMPDIR:-/tmp}/arbuzas-host-mirror-changed.XXXXXX")" || return $?
  DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH="${changed_paths_file}"
  trap 'cleanup_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" >/dev/null 2>&1 || true; rm -f "${changed_paths_file}"; DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH=""; trap - RETURN' RETURN
  prepare_remote_tiny_vless_config_rollback tiny_vless_config_rollback || return $?

  harden_remote_release_env_permissions || return $?
  run_host_mirror_push "${changed_paths_file}" || return $?
  if grep -Eq '^etc/example.invalid/(env/tiny-vless\.env|secrets/tiny-vless(/|$))' "${changed_paths_file}"; then
    tiny_vless_changed=1
  fi
  if affected_output="$(host_mirror_affected_services "${changed_paths_file}")"; then
    :
  else
    if (( tiny_vless_changed == 1 )); then
      restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || true
    fi
    return 1
  fi
  if [[ -z "${affected_output}" ]]; then
    log "Deploy config: mirror is already in sync; no services need restart"
    return 0
  fi

  while IFS= read -r service_name; do
    [[ -n "${service_name}" ]] || continue
    affected_services+=("${service_name}")
  done <<< "${affected_output}"

  log "Deploy config: affected services $(csv_join_services "${affected_services[@]}")"
  for service_name in "${affected_services[@]}"; do
    if [[ "${service_name}" == "tiny_vless" ]]; then
      tiny_vless_changed=1
    else
      compose_services+=("${service_name}")
      service_args+=" ${service_name}"
      if [[ "${service_name}" == "satiksme_bot" ]]; then
        satiksme_changed=1
      fi
    fi
  done
  if ! prepare_remote_ticket_runtime_permissions --selected-services "${compose_services[@]}"; then
    if (( tiny_vless_changed == 1 )); then
      restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || true
    fi
    return 1
  fi
  if (( satiksme_changed == 1 )) && ! preflight_remote_satiksme_private_configuration "${REMOTE_CURRENT_LINK}"; then
    if (( tiny_vless_changed == 1 )); then
      restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || true
    fi
    return 1
  fi
  remote_shell "
    [[ -f '${REMOTE_CURRENT_LINK}/release.env' ]] || { echo 'missing active release: ${REMOTE_CURRENT_LINK}/release.env' >&2; exit 1; }
    [[ -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' ]] || { echo 'missing active compose file under ${REMOTE_CURRENT_LINK}' >&2; exit 1; }
  " || {
    if (( tiny_vless_changed == 1 )); then
      restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || true
    fi
    return 1
  }
  if (( ${#compose_services[@]} > 0 )); then
    remote_root_shell "
      $(compose_image_admission_script)
      require_release_images '${REMOTE_CURRENT_LINK}'${service_args} || exit \$?
      cd '${REMOTE_CURRENT_LINK}'
      docker compose --project-name example.invalid --env-file '${REMOTE_CURRENT_LINK}/release.env' -f '${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml' up -d --no-build --pull never --force-recreate --no-deps${service_args}
    " || {
      if (( tiny_vless_changed == 1 )); then
        restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || true
      fi
      return 1
    }
    if ! stabilize_remote_declared_docker_no_swap_limits; then
      if (( tiny_vless_changed == 1 )); then
        restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || true
      fi
      return 1
    fi
  fi
  if (( tiny_vless_changed == 1 )); then
    if ! run_remote_tiny_vless_manager_at_source \
      deploy \
      "${REMOTE_CURRENT_LINK}/infra/example.invalid/tiny-vless" \
      standard; then
      restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || return 1
      run_remote_tiny_vless_manager_at_source \
        abort \
        "${REMOTE_CURRENT_LINK}/infra/example.invalid/tiny-vless" \
        standard || return 1
      return 1
    fi
    if ! run_remote_tiny_vless_manager_at_source \
      validate \
      "${REMOTE_CURRENT_LINK}/infra/example.invalid/tiny-vless" \
      standard; then
      restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || return 1
      run_remote_tiny_vless_manager_at_source \
        abort \
        "${REMOTE_CURRENT_LINK}/infra/example.invalid/tiny-vless" \
        standard || return 1
      return 1
    fi
    if ! run_remote_tiny_vless_manager_at_source \
      commit \
      "${REMOTE_CURRENT_LINK}/infra/example.invalid/tiny-vless" \
      standard; then
      restore_remote_tiny_vless_config_rollback "${tiny_vless_config_rollback}" || return 1
      run_remote_tiny_vless_manager_at_source \
        abort \
        "${REMOTE_CURRENT_LINK}/infra/example.invalid/tiny-vless" \
        standard || return 1
      return 1
    fi
  fi
}

while (( $# > 0 )); do
  case "$1" in
    check-local-build|deploy|validate|rollback|cleanup-docker|memory-report|install-memory-report|install-config-tools|validate-memory-report|install-netdata|validate-netdata|install-thinkpad-fan|validate-thinkpad-fan|mirror-pull|mirror-audit|mirror-push|deploy-config)
      if [[ -n "${action}" ]]; then
        echo "Only one action is allowed" >&2
        exit 2
      fi
      action="$1"
      ;;
    --release-id)
      shift
      requested_release_id="${1:-}"
      ;;
    --services)
      local_services_before="${#REQUESTED_SERVICES[@]}"
      shift
      if [[ -z "${1:-}" ]]; then
        echo "--services requires a value" >&2
        exit 2
      fi
      IFS=',' read -r -a parsed_services <<< "${1}"
      for service_name in "${parsed_services[@]}"; do
        service_name="$(trim_whitespace "${service_name}")"
        if [[ -z "${service_name}" ]]; then
          continue
        fi
        if ! is_known_service "${service_name}"; then
          echo "Unknown service: ${service_name}" >&2
          exit 2
        fi
        append_unique REQUESTED_SERVICES "${service_name}"
      done
      if [[ "${#REQUESTED_SERVICES[@]}" == "${local_services_before}" ]]; then
        echo "--services requires at least one service name" >&2
        exit 2
      fi
      ;;
    --validation-profile|--validation-level)
      shift
      VALIDATION_PROFILE="${1:-}"
      VALIDATION_PROFILE_OPTION_SET=1
      if [[ -z "${VALIDATION_PROFILE}" ]]; then
        echo "--validation-profile requires a value" >&2
        exit 2
      fi
      ;;
    --ssh-host)
      shift
      ARBUZAS_HOST="${1:-}"
      ;;
    --ssh-user)
      shift
      ARBUZAS_USER="${1:-}"
      ;;
    --ssh-port)
      shift
      ARBUZAS_SSH_PORT="${1:-}"
      ;;
    --ssh-known-hosts-file)
      shift
      ARBUZAS_SSH_KNOWN_HOSTS_FILE="${1:-}"
      ;;
    --env-file)
      shift
      if [[ -f "${1:-}" ]]; then
        set -a
        # shellcheck disable=SC1090
        . "${1}"
        set +a
      fi
      ;;
    --apply)
      CLEANUP_DOCKER_APPLY=1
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

if [[ -z "${action}" ]]; then
  usage >&2
  exit 2
fi

if [[ -n "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}" ]]; then
  [[ "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}" == /* ]] || {
    echo "--ssh-known-hosts-file must be an absolute path" >&2
    exit 2
  }
  [[ -f "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}" && -r "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}" ]] || {
    echo "--ssh-known-hosts-file must name a readable file" >&2
    exit 2
  }
fi

validate_validation_profile
validate_qbittorrent_fixed_parameters
validate_jellyfin_fixed_parameters

if (( VALIDATION_PROFILE_OPTION_SET == 1 )); then
  case "${action}" in
    deploy|validate|rollback)
      ;;
    *)
      echo "--validation-profile is only supported for deploy, validate, and rollback" >&2
      exit 2
      ;;
  esac
fi

if (( ${#REQUESTED_SERVICES[@]} > 0 )); then
  case "${action}" in
    deploy|validate|rollback)
      ;;
    *)
      echo "--services is only supported for deploy, validate, and rollback" >&2
      exit 2
      ;;
  esac
fi

if (( CLEANUP_DOCKER_APPLY == 1 )) && [[ "${action}" != "cleanup-docker" ]]; then
  echo "--apply is only supported for cleanup-docker" >&2
  exit 2
fi

if [[ "${action}" == check-local-build ]]; then
  check_local_build
  exit $?
fi

resolve_requested_services
require_tuvuma_budget_verification

case "${action}" in
  deploy|validate|rollback)
    if [[ "${VALIDATION_PROFILE}" != "full" ]] && (( TARGETED_MODE == 0 )); then
      echo "Validation profile ${VALIDATION_PROFILE} requires --services; unscoped operations use the full profile" >&2
      exit 2
    fi
    ;;
esac

start_deployment_timing_reporting

require_cmd ssh
case "${action}" in
  memory-report)
    ;;
  *)
    require_cmd scp
    ;;
esac
case "${action}" in
  memory-report|install-memory-report|install-config-tools|validate-memory-report|mirror-pull|mirror-audit|mirror-push|deploy-config)
    ;;
  *)
    require_cmd curl
    ;;
esac

case "${action}" in
  mirror-pull)
    run_host_mirror pull
    ;;
  mirror-audit)
    run_host_mirror audit
    ;;
  mirror-push)
    changed_paths_file="$(mktemp "${TMPDIR:-/tmp}/arbuzas-host-mirror-changed.XXXXXX")"
    trap 'rm -f "${changed_paths_file}"' EXIT
    run_host_mirror_push "${changed_paths_file}"
    if [[ -s "${changed_paths_file}" ]]; then
      log "Mirror push changed:"
      sed 's/^/  /' "${changed_paths_file}"
    fi
    ;;
  deploy-config)
    run_timed_phase deploy_config deploy_config_from_mirror
    ;;
  deploy)
    require_cmd tar
    ARBUZAS_RELEASE_ID="${requested_release_id:-${ARBUZAS_RELEASE_ID}}"
    ARBUZAS_RELEASE_DIR="${LOCAL_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
    enforce_release_source_policy
    previous_release_id=""
    run_timed_phase resolve_current_release resolve_remote_current_release_id previous_release_id || true
    run_timed_phase snapshot_running_services prepare_remote_release_rollback
    if (( TARGETED_MODE == 1 )); then
      log "Deploy: targeted services $(csv_join_services "${REQUESTED_SERVICES[@]}") profile=${VALIDATION_PROFILE}"
      if tiny_vless_deployment_selected; then
        log "Deploy: external component tiny_vless profile=${VALIDATION_PROFILE}"
      fi
    fi
    mirror_changed_paths_file="$(mktemp "${TMPDIR:-/tmp}/arbuzas-host-mirror-changed.XXXXXX")"
    DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH="${mirror_changed_paths_file}"
    if ! run_timed_phase package_release prepare_deploy_release_payload || \
        ! run_timed_phase build_images prepare_local_release_artifacts; then
      exit 1
    fi
    run_timed_phase mirror_push run_host_mirror_push "${mirror_changed_paths_file}"
    run_timed_phase prepare_ticket_permissions prepare_remote_ticket_runtime_permissions
    if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then
      log "Host layout preparation skipped: fast profile reuses the active complete release"
    else
      run_timed_phase prepare_host prepare_remote_host_layout
    fi
    run_timed_phase install_config_tools install_remote_config_tools || exit 1
    run_timed_phase upload_release copy_deploy_release_payload
    run_timed_phase install_meshcentral_cert_runtime install_remote_meshcentral_certificate_runtime
    if ! run_timed_phase adopt_tiny_vless adopt_remote_tiny_vless; then
      exit 1
    fi
    if ! run_timed_phase render_tunnels render_deploy_cloudflared_configs; then
      exit 1
    fi
    if ! run_timed_phase prepare_jellyfin prepare_remote_jellyfin_runtime; then
      exit 1
    fi
    if ! run_timed_phase prepare_compose validate_and_prepare_remote_release_compose; then
      log "Compose validation or external image preparation failed before release activation; the current release and running services are unchanged"
      exit 1
    fi
    if [[ "${VALIDATION_PROFILE}" == "fast" ]] && \
        ! run_timed_phase prepare_image_aliases prepare_remote_release_image_aliases; then
      exit 1
    fi
    if ! run_timed_phase load_components load_remote_component_artifacts || \
        ! run_timed_phase load_images load_remote_release_images; then
      log "Image artifact admission failed before release activation; the current release and running services are unchanged"
      exit 1
    fi
    if targeted_service_selected satiksme_bot && \
        ! run_timed_phase preflight_private_configuration preflight_remote_satiksme_private_configuration; then
      log "Private configuration preflight failed before Satiksme recreation; the current release and running services are unchanged"
      exit 1
    fi
    if ! run_timed_phase prepare_qbittorrent prepare_remote_qbittorrent_runtime; then
      exit 1
    fi
    deploy_ready_for_validation=1
    tiny_vless_deploy_completed=0
    [[ -z "${DEPLOY_ROLLBACK_DIR}" ]] || DEPLOY_ROLLBACK_KEEP=1
    if ! run_timed_phase activate_services activate_remote_release_services; then
      deploy_ready_for_validation=0
    fi
    if (( deploy_ready_for_validation == 1 )) && \
        ! run_timed_phase stabilize_limits stabilize_remote_declared_docker_no_swap_limits; then
      deploy_ready_for_validation=0
    fi
    if (( deploy_ready_for_validation == 1 )); then
      if run_timed_phase restart_tiny_vless deploy_remote_tiny_vless; then
        if tiny_vless_deployment_selected; then
          tiny_vless_deploy_completed=1
        fi
      else
        if tiny_vless_deployment_selected; then
          run_timed_phase abort_tiny_vless abort_remote_tiny_vless || true
        fi
        deploy_ready_for_validation=0
      fi
    fi
    if (( deploy_ready_for_validation == 1 )) && ! run_timed_phase bootstrap_jellyfin bootstrap_remote_jellyfin; then
      deploy_ready_for_validation=0
    fi
    if (( deploy_ready_for_validation == 1 )) && ! run_timed_phase publish_qbittorrent publish_remote_qbittorrent_tailscale; then
      deploy_ready_for_validation=0
    fi
    if (( deploy_ready_for_validation == 1 )) && ! run_timed_phase publish_jellyfin publish_remote_jellyfin_tailscale; then
      deploy_ready_for_validation=0
    fi
    if (( deploy_ready_for_validation == 1 )) && run_timed_phase validate_release validate_deployed_release; then
      if run_timed_phase commit_tiny_vless commit_remote_tiny_vless; then
        DEPLOY_ROLLBACK_KEEP=0
        run_timed_phase post_deploy_maintenance run_post_deploy_maintenance
        exit 0
      fi
    fi
    if (( tiny_vless_deploy_completed == 1 )); then
      if ! run_timed_phase rollback_tiny_vless rollback_remote_tiny_vless; then
        log "Tiny-VLESS rollback failed; retaining the current release pointer for explicit recovery"
        exit 1
      fi
    fi
    if [[ -n "${previous_release_id}" && "${previous_release_id}" != "${ARBUZAS_RELEASE_ID}" ]]; then
      log "Deploy validation failed; rolling back to ${previous_release_id}"
      requested_release_id="${previous_release_id}"
      if qbittorrent_deployment_selected && ! previous_release_has_qbittorrent "${previous_release_id}"; then
        run_timed_phase rollback_release rollback_release_before_qbittorrent "${previous_release_id}" owned-only
        if jellyfin_deployment_selected && ! previous_release_has_jellyfin "${previous_release_id}"; then
          run_timed_phase rollback_jellyfin_route remove_remote_jellyfin_tailscale_route owned-only
        fi
        run_timed_phase validate_rollback validate_release_before_qbittorrent_recovery "${previous_release_id}" owned-only
      else
        if qbittorrent_deployment_selected && previous_release_has_qbittorrent "${previous_release_id}"; then
          run_timed_phase prepare_rollback_qbittorrent prepare_remote_qbittorrent_runtime "${previous_release_id}" 1
        fi
        if jellyfin_deployment_selected && previous_release_has_jellyfin "${previous_release_id}"; then
          run_timed_phase prepare_rollback_jellyfin prepare_remote_jellyfin_runtime "${previous_release_id}" 1
        fi
        if jellyfin_deployment_selected && ! previous_release_has_jellyfin "${previous_release_id}"; then
          run_timed_phase rollback_release rollback_release_before_jellyfin "${previous_release_id}" owned-only
          run_timed_phase validate_rollback validate_release_before_jellyfin_recovery "${previous_release_id}" owned-only
        else
          run_timed_phase rollback_release rollback_remote_release
          if [[ -n "${DEPLOY_ROLLBACK_DIR}" || "${VALIDATION_PROFILE}" == "fast" ]]; then
            run_timed_phase validate_rollback validate_remote_selected_smoke_health "${REMOTE_RELEASES_ROOT}/${previous_release_id}" 1
          else
            run_timed_phase validate_rollback validate_remote_current_release_link "${REMOTE_RELEASES_ROOT}/${previous_release_id}"
            run_timed_phase validate_rollback_services validate_remote_release "${previous_release_id}"
          fi
        fi
      fi
    fi
    exit 1
    ;;
  validate)
    if (( TARGETED_MODE == 1 )); then
      log "Validate: targeted services $(csv_join_services "${REQUESTED_SERVICES[@]}") profile=${VALIDATION_PROFILE}"
      if (( VALIDATE_TINY_VLESS == 1 )); then
        log "Validate: external component tiny_vless profile=${VALIDATION_PROFILE}"
      fi
    fi
    run_timed_phase validate_release validate_remote_release "${requested_release_id}"
    ;;
  rollback)
    if [[ -z "${requested_release_id}" ]]; then
      echo "--release-id is required for rollback" >&2
      exit 2
    fi
    run_timed_phase harden_release_env_permissions harden_remote_release_env_permissions
    if qbittorrent_deployment_selected && ! previous_release_has_qbittorrent "${requested_release_id}"; then
      run_timed_phase rollback_release rollback_release_before_qbittorrent "${requested_release_id}" force-managed
      if jellyfin_deployment_selected && ! previous_release_has_jellyfin "${requested_release_id}"; then
        run_timed_phase rollback_jellyfin_route remove_remote_jellyfin_tailscale_route force-managed
      fi
      run_timed_phase validate_rollback validate_release_before_qbittorrent_recovery "${requested_release_id}" force-managed
    else
      if qbittorrent_deployment_selected && previous_release_has_qbittorrent "${requested_release_id}"; then
        run_timed_phase admit_rollback_qbittorrent remote_root_shell "
          $(compose_image_admission_script)
          require_release_images $(shell_quote "${REMOTE_RELEASES_ROOT}/${requested_release_id}") qbittorrent qbittorrent_housekeeper
        "
        run_timed_phase prepare_rollback_qbittorrent prepare_remote_qbittorrent_runtime "${requested_release_id}" 1
      fi
      if jellyfin_deployment_selected && ! previous_release_has_jellyfin "${requested_release_id}"; then
        run_timed_phase rollback_release rollback_release_before_jellyfin "${requested_release_id}" force-managed
        run_timed_phase validate_rollback validate_release_before_jellyfin_recovery "${requested_release_id}" force-managed
      else
        if jellyfin_deployment_selected && previous_release_has_jellyfin "${requested_release_id}"; then
          run_timed_phase prepare_rollback_jellyfin prepare_remote_jellyfin_runtime "${requested_release_id}" 1
        fi
        run_timed_phase rollback_release rollback_remote_release
        if tiny_vless_deployment_selected; then
          run_timed_phase rollback_tiny_vless deploy_remote_tiny_vless_from_release "${requested_release_id}"
        fi
        if jellyfin_deployment_selected && previous_release_has_jellyfin "${requested_release_id}"; then
          run_timed_phase bootstrap_rollback_jellyfin bootstrap_remote_jellyfin "${requested_release_id}" 1
          run_timed_phase publish_rollback_jellyfin publish_remote_jellyfin_tailscale
        fi
        if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then
          run_timed_phase validate_rollback validate_remote_selected_smoke_health "${REMOTE_RELEASES_ROOT}/${requested_release_id}" 1
        else
          run_timed_phase validate_rollback_link validate_remote_current_release_link "${REMOTE_RELEASES_ROOT}/${requested_release_id}"
          run_timed_phase validate_rollback_services validate_remote_release "${requested_release_id}"
        fi
      fi
    fi
    if tiny_vless_deployment_selected; then
      run_timed_phase validate_rollback_tiny_vless \
        validate_remote_tiny_vless_workload_health \
        "${REMOTE_RELEASES_ROOT}/${requested_release_id}" \
        "${VALIDATION_PROFILE}"
      run_timed_phase commit_rollback_tiny_vless commit_remote_tiny_vless
    fi
    run_timed_phase post_rollback_maintenance run_post_deploy_maintenance "${requested_release_id}"
    ;;
  cleanup-docker)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for cleanup-docker" >&2
      exit 2
    fi
    if (( CLEANUP_DOCKER_APPLY == 1 )); then
      remote_run_docker_gc apply
    else
      remote_run_docker_gc preview
    fi
    ;;
  memory-report)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for memory-report" >&2
      exit 2
    fi
    remote_run_memory_report
    ;;
  install-config-tools)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for install-config-tools" >&2
      exit 2
    fi
    require_cmd tar
    require_cmd base64
    install_remote_config_tools
    ;;
  install-memory-report)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for install-memory-report" >&2
      exit 2
    fi
    require_cmd base64
    remote_stage_root="$(stage_memory_report_config_to_remote)"
    install_remote_memory_report "${remote_stage_root}"
    validate_remote_memory_report
    ;;
  validate-memory-report)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for validate-memory-report" >&2
      exit 2
    fi
    validate_remote_memory_report
    ;;
  install-netdata)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for install-netdata" >&2
      exit 2
    fi
    require_cmd base64
    remote_stage_root="$(stage_netdata_config_to_remote)"
    netdata_rollback_root="/tmp/arbuzas-netdata-rollback.$$"
    prepare_remote_netdata_rollback "${netdata_rollback_root}"
    set -E
    trap '
      netdata_install_status=$?
      trap - ERR
      restore_remote_netdata_rollback "${netdata_rollback_root}" || true
      exit "${netdata_install_status}"
    ' ERR
    install_remote_netdata "${remote_stage_root}"
    validate_remote_netdata
    trap - ERR
    set +E
    cleanup_remote_netdata_rollback "${netdata_rollback_root}"
    ;;
  validate-netdata)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for validate-netdata" >&2
      exit 2
    fi
    validate_remote_netdata
    ;;
  install-thinkpad-fan)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for install-thinkpad-fan" >&2
      exit 2
    fi
    require_cmd base64
    remote_stage_root="$(stage_thinkpad_fan_config_to_remote)"
    install_remote_thinkpad_fan "${remote_stage_root}"
    validate_remote_thinkpad_fan
    ;;
  validate-thinkpad-fan)
    if [[ -n "${requested_release_id}" ]]; then
      echo "--release-id is not supported for validate-thinkpad-fan" >&2
      exit 2
    fi
    validate_remote_thinkpad_fan
    ;;
esac
