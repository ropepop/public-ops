#!/usr/bin/env bash
set -euo pipefail
source_env="${1:-$(dirname "${BASH_SOURCE[0]}")/env.sh}"
system="$(uname -s)"
fixture="$(mktemp -d "${TMPDIR:-/tmp}/ops-cloud-env.XXXXXX")"
fixture="$(cd "$fixture" && pwd)"
trap 'chmod -R u+rwX "$fixture"; rm -rf "$fixture"' EXIT
mkdir -p "$fixture/tools/cloud" "$fixture/writable" "$fixture/nested/wrapper/dists/gradle-fixture/hash"
cp "$source_env" "$fixture/tools/cloud/env.sh"
printf 'retained cache\n' > "$fixture/writable/retained"
printf 'retained distribution\n' > "$fixture/nested/wrapper/dists/gradle-fixture/hash/retained"
mkdir -p "$fixture/brave-bin" "$fixture/brave-home/.local/share/ops-cloud/brave"
ln -s "$(command -v dirname)" "$fixture/brave-bin/dirname"
printf '#!/bin/sh\nexit 0\n' > "$fixture/brave-bin/brave-browser"
cp "$fixture/brave-bin/brave-browser" "$fixture/brave-bin/explicit-brave"
cp "$fixture/brave-bin/brave-browser" "$fixture/brave-home/.local/share/ops-cloud/brave/brave"
chmod 0755 "$fixture/brave-bin/brave-browser" "$fixture/brave-bin/explicit-brave" "$fixture/brave-home/.local/share/ops-cloud/brave/brave"
(
  uname() { printf '%s\n' Linux; }
  export HOME="$fixture/brave-home" PATH="$fixture/brave-bin"
  unset TICKET_BRAVE_BIN
  source "$fixture/tools/cloud/env.sh"
  [[ "${TICKET_BRAVE_BIN:-}" == "$fixture/brave-bin/brave-browser" ]] || { echo 'Installed Brave was not selected before the portable fallback.' >&2; exit 1; }
  export TICKET_BRAVE_BIN="$fixture/brave-bin/explicit-brave"
  source "$fixture/tools/cloud/env.sh"
  [[ "$TICKET_BRAVE_BIN" == "$fixture/brave-bin/explicit-brave" ]] || exit 1
  unset TICKET_BRAVE_BIN
  uname() { printf '%s\n' Darwin; }
  source "$fixture/tools/cloud/env.sh"
  [[ -z "${TICKET_BRAVE_BIN:-}" ]] || exit 1
  uname() { printf '%s\n' Linux; }
  /bin/mv "$fixture/brave-bin/brave-browser" "$fixture/brave-browser"
  source "$fixture/tools/cloud/env.sh"
  [[ "${TICKET_BRAVE_BIN:-}" == "$HOME/.local/share/ops-cloud/brave/brave" ]] || exit 1
  /bin/rm "$HOME/.local/share/ops-cloud/brave/brave"
  unset TICKET_BRAVE_BIN
  source "$fixture/tools/cloud/env.sh"
  [[ -z "${TICKET_BRAVE_BIN:-}" ]] || exit 1
)
uname() { printf '%s\n' Linux; }
source "$fixture/tools/cloud/env.sh"

export GRADLE_USER_HOME="$fixture/writable"
pixel_environment
[[ "$GRADLE_USER_HOME" == "$fixture/writable" ]] || exit 1
[[ "$(cat "$fixture/writable/retained")" == 'retained cache' ]] || exit 1
[[ ! -d "$fixture/.gradle" ]] || exit 1

# A path blocked by an existing file must use the workspace cache, even as root.
printf 'preserved blocker\n' > "$fixture/blocked"
export GRADLE_USER_HOME="$fixture/blocked/cache"
pixel_environment
[[ "$GRADLE_USER_HOME" == "$fixture/.gradle" ]] || { echo 'Blocked cache was not replaced with the writable workspace cache.' >&2; exit 1; }
[[ "$(cat "$fixture/blocked")" == 'preserved blocker' ]] || exit 1
printf 'warm cache\n' > "$GRADLE_USER_HOME/retained"
pixel_environment
[[ "$(cat "$GRADLE_USER_HOME/retained")" == 'warm cache' ]] || exit 1

if [[ "$(id -u)" != 0 ]]; then
  # The cache root is writable while its existing distribution lock directory is not.
  chmod 0555 "$fixture/nested/wrapper/dists/gradle-fixture/hash"
  export GRADLE_USER_HOME="$fixture/nested"
  pixel_environment
  [[ "$GRADLE_USER_HOME" == "$fixture/.gradle" ]] || exit 1
  [[ "$(cat "$fixture/nested/wrapper/dists/gradle-fixture/hash/retained")" == 'retained distribution' ]] || exit 1
  chmod 0755 "$fixture/nested/wrapper/dists/gradle-fixture/hash"
fi

