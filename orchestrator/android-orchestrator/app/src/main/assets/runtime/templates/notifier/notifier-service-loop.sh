#!/system/bin/sh
set -eu

SITE_NOTIFIER_ROOT="${SITE_NOTIFIER_ROOT:-/data/local/pixel-stack/apps/site-notifications}"
ENV_FILE="${SITE_NOTIFIER_ROOT}/env/site-notifications.env"
LAUNCH_BIN="${SITE_NOTIFIER_ROOT}/bin/site-notifier-launch"
RUN_DIR="${SITE_NOTIFIER_ROOT}/run"
LOG_DIR="${SITE_NOTIFIER_ROOT}/logs"
SERVICE_LOG="${LOG_DIR}/service-loop.log"
LOOP_NAME="site-notifier-service-loop"
LOCK_DIR="${RUN_DIR}/${LOOP_NAME}.lock"
LOOP_PID_FILE="${RUN_DIR}/${LOOP_NAME}.pid"
NOTIFIER_PID_FILE="${RUN_DIR}/site-notifier.pid"
START_REQUEST_FILE="${RUN_DIR}/site-notifier-service-start.request"
SELF_PATH="${SITE_NOTIFIER_ROOT}/bin/${LOOP_NAME}"
ENTRY_SCRIPT="${NOTIFIER_ENTRY_SCRIPT:-${SITE_NOTIFIER_ROOT}/current/app.py}"
PYTHON_BIN="${NOTIFIER_PYTHON_PATH:-${SITE_NOTIFIER_ROOT}/current/.venv/bin/python}"

mkdir -p "${RUN_DIR}" "${LOG_DIR}"

load_env_file() {
  env_path="$1"
  while IFS= read -r line || [ -n "${line}" ]; do
    case "${line}" in
      ''|'#'*) continue ;;
      *=*) ;;
      *) continue ;;
    esac
    key="${line%%=*}"
    value="${line#*=}"
    case "${key}" in
      [A-Za-z_][A-Za-z0-9_]*) export "${key}=${value}" ;;
      *) continue ;;
    esac
  done < "${env_path}"
}

if [ -r "${ENV_FILE}" ]; then
  load_env_file "${ENV_FILE}"
fi

SERVICE_QUICK_RETRY_LIMIT="${SERVICE_QUICK_RETRY_LIMIT:-${SERVICE_MAX_RAPID_RESTARTS:-2}}"
SERVICE_QUICK_RETRY_SEC="${SERVICE_QUICK_RETRY_SEC:-${SERVICE_BACKOFF_INITIAL_SEC:-1}}"
SERVICE_COOLDOWN_SEC="${SERVICE_COOLDOWN_SEC:-120}"
SERVICE_STABLE_RUN_SEC="${SERVICE_STABLE_RUN_SEC:-${SERVICE_RAPID_WINDOW_SEC:-300}}"
SERVICE_STOP_GRACE_SEC="${SERVICE_STOP_GRACE_SEC:-5}"

ts() { date '+%Y-%m-%dT%H:%M:%S%z'; }
log() { printf '[%s] %s\n' "$(ts)" "$*" >> "${SERVICE_LOG}"; }

pid_cmdline() {
  pid="$1"
  if [ -r "/proc/${pid}/cmdline" ]; then
    timeout 1 tr '\000' ' ' < "/proc/${pid}/cmdline" 2>/dev/null || true
    return 0
  fi
  if command -v ps >/dev/null 2>&1; then
    ps -p "${pid}" -o command= 2>/dev/null || true
    return 0
  fi
  return 1
}

read_pid_file() {
  pid_file="$1"
  if [ -r "${pid_file}" ]; then
    sed -n '1p' "${pid_file}" 2>/dev/null | tr -d '\r'
  fi
}

