#!/usr/bin/env bash
set -euo pipefail
script="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/bootstrap.sh"
fixture="$(mktemp -d)"
trap 'rm -rf "$fixture"' EXIT
export TMPDIR="$fixture" PATH="$fixture:$PATH"

plan="$("$script")"
grep -Fxq 'mode=plan' <<< "$plan"
grep -Fxq 'changes=none' <<< "$plan"
printf '#!/bin/sh\ntouch "$TMPDIR/contacted"\nexit 99\n' > "$fixture/ssh"
chmod 755 "$fixture/ssh"
cp "$fixture/ssh" "$fixture/adb"
if "$script" server --server-host example.invalid --server-user root \
  --ticket-adb-target 192.0.2.1:5555 > "$fixture/refused" 2>&1; then
  exit 1
fi
[[ ! -e "$fixture/contacted" ]]

set --
TICKET_BOOTSTRAP_LIBRARY_ONLY=1 source "$script"
reject() {
  if ("$@") > "$fixture/refused" 2>&1; then
    echo "Unexpected success running $1" >&2
    exit 1
  fi
}

TICKET_ADB_TARGET=203.0.113.1:5555
reject validate_ticket_adb_target_privacy
TICKET_ADB_TARGET=192.0.2.1:5555
validate_ticket_adb_target_privacy

SERVER_HOST=fixture.invalid
for name in accepted other; do
  ssh-keygen -q -t ed25519 -N '' -f "$fixture/$name"
  awk -v host="$SERVER_HOST" '{print host, $1, $2}' "$fixture/$name.pub" >> "$fixture/scan"
done
printf '#!/bin/sh\ncat "$TMPDIR/scan"\n' > "$fixture/ssh-keyscan"
chmod 755 "$fixture/ssh-keyscan"
SERVER_HOST_KEY_SHA256="$(ssh-keygen -lf "$fixture/accepted.pub" -E sha256 | awk '{print $2}')"
prepare_server_known_hosts
head -1 "$fixture/scan" > "$fixture/expected"
cmp "$fixture/expected" "$SERVER_KNOWN_HOSTS_FILE"
SERVER_HOST_KEY_SHA256='SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'
reject prepare_server_known_hosts

SERVER_RECOVERY_MIRROR_ROOT="$fixture/recovery"
SERVER_REMOTE_IS_ROOT=1
staged="$SERVER_RECOVERY_MIRROR_ROOT/$WEB_PUSH_PATH"
server_ssh() {
  local host_path="/$WEB_PUSH_PATH" local_path="$fixture/original"
  bash -c "${1//${host_path}/${local_path}}"
}
reject preflight_recovery_web_push_key
printf 'host-original' > "$fixture/original"
preflight_recovery_web_push_key
mkdir -p "$(dirname "$staged")"
printf '{}\n' > "$SERVER_RECOVERY_MIRROR_ROOT/.host-mirror-manifest.json"
reject preflight_recovery_web_push_key
(umask 077; printf 'staged-key' > "$staged")
preflight_recovery_web_push_key
[[ "$(cat "$staged")" == staged-key && "$(cat "$fixture/original")" == host-original ]]

server_current_link_exists() { [[ "$install" == existing ]]; }
run_canonical_server_deploy() { return 27; }
cleanup_failed_first_server_deploy() { printf '%s\n' "$1" > "$fixture/cleaned"; }
for install in first existing; do
  rm -f "$fixture/cleaned"
  status=0
  (run_server_deploy_with_first_install_cleanup) > "$fixture/result" 2>&1 || status=$?
  [[ "$status" == 27 ]]
  if [[ "$install" == first ]]; then
    grep -Eq '^ticket-recovery-[A-Za-z0-9._-]+$' "$fixture/cleaned"
  else
    [[ ! -e "$fixture/cleaned" ]]
  fi
done
echo 'PASS: plan, private targets, pinned host key, key preservation and recovery cleanup'