rm -rf "$fixture/.gradle"
printf 'workspace blocker\n' > "$fixture/.gradle"
export GRADLE_USER_HOME="$fixture/blocked/cache"
if pixel_environment > "$fixture/failure.log" 2>&1; then
  echo 'Unusable Gradle caches were incorrectly accepted.' >&2
  exit 1
fi
[[ "$(cat "$fixture/.gradle")" == 'workspace blocker' ]] || exit 1

if [[ "$system" == Darwin ]]; then
  uname() { printf '%s\n' Darwin; }
  export GRADLE_USER_HOME="$fixture/mac-cache"
  pixel_environment
  [[ "$GRADLE_USER_HOME" == "$fixture/mac-cache" && ! -e "$fixture/mac-cache" ]] || exit 1
fi

# Exercise the actual recipe entry points with disposable upstream tools. An
# unknown future runtime binding must stop at the owner, before npm/build tools.
mkdir -p "$fixture/bin" "$fixture/home" "$fixture/tools/example.invalid" \
  "$fixture/infra/example.invalid/netdata/web-client" "$fixture/workloads/ticket-remote/web-client"
for recipe in setup check; do cp "$(dirname "$source_env")/$recipe.sh" "$fixture/tools/cloud/$recipe.sh"; done
printf '#!/bin/bash\nexit 0\n' > "$fixture/tools/example.invalid/host-mirror.sh"
printf '#!/bin/bash\nprintf "Darwin\\n"\n' > "$fixture/bin/uname"
python_binary="$(command -v python3)"
"$python_binary" - "$fixture/bin" "$python_binary" <<'PY'
import pathlib, sys
directory = pathlib.Path(sys.argv[1])
program = '''#!%s
import json, os, pathlib, sys
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'Unknown runtime input reached an upstream tool'
assert 'OPS_TICKET_SESSION_TOKEN' not in os.environ, 'Browser token reached an upstream tool'
assert os.environ['HTTP_PROXY']=='http://fixture.invalid:8123', 'Proxy input changed'
assert os.environ['SSH_AUTH_SOCK']==os.environ['FIXTURE_AGENT'], 'Authentication input changed'
assert os.environ['GIT_CONFIG_COUNT']=='0' and os.environ['FIXTURE_ORDINARY_INPUT']=='retained', 'Ordinary input changed'
name=pathlib.Path(sys.argv[0]).name
with pathlib.Path(os.environ['FIXTURE_COMMAND_REPORT']).open('a') as report:
    report.write(json.dumps([name,*sys.argv[1:]])+'\\n')
if os.environ.get('FIXTURE_LINUX')=='1':
    if name in ('sudo','dpkg-query'): sys.exit(1)
    if name in ('apt-get','curl'): sys.exit('Unexpected package installation or download')
    if name=='id': print('1000'); sys.exit(0)
    if name=='python3' and sys.argv[1:]==['--version']: print('Python '+os.environ['FIXTURE_PYTHON_VERSION']); sys.exit(0)
    if name in ('tailscale','tailscaled'): print(os.environ['FIXTURE_TAILSCALE_VERSION']); sys.exit(0)
    if name=='spacetime': print('spacetime tool version '+os.environ['FIXTURE_SPACETIME_VERSION']+';'); sys.exit(0)
    if name=='wasm-opt': print('wasm-opt version '+os.environ['FIXTURE_BINARYEN_VERSION']); sys.exit(0)
    if name=='node': print('v'+os.environ['FIXTURE_NODE_VERSION']); sys.exit(0)
    if name=='rustup' and sys.argv[1:3]==['target','list']: print('wasm32-unknown-unknown'); sys.exit(0)
if name=='python3': os.execv(%r,[%r,*sys.argv[1:]])
if '--version' in sys.argv or 'version' in sys.argv: print('fixture version')
''' % (sys.argv[2], sys.argv[2], sys.argv[2])
for name in ['git','python3','make','curl','jq','openssl','node','npm','cargo','rustc','rustup','cc','ar','pkg-config','cmake','go','spacetime','wasm-opt','tailscale','tailscaled','id','sudo','dpkg-query','apt-get','xz']:
    tool=directory/name
    tool.write_text(program)
    tool.chmod(0o755)
PY
chmod 0755 "$fixture/bin/uname"
export OPS_FUTURE_RUNTIME_SECRET='disposable-future-runtime-marker' OPS_TICKET_SESSION_TOKEN='disposable-session-marker'
export HTTP_PROXY='http://fixture.invalid:8123' SSH_AUTH_SOCK="$fixture/agent" FIXTURE_AGENT="$fixture/agent"
export GIT_CONFIG_COUNT=0 FIXTURE_ORDINARY_INPUT=retained FIXTURE_COMMAND_REPORT="$fixture/commands.jsonl"
failed=0
for recipe in setup check; do
  : > "$FIXTURE_COMMAND_REPORT"
  profile=infra
  [[ "$recipe" != check ]] || profile=ticket-web
  if ! HOME="$fixture/home" PATH="$fixture/bin:$PATH" TICKET_BRAVE_BIN="$fixture/bin/git" \
    bash "$fixture/tools/cloud/$recipe.sh" "$profile" > "$fixture/$recipe.log" 2>&1; then
    printf 'Disposable %s runtime-input boundary failed.\n' "$recipe" >&2
    cat "$fixture/$recipe.log" >&2
    failed=1
    continue
  fi
  "$python_binary" - "$FIXTURE_COMMAND_REPORT" "$recipe" <<'PY'
