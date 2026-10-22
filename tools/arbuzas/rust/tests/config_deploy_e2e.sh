#!/usr/bin/env bash
# Exercise actual deployment owners with active-builder and transport adapters.
set -euo pipefail
export USER="${USER:-$(id -un)}"
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
script="${1:-$repo/tools/example.invalid/deploy.sh}"
owner="${2:-native}"
[[ "$owner" == python || "$owner" == native ]]
fixture="$(mktemp -d "${TMPDIR:-/tmp}/config-deploy-e2e.XXXXXX")"
fixture="$(cd "$fixture" && pwd -P)"
trap 'rm -rf -- "$fixture"' EXIT
export fixture NATIVE_BIN="${CONFIG_NATIVE_BINS:-$repo/tools/example.invalid/go/bin}"
export VALIDATOR="${VALIDATOR_NATIVE:-$repo/tools/example.invalid/go/bin/arbuzas-deployment-validate}"
export COMMANDS="$fixture/commands"
export STAGES="$fixture/stages"
: > "$COMMANDS"
: > "$STAGES"
mkdir -p "$fixture/libexec" "$fixture/releases/candidate/infra/example.invalid/qbittorrent"
chmod 0755 "$fixture/libexec"

load_function() {
  eval "$(awk -v start="$2() {" '
    $0 == start { copying=1; print; next }
    copying && /^[a-zA-Z_][a-zA-Z0-9_]*\(\) \{/ { exit }
    copying && /^while \(\(/ { exit }
    copying { print }
  ' "$1")"
}
for name in shell_quote archive_tar stage_config_tools_to_remote config_tools_names config_tools_recipe \
  local_image_inspect build_local_native_tools stage_native_tools_to_remote upload_remote_file \
  build_memory_report stage_memory_report_config_to_remote \
  install_remote_memory_report install_remote_thinkpad_fan \
  compose_image_admission_script \
  config_tools_prepare_source config_tools_cache_query \
  config_tools_stage_eight config_tools_publish_eight install_remote_config_tools \
  prepare_remote_qbittorrent_runtime restart_existing_qbittorrent_slice \
  render_remote_cloudflared_configs render_deploy_cloudflared_configs \
  fast_profile_requires_cloudflared_render deploy_config_from_mirror; do
  load_function "$script" "$name"
done
load_function "$script" remote_shell
eval "$(declare -f remote_shell | sed '1s/remote_shell/streamed_remote_shell/')"
load_function "$script" remote_inline_shell
eval "$(declare -f upload_remote_file | sed '1s/upload_remote_file/checked_upload_remote_file/')"
upload_remote_file() {
  printf '%s\n' "$2" >> "$fixture/native-upload-paths"
  if [[ "$2" == */programs.tar ]]; then
    tar -tf "$1" > "$fixture/native-archive-members" || return $?
    if grep -Fxq arbuzas-deployment-validate "$fixture/native-archive-members"; then
      echo 'native archive repeats the verified bootstrap' >&2; return 1
    fi
  fi
  checked_upload_remote_file "$@"
}
mkdir -p "$fixture/source/go/cmd"
cp "$script" "$fixture/source/deploy.sh"
cp "$repo/tools/example.invalid/go/go.mod" "$repo/tools/example.invalid/go/go.sum" "$repo/tools/example.invalid/go/Makefile" "$fixture/source/go/"
cp -R "$repo/tools/example.invalid/go/cmd/." "$fixture/source/go/cmd/"
cp -R "$repo/tools/example.invalid/go/internal" "$fixture/source/go/"
python3 - "$fixture/source/go/cmd/arbuzas-qbittorrent-config/large_transport_fixture.go" <<'PY'
from pathlib import Path
import sys
Path(sys.argv[1]).write_bytes(b'package main\nvar _ = `'+b'bounded transport fixture\n' * 16000+b'`\n')
PY
SCRIPT_DIR="$fixture/source"
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$VALIDATOR"
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$fixture/libexec/arbuzas-deployment-validate"
MEMORY_REPORT_CONFIG_ROOT="$repo/infra/example.invalid/memory-report"
require_cmd() { command -v "$1" >/dev/null; }
cargo() { :; }
build_deployment_validator() { :; }
# The compiler is an adapter here for the admitted eight Go programs;
# the primary producer fixture separately executes the actual pinned compiler.
make() {
  local target="${@: -1}" program
  case "$target" in
    build-validator-linux) program=arbuzas-deployment-validate ;;
    build-arbuzas-*-linux) program="${target#build-}"; program="${program%-linux}" ;;
    *) return 95 ;;
  esac
  local source="" previous="" arg
  for arg in "$@"; do [[ "$previous" != -C ]] || source="$arg"; previous="$arg"; done
  [[ -f "$source/go.mod" && -f "$source/Makefile" && -f "$source/cmd/arbuzas-deployment-validate/main.go" ]]
  printf 'native-build %s\n' "$program" >> "$COMMANDS"
  if [[ "$program" == arbuzas-qbittorrent-config ]]; then
    printf '%s\n' active-build >> "$COMMANDS"
    printf '%s\n' "${source%/go}" >> "$STAGES"
    printf '%s\n' "${destination%/native}" > "$fixture/build-output"
    if [[ "${CANCEL_HOLD:-0}" == 1 ]]; then sleep 30; fi
    [[ "${BUILD_FAIL:-0}" != 1 ]] || return 73
  fi
  mkdir -p "$source/bin"
  cp "$NATIVE_BIN/$program" "$source/bin/$program"
  if [[ "$program" == arbuzas-public-validate && "${NON_ELF:-0}" == 1 ]]; then printf 'not elf\n' > "$source/bin/$program"; fi
}
ARBUZAS_HOST=fixture
ARBUZAS_USER=fixture
ARBUZAS_RELEASE_ID=candidate
REMOTE_RELEASES_ROOT="$fixture/releases"
REMOTE_CURRENT_LINK="$fixture/releases/candidate"
QBITTORRENT_REMOTE_CONFIG_FILE="$fixture/qBittorrent.conf"
QBITTORRENT_REMOTE_CONFIG_TOOL="$fixture/libexec/arbuzas-qbittorrent-config"
QBITTORRENT_STORAGE_REMOTE_TOOL="$fixture/libexec/arbuzas-qbittorrent-storage"
CLOUDFLARED_REMOTE_CONFIG_TOOL="$fixture/libexec/arbuzas-cloudflared-config"
RELEASE_ENV_REMOTE_TOOL="$fixture/libexec/arbuzas-release-env"
NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER="$fixture/libexec/arbuzas-netdata-native-dashboard.py"
ARBUZAS_TRAIN_BOT_HOSTNAME=train.fixture ARBUZAS_TRAIN_BOT_PORT=10001
ARBUZAS_SATIKSME_BOT_HOSTNAME=satiksme.fixture ARBUZAS_SATIKSME_BOT_PORT=10002
ARBUZAS_TICKET_REMOTE_HOSTNAME=ticket.fixture ARBUZAS_TICKET_REMOTE_PORT=10003
log() { printf '%s\n' "$*" >&2; }
qbittorrent_deployment_selected() { return 0; }
stabilize_remote_declared_docker_no_swap_limits() { :; }
remote_target() { printf 'fixture\n'; }
run_ssh() {
  local argument command=""
  for argument in "$@"; do
    [[ ${#argument} -lt 262144 ]] || { echo 'SSH multiplex request exceeds 256 KiB' >&2; return 74; }
    command="$argument"
  done
  bash -euo pipefail -c "$command"
}
remote_shell() {
  local command="$1"
  command="${command//\/etc\/example.invalid\/cloudflared/$fixture/credentials}"
  streamed_remote_shell "$command"
}
remote_inline_shell() {
  # Root owns this disposable installation; qBittorrent's operator remains a
  # positive UID/GID, as it is on the real SSH boundary and regular-user host.
  if [[ "$EUID" == 0 && "$1" == *'id -u'* && "$1" == *'id -g'* ]]; then
    printf '1001:1001\n'
  else
    remote_shell "$1"
  fi
}
remote_root_shell() { remote_shell "$1"; }
remote_root_command() {
  local command="$1"
  if [[ "${ADMISSION_FAIL:-0}" == 1 && "$command" == *install_root* ]]; then
    return 1
  fi
  command="${command//\/usr\/local\/libexec/$fixture/libexec}"
  if [[ "${INSTALL_LIMIT:-0}" == 1 ]]; then
    bash -euo pipefail -c 'ulimit -f 1; eval "$1"' fixture "$command"
  else
    bash -euo pipefail -c "$command"
  fi
}
# Local ownership maps the root installation into the regular user's sandbox.
install() {
  local arg
  local -a args=()
  while (( $# )); do
    arg="$1"; shift
    if [[ "$arg" == -o || "$arg" == -g ]]; then
      [[ "$1" == root ]]; shift
    else args+=("$arg")
    fi
  done
  command install "${args[@]}"
}
mv() {
  if [[ "${PUBLICATION_FAIL:-0}" == 1 && "$1" == -fT && "${@: -1}" == *arbuzas-qbittorrent-config ]]; then
    return 1
  fi
  if [[ "$1" == -fT ]]; then shift; command mv -f "$@"
  else command mv "$@"
  fi
}
sudo() { [[ "$1" == -n ]]; shift; "$@"; }
stat() {
  if [[ "$1" == -c ]]; then
    local format="$2" target="${@: -1}" rendered=""
    rendered="$(command stat -c "$format" "$target")"
    if [[ "$target" == "$fixture/libexec" || "$target" == "$fixture/libexec/"* ]]; then
      rendered="${rendered//$(id -u):$(id -g)/0:0}"
    fi
    printf '%s\n' "$rendered"
    return 0
  fi
  command stat "$@"
}
local_docker() { echo 'Go configuration producer unexpectedly invoked Docker' >&2; return 95; }

docker() {
  printf '%s\n' "$*" >> "$COMMANDS"
  if [[ "$1" == ps ]]; then
    local last=""
    for last in "$@"; do :; done
    case "$last" in
      *service=qbittorrent_housekeeper) printf 'housekeeper-container\n' ;;
      *service=qbittorrent) printf 'qbit-container\n' ;;
      *) return 94 ;;
    esac
  elif [[ "$1" == stop || "$1" == start || "$1" == compose ]]; then :
  else echo "unexpected Docker effect: $*" >&2; return 95
  fi
}
export -f install mv sudo docker stat

# Real Linux extraction must preserve system ancestors from operator-owned stages.
if [[ "$(uname -s)" == Linux && "$(id -u)" == 0 ]]; then
  (
    system_root="$fixture/system-root"
    export system_root
    umask 022
    ancestors=("$system_root" "$system_root/etc" "$system_root/etc/default"
      "$system_root/etc/systemd" "$system_root/etc/systemd/system" "$system_root/usr"
      "$system_root/usr/local" "$system_root/usr/local/libexec")
    mkdir -p "${ancestors[@]}"
    chmod 0755 "${ancestors[@]}"
    command chown 2002:2003 "$system_root/etc/default"
    chmod 0750 "$system_root/etc/default"
    before="$(command stat -c '%n %u:%g:%a' "${ancestors[@]}")"
    MEMORY_REPORT_REMOTE_DEFAULT_FILE="$system_root/etc/default/arbuzas-memory-report"
    MEMORY_REPORT_REMOTE_SERVICE_FILE="$system_root/etc/systemd/system/arbuzas-memory-report.service"
    MEMORY_REPORT_REMOTE_TIMER_FILE="$system_root/etc/systemd/system/arbuzas-memory-report.timer"
    MEMORY_REPORT_REMOTE_SCRIPT_FILE="$system_root/usr/local/libexec/arbuzas-memory-report"
    MEMORY_REPORT_REMOTE_OUTPUT_DIR="$system_root/var/lib/example.invalid/memory-report"
    MEMORY_REPORT_REMOTE_JSON_FILE="$MEMORY_REPORT_REMOTE_OUTPUT_DIR/latest.json"
    MEMORY_REPORT_REMOTE_TEXT_FILE="$MEMORY_REPORT_REMOTE_OUTPUT_DIR/latest.txt"
    MEMORY_REPORT_REMOTE_PROM_FILE="$MEMORY_REPORT_REMOTE_OUTPUT_DIR/latest.prom"
    THINKPAD_FAN_REMOTE_DEFAULT_FILE="$system_root/etc/default/arbuzas-thinkpad-fan"
    THINKPAD_FAN_REMOTE_MODPROBE_FILE="$system_root/etc/modprobe.d/arbuzas-thinkpad-fan.conf"
    THINKPAD_FAN_REMOTE_SERVICE_FILE="$system_root/etc/systemd/system/arbuzas-thinkpad-fan.service"
    THINKPAD_FAN_REMOTE_SCRIPT_FILE="$system_root/usr/local/libexec/arbuzas-thinkpad-fan.py"
    THINKPAD_FAN_REMOTE_PROC_FILE="$fixture/fan-control"
    THINKPAD_FAN_REMOTE_PARAM_FILE="$fixture/fan-enabled"
    printf 'Y\n' > "$THINKPAD_FAN_REMOTE_PARAM_FILE"
    : > "$THINKPAD_FAN_REMOTE_PROC_FILE"
    systemctl() {
      if [[ "$*" == 'start arbuzas-memory-report.service' ]]; then
        "$system_root/usr/local/libexec/arbuzas-memory-report" \
          --write-dir "$system_root/var/lib/example.invalid/memory-report" >/dev/null
      fi
    }
    export -f systemctl
    remote_root_command() {
      local command="$1"
      command="${command// -C \/ -xf -/ -C '$system_root' -xf -}"
      printf '%s\n' 'set -euo pipefail' "umask $caller_mask" "$command" | bash -s
    }
    for caller_mask in 002 077; do
      for component in memory-report thinkpad-fan; do
        stage="$fixture/stage-$component"
        (umask 002; mkdir -p "$stage"; cp -R "$repo/infra/example.invalid/$component/." "$stage/")
        if [[ "$component" == memory-report ]]; then
          (umask 002; mkdir -p "$stage/usr/local/libexec")
          cp "$repo/tools/example.invalid/go/bin/arbuzas-memory-report" "$stage/usr/local/libexec/"
        fi
        public_directory="etc/ownership-$component-$caller_mask"
        (umask 002; mkdir -p "$stage/$public_directory"; printf 'synthetic public leaf\n' > "$stage/$public_directory/leaf")
        find "$stage" -type d -exec chmod 0775 {} +
        command chown -R 1001:1001 "$stage"
        # Reinstallation must also replace leaves carrying the incident's owner.
        while IFS= read -r file; do
          destination="$system_root${file#"$stage"}"
          [[ ! -f "$destination" ]] || command chown 1001:1001 "$destination"
        done < <(find "$stage" -type f -print)
        case "$component" in
          memory-report) install_remote_memory_report "$stage" ;;
          thinkpad-fan) install_remote_thinkpad_fan "$stage" ;;
        esac
        [[ "$(command stat -c '%n %u:%g:%a' "${ancestors[@]}")" == "$before" ]] || {
          echo "$component installation changed existing system directory ownership or permissions" >&2
          exit 1
        }
        [[ ! -e "$stage" ]]
        [[ "$(command stat -c '%u:%g:%a' "$system_root/$public_directory")" == 0:0:755 ]]
        [[ "$(command stat -c '%u:%g:%a' "$system_root/$public_directory/leaf")" == 0:0:644 ]]
      done
    done
    for file in "$MEMORY_REPORT_REMOTE_DEFAULT_FILE" "$MEMORY_REPORT_REMOTE_SERVICE_FILE" \
      "$MEMORY_REPORT_REMOTE_TIMER_FILE" "$THINKPAD_FAN_REMOTE_DEFAULT_FILE" \
      "$THINKPAD_FAN_REMOTE_MODPROBE_FILE" "$THINKPAD_FAN_REMOTE_SERVICE_FILE" \
      "$MEMORY_REPORT_REMOTE_JSON_FILE" "$MEMORY_REPORT_REMOTE_TEXT_FILE" "$MEMORY_REPORT_REMOTE_PROM_FILE"; do
      [[ "$(command stat -c '%u:%g:%a' "$file")" == 0:0:644 ]]
    done
    for file in "$MEMORY_REPORT_REMOTE_SCRIPT_FILE" "$THINKPAD_FAN_REMOTE_SCRIPT_FILE"; do
      [[ "$(command stat -c '%u:%g:%a' "$file")" == 0:0:755 ]]
    done
    [[ "$(command stat -c '%u:%g:%a' "$system_root/etc/modprobe.d")" == 0:0:755 ]]
    "$VALIDATOR" memory-report "$MEMORY_REPORT_REMOTE_JSON_FILE"
    printf 'PASS: actual maintenance installers preserve all existing system ancestors; new leaves are root-owned with required modes; real reporter snapshots validate\n'
  )
elif [[ "${3:-}" == maintenance ]]; then
  echo 'Maintenance ownership regression requires root in an isolated Linux fixture' >&2
  exit 1
fi
[[ "${3:-}" != maintenance ]] || exit 0

# The fresh bootstrap also serves a validator-only request with an empty archive.
native_stage="$(stage_native_tools_to_remote "$NATIVE_BIN" arbuzas-deployment-validate)"
[[ ! -s "$fixture/native-archive-members" ]]
cmp "$native_stage/native/arbuzas-deployment-validate" "$VALIDATOR"
[[ "$(stat -c '%a' "$native_stage")" == 700 ]]
rm -rf -- "$native_stage"
mkdir "$fixture/staging-inputs"
for fault in missing-validator invalid-validator missing-program invalid-program; do
  cp "$VALIDATOR" "$NATIVE_BIN/arbuzas-public-validate" "$fixture/staging-inputs/"
  case "$fault" in
    missing-validator) rm "$fixture/staging-inputs/arbuzas-deployment-validate" ;;
    invalid-validator) printf 'not ELF\n' > "$fixture/staging-inputs/arbuzas-deployment-validate" ;;
    missing-program) rm "$fixture/staging-inputs/arbuzas-public-validate" ;;
    invalid-program) printf 'not ELF\n' > "$fixture/staging-inputs/arbuzas-public-validate" ;;
  esac
  : > "$fixture/native-upload-paths"
  if stage_native_tools_to_remote "$fixture/staging-inputs" arbuzas-deployment-validate arbuzas-public-validate > /dev/null 2> "$fixture/staging-error"; then
    echo "native staging accepted $fault" >&2; exit 1
  fi
  native_stage="$(head -n 1 "$fixture/native-upload-paths")"
  [[ ! -e "${native_stage%/native/arbuzas-deployment-validate}" ]]
