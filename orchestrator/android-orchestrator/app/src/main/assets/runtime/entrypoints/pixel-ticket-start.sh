#!/system/bin/sh
set -eu

DEEP_MODE=0
FORCE_START=0
for arg in "$@"; do
  case "${arg}" in
    --deep|--full)
      DEEP_MODE=1
      FORCE_START=1
      ;;
    --force) FORCE_START=1 ;;
    *)
      echo "unsupported ticket start argument: ${arg}" >&2
      exit 2
      ;;
  esac
done

STACK_ROOT="${PIXEL_STACK_ROOT:-/data/local/pixel-stack}"
BASE="${STACK_ROOT}/apps/ticket-screen"
CONF_ENV="${STACK_ROOT}/conf/apps/ticket-screen.env"
RUNTIME_ENV="${BASE}/env/ticket-screen.env"
TPL_DIR="${STACK_ROOT}/templates/ticket"
BIN_DIR="${BASE}/bin"
STACK_BIN_DIR="${STACK_ROOT}/bin"
RUN_DIR="${BASE}/run"
LOG_DIR="${BASE}/logs"
STATE_DIR="${BASE}/state"
TUNNEL_LOOP_BIN="${BIN_DIR}/ticket-web-tunnel-service-loop"
TUNNEL_LOOP_PID_FILE="${RUN_DIR}/ticket-web-tunnel-service-loop.pid"
TUNNEL_LOOP_LOG_FILE="${LOG_DIR}/ticket-web-tunnel-service-loop.log"
CLOUDFLARED_PID_FILE="${RUN_DIR}/ticket-screen-cloudflared.pid"
TPL_TUNNEL_LOOP="${TPL_DIR}/ticket-web-tunnel-service-loop.sh"
HEALTH_BIN="${PIXEL_TICKET_HEALTH_BIN:-${STACK_BIN_DIR}/pixel-ticket-health.sh}"
LOCK_DIR="${RUN_DIR}/ticket-screen-start-stop.lock"
LOCK_OWNER_FILE="${LOCK_DIR}/owner.pid"
APP_PACKAGE="lv.jolkins.pixelorchestrator"
SUPERVISOR="${APP_PACKAGE}/.app.SupervisorService"
ACTION_TICKET_START="lv.jolkins.pixelorchestrator.action.TICKET_START_SERVER"

is_true() {
  case "${1:-}" in
    1|true|TRUE|yes|YES|on|ON) return 0 ;;
    *) return 1 ;;
  esac
}

if [ -r "${CONF_ENV}" ]; then
  set -a
  # shellcheck disable=SC1090
  . "${CONF_ENV}"
  set +a
fi
if [ -r "${RUNTIME_ENV}" ]; then
  set -a
  # shellcheck disable=SC1090
  . "${RUNTIME_ENV}"
  set +a
fi

ticket_ready() {
  [ -r "${HEALTH_BIN}" ] || return 1
  if [ "${DEEP_MODE}" = "1" ]; then
    sh "${HEALTH_BIN}" --deep >/dev/null 2>&1
  else
    sh "${HEALTH_BIN}" >/dev/null 2>&1
  fi
}

ticket_runtime_inputs_current() {
  if [ -f "${CONF_ENV}" ]; then
    [ -f "${RUNTIME_ENV}" ] || return 1
    if command -v cmp >/dev/null 2>&1; then
      cmp -s "${CONF_ENV}" "${RUNTIME_ENV}" || return 1
    elif [ "$(cat "${CONF_ENV}")" != "$(cat "${RUNTIME_ENV}")" ]; then
      return 1
    fi
  fi
  if is_true "${TICKET_SCREEN_TUNNEL_ENABLED:-1}"; then
    [ -f "${TPL_TUNNEL_LOOP}" ] && [ -f "${TUNNEL_LOOP_BIN}" || return 1
    if command -v cmp >/dev/null 2>&1; then
      cmp -s "${TPL_TUNNEL_LOOP}" "${TUNNEL_LOOP_BIN}" || return 1
    elif [ "$(cat "${TPL_TUNNEL_LOOP}")" != "$(cat "${TUNNEL_LOOP_BIN}")" ]; then
      return 1
    fi
  fi
  return 0
}

open_orchestrator_if_requested() {
  if is_true "${TICKET_SCREEN_OPEN_ORCHESTRATOR_ON_START:-0}"; then
    am start -n "${APP_PACKAGE}/.app.MainActivity" >/dev/null 2>&1 || true
  fi
}

wait_for_ticket_ready() {
  timeout_seconds="${1:-${TICKET_SCREEN_START_TIMEOUT_SECONDS:-15}}"
  case "${timeout_seconds}" in
    ''|*[!0-9]*) timeout_seconds=15 ;;
  esac
  attempts=$((timeout_seconds * 5))
  [ "${attempts}" -gt 0 ] || attempts=1
  attempt=1
  while [ "${attempt}" -le "${attempts}" ]; do
    if ticket_ready; then
      return 0
    fi
    sleep 0.2
    attempt=$((attempt + 1))
  done
  return 1
}