pid_matches_target() {
  pid="$1"
  target="$2"
  if [ -z "${pid}" ] || ! kill -0 "${pid}" >/dev/null 2>&1; then
    return 1
  fi
  cmdline="$(pid_cmdline "${pid}" || true)"
  target_base="$(basename "${target}")"
  case "${cmdline}" in
    *"${target}"*|*" ${target_base} "*|"${target_base}"|*" ${target_base}") return 0 ;;
    *) return 1 ;;
  esac
}

pid_matches_loop() {
  pid_matches_target "${1:-}" "${SELF_PATH}"
}

pid_matches_notifier() {
  pid="$1"
  pid_matches_target "${pid}" "${ENTRY_SCRIPT}" || \
    pid_matches_target "${pid}" "${LAUNCH_BIN}" || \
    pid_matches_target "${pid}" "${PYTHON_BIN}"
}

find_existing_pid() {
  target="$1"
  target_base="$(basename "${target}")"
  ps -A -o PID=,NAME=,ARGS= 2>/dev/null | awk -v target="${target}" -v target_base="${target_base}" -v self_pid="$$" '
    function starts_with(value, prefix) { return index(value, prefix) == 1 }
    function next_is_boundary(value, prefix_len) {
      c = substr(value, prefix_len + 1, 1)
      return c == "" || c == " "
    }
    {
      pid = $1
      name = $2
      if (pid == self_pid) {
        next
      }
      args = ""
      if (NF >= 3) {
        args = substr($0, index($0, $3))
      }
      if (name == target_base ||
        args == target ||
        (starts_with(args, target) && next_is_boundary(args, length(target))) ||
        (starts_with(args, "sh " target) && next_is_boundary(args, length("sh " target))) ||
        index(args, target) > 0) {
        print pid
        exit
      }
    }
  '
}

find_running_notifier_pid() {
  running_pid="$(read_pid_file "${NOTIFIER_PID_FILE}" || true)"
  if pid_matches_notifier "${running_pid}"; then
    printf '%s\n' "${running_pid}"
    return 0
  fi

  for target in "${ENTRY_SCRIPT}" "${LAUNCH_BIN}" "${PYTHON_BIN}"; do
    running_pid="$(find_existing_pid "${target}" || true)"
    if pid_matches_notifier "${running_pid}"; then
      printf '%s\n' "${running_pid}"
      return 0
    fi
  done
  return 1
}

sync_notifier_pid_file() {
  running_pid="$(find_running_notifier_pid || true)"
  if [ -n "${running_pid}" ]; then
    echo "${running_pid}" > "${NOTIFIER_PID_FILE}"
    return 0
  fi
  rm -f "${NOTIFIER_PID_FILE}" >/dev/null 2>&1 || true
  return 1
}

wait_for_pid_exit() {
  pid="$1"
  while kill -0 "${pid}" >/dev/null 2>&1; do
    sleep 1
  done
}

terminate_pid() {
  pid="$1"
  [ -n "${pid}" ] || return 0
  kill "${pid}" >/dev/null 2>&1 || true
  attempts=0
  while [ "${attempts}" -lt "${SERVICE_STOP_GRACE_SEC}" ]; do
    if ! kill -0 "${pid}" >/dev/null 2>&1; then
      return 0
    fi
    attempts=$((attempts + 1))
    sleep 1
  done
  kill -9 "${pid}" >/dev/null 2>&1 || true
}

acquire_lock() {
  if mkdir "${LOCK_DIR}" >/dev/null 2>&1; then
    return 0
  fi

  pid="$(sed -n '1p' "${LOOP_PID_FILE}" 2>/dev/null | tr -d '\r' || true)"
  if pid_matches_loop "${pid}"; then
    log "another ${LOOP_NAME} instance is already running (pid=${pid})"
    return 1
  fi

  log "stale ${LOOP_NAME} lock detected; resetting lock state"
  rm -f "${LOOP_PID_FILE}" >/dev/null 2>&1 || true
  rmdir "${LOCK_DIR}" >/dev/null 2>&1 || true
  mkdir "${LOCK_DIR}" >/dev/null 2>&1 || return 1
  return 0
}