done
printf 'PASS: one fresh bootstrap, validator-only staging, and missing/invalid native inputs reject with stage cleanup\n'

# A build or short-copy failure must preserve both installed executables.
printf '#!/bin/sh\nexit 0\n# original complete program\n' > "$QBITTORRENT_REMOTE_CONFIG_TOOL"
cp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
cp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$fixture/libexec/arbuzas-qbittorrent-storage"
cp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$fixture/libexec/arbuzas-public-validate"
cp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$fixture/libexec/arbuzas-meshcentral-renew-cert"
chmod 0755 "$fixture/libexec/arbuzas-qbittorrent-storage"
chmod 0755 "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
original="$(cat "$QBITTORRENT_REMOTE_CONFIG_TOOL")"
if [[ "${CONFIG_DEPLOY_NETDATA:-0}" == 1 ]]; then
  cp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
fi
BUILD_FAIL=1; export BUILD_FAIL
if install_remote_config_tools >/dev/null 2>&1; then echo 'build failure accepted' >&2; exit 1; fi
unset BUILD_FAIL
INSTALL_LIMIT=1; export INSTALL_LIMIT
if install_remote_config_tools >/dev/null 2>&1; then echo 'partial copy accepted' >&2; exit 1; fi
unset INSTALL_LIMIT
[[ "$(cat "$QBITTORRENT_REMOTE_CONFIG_TOOL")" == "$original" && "$(cat "$CLOUDFLARED_REMOTE_CONFIG_TOOL")" == "$original" ]]
[[ "$(cat "$fixture/libexec/arbuzas-qbittorrent-storage")" == "$original" ]]
[[ "$(cat "$fixture/libexec/arbuzas-public-validate")" == "$original" ]]
[[ "$(cat "$fixture/libexec/arbuzas-meshcentral-renew-cert")" == "$original" ]]
if [[ "${CONFIG_DEPLOY_NETDATA:-0}" == 1 ]]; then
  [[ "$(cat "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER")" == "$original" ]]
  exec 4< "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