# The normal start command is also the common deploy healthy path. Prove the
# complete local service/tunnel contract before touching runtime state.
if [ "${FORCE_START}" != "1" ] && ticket_ready && ticket_runtime_inputs_current; then
  open_orchestrator_if_requested
  exit 0
fi

mkdir -p "${BIN_DIR}" "${RUN_DIR}" "${LOG_DIR}" "${STATE_DIR}" "${BASE}/env"
chcon u:object_r:shell_data_file:s0 "${BASE}" "${BIN_DIR}" "${RUN_DIR}" "${LOG_DIR}" "${STATE_DIR}" "${BASE}/env" 2>/dev/null || true

pid_cmdline() {
  pid="$1"
  if [ -r "/proc/${pid}/cmdline" ]; then
    tr '\000' ' ' < "/proc/${pid}/cmdline" 2>/dev/null || true
    return 0
  fi
  ps -p "${pid}" -o ARGS= 2>/dev/null || true
}

lock_owner_active() {
  owner_pid="${1:-}"
  [ -n "${owner_pid}" ] || return 1
  kill -0 "${owner_pid}" >/dev/null 2>&1 || return 1
  case "$(pid_cmdline "${owner_pid}")" in
    *pixel-ticket-start*|*pixel-ticket-stop*) return 0 ;;
    *) return 1 ;;
  esac
}

LOCK_HELD=0
release_lock() {
  [ "${LOCK_HELD}" = "1" ] || return 0
  owner_pid="$(sed -n '1p' "${LOCK_OWNER_FILE}" 2>/dev/null | tr -d '\r' || true)"
  if [ "${owner_pid}" = "$$" ]; then
    rm -f "${LOCK_OWNER_FILE}" >/dev/null 2>&1 || true
    rmdir "${LOCK_DIR}" >/dev/null 2>&1 || true
  fi
  LOCK_HELD=0
}

acquire_lock() {
  if mkdir "${LOCK_DIR}" >/dev/null 2>&1; then
    printf '%s\n' "$$" > "${LOCK_OWNER_FILE}"
    LOCK_HELD=1
    trap release_lock EXIT HUP INT TERM
    return 0
  fi

  # Give a just-created lock time to publish its owner before judging it stale.
  sleep 0.1
  owner_pid="$(sed -n '1p' "${LOCK_OWNER_FILE}" 2>/dev/null | tr -d '\r' || true)"
  if lock_owner_active "${owner_pid}"; then
    return 1
  fi
  # Never recursively remove a lock directory: another caller may have
  # published ownership between our read and cleanup attempt.
  rm -f "${LOCK_OWNER_FILE}" >/dev/null 2>&1 || return 1
  rmdir "${LOCK_DIR}" >/dev/null 2>&1 || return 1
  if ! mkdir "${LOCK_DIR}" >/dev/null 2>&1; then
    return 1
  fi
  printf '%s\n' "$$" > "${LOCK_OWNER_FILE}"
  LOCK_HELD=1
  trap release_lock EXIT HUP INT TERM
}

if ! acquire_lock; then
  if wait_for_ticket_ready "${TICKET_SCREEN_START_LOCK_WAIT_SECONDS:-10}"; then
    open_orchestrator_if_requested
    exit 0
  fi
  echo "ticket start/stop is active but Ticket did not become ready" >&2
  exit 1
fi

# A concurrent caller may have completed between the first probe and lock.
if [ "${FORCE_START}" != "1" ] && ticket_ready && ticket_runtime_inputs_current; then
  open_orchestrator_if_requested
  exit 0
fi

