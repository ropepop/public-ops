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
if name=='python3': os.execv(%r,[%r,*sys.argv[1:]])
if '--version' in sys.argv or 'version' in sys.argv: print('fixture version')
''' % (sys.argv[2], sys.argv[2], sys.argv[2])
for name in ['git','python3','make','curl','jq','openssl','node','npm','cargo','rustc','rustup','cc','pkg-config','cmake','go','spacetime']:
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
[[ "$OPS_FUTURE_RUNTIME_SECRET" == disposable-future-runtime-marker && "$OPS_TICKET_SESSION_TOKEN" == disposable-session-marker ]] || exit 1
[[ "$HTTP_PROXY" == http://fixture.invalid:8123 && "$SSH_AUTH_SOCK" == "$FIXTURE_AGENT" && "$GIT_CONFIG_COUNT" == 0 ]] || exit 1
[[ "$failed" == 0 ]] || exit 1

echo 'Cloud environment checks passed: installed Brave reuse/fallback/overrides, native cache reuse/fallback, preservation, Mac behavior and runtime-input isolation at setup/build tools.'
