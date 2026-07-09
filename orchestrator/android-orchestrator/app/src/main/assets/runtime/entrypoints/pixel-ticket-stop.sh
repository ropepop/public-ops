#!/system/bin/sh
set -eu

DEEP_MODE=0
for arg in "$@"; do
  case "${arg}" in
    --deep|--full) DEEP_MODE=1 ;;
    *)
      echo "unsupported ticket stop argument: ${arg}" >&2
      exit 2
      ;;
  esac
done

STACK_ROOT="${PIXEL_STACK_ROOT:-/data/local/pixel-stack}"
BASE="${STACK_ROOT}/apps/ticket-screen"
CONF_ENV="${STACK_ROOT}/conf/apps/ticket-screen.env"
RUNTIME_ENV="${BASE}/env/ticket-screen.env"
RUN_DIR="${BASE}/run"
LOCK_DIR="${RUN_DIR}/ticket-screen-start-stop.lock"
LOCK_OWNER_FILE="${LOCK_DIR}/owner.pid"
APP_PACKAGE="lv.jolkins.pixelorchestrator"
SUPERVISOR="${APP_PACKAGE}/.app.SupervisorService"
ACTION_TICKET_STOP="lv.jolkins.pixelorchestrator.action.TICKET_STOP_SERVER"

if [ -r "${CONF_ENV}" ]; then
  # shellcheck disable=SC1090
  . "${CONF_ENV}"
fi
if [ -r "${RUNTIME_ENV}" ]; then
  # shellcheck disable=SC1090
  . "${RUNTIME_ENV}"
fi
: "${TICKET_SCREEN_PORT:=9388}"

mkdir -p "${RUN_DIR}"
chcon u:object_r:shell_data_file:s0 "${BASE}" "${RUN_DIR}" 2>/dev/null || true

pid_cmdline() {
  pid="$1"
  if [ -r "/proc/${pid}/cmdline" ]; then
    tr '\000' ' ' < "/proc/${pid}/cmdline" 2>/dev/null || true
    return 0
  fi
  ps -p "${pid}" -o ARGS= 2>/dev/null || true
}

pid_matches() {
  pid="$1"
  needle="$2"
  [ -n "${pid}" ] || return 1
  kill -0 "${pid}" >/dev/null 2>&1 || return 1
  case "$(pid_cmdline "${pid}")" in
    *"${needle}"*) return 0 ;;
    *) return 1 ;;
  esac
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

acquire_lock_once() {
  if mkdir "${LOCK_DIR}" >/dev/null 2>&1; then
    printf '%s\n' "$$" > "${LOCK_OWNER_FILE}"
    LOCK_HELD=1
    trap release_lock EXIT HUP INT TERM
    return 0
  fi
  sleep 0.1
  owner_pid="$(sed -n '1p' "${LOCK_OWNER_FILE}" 2>/dev/null | tr -d '\r' || true)"
  if lock_owner_active "${owner_pid}"; then
    return 1
  fi
  # Do not recursively remove a contested lock directory. A failed rmdir is
  # safer than deleting state a concurrent start/stop command just created.
  rm -f "${LOCK_OWNER_FILE}" >/dev/null 2>&1 || return 1
  rmdir "${LOCK_DIR}" >/dev/null 2>&1 || return 1
  if ! mkdir "${LOCK_DIR}" >/dev/null 2>&1; then
    return 1
  fi
  printf '%s\n' "$$" > "${LOCK_OWNER_FILE}"
  LOCK_HELD=1
  trap release_lock EXIT HUP INT TERM
}

acquire_lock() {
  wait_seconds="${TICKET_SCREEN_STOP_LOCK_WAIT_SECONDS:-10}"
  case "${wait_seconds}" in
    ''|*[!0-9]*) wait_seconds=10 ;;
  esac
  attempts=$((wait_seconds * 5))
  [ "${attempts}" -gt 0 ] || attempts=1
  attempt=1
  while [ "${attempt}" -le "${attempts}" ]; do
    if acquire_lock_once; then
      return 0
    fi
    sleep 0.2
    attempt=$((attempt + 1))
  done
  return 1
}

if ! acquire_lock; then
  echo "ticket start/stop lock remained active" >&2
  exit 1
fi

reset_debuggable() {
  value="$1"
  if [ -x /debug_ramdisk/magisk ]; then
    su -M -c "/debug_ramdisk/magisk resetprop ro.debuggable ${value}"
    return "$?"
  fi
  if command -v resetprop >/dev/null 2>&1; then
    su -M -c "resetprop ro.debuggable ${value}"
    return "$?"
  fi
  su -M -c "/system_ext/bin/magisk resetprop ro.debuggable ${value}"
}

kill_one() {
  signal="$1"
  pid="$2"
  [ -n "${pid}" ] || return 0
  kill "${signal}" "${pid}" >/dev/null 2>&1 || su -M -c "kill ${signal} ${pid}" >/dev/null 2>&1 || true
}