if [ ! -f "${RUNTIME_ENV}" ] && [ -f "${CONF_ENV}" ]; then
  cp "${CONF_ENV}" "${RUNTIME_ENV}"
  chmod 600 "${RUNTIME_ENV}" >/dev/null 2>&1 || true
  chcon u:object_r:shell_data_file:s0 "${RUNTIME_ENV}" 2>/dev/null || true
fi

pid_matches_target() {
  pid="$1"
  target="$2"
  [ -n "${pid}" ] || return 1
  kill -0 "${pid}" >/dev/null 2>&1 || return 1
  cmdline="$(pid_cmdline "${pid}")"
  case "${cmdline}" in
    *"${target}"*) return 0 ;;
    *) return 1 ;;
  esac
}

read_pid_file() {
  if [ -r "${1}" ]; then
    sed -n '1p' "${1}" 2>/dev/null | tr -d '\r'
  fi
}

kill_one() {
  signal="$1"
  pid="$2"
  [ -n "${pid}" ] || return 0
  if [ -n "${signal}" ]; then
    kill "${signal}" "${pid}" >/dev/null 2>&1 || su -M -c "kill ${signal} ${pid}" >/dev/null 2>&1 || true
  else
    kill "${pid}" >/dev/null 2>&1 || su -M -c "kill ${pid}" >/dev/null 2>&1 || true
  fi
}

kill_matching_with_signal() {
  signal="$1"
  needle="$2"
  keep_pid="${3:-}"
  ps -A -o PID,ARGS 2>/dev/null | while IFS= read -r line; do
    case "${line}" in
      *"${needle}"*)
        set -- ${line}
        pid="${1:-}"
        case "${pid}" in
          ''|*[!0-9]*|"$$"|"${keep_pid}") ;;
          *) kill_one "${signal}" "${pid}" ;;
        esac
        ;;
    esac
  done
}

cleanup_extra_tunnel_loops() {
  keep_loop_pid="${1:-}"
  keep_cloudflared_pid="${2:-}"
  kill_matching_with_signal "-9" "${TUNNEL_LOOP_BIN}" "${keep_loop_pid}"
  kill_matching_with_signal "-9" "/state/ticket-screen-cloudflared.yml" "${keep_cloudflared_pid}"
  if [ -z "${keep_loop_pid}" ]; then
    rm -f "${TUNNEL_LOOP_PID_FILE}" "${CLOUDFLARED_PID_FILE}" >/dev/null 2>&1 || true
  fi
}

start_tunnel_loop_if_needed() {
  if ! is_true "${TICKET_SCREEN_TUNNEL_ENABLED:-1}"; then
    cleanup_extra_tunnel_loops "" ""
    return 0
  fi
  if [ ! -f "${TPL_TUNNEL_LOOP}" ]; then
    echo "missing ticket tunnel loop template: ${TPL_TUNNEL_LOOP}" >&2
    return 1
  fi
  pid="$(read_pid_file "${TUNNEL_LOOP_PID_FILE}" || true)"
  cloudflared_pid="$(read_pid_file "${CLOUDFLARED_PID_FILE}" || true)"
  if pid_matches_target "${pid}" "${TUNNEL_LOOP_BIN}"; then
    cleanup_extra_tunnel_loops "${pid}" "${cloudflared_pid}"
    return 0
  fi
  cleanup_extra_tunnel_loops "" ""
  cp "${TPL_TUNNEL_LOOP}" "${TUNNEL_LOOP_BIN}"
  chmod 0755 "${TUNNEL_LOOP_BIN}"
  chcon u:object_r:shell_data_file:s0 "${TUNNEL_LOOP_BIN}" 2>/dev/null || true
  nohup "${TUNNEL_LOOP_BIN}" >> "${TUNNEL_LOOP_LOG_FILE}" 2>&1 &
  echo "$!" > "${TUNNEL_LOOP_PID_FILE}"
}

am start-foreground-service \
  -n "${SUPERVISOR}" \
  -a "${ACTION_TICKET_START}" \
  --es orchestrator_action ticket_start_server >/dev/null

start_tunnel_loop_if_needed
open_orchestrator_if_requested

if ! wait_for_ticket_ready; then
  echo "Ticket did not become ready within ${TICKET_SCREEN_START_TIMEOUT_SECONDS:-15}s" >&2
  exit 1
fi

exit 0
