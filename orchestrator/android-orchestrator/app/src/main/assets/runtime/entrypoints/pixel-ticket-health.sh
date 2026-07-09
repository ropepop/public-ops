#!/system/bin/sh
set -eu

DEEP_MODE=0
for arg in "$@"; do
  case "${arg}" in
    --deep|--full) DEEP_MODE=1 ;;
    *)
      echo "unsupported ticket health argument: ${arg}" >&2
      exit 2
      ;;
  esac
done
if [ "${PIXEL_TICKET_HEALTH_DEEP:-0}" = "1" ]; then
  DEEP_MODE=1
fi

STACK_ROOT="${PIXEL_STACK_ROOT:-/data/local/pixel-stack}"
BASE="${STACK_ROOT}/apps/ticket-screen"
CONF_ENV="${STACK_ROOT}/conf/apps/ticket-screen.env"
RUNTIME_ENV="${BASE}/env/ticket-screen.env"
RUN_DIR="${BASE}/run"

if [ -r "${CONF_ENV}" ]; then
  # shellcheck disable=SC1090
  . "${CONF_ENV}"
fi
if [ -r "${RUNTIME_ENV}" ]; then
  # shellcheck disable=SC1090
  . "${RUNTIME_ENV}"
fi

: "${TICKET_SCREEN_PORT:=9388}"
: "${TICKET_SCREEN_TUNNEL_METRICS_ADDR:=127.0.0.1:20388}"

is_true() {
  case "${1:-}" in
    1|true|TRUE|yes|YES|on|ON) return 0 ;;
    *) return 1 ;;
  esac
}

valid_port() {
  case "${1:-}" in
    ''|*[!0-9]*) return 1 ;;
    *) [ "${1}" -ge 1 ] && [ "${1}" -le 65535 ] ;;
  esac
}

listener_ready() {
  port="$1"
  command -v ss >/dev/null 2>&1 || return 1
  ss -ltn 2>/dev/null | grep -E "[:.]${port}[[:space:]]" >/dev/null 2>&1
}

http_status_ready() {
  host="$1"
  port="$2"
  path="$3"
  status=""
  first_line=""

  valid_port "${port}" || return 1
  if command -v curl >/dev/null 2>&1; then
    status="$(curl -sS -o /dev/null -w '%{http_code}' --connect-timeout 1 --max-time 1 "http://${host}:${port}${path}" 2>/dev/null || true)"
    [ "${status}" = "200" ]
    return $?
  fi
  if command -v nc >/dev/null 2>&1; then
    if command -v timeout >/dev/null 2>&1; then
      first_line="$(printf 'GET %s HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n' "${path}" "${host}" | timeout 2 nc -w 1 "${host}" "${port}" 2>/dev/null | sed -n '1p' | tr -d '\r' || true)"
    else
      first_line="$(printf 'GET %s HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n' "${path}" "${host}" | nc -w 1 "${host}" "${port}" 2>/dev/null | sed -n '1p' | tr -d '\r' || true)"
    fi
    case "${first_line}" in
      HTTP/*' 200 '*) return 0 ;;
      *) return 1 ;;
    esac
  fi

  # Listener-only fallback keeps older Android images operable when neither
  # bounded HTTP client is installed. Normal deployed images use curl or nc.
  listener_ready "${port}"
}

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

read_pid() {
  [ -r "${1}" ] && sed -n '1p' "${1}" 2>/dev/null | tr -d '\r'
}

http_status_ready 127.0.0.1 "${TICKET_SCREEN_PORT}" /api/v1/health || exit 1

if ! is_true "${TICKET_SCREEN_TUNNEL_ENABLED:-1}"; then
  exit 0
fi

loop_pid="$(read_pid "${RUN_DIR}/ticket-web-tunnel-service-loop.pid" || true)"
cloudflared_pid="$(read_pid "${RUN_DIR}/ticket-screen-cloudflared.pid" || true)"

pid_matches "${loop_pid}" "${BASE}/bin/ticket-web-tunnel-service-loop" || exit 1
pid_matches "${cloudflared_pid}" "/state/ticket-screen-cloudflared.yml" || exit 1

if [ "${DEEP_MODE}" = "1" ]; then
  metrics_host="${TICKET_SCREEN_TUNNEL_METRICS_ADDR%:*}"
  metrics_port="${TICKET_SCREEN_TUNNEL_METRICS_ADDR##*:}"
  [ -n "${metrics_host}" ] || metrics_host="127.0.0.1"
  http_status_ready "${metrics_host}" "${metrics_port}" /ready || exit 1
fi

exit 0
