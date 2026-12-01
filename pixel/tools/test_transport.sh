#!/usr/bin/env bash
set -euo pipefail

tools_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
export PATH="$tmp:$PATH" ADB_BIN="$tmp/adb"
export PIXEL_TRANSPORT_CONTROL_DIR="$tmp/control" PIXEL_SSH_KNOWN_HOSTS_FILE="$tmp/known"
export PIXEL_SSH_IDENTITY_FILE="$tmp/identity" PIXEL_TAILSCALE_BIN="$tmp/absent"
export PIXEL_SSH_HOST=fixture.invalid CALL_LOG="$tmp/ssh.log" CHILDREN="$tmp/children"
unset PIXEL_DEVICE_SSH_PASSWORD PIXEL_TRANSPORT_SH_LOADED
printf 'fixture identity\n' > "$PIXEL_SSH_IDENTITY_FILE"

cat > "$tmp/peer" <<'PEER'
#!/usr/bin/env bash
set -eu
if [[ "${DELAY_PEER:-}" == yes ]]; then
  sleep 5 &
  child=$!
  ps -p "$$,$child" -o pid=,lstart= > "$CHILDREN"
  wait "$child"
fi
if [[ "${0##*/}" == ssh ]]; then
  arguments="$*"
  printf '%s\n' "${arguments//$'\n'/ }" >> "$CALL_LOG"
  printf 'remote_uid=%s\nmanagement_enabled=1\nmanagement_healthy=1\nvpn_enabled=1\nvpn_health=%s\ntailscaled_sock=1\nguard_chain_ipv4=1\nguard_chain_ipv6=1\ntailnet_ipv4=192.0.2.1\npm_path=/system/bin/pm\nam_path=/system/bin/am\nlogcat_path=/system/bin/logcat\n' "${REMOTE_UID:-0}" "${VPN_HEALTH:-1}"
fi
PEER
chmod +x "$tmp/peer"
ln -s peer "$tmp/adb"
ln -s peer "$tmp/ssh"
source "$tools_dir/transport.sh"

assert_processes_gone() {
  python3 - "$CHILDREN" <<'PY'
from pathlib import Path
import subprocess, sys
rows = Path(sys.argv[1]).read_text().splitlines()
assert len(rows) == 2, "fixture did not record both remote adapter processes"
for row in rows:
    pid, started = row.strip().split(None, 1)
    current = subprocess.run(["ps", "-p", pid, "-o", "lstart="], capture_output=True, text=True)
    assert current.stdout.strip() != started, "timed-out process survived"
PY
  rm "$CHILDREN"
}

pixel_transport_host_ssh_ready >/dev/null
[[ "$(wc -l < "$CALL_LOG" | tr -d ' ')" == 1 ]] || { echo 'Expected exactly one SSH readiness call.' >&2; exit 1; }
rg -Fq 'StrictHostKeyChecking=yes' "$CALL_LOG"
rg -Fq 'pixel-management-health.sh --report' "$CALL_LOG"
if REMOTE_UID=2000 pixel_transport_host_ssh_ready >/dev/null; then exit 1; fi
if VPN_HEALTH=0 pixel_transport_host_ssh_ready >/dev/null; then exit 1; fi

export DELAY_PEER=yes
PIXEL_TRANSPORT_PROBE_TIMEOUT_SEC=0.3
if pixel_transport_host_ssh_ready >/dev/null; then exit 1; fi
assert_processes_gone

ADB_SERIAL=fixture
status=0
pixel_transport_adb_run 0.3 shell true >"$tmp/adb-output" 2>&1 || status=$?
[[ "$status" == 124 ]] || { echo "Unexpected ADB timeout status $status" >&2; exit 1; }
assert_processes_gone
echo "PASS: authenticated management readiness and bounded ADB/SSH process cleanup"
