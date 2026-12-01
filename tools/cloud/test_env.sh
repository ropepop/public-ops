#!/usr/bin/env bash
set -euo pipefail
source_env="${1:-$(dirname "${BASH_SOURCE[0]}")/env.sh}"
fixture="$(mktemp -d "${TMPDIR:-/tmp}/ops-cloud-env.XXXXXX")"
fixture="$(cd "$fixture" && pwd)"
trap 'chmod -R u+rwX "$fixture"; rm -rf "$fixture"' EXIT
mkdir -p "$fixture/tmp"
export TMPDIR="$fixture/tmp"
unset GOCACHE GOMODCACHE npm_config_cache NPM_CONFIG_CACHE npm_config_logs_dir NPM_CONFIG_LOGS_DIR
export HOME="$fixture/home"
unset JAVA_HOME ANDROID_HOME ANDROID_SDK_ROOT ANDROID_NDK_HOME JAVA_TOOL_OPTIONS _JAVA_OPTIONS JDK_JAVA_OPTIONS SDKMAN_DISABLE_CACHE
unset ANDROID_USER_HOME ANDROID_PREFS_ROOT ANDROID_SDK_HOME TEST_TMPDIR XDG_CONFIG_HOME
mkdir -p "$fixture/tools/cloud" "$fixture/tools/example.invalid/go" "$fixture/writable"
cp "$source_env" "$fixture/tools/cloud/env.sh"
printf 'retained cache\n' > "$fixture/writable/retained"
uname() { printf '%s\n' Linux; }
source "$fixture/tools/cloud/env.sh"

export GRADLE_USER_HOME="$fixture/writable"
pixel_environment
[[ "$GRADLE_USER_HOME" == "$fixture/writable" ]] || exit 1
[[ "$ANDROID_USER_HOME" == "$HOME/.android" ]] || exit 1
[[ "$(< "$fixture/writable/retained")" == 'retained cache' ]] || exit 1
[[ ! -d "$fixture/.gradle" ]] || exit 1

# A path blocked by an existing file must use the workspace cache, even as root.
printf 'preserved blocker\n' > "$fixture/blocked"
export GRADLE_USER_HOME="$fixture/blocked/cache"
pixel_environment
[[ "$GRADLE_USER_HOME" == "$fixture/.gradle" ]] || { echo 'Blocked cache was not replaced with the writable workspace cache.' >&2; exit 1; }
[[ "$(< "$fixture/blocked")" == 'preserved blocker' ]] || exit 1

# Exercise the real recipe entry points. Both downstream tools must receive only
# ordinary build inputs. Everything they touch belongs to this fixture.
mkdir -p "$fixture/bin" "$fixture/tools/example.invalid" "$fixture/pixel/access"
for recipe in setup check; do
  cp "$(dirname "$source_env")/$recipe.sh" "$fixture/tools/cloud/"
done
printf '#!/bin/sh\necho Darwin\n' > "$fixture/bin/uname"
cat > "$fixture/bin/make" <<'WITNESS'
#!/usr/bin/env bash
set -eu
[[ -z "${OPS_FUTURE_RUNTIME_SECRET+x}${OPS_TICKET_SESSION_TOKEN+x}${ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN+x}" ]]
[[ "$ORDINARY_INPUT" == preserved ]]
printf '%s\n' "$*" >> "$WITNESS_LOG"
WITNESS
chmod +x "$fixture/bin/make" "$fixture/bin/uname"
for version_tool in node go spacetime; do
  cp "$fixture/bin/make" "$fixture/bin/$version_tool"
done
cp "$fixture/bin/make" "$fixture/tools/example.invalid/host-mirror.sh"
export WITNESS_LOG="$fixture/calls" ORDINARY_INPUT=preserved
export OPS_TICKET_SESSION_TOKEN=synthetic OPS_FUTURE_RUNTIME_SECRET=synthetic ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN=synthetic
for recipe in setup check; do
  PATH="$fixture/bin:$PATH" bash "$fixture/tools/cloud/$recipe.sh" housekeeper
done
grep -q '^permissions --profile example.invalid ' "$WITNESS_LOG"
grep -Fxq -- '-j2 -C workloads/qbittorrent-housekeeper check' "$WITNESS_LOG"
echo 'PASS: cache selection and scoped setup/check credential isolation'