release_lock() {
  rm -f "${LOOP_PID_FILE}" >/dev/null 2>&1 || true
  rm -f "${NOTIFIER_PID_FILE}" >/dev/null 2>&1 || true
  rm -f "${START_REQUEST_FILE}" >/dev/null 2>&1 || true
  rmdir "${LOCK_DIR}" >/dev/null 2>&1 || true
}

current_launch_pid=""
current_notifier_pid=""
cleanup_done=0

cleanup_runtime() {
  if [ "${cleanup_done}" -eq 1 ]; then
    return 0
  fi
  cleanup_done=1
  release_lock
}

handle_shutdown() {
  if [ -n "${current_launch_pid}" ] && kill -0 "${current_launch_pid}" >/dev/null 2>&1; then
    terminate_pid "${current_launch_pid}"
  fi
  if [ -n "${current_notifier_pid}" ] && kill -0 "${current_notifier_pid}" >/dev/null 2>&1; then
    terminate_pid "${current_notifier_pid}"
  fi
  cleanup_runtime
  exit 0
}

sleep_cooldown() {
  elapsed=0
  log "rapid restart limit reached; cooling down for up to ${SERVICE_COOLDOWN_SEC}s"
  while [ "${elapsed}" -lt "${SERVICE_COOLDOWN_SEC}" ]; do
    if [ -f "${START_REQUEST_FILE}" ]; then
      rm -f "${START_REQUEST_FILE}" >/dev/null 2>&1 || true
      log "cooldown interrupted by an explicit start request"
      return 0
    fi
    sleep 1
    elapsed=$((elapsed + 1))
  done
}

if ! acquire_lock; then
  exit 0
fi

echo "$$" > "${LOOP_PID_FILE}"
rm -f "${START_REQUEST_FILE}" >/dev/null 2>&1 || true
trap cleanup_runtime EXIT
trap handle_shutdown HUP INT TERM

rapid_count=0

log "${LOOP_NAME} started"

while true; do
  echo "$$" > "${LOOP_PID_FILE}"

  if sync_notifier_pid_file; then
    current_notifier_pid="$(read_pid_file "${NOTIFIER_PID_FILE}" || true)"
    log "adopting existing site notifier pid=${current_notifier_pid}"
    wait_for_pid_exit "${current_notifier_pid}"
    current_notifier_pid=""
    rm -f "${NOTIFIER_PID_FILE}" >/dev/null 2>&1 || true
    log "adopted site notifier exited"
  fi

  log "starting site notifier"
  started_at="$(date +%s)"
  env SITE_NOTIFIER_ROOT="${SITE_NOTIFIER_ROOT}" SITE_NOTIFIER_PID_FILE="${NOTIFIER_PID_FILE}" "${LAUNCH_BIN}" >> "${LOG_DIR}/daemon.log" 2>&1 &
  child_pid="$!"
  current_launch_pid="${child_pid}"

  set +e
  wait "${child_pid}"
  child_rc=$?
  set -e
  current_launch_pid=""
  current_notifier_pid=""
  rm -f "${NOTIFIER_PID_FILE}" >/dev/null 2>&1 || true
  log "site notifier exited rc=${child_rc}"

  now="$(date +%s)"
  run_sec=$((now - started_at))
  if [ "${run_sec}" -ge "${SERVICE_STABLE_RUN_SEC}" ]; then
    rapid_count=0
  fi

  rapid_count=$((rapid_count + 1))
  if [ "${rapid_count}" -gt "${SERVICE_QUICK_RETRY_LIMIT}" ]; then
    sleep_cooldown
    rapid_count=0
    continue
  fi

  log "quick retry ${rapid_count}/${SERVICE_QUICK_RETRY_LIMIT} in ${SERVICE_QUICK_RETRY_SEC}s"
  sleep "${SERVICE_QUICK_RETRY_SEC}"
done