wait_for_ticket_pids_exit() {
  pids="$1"
  attempts="${2:-25}"
  attempt=1
  while [ "${attempt}" -le "${attempts}" ]; do
    survivors=""
    for pid in ${pids}; do
      if kill -0 "${pid}" >/dev/null 2>&1; then
        survivors="${survivors} ${pid}"
      fi
    done
    [ -z "${survivors}" ] && return 0
    sleep 0.1
    attempt=$((attempt + 1))
  done
  return 1
}

queue_ticket_pid_file() {
  pid_file="$1"
  needle="$2"
  [ -r "${pid_file}" ] || return 0
  pid="$(sed -n '1p' "${pid_file}" 2>/dev/null | tr -d '\r' || true)"
  if pid_matches "${pid}" "${needle}"; then
    kill_one "-TERM" "${pid}"
    TICKET_TERM_PIDS="${TICKET_TERM_PIDS} ${pid}"
  fi
  rm -f "${pid_file}" >/dev/null 2>&1 || true
}

kill_ticket_pid_survivors() {
  for pid in ${TICKET_TERM_PIDS}; do
    kill -0 "${pid}" >/dev/null 2>&1 || continue
    kill_one "-9" "${pid}"
  done
}

ticket_process_lines() {
  ps -A -o PID,ARGS 2>/dev/null | while IFS= read -r line; do
    case "${line}" in
      *"${BASE}/bin/ticket-web-tunnel-service-loop"*|*'/state/ticket-screen-cloudflared.yml'*|*"${STACK_ROOT}/chroots/pihole/usr/bin/ffmpeg"*|*'/usr/bin/ffmpeg -hide_banner -loglevel warning -nostats -f rawvideo'*|*'while :; do screencap; sleep'*)
        printf '%s\n' "${line}"
        ;;
    esac
  done
}

ticket_processes_present() {
  ticket_process_lines | sed -n '1p' | grep -q .
}

kill_ticket_runtime_processes() {
  signal="$1"
  ticket_process_lines | while IFS= read -r line; do
    set -- ${line}
    pid="${1:-}"
    case "${pid}" in
      ''|*[!0-9]*|"$$") ;;
      *) kill_one "${signal}" "${pid}" ;;
    esac
  done
}

ticket_port_listening() {
  command -v ss >/dev/null 2>&1 || return 1
  ss -ltn 2>/dev/null | grep -E "[:.]${TICKET_SCREEN_PORT}[[:space:]]" >/dev/null 2>&1
}

wait_for_ticket_stopped() {
  attempts="${1:-15}"
  attempt=1
  while [ "${attempt}" -le "${attempts}" ]; do
    if ! ticket_port_listening && ! ticket_processes_present; then
      return 0
    fi
    sleep 0.2
    attempt=$((attempt + 1))
  done
  return 1
}

am start-foreground-service \
  -n "${SUPERVISOR}" \
  -a "${ACTION_TICKET_STOP}" \
  --es orchestrator_action ticket_stop_server >/dev/null 2>&1 || true

settings put secure disable_secure_windows 0 >/dev/null 2>&1 || true
state_file="${BASE}/state/ro-debuggable-before-ticket"
if [ -r "${state_file}" ]; then
  original="$(sed -n '1p' "${state_file}" 2>/dev/null | tr -d '\r' || true)"
  case "${original}" in
    1) reset_debuggable 1 >/dev/null 2>&1 || true ;;
    *) reset_debuggable 0 >/dev/null 2>&1 || true ;;
  esac
  rm -f "${state_file}" >/dev/null 2>&1 || true
fi

TICKET_TERM_PIDS=""
queue_ticket_pid_file "${RUN_DIR}/ticket-web-tunnel-service-loop.pid" "${BASE}/bin/ticket-web-tunnel-service-loop"
queue_ticket_pid_file "${RUN_DIR}/ticket-screen-cloudflared.pid" "/state/ticket-screen-cloudflared.yml"
if [ -n "${TICKET_TERM_PIDS}" ] && ! wait_for_ticket_pids_exit "${TICKET_TERM_PIDS}" 25; then
  kill_ticket_pid_survivors
fi

if ! wait_for_ticket_stopped 10 || [ "${DEEP_MODE}" = "1" ]; then
  kill_ticket_runtime_processes "-TERM"
  if ! wait_for_ticket_stopped 5; then
    kill_ticket_runtime_processes "-9"
  fi
fi

rm -f "${RUN_DIR}/ticket-web-tunnel-service-loop.pid" "${RUN_DIR}/ticket-screen-cloudflared.pid" >/dev/null 2>&1 || true

if ticket_port_listening || ticket_processes_present; then
  echo "Ticket runtime did not stop cleanly" >&2
  exit 1
fi

exit 0