fi
[[ -z "$(find "$fixture/libexec" -name '.arbuzas-config-tools.*' -print)" ]]
exec 3< "$QBITTORRENT_REMOTE_CONFIG_TOOL"
install_remote_config_tools
[[ "$(cat <&3)" == "$original" ]]
exec 3<&-
cmp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-qbittorrent-config"
cmp "$CLOUDFLARED_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-cloudflared-config"
cmp "$fixture/libexec/arbuzas-qbittorrent-storage" "$NATIVE_BIN/arbuzas-qbittorrent-storage"
for tool in arbuzas-qbittorrent-config arbuzas-cloudflared-config arbuzas-release-env \
  arbuzas-tailscale-route arbuzas-jellyfin-bootstrap arbuzas-qbittorrent-storage \
  arbuzas-deployment-validate arbuzas-public-validate; do
  if [[ "$tool" == arbuzas-deployment-validate ]]; then cmp "$fixture/libexec/$tool" "$VALIDATOR"
  else cmp "$fixture/libexec/$tool" "$NATIVE_BIN/$tool"; fi
  "$fixture/libexec/$tool" --help >/dev/null
  python3 -B - "$fixture/libexec/$tool" <<'PY'
import os,stat,sys
info=os.stat(sys.argv[1])
assert stat.S_IMODE(info.st_mode)==0o755
PY
done
[[ "$(cat "$fixture/libexec/arbuzas-meshcentral-renew-cert")" == "$original" ]]
commands_before="$(wc -l < "$COMMANDS")"

