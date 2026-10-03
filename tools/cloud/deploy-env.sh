#!/usr/bin/env bash
# Run the existing deployment command with task-owned cloud access; never deploy implicitly.
set -euo pipefail
set +x
if [[ "${1:-}" == --help || "${1:-}" == -h ]]; then
  cat <<'HELP'
Usage: bash tools/cloud/deploy-env.sh mac|codex|cursor server|pixel check
       bash tools/cloud/deploy-env.sh mac|codex|cursor server|pixel -- COMMAND [ARG...]

check authenticates read-only; -- runs the existing command after that check.
Cloud server bindings: OPS_DEPLOY_SSH_KEY_B64, OPS_DEPLOY_KNOWN_HOSTS_B64.
Cloud Pixel signing: OPS_ANDROID_KEYSTORE_B64, OPS_ANDROID_KEYSTORE_PASSWORD,
                    OPS_ANDROID_KEY_ALIAS, OPS_ANDROID_KEY_PASSWORD.
Pixel SSH uses its existing private access files. Mac uses its existing tools/key.
Cursor also requires OPS_TAILSCALE_AUTH_KEY for repeated ephemeral task logins.
Codex requires configured VPN/TCP access through its managed CONNECT proxy.
Cloud destinations: server 192.0.2.1:22; Pixel 192.0.2.1:2222.
Server SSH identity remains example.invalid/ropepop at 38.45.80.240.
Task keys, signing files, SSH configuration and Cursor state are cleaned on exit.
HELP
  exit 0
fi
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$ROOT/tools/cloud/env.sh"
provider="${1:-}" target="${2:-}" operation="${3:-}"
case "$provider:$target" in mac:server|mac:pixel|codex:server|codex:pixel|cursor:server|cursor:pixel) ;; *)
  echo 'Usage: deploy-env.sh mac|codex|cursor server|pixel check|-- COMMAND [ARG...]' >&2; exit 2 ;; esac
[[ "$operation" == check || "$operation" == -- ]] || { echo 'Choose check or -- COMMAND.' >&2; exit 2; }
shift 3
[[ "$operation" == check && "$#" == 0 || "$operation" == -- && "$#" != 0 ]] || { echo 'Invalid deployment command.' >&2; exit 2; }
for tool in ssh python3; do command -v "$tool" >/dev/null || { echo "Missing prerequisite: $tool" >&2; exit 1; }; done
required=()
if [[ "$provider" != mac ]]; then
  [[ "$provider" != codex ]] || command -v socat >/dev/null || { echo 'Missing prerequisite: maintained socat.' >&2; exit 1; }
  [[ "$target" != server ]] || required+=(OPS_DEPLOY_SSH_KEY_B64 OPS_DEPLOY_KNOWN_HOSTS_B64)
  [[ "$provider" != cursor ]] || required+=(OPS_TAILSCALE_AUTH_KEY)
  if [[ "$target" == pixel ]]; then
    required+=(OPS_ANDROID_KEYSTORE_B64 OPS_ANDROID_KEYSTORE_PASSWORD OPS_ANDROID_KEY_ALIAS OPS_ANDROID_KEY_PASSWORD)
  fi