import json, pathlib, sys
calls=[json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
if sys.argv[2]=='setup':
    assert any(call[0:2]==['npm','ci'] for call in calls) and any(call[0:2]==['cargo','fetch'] for call in calls), 'Setup did not reach dependency tools'
else:
    assert any(call[0]=='make' and 'web-client-build' in call for call in calls) and ['npm','test'] in calls, 'Checks did not reach build/test tools'
PY
done
# A no-sudo Linux host with cached tools must prepare only the selected workload.
printf '#!/bin/bash\ncase "$1" in -m) echo x86_64 ;; *) echo Linux ;; esac\n' > "$fixture/bin/uname"
export FIXTURE_PYTHON_VERSION="$CLOUD_PYTHON_VERSION" FIXTURE_TAILSCALE_VERSION="$CLOUD_TAILSCALE_VERSION" \
  FIXTURE_SPACETIME_VERSION="$CLOUD_SPACETIME_VERSION" FIXTURE_BINARYEN_VERSION="$CLOUD_BINARYEN_VERSION" \
  FIXTURE_NODE_VERSION="$CLOUD_NODE_VERSION"
mkdir -p "$fixture/home/example/share/ops-cloud/python-$CLOUD_PYTHON_VERSION/bin" \
  "$fixture/workloads/qbittorrent-housekeeper" "$fixture/workloads/operational-logging/spacetimedb" \
  "$fixture/workloads/operational-logging/reporter"
ln -s "$fixture/bin/python3" "$fixture/home/example/share/ops-cloud/python-$CLOUD_PYTHON_VERSION/bin/python3"
for profile in housekeeper automation infra logging ticket tuvuma; do
  rm -f "$fixture/bin/cmake"
  case "$profile" in infra|ticket|tuvuma) cp "$fixture/bin/cc" "$fixture/bin/cmake" ;; esac
  : > "$FIXTURE_COMMAND_REPORT"
  status=0
  HOME="$fixture/home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 \
    bash "$fixture/tools/cloud/setup.sh" "$profile" > "$fixture/linux-$profile.log" 2>&1 || status=$?
  if [[ "$profile" == ticket || "$profile" == tuvuma ]]; then
    [[ "$status" != 0 ]] && grep -Fq 'Missing Linux packages: ca-certificates libssl-dev.' "$fixture/linux-$profile.log" || {
      echo "Missing OpenSSL development files were not rejected for $profile." >&2; exit 1;
    }
  else
    if [[ "$status" != 0 ]]; then
      printf 'No-sudo Linux setup failed for %s.\n' "$profile" >&2
      cat "$fixture/linux-$profile.log" >&2
      exit 1
    fi
    "$python_binary" - "$FIXTURE_COMMAND_REPORT" "$profile" <<'PY'
import json, pathlib, sys
calls=[json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
profile=sys.argv[2]
assert not any(call[0] in ('apt-get','curl','sudo') for call in calls), 'Cached setup tried administrator access or downloads'
if profile=='automation':
    assert not any(call[0]=='rustup' or call[0:2]==['cargo','fetch'] for call in calls), 'Automation provisioned a native workload'
else:
    assert any(call[0:2]==['cargo','fetch'] for call in calls), 'Native dependencies were not prepared'
if profile in ('housekeeper','infra'):
    assert [call for call in calls if call[0]=='spacetime']==[['spacetime','--version']], 'A non-module profile provisioned Spacetime'
    assert not any(call[0:3]==['rustup','target','list'] for call in calls), 'A non-module profile provisioned WASM'
if profile=='logging':
    assert any(call[0:3]==['rustup','target','list'] for call in calls), 'Module prerequisite was omitted'
PY
  fi
done
[[ "$OPS_FUTURE_RUNTIME_SECRET" == disposable-future-runtime-marker && "$OPS_TICKET_SESSION_TOKEN" == disposable-session-marker ]] || exit 1
[[ "$HTTP_PROXY" == http://fixture.invalid:8123 && "$SSH_AUTH_SOCK" == "$FIXTURE_AGENT" && "$GIT_CONFIG_COUNT" == 0 ]] || exit 1
[[ "$failed" == 0 ]] || exit 1

echo 'Cloud environment checks passed: installed Brave reuse/fallback/overrides, native cache reuse/fallback, preservation, Mac behavior, no-sudo Linux profile prerequisites and runtime-input isolation at setup/build tools.'
