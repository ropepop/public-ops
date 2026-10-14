#!/usr/bin/env bash
# Actual frozen/current setup and rollback functions; all paths/adapters are owned.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
candidate="${1:-$repo/tools/example.invalid/deploy.sh}"
fixture="$(mktemp -d "${TMPDIR:-/tmp}/netdata-deploy-e2e.XXXXXX")"
fixture="$(cd "$fixture" && pwd -P)"
trap 'rm -rf -- "$fixture"' EXIT
export VALIDATOR="${VALIDATOR_NATIVE:-$repo/tools/example.invalid/go/bin/arbuzas-deployment-validate}"
export fixture NATIVE_BIN="$repo/tools/example.invalid/rust/target/release" EFFECTS="$fixture/effects"
: > "$EFFECTS"
load_function() {
  eval "$(awk -v start="$2() {" '$0 == start { copying=1; print; next } copying && /^[a-zA-Z_][a-zA-Z0-9_]*\(\) \{/ { exit } copying { print }' "$1")"
}
git -C "$repo" show af78e96f:tools/example.invalid/deploy.sh > "$fixture/frozen-deploy.sh"
git -C "$repo" show 01caa654:infra/example.invalid/netdata/native-dashboard/arbuzas_netdata_native_dashboard.py > "$fixture/frozen-owner.py"
mkdir -p "$fixture/bin" "$fixture/source/rust"
cp "$repo/tools/example.invalid/rust/Cargo.toml" "$repo/tools/example.invalid/rust/Cargo.lock" "$repo/tools/example.invalid/rust/Dockerfile" "$fixture/source/rust/"
cp -R "$repo/tools/example.invalid/rust/src" "$fixture/source/rust/"
mkdir -p "$fixture/source/go/cmd"
cp "$repo/tools/example.invalid/go/go.mod" "$repo/tools/example.invalid/go/go.sum" "$repo/tools/example.invalid/go/Makefile" "$fixture/source/go/"
cp -R "$repo/tools/example.invalid/go/cmd/." "$fixture/source/go/cmd/"
cp -R "$repo/tools/example.invalid/go/internal" "$fixture/source/go/"
SCRIPT_DIR="$fixture/source"
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$VALIDATOR"
require_cmd() { command -v "$1" >/dev/null; }
cargo() { :; }
build_deployment_validator() { :; }
make() {
  [[ "${@: -1}" == build-validator-linux ]] || return 95
  local source="" previous="" arg
  for arg in "$@"; do [[ "$previous" != -C ]] || source="$arg"; previous="$arg"; done
  mkdir -p "$source/bin"
  cp "$VALIDATOR" "$source/bin/arbuzas-deployment-validate"
}
for function in shell_quote config_tools_prepare_source build_local_native_tools stage_native_tools_to_remote; do load_function "$candidate" "$function"; done
ARBUZAS_HOST=fixture ARBUZAS_NETDATA_PORT=19999 NETDATA_KICKSTART_URL=forbidden
log() { printf '%s\n' "$*" >&2; }
remote_shell() { printf '%s\n' 'set -euo pipefail' "$1" | bash -s; }
remote_inline_shell() { remote_shell "$1"; }
upload_remote_file() { cp "$1" "$2"; }
remote_root_command() {
  local command="$1"
  command="${command//tar -C \/etc /tar -C '$fixture/etc-root' }"
  command="${command//\/var\/lib\/netdata\/cloud.d\/claim.conf/$fixture/claim.conf}"
  printf '%s\n' 'set -euo pipefail' "$command" | bash -s
}
install() {
  local -a args=()
  while (( $# )); do
    if [[ "$1" == -o || "$1" == -g ]]; then shift 2
    else args+=("$1"); shift; fi
  done
  command install "${args[@]}"
}
chown() { :; }
mv() { if [[ "$1" == -fT ]]; then shift; command mv -f "$@"; else command mv "$@"; fi; }
docker() {
  printf 'build %s\n' "$*" >> "$EFFECTS"
  [[ "${BUILD_FAIL:-0}" != 1 ]] || return 73
  local arg stage=""
  for arg in "$@"; do [[ "$arg" != *:/stage ]] || stage="${arg%:/stage}"; done
  [[ -f "$stage/rust/src/netdata_dashboard.rs" ]]
  cp "$NATIVE_BIN/arbuzas-netdata-dashboard" "$stage/native/"
}
local_docker() {
  [[ "$1 $2" != 'buildx version' ]] || return 0
  [[ "$1 $2" == 'buildx build' ]] || return 95
  printf 'active-build\n' >> "$EFFECTS"
  [[ "${BUILD_FAIL:-0}" != 1 ]] || return 73
  local arg destination="" programs=""
  for arg in "$@"; do
    case "$arg" in type=local,dest=*) destination="${arg#type=local,dest=}" ;; ARBUZAS_NATIVE_BINS=*) programs="${arg#ARBUZAS_NATIVE_BINS=}" ;; esac
  done
  for arg in $programs; do cp "$NATIVE_BIN/$arg" "$destination/$arg"; done
}
export -f install chown mv docker
cat > "$fixture/bin/tailscale" <<'SH'
#!/bin/sh
if [ "$*" = 'status --json' ]; then printf '{"Self":{"DNSName":"netdata.fixture."}}\n'
elif [ "$*" = 'serve status --json' ]; then cat "$fixture/routes.json"
elif [ "$*" = 'serve --yes --tcp 19999 off' ] || [ "$*" = 'serve --bg --yes --https 19999 http://127.0.0.1:19999' ]; then printf 'owned restore %s\n' "$*" >> "$EFFECTS"
else printf 'unexpected tailscale mutation: %s\n' "$*" >&2; exit 77; fi
SH
cat > "$fixture/bin/systemctl" <<'SH'
#!/bin/sh
printf 'systemctl %s\n' "$*" >> "$EFFECTS"
if [ "$*" = 'restart netdata' ] && [ "${RESTART_FAIL:-0}" = 1 ]; then exit 79; fi
exit 0
SH
for adapter in netdata curl; do printf '#!/bin/sh\nexit 0\n' > "$fixture/bin/$adapter"; done
printf '#!/bin/sh\nprintf "netdata-dashboard fixture-version\\n"\n' > "$fixture/bin/dpkg-query"
chmod 0755 "$fixture/bin/"*
export PATH="$fixture/bin:$PATH"
printf '{"TCP":{"19999":{"HTTPS":true},"10000":{"HTTPS":true}},"Web":{"netdata.fixture:19999":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:19999"}}},"netdata.fixture:10000":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:12053"}}}}}\n' > "$fixture/routes.json"
NETDATA_CONFIG_ROOT="$fixture/input"
NETDATA_DASHBOARD_WEB_ROOT="$NETDATA_CONFIG_ROOT/web/example.invalid"
NETDATA_NATIVE_DASHBOARD_ROOT="$NETDATA_CONFIG_ROOT/native-dashboard"
NETDATA_REMOTE_CONFIG_DIR="$fixture/etc-root/netdata"
NETDATA_REMOTE_CONFIG_FILE="$NETDATA_REMOTE_CONFIG_DIR/netdata.conf"
NETDATA_REMOTE_DOCKER_CONFIG_FILE="$NETDATA_REMOTE_CONFIG_DIR/go.d/docker.conf"
NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE="$NETDATA_REMOTE_CONFIG_DIR/go.d/sd/docker.conf"
NETDATA_REMOTE_SYSTEMD_CONFIG_FILE="$NETDATA_REMOTE_CONFIG_DIR/go.d/systemdunits.conf"
NETDATA_REMOTE_WEB_ROOT="$fixture/upstream"
NETDATA_REMOTE_DASHBOARD_DIR="$NETDATA_REMOTE_WEB_ROOT/example.invalid"
NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER="$fixture/libexec/arbuzas-netdata-native-dashboard.py"
NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE="$fixture/units/mobile.service"
NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN="$fixture/units/dropin/mobile.conf"
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$VALIDATOR"
mkdir -p "$NETDATA_CONFIG_ROOT/go.d/sd" "$NETDATA_NATIVE_DASHBOARD_ROOT" "$NETDATA_DASHBOARD_WEB_ROOT" "$fixture/libexec" "$fixture/units/dropin" "$fixture/etc-root" "$NETDATA_REMOTE_WEB_ROOT/v3"
cp "$fixture/frozen-owner.py" "$NETDATA_NATIVE_DASHBOARD_ROOT/arbuzas_netdata_native_dashboard.py"
cp "$repo/infra/example.invalid/netdata/native-dashboard/arbuzas-netdata-native-dashboard.service" "$NETDATA_NATIVE_DASHBOARD_ROOT/"
cp "$repo/infra/example.invalid/netdata/native-dashboard/netdata-native-dashboard.conf" "$NETDATA_NATIVE_DASHBOARD_ROOT/"
for config in netdata.conf go.d/docker.conf go.d/sd/docker.conf go.d/systemdunits.conf; do printf 'fixture owned config\n' > "$NETDATA_CONFIG_ROOT/$config"; done
printf '{"assets":["native-mobile.ABCDEF12.js","native-mobile.ABCDEF12.css"],"nativeMobile":{"script":"native-mobile.ABCDEF12.js","stylesheet":"native-mobile.ABCDEF12.css","viewport":"width=device-width, initial-scale=1, viewport-fit=cover"}}\n' > "$NETDATA_DASHBOARD_WEB_ROOT/build.json"
for asset in index.html native-mobile.ABCDEF12.js native-mobile.ABCDEF12.css; do printf 'built fixture asset\n' > "$NETDATA_DASHBOARD_WEB_ROOT/$asset"; done
for entry in index.html v3/agent.html v3/index.html v3/local-agent.html; do printf '<html><head><title>upstream</title></head><body>kept</body></html>' > "$NETDATA_REMOTE_WEB_ROOT/$entry"; done
cp -a "$NETDATA_DASHBOARD_WEB_ROOT" "$NETDATA_REMOTE_DASHBOARD_DIR"
reset_owner() {
  cp "$fixture/frozen-owner.py" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
  chmod 0755 "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
  "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER" apply --web-root "$NETDATA_REMOTE_WEB_ROOT" >/dev/null
}
reset_owner
load_function "$candidate" archive_tar
if command tar --version 2>/dev/null | head -n 1 | grep -q 'GNU tar'; then
  tar() {
    if [[ "$#" -eq 8 && "$1" == --no-xattrs && "$2" == --no-mac-metadata && "$3" == -cf && "$5" == netdata.conf && "$6" == go.d && "$7" == web/example.invalid && "$8" == native-dashboard ]]; then
      archive_tar -cf "$4" "$5" "$6" "$7" "$8"
      return
    fi
    command tar "$@"
  }
fi
for function in prepare_remote_netdata_rollback restore_remote_netdata_rollback; do load_function "$candidate" "$function"; done
for source in "$fixture/frozen-deploy.sh" "$candidate"; do
  load_function "$source" stage_netdata_config_to_remote
  load_function "$source" install_remote_netdata
  load_function "$source" stage_config_tools_to_remote
  baseline="$fixture/baseline"
  mkdir -p "$baseline"
  cp "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER" "$baseline/helper"
  cp -R "$NETDATA_REMOTE_WEB_ROOT" "$baseline/web"
  if [[ "$source" == "$candidate" ]]; then
    BUILD_FAIL=1; export BUILD_FAIL
    if stage_netdata_config_to_remote >/dev/null 2>&1; then echo 'failed native build accepted' >&2; exit 1; fi
    unset BUILD_FAIL
    cmp "$baseline/helper" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
    diff -r "$baseline/web" "$NETDATA_REMOTE_WEB_ROOT" >/dev/null
  fi
  stage="$(stage_netdata_config_to_remote)"
  cmp "$baseline/helper" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
  if [[ "$source" == "$candidate" ]]; then
    [[ ! -e "$stage/native-dashboard/arbuzas_netdata_native_dashboard.py" ]]
    cmp "$stage/native-dashboard/arbuzas-netdata-native-dashboard" "$NATIVE_BIN/arbuzas-netdata-dashboard"
    effects_before="$(cat "$EFFECTS")"
    for rejected_helper in "$fixture/missing-validator" "$repo/tools/example.invalid/go/bin/arbuzas-public-validate"; do
      DEPLOYMENT_VALIDATE_REMOTE_TOOL="$rejected_helper"
      if install_remote_netdata "$stage" >"$fixture/preflight.log" 2>&1; then echo 'missing or incompatible policy owner accepted' >&2; exit 1; fi
      grep -Fq 'run install-config-tools first' "$fixture/preflight.log"
      cmp "$baseline/helper" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
      diff -r "$baseline/web" "$NETDATA_REMOTE_WEB_ROOT" >/dev/null
      [[ "$(cat "$EFFECTS")" == "$effects_before" ]]
    done
    DEPLOYMENT_VALIDATE_REMOTE_TOOL="$VALIDATOR"
  fi
  backup="$fixture/rollback"
  prepare_remote_netdata_rollback "$backup"
  cmp "$backup/native-dashboard-patcher" "$baseline/helper"
  if [[ "$source" == "$candidate" ]]; then
    effects_before="$(cat "$EFFECTS")"
    DEPLOYMENT_VALIDATE_REMOTE_TOOL="$fixture/missing-validator"
    if restore_remote_netdata_rollback "$backup" >"$fixture/preflight.log" 2>&1; then echo 'rollback without policy owner accepted' >&2; exit 1; fi
    grep -Fq 'run install-config-tools first' "$fixture/preflight.log"
    cmp "$baseline/helper" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
    diff -r "$baseline/web" "$NETDATA_REMOTE_WEB_ROOT" >/dev/null
    [[ "$(cat "$EFFECTS")" == "$effects_before" ]]
    DEPLOYMENT_VALIDATE_REMOTE_TOOL="$VALIDATOR"
  fi
  exec 3< "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
  install_remote_netdata "$stage"
  cmp <(cat <&3) "$baseline/helper";exec 3<&-
  "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER" check --web-root "$NETDATA_REMOTE_WEB_ROOT" >/dev/null
  if [[ "$source" == "$candidate" ]]; then cmp "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER" "$NATIVE_BIN/arbuzas-netdata-dashboard"; fi
  restore_remote_netdata_rollback "$backup"
  cmp "$baseline/helper" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
  diff -r "$baseline/web" "$NETDATA_REMOTE_WEB_ROOT" >/dev/null
  stage="$(stage_netdata_config_to_remote)"
  prepare_remote_netdata_rollback "$backup"
  RESTART_FAIL=1;export RESTART_FAIL
  if install_remote_netdata "$stage" >/dev/null 2>&1; then echo 'late upstream restart failure accepted' >&2; exit 1; fi
  unset RESTART_FAIL
  restore_remote_netdata_rollback "$backup"
  cmp "$baseline/helper" "$NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER"
  diff -r "$baseline/web" "$NETDATA_REMOTE_WEB_ROOT" >/dev/null
  [[ -z "$(find "$fixture/libexec" -name '*.next.*' -print)" ]]
  rm -rf "$baseline" "$backup"
done
printf '%s\n' 'PASS: actual frozen/native setup; missing/incompatible policy owner and build failure have no effects; stage before snapshot preserves old owner; single-path atomic replacement; native check; explicit and late-failure rollback restore exact helper/HTML; unrelated route mutation refused'