# The dedicated memory installer receives the actual Go ELF and existing validator.
mkdir "$fixture/memory-native"
cp "$repo/tools/example.invalid/go/bin/arbuzas-memory-report" "$VALIDATOR" "$fixture/memory-native/"
memory_stage="$(LOCAL_NATIVE_ARTIFACT_DIR="$fixture/memory-native" stage_memory_report_config_to_remote)"
cmp "$memory_stage/usr/local/libexec/arbuzas-memory-report" "$repo/tools/example.invalid/go/bin/arbuzas-memory-report"
"$memory_stage/usr/local/libexec/arbuzas-memory-report" --meminfo /proc/meminfo --json \
  --write-dir "$fixture/memory-snapshots" > "$fixture/memory.json"
"$VALIDATOR" memory-report "$fixture/memory.json"
cmp "$fixture/memory.json" "$fixture/memory-snapshots/latest.json"
for name in latest.json latest.txt latest.prom; do
  [[ "$(stat -c '%a' "$fixture/memory-snapshots/$name")" == 644 ]]
done
rm -rf -- "$memory_stage"
printf 'PASS: dedicated memory staging transfers the actual Go reporter through the existing ELF receiver\n'
commands_before="$(wc -l < "$COMMANDS")"
inode_before="$(stat -c '%i' "$QBITTORRENT_REMOTE_CONFIG_TOOL")"
install_remote_config_tools
[[ "$(wc -l < "$COMMANDS")" -eq "$commands_before" ]]
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" != *'active-build'* ]]
[[ "$(stat -c '%i' "$QBITTORRENT_REMOTE_CONFIG_TOOL")" == "$inode_before" ]]
[[ -f "$fixture/libexec/arbuzas-config-tools.receipt" ]]
python3 -B - "$fixture/libexec/arbuzas-config-tools.receipt" <<'PY'
import os, stat, sys
info = os.stat(sys.argv[1])
assert stat.S_IMODE(info.st_mode) == 0o644 and info.st_nlink == 1
text = open(sys.argv[1], encoding='utf-8').read().splitlines()
assert [line.split()[0] for line in text[:4]] == ['toolchain', 'platform', 'recipe', 'source']
assert text[1] == 'platform linux/amd64'
assert len(text) == 12
PY
[[ "$(sed -n '1p' "$fixture/libexec/arbuzas-config-tools.receipt")" == "toolchain go1.26.10" ]]
# A missing recipe owner must stop before rebuilding or publishing.
cp "$fixture/libexec/arbuzas-config-tools.receipt" "$fixture/recipe-receipt"
mv "$fixture/source/go/Makefile" "$fixture/recipe-owner"
commands_before="$(wc -l < "$COMMANDS")"
inode_before="$(stat -c '%i' "$QBITTORRENT_REMOTE_CONFIG_TOOL")"
if install_remote_config_tools >/dev/null 2>&1; then echo 'missing recipe owner accepted' >&2; exit 1; fi
[[ "$(wc -l < "$COMMANDS")" -eq "$commands_before" && "$(stat -c '%i' "$QBITTORRENT_REMOTE_CONFIG_TOOL")" == "$inode_before" ]]
cmp "$fixture/recipe-receipt" "$fixture/libexec/arbuzas-config-tools.receipt"
mv "$fixture/recipe-owner" "$fixture/source/go/Makefile"
printf '\n# unrelated deployment policy\n' >> "$fixture/source/deploy.sh"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(wc -l < "$COMMANDS")" -eq "$commands_before" && "$(stat -c '%i' "$QBITTORRENT_REMOTE_CONFIG_TOOL")" == "$inode_before" ]]
cmp "$fixture/recipe-receipt" "$fixture/libexec/arbuzas-config-tools.receipt"
# A miss completes the existing advance output without rebuilding its validator.
mkdir "$fixture/partial-native"
cp "$VALIDATOR" "$fixture/partial-native/arbuzas-deployment-validate"
validator_inode="$(stat -c '%i' "$fixture/partial-native/arbuzas-deployment-validate")"
printf '\n' >> "$fixture/source/go/cmd/arbuzas-qbittorrent-config/large_transport_fixture.go"
commands_before="$(wc -l < "$COMMANDS")"
inode_before="$(stat -c '%i' "$QBITTORRENT_REMOTE_CONFIG_TOOL")"
LOCAL_NATIVE_ARTIFACT_DIR="$fixture/partial-native" install_remote_config_tools
new_builds="$(tail -n +"$((commands_before + 1))" "$COMMANDS" | sed -n 's/^native-build //p')"
[[ "$(printf '%s\n' "$new_builds" | wc -l)" -eq 7 && "$new_builds" != *arbuzas-deployment-validate* ]]
[[ "$(stat -c '%i' "$fixture/partial-native/arbuzas-deployment-validate")" == "$validator_inode" ]]
[[ "$(stat -c '%i' "$QBITTORRENT_REMOTE_CONFIG_TOOL")" != "$inode_before" ]]
commands_before="$(wc -l < "$COMMANDS")"
LOCAL_NATIVE_ARTIFACT_DIR="$fixture/partial-native" install_remote_config_tools
[[ "$(wc -l < "$COMMANDS")" -eq "$commands_before" ]]
cp "$fixture/libexec/arbuzas-config-tools.receipt" "$fixture/partial-receipt"
cp "$fixture/partial-native/arbuzas-public-validate" "$fixture/partial-public"
printf '\n' >> "$fixture/source/go/cmd/arbuzas-qbittorrent-config/large_transport_fixture.go"
for fault in malformed symlink dangling; do
  rm "$fixture/partial-native/arbuzas-public-validate"
  case "$fault" in
    malformed) printf 'not ELF\n' > "$fixture/partial-native/arbuzas-public-validate" ;;
    symlink) ln -s "$fixture/partial-public" "$fixture/partial-native/arbuzas-public-validate" ;;
    dangling) ln -s "$fixture/absent-public" "$fixture/partial-native/arbuzas-public-validate" ;;
  esac
  if LOCAL_NATIVE_ARTIFACT_DIR="$fixture/partial-native" install_remote_config_tools >/dev/null 2>&1; then
    echo "invalid prepared output accepted: $fault" >&2; exit 1
  fi
  [[ "$(wc -l < "$COMMANDS")" -eq "$commands_before" ]]
  cmp "$fixture/partial-receipt" "$fixture/libexec/arbuzas-config-tools.receipt"
  if [[ "$fault" == malformed ]]; then [[ "$(cat "$fixture/partial-native/arbuzas-public-validate")" == 'not ELF' ]]
  else [[ -L "$fixture/partial-native/arbuzas-public-validate" ]]; fi
  rm "$fixture/partial-native/arbuzas-public-validate"
  cp "$fixture/partial-public" "$fixture/partial-native/arbuzas-public-validate"