fi
missing=0
if (( ${#required[@]} )); then
  for key in "${required[@]}"; do
    if [[ -z "${!key:-}" ]]; then echo "Missing runtime binding: $key" >&2; missing=1; fi
  done
fi
[[ "$missing" == 0 ]] || exit 1
if [[ "$target" == pixel ]]; then
  for file in "$ROOT/pixel/access/pixel_ssh" "$ROOT/pixel/access/known_hosts"; do
    [[ -f "$file" && ! -L "$file" ]] || { echo 'Missing private Pixel access files.' >&2; exit 1; }
  done
fi
if [[ "$provider" == codex ]]; then
  python3 - <<'PY'
import json
from pathlib import Path
try:
    policy = json.loads(Path('/etc/codex/network-policy.json').read_text())
except (OSError, ValueError):
    raise SystemExit('Codex network policy is unavailable; verify the managed runtime before deployment.')
if policy.get('vpn_configured') is not True or not policy.get('tcp_network_access'):
    raise SystemExit('Codex VPN/TCP grants are unavailable; configure and verify deployment access in this environment.')
PY
fi
if [[ "$provider" == cursor ]]; then
  for tool in tailscale tailscaled; do command -v "$tool" >/dev/null || { echo "Missing prerequisite: $tool" >&2; exit 1; }; done
fi

runtime="" config_changed=0 had_config=0 daemon_pid="" command_pid=""
bounded() {
  python3 -c '
import subprocess, sys
try:
    result = subprocess.run(sys.argv[2:], timeout=float(sys.argv[1]))
except subprocess.TimeoutExpired:
    raise SystemExit(124)
raise SystemExit(result.returncode)
' "$@"
}
stop_command() {
  [[ -n "$command_pid" ]] || return 0
  kill -TERM -- "-$command_pid" >/dev/null 2>&1 || true
  for attempt in {1..50}; do
    kill -0 -- "-$command_pid" 2>/dev/null || break
    sleep 0.1
  done
  kill -KILL -- "-$command_pid" >/dev/null 2>&1 || true
  wait "$command_pid" >/dev/null 2>&1 || true
  command_pid=""
}
run_owned() {
  # Give delegated commands a process group; wait can receive cancellation.
  set -m
  "$@" &
  command_pid=$!
  set +m
  wait "$command_pid"
  local status=$?
  stop_command
  return "$status"
}
cleanup() {
  local status=$?
  trap - EXIT
  trap '' INT TERM HUP
  stop_command
  if [[ -n "$runtime" && "$target" == pixel ]]; then
    for socket in "$runtime/control/"* "$runtime/forward/"*; do
      [[ ! -S "$socket" ]] || bounded 2 ssh -S "$socket" -O exit -p "$port" "$user@$host" >/dev/null 2>&1 || true
    done
  fi
  if [[ "$config_changed" == 1 ]]; then
    if [[ "$had_config" == 1 ]]; then cp -p "$runtime/original-config" "$HOME/.ssh/config"
    else rm -f "$HOME/.ssh/config"; fi
  fi
  if [[ -n "$daemon_pid" ]]; then
    bounded 5 tailscale --socket="$runtime/tailscale.sock" logout >/dev/null 2>&1 || true
    command_pid="$daemon_pid"
    stop_command
  fi
  [[ -z "$runtime" ]] || rm -rf -- "$runtime"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

decode_binding() {
  python3 - "$1" "$2" <<'PY'
import base64, binascii, os, pathlib, sys
try:
    data = base64.b64decode(os.environ[sys.argv[1]], validate=True)
    if not data:
        raise ValueError()
except (ValueError, binascii.Error):
    raise SystemExit('Invalid encoded runtime binding: ' + sys.argv[1])
path = pathlib.Path(sys.argv[2])
with path.open('xb') as output:
    os.chmod(path, 0o600)
    output.write(data)
PY
}

host=example.invalid user=ropepop port=22 address=192.0.2.1
if [[ "$target" == pixel ]]; then
  host=192.0.2.1 user=root port=2222 address=192.0.2.1
  export PIXEL_TRANSPORT=ssh PIXEL_SSH_HOST="$host" PIXEL_SSH_PORT="$port"
  export PIXEL_SSH_IDENTITY_FILE="$ROOT/pixel/access/pixel_ssh" PIXEL_SSH_KNOWN_HOSTS_FILE="$ROOT/pixel/access/known_hosts"
fi
if [[ "$provider" == mac && "$target" == pixel ]]; then
  export OPS_ANDROID_KEYSTORE_FILE="${OPS_ANDROID_KEYSTORE_FILE:-$HOME/.android/debug.keystore}"
  [[ -f "$OPS_ANDROID_KEYSTORE_FILE" ]] || { echo 'Missing existing Mac Android signing file.' >&2; exit 1; }
  export OPS_ANDROID_KEYSTORE_PASSWORD="${OPS_ANDROID_KEYSTORE_PASSWORD:-android}"
  export OPS_ANDROID_KEY_ALIAS="${OPS_ANDROID_KEY_ALIAS:-androiddebugkey}"
  export OPS_ANDROID_KEY_PASSWORD="${OPS_ANDROID_KEY_PASSWORD:-android}"
  chmod 0600 "$PIXEL_SSH_IDENTITY_FILE"
fi
if [[ "$provider" != mac ]]; then
  umask 077
  runtime="$(mktemp -d "${TMPDIR:-/tmp}/ops-deploy.XXXXXXXX")"
  chmod 0700 "$runtime"
  if [[ "$target" == server ]]; then
    decode_binding OPS_DEPLOY_SSH_KEY_B64 "$runtime/key"
    decode_binding OPS_DEPLOY_KNOWN_HOSTS_B64 "$runtime/known_hosts"
  else
    cp "$PIXEL_SSH_IDENTITY_FILE" "$runtime/key"
    cp "$PIXEL_SSH_KNOWN_HOSTS_FILE" "$runtime/known_hosts"
    chmod 0600 "$runtime/key" "$runtime/known_hosts"
    export PIXEL_SSH_IDENTITY_FILE="$runtime/key" PIXEL_SSH_KNOWN_HOSTS_FILE="$runtime/known_hosts"
    export PIXEL_TRANSPORT_CONTROL_DIR="$runtime/control"
    export PIXEL_TRANSPORT_FORWARD_DIR="$runtime/forward" PIXEL_SSH_CONTROL_PERSIST_SEC=no
    unset PIXEL_DEVICE_SSH_PASSWORD
    decode_binding OPS_ANDROID_KEYSTORE_B64 "$runtime/android.keystore"
    export OPS_ANDROID_KEYSTORE_FILE="$runtime/android.keystore"
  fi
  unset OPS_DEPLOY_SSH_KEY_B64 OPS_DEPLOY_KNOWN_HOSTS_B64 OPS_ANDROID_KEYSTORE_B64
  if [[ "$provider" == cursor ]]; then
    python3 - "$runtime/tailscale-auth" <<'PY'
import os, pathlib, sys
path = pathlib.Path(sys.argv[1])
path.write_text(os.environ['OPS_TAILSCALE_AUTH_KEY'])
path.chmod(0o600)
PY
    unset OPS_TAILSCALE_AUTH_KEY
    set -m
    tailscaled --tun=userspace-networking --state="$runtime/tailscale-state" --socket="$runtime/tailscale.sock" \
      >"$runtime/tailscale.log" 2>&1 &
    daemon_pid=$!
    set +m
    for attempt in {1..100}; do
      [[ ! -S "$runtime/tailscale.sock" ]] || break
      kill -0 "$daemon_pid" 2>/dev/null || { echo 'Cursor Tailscale process did not start.' >&2; exit 1; }
      sleep 0.1
    done
    [[ -S "$runtime/tailscale.sock" ]] || { echo 'Cursor Tailscale socket was not ready.' >&2; exit 1; }
    run_owned tailscale --socket="$runtime/tailscale.sock" up --auth-key="file:$runtime/tailscale-auth" --accept-dns=false --shields-up --timeout=30s \
      >"$runtime/tailscale-up.log" 2>&1 || { echo 'Cursor Tailscale authentication failed.' >&2; exit 1; }
    proxy="$(command -v tailscale) --socket=$runtime/tailscale.sock nc $address $port"
  else
    proxy="$(command -v socat) STDIO PROXY:proxy:$address:$port,proxyport=8088,resolve=0"
  fi
  [[ ! -L "$HOME/.ssh" && ! -L "$HOME/.ssh/config" ]] || { echo 'Refusing to replace a linked SSH configuration.' >&2; exit 1; }
  mkdir -p "$HOME/.ssh"
  if [[ -e "$HOME/.ssh/config" ]]; then
    [[ -f "$HOME/.ssh/config" ]] || { echo 'SSH configuration is not a regular file.' >&2; exit 1; }
    cp -p "$HOME/.ssh/config" "$runtime/original-config"; had_config=1
  fi
  cat >"$runtime/ssh-config" <<EOF
Host $host
  HostName $([[ "$target" == server ]] && printf 192.0.2.1 || printf "$host")
  HostKeyAlias $([[ "$target" == server ]] && printf 192.0.2.1 || printf '[192.0.2.1]:2222')
  User $user
  Port $port
  IdentityFile "$runtime/key"
  IdentitiesOnly yes
  BatchMode yes
  StrictHostKeyChecking yes
  UserKnownHostsFile "$runtime/known_hosts"
  ControlMaster no
  ControlPath none
  ControlPersist no
  ProxyCommand $proxy
EOF
  { printf 'Include "%s"\n' "$runtime/ssh-config"; [[ "$had_config" == 0 ]] || cat "$runtime/original-config"; } >"$runtime/combined-config"
  config_changed=1
  cp "$runtime/combined-config" "$HOME/.ssh/config"
fi

unset OPS_DEPLOY_SSH_KEY_B64 OPS_DEPLOY_KNOWN_HOSTS_B64 OPS_ANDROID_KEYSTORE_B64 OPS_TAILSCALE_AUTH_KEY
ssh_args=(-o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=10 -o ConnectionAttempts=1 -p "$port")
if [[ "$target" == pixel ]]; then
  ssh_args+=(-i "$PIXEL_SSH_IDENTITY_FILE" -o IdentitiesOnly=yes -o "UserKnownHostsFile=$PIXEL_SSH_KNOWN_HOSTS_FILE")
fi
run_owned bounded 20 ssh "${ssh_args[@]}" "$user@$host" "test \"\$(id -un)\" = '$user'" \
  > /dev/null || { echo "Authenticated $target preflight failed; the deployment command was not run." >&2; exit 1; }
printf 'Authenticated %s deployment access is ready.\n' "$target"
if [[ "$operation" == -- ]]; then
  [[ "$target" != pixel ]] || pixel_environment
  run_owned "$@"
fi
