#!/system/bin/sh
set +e

BASE="/data/local/pixel-stack"
CONF_FILE="${BASE}/conf/adguardhome.env"
RUN_DIR="${BASE}/run"
PID_FILE="${RUN_DIR}/adguardhome-service-loop.pid"
ROOTFS="/data/local/pixel-stack/chroots/adguardhome"
LEGACY_ROOTFS="/data/local/pixel-stack/chroots/pihole"

if [ -r "${CONF_FILE}" ]; then
  # shellcheck disable=SC1090
  set -a
  . "${CONF_FILE}"
  set +a
fi

runtime_pids() {
  for pid_file in "${PID_FILE}" "${RUN_DIR}/adguardhome-host.pid"; do
    [ -f "${pid_file}" ] || continue
    sed -n '1p' "${pid_file}" 2>/dev/null | tr -d '\r' || true
  done

  ps -A -o PID=,NAME=,ARGS= 2>/dev/null | awk '
    function starts_with(value, prefix) { return index(value, prefix) == 1 }
    {
      pid=$1
      name=$2
      args=""
      if (NF >= 3) args=substr($0, index($0, $3))
      if (name == "AdGuardHome" ||
          name == "dnscrypt-proxy" ||
          name == "pihole-FTL" ||
          starts_with(args, "sh /data/local/pixel-stack/bin/adguardhome-service-loop") ||
          starts_with(args, "/data/local/pixel-stack/bin/adguardhome-service-loop") ||
          starts_with(args, "sh /data/local/pixel-stack/bin/pihole-service-loop") ||
          starts_with(args, "/data/local/pixel-stack/bin/pihole-service-loop") ||
          starts_with(args, "/bin/bash /usr/local/bin/adguardhome-remote-watchdog") ||
          (name == "nginx" && index(args, "pixel-stack-adguardhome-remote-nginx.conf") > 0)) {
        print pid
      }
    }
  ' | tr -d '\r'
}

live_runtime_pids() {
  for pid in $(runtime_pids | sort -nu); do
    case "${pid}" in
      ''|*[!0-9]*) continue ;;
    esac
    if kill -0 "${pid}" >/dev/null 2>&1; then
      printf '%s\n' "${pid}"
    fi
  done
}

clear_runtime_markers() {
  rm -f "${PID_FILE}" "${RUN_DIR}/adguardhome-host.pid" \
    "${RUN_DIR}/pihole-service-loop.pid" "${RUN_DIR}/pihole-rooted-host.pid" >/dev/null 2>&1 || true
  rmdir "${RUN_DIR}/pihole-rooted-service-loop.lock" >/dev/null 2>&1 || rm -rf "${RUN_DIR}/pihole-rooted-service-loop.lock" >/dev/null 2>&1 || true
  rmdir "${RUN_DIR}/pihole-service-loop.lock" >/dev/null 2>&1 || rm -rf "${RUN_DIR}/pihole-service-loop.lock" >/dev/null 2>&1 || true
}

if [ -z "$(live_runtime_pids)" ]; then
  clear_runtime_markers
  exit 0
fi

if [ -x "${ROOTFS}/usr/local/bin/adguardhome-stop" ]; then
  chroot "${ROOTFS}" /usr/local/bin/adguardhome-stop >/dev/null 2>&1 || true
fi
if [ -x "${LEGACY_ROOTFS}/usr/local/bin/pihole-stop" ]; then
  chroot "${LEGACY_ROOTFS}" /usr/local/bin/pihole-stop >/dev/null 2>&1 || true
fi

pids="$(live_runtime_pids | sort -nu)"
if [ -n "${pids}" ]; then
  kill ${pids} >/dev/null 2>&1 || true
  attempt=0
  while [ "${attempt}" -lt 20 ]; do
    remaining="$(live_runtime_pids | sort -nu)"
    [ -z "${remaining}" ] && break
    sleep 0.1
    attempt=$((attempt + 1))
  done
  remaining="$(live_runtime_pids | sort -nu)"
  [ -z "${remaining}" ] || kill -9 ${remaining} >/dev/null 2>&1 || true
fi

clear_runtime_markers

exit 0