done
rm -rf "$fixture/partial-native"
chmod 0644 "$QBITTORRENT_REMOTE_CONFIG_TOOL"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
[[ "$(stat -c '%a' "$QBITTORRENT_REMOTE_CONFIG_TOOL")" == 755 ]]
ln "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$fixture/qbit-link"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
[[ "$(stat -c '%h' "$QBITTORRENT_REMOTE_CONFIG_TOOL")" == 1 ]]
rm -f "$fixture/qbit-link"
printf 'package main\n' > "$fixture/source/go/cmd/arbuzas-qbittorrent-config/cache_path.go"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
printf '\n' >> "$fixture/source/go/go.mod"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
# Both Go policy bytes and the pinned recipe own the unchanged eight-tool identity.
for source in "$fixture/source/go/cmd/arbuzas-deployment-validate/main.go" "$fixture/source/go/Makefile" "$fixture/source/go/go.sum" "$fixture/source/go/internal/configutil/atomic.go"; do
  printf '\n' >> "$source"
  commands_before="$(wc -l < "$COMMANDS")"
  install_remote_config_tools
  [[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
done
cp "$fixture/libexec/arbuzas-config-tools.receipt" "$fixture/test-only-receipt"
printf 'package main\n' > "$fixture/source/go/cmd/arbuzas-public-validate/ignored_test.go"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" != *'active-build'* ]]
cmp "$fixture/test-only-receipt" "$fixture/libexec/arbuzas-config-tools.receipt"
# Historical image receipts and a different compiler version are ordinary misses.
for first_line in 'image sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef' 'toolchain go1.26.6'; do
  python3 - "$fixture/libexec/arbuzas-config-tools.receipt" "$first_line" <<'PY_RECEIPT'
import pathlib,sys
path=pathlib.Path(sys.argv[1]);rows=path.read_text().splitlines();rows[0]=sys.argv[2];path.write_text('\n'.join(rows)+'\n')
PY_RECEIPT
  commands_before="$(wc -l < "$COMMANDS")"
  install_remote_config_tools
  [[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
  [[ "$(sed -n '1p' "$fixture/libexec/arbuzas-config-tools.receipt")" == 'toolchain go1.26.10' ]]
done
printf 'x' >> "$fixture/libexec/arbuzas-config-tools.receipt"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
python3 -B - "$fixture/libexec/arbuzas-config-tools.receipt" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
path.write_text(path.read_text().replace('toolchain ', 'toolchain  ', 1))
PY
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
printf 'x' >> "$QBITTORRENT_REMOTE_CONFIG_TOOL"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
cmp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-qbittorrent-config"
forged="$(mktemp)"
printf 'not elf\n' > "$forged"
chmod 0755 "$forged"
forged_hash="$(sha256sum "$forged" | awk '{print $1}')"
cp "$forged" "$fixture/libexec/arbuzas-public-validate"
python3 -B - "$fixture/libexec/arbuzas-config-tools.receipt" "$forged_hash" <<'PY'
import pathlib, sys
path, digest = sys.argv[1:]
lines = pathlib.Path(path).read_text().splitlines()
lines = [f'tool arbuzas-public-validate {digest}' if line.startswith('tool arbuzas-public-validate ') else line for line in lines]
pathlib.Path(path).write_text('\n'.join(lines) + '\n')
PY
rm -f "$forged"
commands_before="$(wc -l < "$COMMANDS")"
install_remote_config_tools
[[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
cmp "$fixture/libexec/arbuzas-public-validate" "$NATIVE_BIN/arbuzas-public-validate"
for kind in truncated relocatable version-zero; do
  python3 -B - "$fixture/libexec/arbuzas-public-validate" "$fixture/libexec/arbuzas-config-tools.receipt" "$NATIVE_BIN/arbuzas-public-validate" "$kind" <<'PY'
import hashlib, pathlib, sys
dest, receipt, native, kind = sys.argv[1:]
original = pathlib.Path(native).read_bytes()
if kind == 'truncated':
    blob = original[:20]
else:
    blob = bytearray(original)
    if kind == 'relocatable':
        blob[16:18] = b'\x01\x00'
    else:
        blob[6] = 0
        blob[20:24] = b'\x00\x00\x00\x00'
    blob = bytes(blob)
digest = hashlib.sha256(blob).hexdigest()
pathlib.Path(dest).write_bytes(blob)
pathlib.Path(dest).chmod(0o755)
text = pathlib.Path(receipt).read_text().splitlines()
text = [f'tool arbuzas-public-validate {digest}' if line.startswith('tool arbuzas-public-validate ') else line for line in text]
pathlib.Path(receipt).write_text('\n'.join(text) + '\n')
PY
  commands_before="$(wc -l < "$COMMANDS")"
  install_remote_config_tools
  [[ "$(tail -n +"$((commands_before + 1))" "$COMMANDS")" == *'active-build'* ]]
  cmp "$fixture/libexec/arbuzas-public-validate" "$NATIVE_BIN/arbuzas-public-validate"
done
chmod 0700 "$fixture/libexec"
if install_remote_config_tools >/dev/null 2>&1; then echo 'unsafe libexec parent accepted' >&2; exit 1; fi
cmp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-qbittorrent-config"
chmod 0755 "$fixture/libexec"
stage_count="$(wc -l < "$STAGES")"
ADMISSION_FAIL=1; export ADMISSION_FAIL
printf '\n' >> "$fixture/source/go/cmd/arbuzas-qbittorrent-config/cache_path.go"
if install_remote_config_tools >/dev/null 2>&1; then echo 'privilege admission failure accepted' >&2; exit 1; fi
unset ADMISSION_FAIL
[[ "$(wc -l < "$STAGES")" -gt "$stage_count" ]]
[[ ! -e "$(tail -n 1 "$STAGES")" ]]
cmp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-qbittorrent-config"
PUBLICATION_FAIL=1; export PUBLICATION_FAIL
if install_remote_config_tools >/dev/null 2>&1; then echo 'partial publication accepted' >&2; exit 1; fi
unset PUBLICATION_FAIL
[[ ! -e "$fixture/libexec/arbuzas-config-tools.receipt" ]]
cmp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-qbittorrent-config"
[[ -z "$(find "$fixture/libexec" -name '.arbuzas-config-tools.*' -print)" ]]
install_remote_config_tools
cmp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-qbittorrent-config"
if [[ "${CONFIG_DEPLOY_NETDATA:-0}" == 1 ]]; then
  [[ "$(cat <&4)" == "$original" ]]
  exec 4<&-
  [[ "$(cat "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER")" == "$original" ]]
  [[ ! -e "$fixture/libexec/arbuzas-netdata-dashboard" ]]
fi
cp "$CLOUDFLARED_REMOTE_CONFIG_TOOL" "$fixture/cloud-original"
rm "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
ln -s "$fixture/cloud-original" "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
if install_remote_config_tools >/dev/null 2>&1; then echo 'symlink destination accepted' >&2; exit 1; fi
[[ -L "$CLOUDFLARED_REMOTE_CONFIG_TOOL" ]]
cmp "$fixture/cloud-original" "$NATIVE_BIN/arbuzas-cloudflared-config"
rm "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
cp "$fixture/cloud-original" "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
rm "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
ln -s "$fixture/missing-cloud-target" "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
if install_remote_config_tools >/dev/null 2>&1; then echo 'dangling destination accepted' >&2; exit 1; fi
[[ -L "$CLOUDFLARED_REMOTE_CONFIG_TOOL" && ! -e "$CLOUDFLARED_REMOTE_CONFIG_TOOL" ]]
rm "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
cp "$fixture/cloud-original" "$CLOUDFLARED_REMOTE_CONFIG_TOOL"

printf '\n' >> "$fixture/source/go/cmd/arbuzas-qbittorrent-config/cache_path.go"
NON_ELF=1; export NON_ELF
before_public="$(sha256sum "$fixture/libexec/arbuzas-public-validate" | awk '{print $1}')"
if install_remote_config_tools >/dev/null 2>&1; then echo 'non-ELF publication accepted' >&2; exit 1; fi
[[ "$(sha256sum "$fixture/libexec/arbuzas-public-validate" | awk '{print $1}')" == "$before_public" ]]
unset NON_ELF
ln -s "$fixture/source/go/go.mod" "$fixture/source/go/cmd/arbuzas-deployment-validate/linked-source.go"
if install_remote_config_tools >/dev/null 2>&1; then echo 'Go source symlink accepted' >&2; exit 1; fi
rm "$fixture/source/go/cmd/arbuzas-deployment-validate/linked-source.go"
mv "$fixture/source/go/cmd" "$fixture/source/go/owned-cmd"
ln -s "$fixture/source/go/owned-cmd" "$fixture/source/go/cmd"
if install_remote_config_tools >/dev/null 2>&1; then echo 'Go command ancestor symlink accepted' >&2; exit 1; fi
rm "$fixture/source/go/cmd"
mv "$fixture/source/go/owned-cmd" "$fixture/source/go/cmd"
exit_before="$(trap -p EXIT)"
int_before="$(trap -p INT)"
term_before="$(trap -p TERM)"
printf 'package main\n' > "$fixture/source/go/cmd/arbuzas-qbittorrent-config/cancel_only.go"
archives_before="$(find /tmp -name 'arbuzas-config-source.*' -print 2>/dev/null | sort)"
stage_count="$(wc -l < "$STAGES")"
set -m
export CANCEL_HOLD=1
install_remote_config_tools &
cancel_pid=$!
for _ in $(seq 1 100); do
  [[ "$(wc -l < "$STAGES")" -gt "$stage_count" ]] && break
  sleep 0.05
done
[[ "$(wc -l < "$STAGES")" -gt "$stage_count" ]]
kill -TERM -- -"$cancel_pid"
set +e
wait "$cancel_pid"
cancel_status=$?
set -e
set +m
unset CANCEL_HOLD
[[ "$cancel_status" == 143 ]]
# The asynchronous function wrapper can exit before its nested EXIT cleanup.
# Bound that observation while retaining the same final cleanup assertions.
cancel_source="$(tail -n 1 "$STAGES")"
cancel_output="$(cat "$fixture/build-output")"
for _ in $(seq 1 100); do
  if [[ ! -e "$cancel_source" && ! -e "$cancel_output" && "$(find /tmp -name 'arbuzas-config-source.*' -print 2>/dev/null | sort)" == "$archives_before" ]]; then
    break
  fi
  sleep 0.05
done
[[ ! -e "$(tail -n 1 "$STAGES")" ]]
[[ ! -e "$cancel_output" ]]
[[ "$(find /tmp -name 'arbuzas-config-source.*' -print 2>/dev/null | sort)" == "$archives_before" ]]
cmp "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$NATIVE_BIN/arbuzas-qbittorrent-config"
[[ "$(trap -p EXIT)" == "$exit_before" && "$(trap -p INT)" == "$int_before" && "$(trap -p TERM)" == "$term_before" ]]
rm -f "$fixture/source/go/cmd/arbuzas-qbittorrent-config/cancel_only.go"

# Reproduce the old missing-program ordering: it stopped both containers first.
git -C "$repo" show "${CONFIG_DEPLOY_BASELINE:-dc6b96ff}:tools/example.invalid/deploy.sh" > "$fixture/old-deploy.sh"
load_function "$fixture/old-deploy.sh" prepare_remote_qbittorrent_runtime
: > "$COMMANDS"
prepare_remote_qbittorrent_runtime >/dev/null 2>&1 && exit 1
[[ "$(cat "$COMMANDS")" == *'stop --time 30 housekeeper-container'* && "$(cat "$COMMANDS")" == *'stop --time 30 qbit-container'* ]]
load_function "$script" prepare_remote_qbittorrent_runtime
saved_qbit="$fixture/saved-native"
mv "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$saved_qbit"
: > "$COMMANDS"
prepare_remote_qbittorrent_runtime >/dev/null 2>&1 && exit 1
[[ ! -s "$COMMANDS" ]]
printf '#!/bin/sh\nexit 78\n' > "$QBITTORRENT_REMOTE_CONFIG_TOOL"; chmod 0755 "$QBITTORRENT_REMOTE_CONFIG_TOOL"
printf 'raise SystemExit(78)\n' > "$REMOTE_CURRENT_LINK/infra/example.invalid/qbittorrent/reconcile-config.py"
prepare_remote_qbittorrent_runtime >/dev/null 2>&1 && exit 1
[[ ! -s "$COMMANDS" ]]
rm "$QBITTORRENT_REMOTE_CONFIG_TOOL" "$REMOTE_CURRENT_LINK/infra/example.invalid/qbittorrent/reconcile-config.py"
if [[ "$owner" == native ]]; then
  mv "$saved_qbit" "$QBITTORRENT_REMOTE_CONFIG_TOOL"
else
  rm "$CLOUDFLARED_REMOTE_CONFIG_TOOL"
  git -C "$repo" show "${CONFIG_DEPLOY_BASELINE:-dc6b96ff}:infra/example.invalid/qbittorrent/reconcile-config.py" > "$REMOTE_CURRENT_LINK/infra/example.invalid/qbittorrent/reconcile-config.py"
  for name in prepare_remote_qbittorrent_runtime render_remote_cloudflared_configs render_deploy_cloudflared_configs; do
    load_function "$fixture/old-deploy.sh" "$name"
  done
fi
# The current thin storage launcher must fail before any Docker stop. Historical
# full shell installers remain self-contained, even without the new artifact.
if [[ "$owner" == native ]]; then
  cp "$repo/infra/example.invalid/qbittorrent/install-storage.sh" "$REMOTE_CURRENT_LINK/infra/example.invalid/qbittorrent/install-storage.sh"
  mv "$QBITTORRENT_STORAGE_REMOTE_TOOL" "$fixture/saved-storage"
  for fault in missing directory symlink nonexecutable unusable; do
    case "$fault" in
      missing) : ;;
      directory) mkdir "$QBITTORRENT_STORAGE_REMOTE_TOOL" ;;
      symlink) ln -s "$fixture/saved-storage" "$QBITTORRENT_STORAGE_REMOTE_TOOL" ;;
      nonexecutable) cp "$fixture/saved-storage" "$QBITTORRENT_STORAGE_REMOTE_TOOL"; chmod 0644 "$QBITTORRENT_STORAGE_REMOTE_TOOL" ;;
      unusable) printf '#!/bin/sh\nexit 78\n' > "$QBITTORRENT_STORAGE_REMOTE_TOOL"; chmod 0755 "$QBITTORRENT_STORAGE_REMOTE_TOOL" ;;
    esac
    : > "$COMMANDS"
    if prepare_remote_qbittorrent_runtime >/dev/null 2>&1; then echo "accepted bad storage artifact: $fault" >&2; exit 1; fi
    [[ ! -s "$COMMANDS" ]]
    if [[ -d "$QBITTORRENT_STORAGE_REMOTE_TOOL" && ! -L "$QBITTORRENT_STORAGE_REMOTE_TOOL" ]]; then rmdir "$QBITTORRENT_STORAGE_REMOTE_TOOL"; else rm -f "$QBITTORRENT_STORAGE_REMOTE_TOOL"; fi
  done
fi
printf '#!/bin/sh\nprintf "storage %%s\\n" "$*" >> "$COMMANDS"\n' > "$REMOTE_CURRENT_LINK/infra/example.invalid/qbittorrent/install-storage.sh"
printf 'UNRELATED=preserved\nARBUZAS_JELLYFIN_PUID=9999\n' > "$REMOTE_CURRENT_LINK/release.env"
chmod 0600 "$REMOTE_CURRENT_LINK/release.env"
printf '[Extra]\nunmanaged=preserved\n' > "$QBITTORRENT_REMOTE_CONFIG_FILE"
prepare_remote_qbittorrent_runtime
if [[ "$owner" == native ]]; then mv "$fixture/saved-storage" "$QBITTORRENT_STORAGE_REMOTE_TOOL"; fi
python3 - "$fixture" <<'PY'
import os,stat,sys
from pathlib import Path
root=Path(sys.argv[1])
lines=(root/'releases/candidate/release.env').read_text().splitlines()
assert lines[0]=='UNRELATED=preserved'
uid,gid=(1001,1001) if os.getuid()==0 else (os.getuid(),os.getgid())
assert lines[1:]==[f'ARBUZAS_QBITTORRENT_PUID={uid}',f'ARBUZAS_QBITTORRENT_PGID={gid}',f'ARBUZAS_JELLYFIN_PUID={uid}',f'ARBUZAS_JELLYFIN_PGID={gid}']
assert stat.S_IMODE((root/'releases/candidate/release.env').stat().st_mode)==0o600
assert b'unmanaged=preserved' in (root/'qBittorrent.conf').read_bytes()
PY
# Exercise the actual selected deploy arm with real qbit preparation. Only
# unrelated external phases are doubled, so an ordering regression still stops
# the fixture's Docker slice before the injected failure.
if [[ "$owner" == native ]]; then
  git -C "$repo" show 44336f45:tools/example.invalid/deploy.sh > "$fixture/pre-ordering-deploy.sh"
  python3 - "$fixture/pre-ordering-deploy.sh" "$script" "$fixture" <<'PY'
from pathlib import Path
import sys
for source, name in zip(sys.argv[1:3], ('old', 'new')):
    text = Path(source).read_text()
    arm = text.split('  deploy)\n', 1)[1].split('  validate)\n', 1)[0]
    assert arm.rstrip().endswith(';;')
    Path(sys.argv[3], 'deploy-arm-' + name + '.sh').write_text('case deploy in\n  deploy)\n' + arm + '\nesac\n')
PY
  run_deploy_arm_fault() (
    trap - EXIT INT TERM
    local arm="$1" fault="$2"
    local source="$script"
    [[ "$arm" != old ]] || source="$fixture/pre-ordering-deploy.sh"
    load_function "$source" prepare_remote_qbittorrent_runtime
    TARGETED_MODE=1 VALIDATION_PROFILE=standard
    REQUESTED_SERVICES=(qbittorrent)
    COMPOSE_TARGET_SERVICES=(qbittorrent qbittorrent_housekeeper)
    requested_release_id=candidate previous_release_id=""
    LOCAL_RELEASES_ROOT="$fixture/releases"
    DEPLOY_ROLLBACK_DIR="" DEPLOY_ROLLBACK_KEEP=0
    : > "$COMMANDS"
    : > "$fixture/deploy-phases"
    printf '[Extra]\nunmanaged=preserved\n' > "$QBITTORRENT_REMOTE_CONFIG_FILE"
    require_cmd() { command -v "$1" >/dev/null; }
    enforce_release_source_policy() { :; }
    csv_join_services() { printf '%s' "$*"; }
    targeted_service_selected() {
      # The private-preflight control uses the real conditional branch of a
      # combined selection; ordinary qbit selection skips it.
      [[ "$fault" == preflight_private_configuration && "$1" == satiksme_bot ]]
    }
    tiny_vless_deployment_selected() { return 1; }
    fast_profile_requires_cloudflared_render() { return 1; }
    run_timed_phase() {
      local phase="$1" function_name="$2"; shift 2
      printf '%s\n' "$phase" >> "$fixture/deploy-phases"
      [[ "$phase" != "$fault" ]] || return 77
      if [[ "$phase" == prepare_qbittorrent ]]; then "$function_name" "$@"; fi
    }
    source "$fixture/deploy-arm-$arm.sh"
  )
  status=0
  run_deploy_arm_fault old build_images >/dev/null 2>&1 || status=$?
  [[ "$status" == 1 ]]
  [[ "$(cat "$COMMANDS")" == *'stop --time 30 housekeeper-container'* && "$(cat "$COMMANDS")" == *'stop --time 30 qbit-container'* ]]
  for fault in prepare_compose build_images load_images preflight_private_configuration; do
    status=0
    run_deploy_arm_fault new "$fault" >/dev/null 2>&1 || status=$?
    [[ "$status" == 1 ]]
    [[ ! -s "$COMMANDS" ]]
    ! grep -Fxq activate_services "$fixture/deploy-phases"
  done
  run_deploy_arm_fault new none >/dev/null 2>&1
  [[ "$(cat "$COMMANDS")" == *'stop --time 30 housekeeper-container'* && "$(cat "$COMMANDS")" == *'stop --time 30 qbit-container'* ]]
  python3 - "$fixture/deploy-phases" <<'PY'
from pathlib import Path
import sys
phases = Path(sys.argv[1]).read_text().splitlines()
assert phases.index('build_images') < phases.index('mirror_push') < phases.index('prepare_compose') < phases.index('load_images') < phases.index('prepare_qbittorrent') < phases.index('activate_services')
PY
  printf 'PASS: six actual deploy-arm journeys; frozen443 build failure leaves the stopped slice; current Compose/build/private-preflight failure has zero Docker effects; successful build precedes actual qbit stop and activation\n'
fi

printf 'invalid without section\n' > "$QBITTORRENT_REMOTE_CONFIG_FILE"
: > "$COMMANDS"
prepare_remote_qbittorrent_runtime >/dev/null 2>&1 && exit 1
[[ "$(cat "$COMMANDS")" == *'start qbit-container'* && "$(cat "$COMMANDS")" == *'start housekeeper-container'* ]]

# Deliver all three real renderer invocations with only the intended owner present.
mkdir "$fixture/credentials"
if [[ "$owner" == python ]]; then
  mkdir -p "$REMOTE_CURRENT_LINK/tools/example.invalid"
  git -C "$repo" show "${CONFIG_DEPLOY_BASELINE:-dc6b96ff}:tools/example.invalid/render_cloudflared_config.py" > "$REMOTE_CURRENT_LINK/tools/example.invalid/render_cloudflared_config.py"
fi
for service in train-bot satiksme-bot ticket-remote; do
  printf '{"TunnelID":"fixture-%s","AccountTag":"sanitized"}\n' "$service" > "$fixture/credentials/$service.json"
done
render_remote_cloudflared_configs
python3 - "$fixture" <<'PY'
from pathlib import Path
import sys
root=Path(sys.argv[1])/'releases/candidate/generated/cloudflared'
for name,hostname,upstream in [('train-bot','train.fixture','http://train_bot:10001'),('satiksme-bot','satiksme.fixture','http://satiksme_bot:10002'),('ticket-remote','ticket.fixture','http://ticket_remote:10003')]:
    expected=f'tunnel: fixture-{name}\ncredentials-file: /run/example.invalid/cloudflared/credentials.json\ningress:\n  - hostname: {hostname}\n    service: {upstream}\n  - service: http_status:404\n'
    assert (root/(name+'.yml')).read_text()==expected
PY
VALIDATION_PROFILE=fast COMPOSE_TARGET_SERVICES=(ticket_phone_bridge)
CLOUDFLARED_REMOTE_CONFIG_TOOL="$fixture/missing-renderer"
render_deploy_cloudflared_configs

# An unchanged mirror must not build binaries or restart any service.
prepare_remote_tiny_vless_config_rollback() { printf -v "$1" ''; }
cleanup_remote_tiny_vless_config_rollback() { :; }
harden_remote_release_env_permissions() { :; }
run_host_mirror_push() { : > "$1"; }
host_mirror_affected_services() { :; }
: > "$COMMANDS"
deploy_config_from_mirror
[[ ! -s "$COMMANDS" ]]

# Public action recognition is checked through the CLI, independent of case ordering.
mkdir "$fixture/bin"
printf '#!/bin/sh\nprintf "unexpected ssh\\n" >> "$COMMANDS"\nexit 97\n' > "$fixture/bin/ssh"
chmod 0755 "$fixture/bin/ssh"
for action in deploy validate rollback memory-report install-memory-report install-config-tools \
  validate-memory-report install-netdata validate-netdata install-thinkpad-fan \
  validate-thinkpad-fan mirror-pull mirror-audit mirror-push deploy-config; do
  status=0
  output="$(PATH="$fixture/bin:$PATH" bash "$script" "$action" --apply 2>&1)" || status=$?
  [[ "$status" == 2 && "$output" == '--apply is only supported for cleanup-docker' ]]
done
status=0
output="$(PATH="$fixture/bin:$PATH" bash "$script" cleanup-docker --services qbittorrent 2>&1)" || status=$?
[[ "$status" == 2 && "$output" == '--services is only supported for deploy, validate, and rollback' ]]
[[ ! -s "$COMMANDS" ]]
while IFS= read -r stage; do [[ ! -e "$stage" && ! -L "$stage" ]]; done < "$STAGES"
printf 'PASS: installer/atomic copy preservation; old premature stops reproduced; missing/unusable required program causes zero Docker effects; actual %s config owner with other owner absent; qbit apply/check/materializer/restart; all three renderer deliveries; unchanged deploy-config scope\n' "$owner"
