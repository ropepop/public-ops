#!/system/bin/sh
set -eu

BASE="/data/local/pixel-stack/apps/site-notifications"
CONF_ENV="/data/local/pixel-stack/conf/apps/site-notifications.env"
RUNTIME_ENV="${BASE}/env/site-notifications.env"
TPL_DIR="/data/local/pixel-stack/templates/notifier"
BIN_DIR="${BASE}/bin"
RUN_DIR="${BASE}/run"
LOG_DIR="${BASE}/logs"
PID_FILE="${RUN_DIR}/site-notifier-service-loop.pid"
NOTIFIER_PID_FILE="${RUN_DIR}/site-notifier.pid"
HEARTBEAT_FILE="${RUN_DIR}/heartbeat.epoch"
LOOP_BIN="${BIN_DIR}/site-notifier-service-loop"
LAUNCH_BIN="${BIN_DIR}/site-notifier-launch"
TPL_LAUNCH="${TPL_DIR}/notifier-launch.sh"
TPL_LOOP="${TPL_DIR}/notifier-service-loop.sh"

install_template_if_changed() {
  template="$1"; target="$2"
  if [ ! -f "${target}" ] || ! cmp -s "${template}" "${target}"; then cp "${template}" "${target}"; fi
  chmod 0755 "${target}"
}

mkdir -p "${BIN_DIR}" "${RUN_DIR}" "${LOG_DIR}" "${BASE}/env" "${BASE}/state" "${BASE}/current"

if [ ! -f "${RUNTIME_ENV}" ] && [ -f "${CONF_ENV}" ]; then
  cp "${CONF_ENV}" "${RUNTIME_ENV}"
  chmod 600 "${RUNTIME_ENV}" >/dev/null 2>&1 || true
fi

if [ ! -f "${TPL_LAUNCH}" ]; then
  echo "missing notifier launch template: ${TPL_LAUNCH}" >&2
  exit 1
fi
if [ ! -f "${TPL_LOOP}" ]; then
  echo "missing notifier loop template: ${TPL_LOOP}" >&2
  exit 1
fi

install_template_if_changed "${TPL_LAUNCH}" "${LAUNCH_BIN}"
install_template_if_changed "${TPL_LOOP}" "${LOOP_BIN}"

if [ ! -x "${LOOP_BIN}" ]; then
  echo "missing loop binary: ${LOOP_BIN}" >&2
  exit 1
fi

find_existing_loop_pid() {
  target_base="$(basename "${LOOP_BIN}")"
  ps -A -o PID=,NAME=,ARGS= 2>/dev/null | awk -v target="${LOOP_BIN}" -v target_base="${target_base}" -v self_pid="$$" '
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
        (starts_with(args, target_base) && next_is_boundary(args, length(target_base)))) {
        print pid
        exit
      }
    }
  '
}

pid_cmdline() {
  pid="$1"
  if [ -r "/proc/${pid}/cmdline" ]; then
    timeout 1 tr '\000' ' ' < "/proc/${pid}/cmdline" 2>/dev/null || true
    return 0
  fi
  ps -p "${pid}" -o ARGS= 2>/dev/null || true
}

read_pid_file() {
  pid_file="$1"
  if [ -r "${pid_file}" ]; then
    sed -n '1p' "${pid_file}" 2>/dev/null | tr -d '\r'
  fi
}

pid_matches_loop() {
  pid="$1"
  [ -n "${pid}" ] || return 1
  kill -0 "${pid}" >/dev/null 2>&1 || return 1
  cmdline="$(pid_cmdline "${pid}")"
  target_base="$(basename "${LOOP_BIN}")"
  case "${cmdline}" in
    *"${LOOP_BIN}"*|*" ${target_base} "*|"${target_base}"|*" ${target_base}") return 0 ;;
    *) return 1 ;;
  esac
}

sync_pid_file_with_loop() {
  pid="$(read_pid_file "${PID_FILE}" || true)"
  if pid_matches_loop "${pid}"; then
    echo "${pid}" > "${PID_FILE}"
    return 0
  fi

  existing_pid="$(find_existing_loop_pid || true)"
  if pid_matches_loop "${existing_pid}"; then
    echo "${existing_pid}" > "${PID_FILE}"
    return 0
  fi

  rm -f "${PID_FILE}" >/dev/null 2>&1 || true
  return 1
}

heartbeat_ready() {
  [ -r "${HEARTBEAT_FILE}" ] || return 1
  heartbeat_epoch="$(sed -n '1p' "${HEARTBEAT_FILE}" 2>/dev/null | tr -d '[:space:]')"
  case "${heartbeat_epoch}" in ''|*[!0-9]*) return 1 ;; esac
  now_epoch="$(date +%s)"
  [ "${heartbeat_epoch}" -le "${now_epoch}" ] && [ $((now_epoch - heartbeat_epoch)) -le 30 ]
}

runtime_ready() {
  notifier_pid="$(read_pid_file "${NOTIFIER_PID_FILE}" || true)"
  [ -n "${notifier_pid}" ] && kill -0 "${notifier_pid}" >/dev/null 2>&1 && heartbeat_ready
}

wait_for_runtime_ready() {
  timeout_seconds="${NOTIFIER_START_TIMEOUT_SECONDS:-10}"
  attempts=$((timeout_seconds * 10))
  while [ "${attempts}" -gt 0 ]; do
    runtime_ready && return 0
    sleep 0.1
    attempts=$((attempts - 1))
  done
  return 1
}

if sync_pid_file_with_loop; then
  wait_for_runtime_ready || exit 1
  exit 0
fi

nohup env SITE_NOTIFIER_ROOT="${BASE}" "${LOOP_BIN}" >>"${LOG_DIR}/service-loop.log" 2>&1 &
pid="$!"
if pid_matches_loop "${pid}"; then
  echo "${pid}" > "${PID_FILE}"
elif sync_pid_file_with_loop; then
  :
else
  rm -f "${PID_FILE}" >/dev/null 2>&1 || true
  exit 1
fi

wait_for_runtime_ready || {
  echo "site notifier did not publish a fresh heartbeat within ${NOTIFIER_START_TIMEOUT_SECONDS:-10}s" >&2
  exit 1
}

exit 0
