#!/usr/bin/env bash
set -euo pipefail
source_env="${1:-$(dirname "${BASH_SOURCE[0]}")/env.sh}"
system="$(uname -s)"
fixture="$(mktemp -d "${TMPDIR:-/tmp}/ops-cloud-env.XXXXXX")"
fixture="$(cd "$fixture" && pwd)"
trap 'chmod -R u+rwX "$fixture"; rm -rf "$fixture"' EXIT
mkdir -p "$fixture/tmp"
export TMPDIR="$fixture/tmp"
unset GOCACHE GOMODCACHE npm_config_cache NPM_CONFIG_CACHE npm_config_logs_dir NPM_CONFIG_LOGS_DIR
export HOME="$fixture/home"
unset JAVA_HOME ANDROID_HOME ANDROID_SDK_ROOT ANDROID_NDK_HOME JAVA_TOOL_OPTIONS _JAVA_OPTIONS JDK_JAVA_OPTIONS SDKMAN_DISABLE_CACHE
unset ANDROID_USER_HOME ANDROID_PREFS_ROOT ANDROID_SDK_HOME TEST_TMPDIR XDG_CONFIG_HOME
assert_no_install_temp() {
  ! compgen -G "$TMPDIR/ops-cloud-install.*" >/dev/null && ! compgen -G "$TMPDIR/ops-android-install.*" >/dev/null ||
    { echo "Setup left an install temporary: $1" >&2; exit 1; }
}
mkdir -p "$fixture/tools/cloud" "$fixture/tools/example.invalid/go" "$fixture/writable" "$fixture/nested/wrapper/dists/gradle-fixture/hash"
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
[[ "$ANDROID_USER_HOME" == "$HOME/.android" ]] || exit 1
[[ "$(< "$fixture/writable/retained")" == 'retained cache' ]] || exit 1
[[ ! -d "$fixture/.gradle" ]] || exit 1

# A path blocked by an existing file must use the workspace cache, even as root.
printf 'preserved blocker\n' > "$fixture/blocked"
export GRADLE_USER_HOME="$fixture/blocked/cache"
pixel_environment
[[ "$GRADLE_USER_HOME" == "$fixture/.gradle" ]] || { echo 'Blocked cache was not replaced with the writable workspace cache.' >&2; exit 1; }
[[ "$(< "$fixture/blocked")" == 'preserved blocker' ]] || exit 1
printf 'warm cache\n' > "$GRADLE_USER_HOME/retained"
pixel_environment
[[ "$(< "$GRADLE_USER_HOME/retained")" == 'warm cache' ]] || exit 1

if [[ "$(id -u)" != 0 ]]; then
  # The cache root is writable while its existing distribution lock directory is not.
  chmod 0555 "$fixture/nested/wrapper/dists/gradle-fixture/hash"
  export GRADLE_USER_HOME="$fixture/nested"
  pixel_environment
  [[ "$GRADLE_USER_HOME" == "$fixture/.gradle" ]] || exit 1
  [[ "$(< "$fixture/nested/wrapper/dists/gradle-fixture/hash/retained")" == 'retained distribution' ]] || exit 1
  chmod 0755 "$fixture/nested/wrapper/dists/gradle-fixture/hash"
fi

rm -rf "$fixture/.gradle"
printf 'workspace blocker\n' > "$fixture/.gradle"
export GRADLE_USER_HOME="$fixture/blocked/cache"
if pixel_environment > "$fixture/failure.log" 2>&1; then
  echo 'Unusable Gradle caches were incorrectly accepted.' >&2
  exit 1
fi
[[ "$(< "$fixture/.gradle")" == 'workspace blocker' ]] || exit 1

unset ANDROID_USER_HOME
if [[ "$system" == Darwin ]]; then
  uname() { printf '%s\n' Darwin; }
  export GRADLE_USER_HOME="$fixture/mac-cache"
  pixel_environment
  [[ "$GRADLE_USER_HOME" == "$fixture/mac-cache" && ! -e "$fixture/mac-cache" ]] || exit 1
  [[ -z "${ANDROID_USER_HOME+x}" ]] || exit 1
fi

# Exercise the actual recipe entry points with disposable upstream tools. An
# unknown future runtime binding must stop at the owner, before npm/build tools.
mkdir -p "$fixture/bin" "$fixture/home" "$fixture/tools/example.invalid" \
  "$fixture/infra/example.invalid/netdata/web-client" "$fixture/workloads/ticket-remote/web-client" "$fixture/workloads/ticket-remote/spacetime-sidecar" \
  "$fixture/workloads/ticket-remote/spacetimedb" "$fixture/workloads/shared-go"
for recipe in setup check; do cp "$(dirname "$source_env")/$recipe.sh" "$fixture/tools/cloud/$recipe.sh"; done
printf '#!/bin/bash\nexit 0\n' > "$fixture/tools/example.invalid/host-mirror.sh"
printf '#!/bin/bash\nprintf "Darwin\\n"\n' > "$fixture/bin/uname"
python_binary="$(command -v python3)"
"$python_binary" -S - "$fixture/bin" "$python_binary" <<'PY'
import pathlib, sys
directory = pathlib.Path(sys.argv[1])
program = '''#!%s -S
import json, os, sys
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'Unknown runtime input reached an upstream tool'
assert 'OPS_TICKET_SESSION_TOKEN' not in os.environ, 'Browser token reached an upstream tool'
assert 'ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN' not in os.environ, 'Service event token reached an upstream tool'
assert os.environ['HTTP_PROXY']=='http://fixture.invalid:8123', 'Proxy input changed'
assert os.environ['SSH_AUTH_SOCK']==os.environ['FIXTURE_AGENT'], 'Authentication input changed'
assert os.environ['GIT_CONFIG_COUNT']=='0' and os.environ['FIXTURE_ORDINARY_INPUT']=='retained', 'Ordinary input changed'
name=os.path.basename(sys.argv[0])
if name!='sdkmanager': assert 'SDKMAN_DISABLE_CACHE' not in os.environ, 'SDK cache setting reached an unrelated tool'
with open(os.environ['FIXTURE_COMMAND_REPORT'], 'a') as report:
    report.write(json.dumps([name,*sys.argv[1:]])+'\\n')
if name=='spacetime' and 'start' in sys.argv:
    import pathlib
    flags=('--jwt-pub-key-path','--jwt-priv-key-path')
    assert all(flag in sys.argv for flag in flags), 'Disposable database JWT key paths are missing'
    keys=[pathlib.Path(sys.argv[sys.argv.index(flag)+1]) for flag in flags]
    owner=pathlib.Path(sys.argv[sys.argv.index('--data-dir')+1]).parent
    assert keys[0]!=keys[1] and all(key.parent==owner for key in keys), 'Disposable database JWT keys escape their runtime owner'
    assert pathlib.Path(sys.argv[sys.argv.index('--config-path')+1]).parent==owner and owner.stat().st_mode & 0o777==0o700, 'Disposable database runtime owner is not private'
    print('Synthetic database startup exception pid='+str(os.getpid()),file=sys.stderr); sys.exit(17)
if name=='curl' and any(arg.startswith('http://127.0.0.1:') and arg.endswith('/v1/ping') for arg in sys.argv): sys.exit(1)
if name=='docker':
    if sys.argv[1:3]==['buildx','version']: print('github.com/docker/buildx fixture'); sys.exit(0)
    if sys.argv[1:]==['image','save','--help']: print('--platform'); sys.exit(0)
    if sys.argv[1:]==['info']: sys.exit(0)
    raise SystemExit('Unexpected Docker operation in setup fixture')
if os.environ.get('FIXTURE_LINUX')=='1':
    if name=='sudo':
        if os.environ.get('FIXTURE_ADMIN')!='1': sys.exit(1)
        if sys.argv[1:]==['-n','true']: sys.exit(0)
        os.execvp(sys.argv[2],sys.argv[2:])
    if name=='apt-get' and 'openssh-server' in sys.argv: sys.exit('Unsafe server package installation')
    if name=='apt-get': sys.exit(0 if os.environ.get('FIXTURE_ADMIN')=='1' else 'Unexpected package installation')
    if name=='id': print('1000'); sys.exit(0)
    if name=='getconf': print('glibc 2.38'); sys.exit(0)
    if name=='curl':
        if os.environ.get('FIXTURE_CURL_WITNESS'):
            import time
            open(os.environ['FIXTURE_CURL_WITNESS'], 'w').close()
            time.sleep(30)
        if sys.argv[1:]==['-fsSL','--output','/dev/null','--write-out','%%{url_effective}','https://github.com/brave/brave-browser/releases/latest']:
            print('https://github.com/brave/brave-browser/releases/tag/v1.2.3'); sys.exit(0)
        source=json.loads(os.environ.get('FIXTURE_DOWNLOADS','{}')).get(sys.argv[2])
        assert source is not None, 'Unexpected download'
        with open(source, 'rb') as package_file:
            payload=package_file.read()
        with open(sys.argv[4], 'wb') as download:
            download.write(payload+b'corrupt' if os.environ.get('FIXTURE_CORRUPT')=='1' else payload)
        sys.exit(0)
    if name=='dpkg-deb':
        import zipfile
        with zipfile.ZipFile(sys.argv[2]) as package:
            if sys.argv[1]=='-f':
                metadata=json.loads(package.read('package.json'))
                if os.environ.get('FIXTURE_WRONG_IDENTITY')==metadata['Package']: metadata['Version']='0-other'
                for field in sys.argv[3:]: print(field+': '+metadata[field])
            else:
                package.extractall(sys.argv[3])
                for member in package.namelist():
                    if member.startswith('usr/sbin/'): os.chmod(os.path.join(sys.argv[3], member), 0o755)
                if os.environ.get('FIXTURE_EXTRACT_FAIL')==json.loads(package.read('package.json'))['Package']: sys.exit(1)
        sys.exit(0)
    if name in ('java','javac'):
        version='21.0.12' if os.environ.get('FIXTURE_MISSING_JAVA')=='1' and os.path.realpath(__file__)==os.path.realpath(os.environ['FIXTURE_OLD_'+name.upper()]) else '17.0.18'
        print('javac '+version if name=='javac' else 'openjdk version "'+version+'"'); sys.exit(0)
    if name=='unzip':
        import pathlib, zipfile
        with zipfile.ZipFile(sys.argv[2]) as package:
            package.extractall(sys.argv[4])
            for member in package.namelist():
                if '/bin/' in member: pathlib.Path(sys.argv[4],member).chmod(0o755)
        sys.exit(0)
    if name=='sdkmanager':
        import pathlib, shutil
        sdk=pathlib.Path(next(arg.split('=',1)[1] for arg in sys.argv if arg.startswith('--sdk_root=')))
        if 'SDKMAN_DISABLE_CACHE' not in os.environ:
            cache=pathlib.Path(os.environ.get('ANDROID_USER_HOME',os.environ['HOME']+'/.android'))/'cache'
            try: cache.mkdir(parents=True,exist_ok=True)
            except OSError: pass
            (cache/'manifest').write_bytes(b'fixture SDK manifest')
        if '--licenses' in sys.argv: sys.stdin.read(); sys.exit(0)
        for package in sys.argv[1:]:
            if package.startswith('--'): continue
            directory=sdk.joinpath(*package.split(';')); directory.mkdir(parents=True,exist_ok=True)
            if package.startswith('ndk;'): (directory/'toolchains').mkdir()
            if package.startswith('platforms;'): (directory/'android.jar').touch()
            if package=='platform-tools': shutil.copy2(__file__,directory/'adb')
        sys.exit(0)
    if name=='gradlew':
        import pathlib
        preferences=pathlib.Path(os.environ.get('ANDROID_USER_HOME',os.environ['HOME']+'/.android'))
        preferences.mkdir(parents=True,exist_ok=True)
        (preferences/'gradle-preferences').write_bytes(b'fixture Gradle preferences')
    if name=='keytool':
        import pathlib
        store=pathlib.Path(sys.argv[sys.argv.index('-keystore')+1])
        if '-exportcert' in sys.argv:
            payload=store.read_bytes()
            if b'proxy=' not in payload: sys.exit(1)
            sys.stdout.buffer.write(payload.rsplit(b'proxy=',1)[1]); sys.exit(0)
        certificate=pathlib.Path(sys.argv[sys.argv.index('-file')+1]).read_bytes()
        store.write_bytes(store.read_bytes()+b'\\nproxy='+certificate); sys.exit(0)
    if name=='openssl' and sys.argv[1:2]==['x509']:
        import pathlib
        pathlib.Path(sys.argv[sys.argv.index('-out')+1]).write_bytes(pathlib.Path(sys.argv[sys.argv.index('-in')+1]).read_bytes()); sys.exit(0)
    if name=='python3' and sys.argv[1:]==['-m','pip','--version']: sys.exit(0)
    if name=='python3' and sys.argv[1:4]==['-m','pip','install']:
        assert os.path.realpath(__file__)!=os.path.realpath(os.environ.get('FIXTURE_READONLY_PYTHON','')), 'Package installation reached the prepared read-only environment'
        sys.exit(0)
    if name=='python3' and sys.argv[1:2]==['-c']:
        if sys.argv[2]=='import yaml, jsonschema': sys.exit(0)
        if 'platform.freedesktop_os_release' in sys.argv[2]: print(os.environ.get('FIXTURE_OS','ubuntu 24.04')); sys.exit(0)
        if 'importlib.metadata' in sys.argv[2]: sys.exit(int(os.path.realpath(__file__)==os.path.realpath(os.environ.get('FIXTURE_READONLY_PYTHON',''))))
        if 'sys._base_executable' in sys.argv[2]: print(os.environ['FIXTURE_BASE_PYTHON']); sys.exit(0)
    if name=='python3' and sys.argv[1:3]==['-m','venv']:
        import pathlib, shutil
        destination=pathlib.Path(sys.argv[3])/'bin/python3'
        destination.parent.mkdir(parents=True,exist_ok=True)
        shutil.copy2(__file__,destination); sys.exit(0)
    if name=='go':
        if os.environ.get('FIXTURE_MISSING_GO')=='1' and os.path.realpath(__file__)==os.path.realpath(os.environ['FIXTURE_OLD_GO']): sys.exit(2)
        if sys.argv[1:]==['env','GOHOSTOS','GOCACHE','GOMODCACHE']:
            print('linux'); print(os.environ.get('GOCACHE',os.environ['HOME']+'/.cache/go-build')); print(os.environ.get('GOMODCACHE',os.environ['HOME']+'/go/pkg/mod')); sys.exit(0)
        print('go version go'+os.environ['FIXTURE_GO_VERSION']+' linux/amd64'); sys.exit(0)
    if name=='python3' and sys.argv[1:]==['--version']: print('Python '+os.environ['FIXTURE_PYTHON_VERSION']); sys.exit(0)
    if name in ('tailscale','tailscaled'): print(os.environ['FIXTURE_TAILSCALE_VERSION']); sys.exit(0)
    if name in ('spacetime','spacetimedb-cli'):
        if os.environ.get('FIXTURE_MISSING_SPACETIME')=='1' and os.path.realpath(__file__)==os.path.realpath(os.environ['FIXTURE_OLD_SPACETIME']): sys.exit(2)
        assert sys.argv[1:]==['--version'], 'Unexpected Spacetime operation'
        print('spacetime tool version '+os.environ['FIXTURE_SPACETIME_VERSION']+';'); sys.exit(0)
    if name=='npm':
        import pathlib, tempfile
        cache=os.environ.get('npm_config_cache',os.environ.get('NPM_CONFIG_CACHE',os.environ['HOME']+'/.npm'))
        logs=os.environ.get('npm_config_logs_dir',os.environ.get('NPM_CONFIG_LOGS_DIR','null'))
        if sys.argv[1:]==['config','get','cache','logs-dir']:
            print('cache='+cache); print('logs-dir='+logs); sys.exit(0)
        for directory in (pathlib.Path(cache)/'_cacache/tmp',pathlib.Path(logs) if logs!='null' else pathlib.Path(cache)/'_logs'):
            directory.mkdir(parents=True,exist_ok=True)
            with tempfile.TemporaryFile(dir=directory): pass
        sys.exit(0)
    if name=='wasm-opt': print('wasm-opt version '+os.environ['FIXTURE_BINARYEN_VERSION']); sys.exit(0)
    if name=='node':
        if os.environ.get('FIXTURE_MISSING_NODE')=='1' and os.path.realpath(__file__)==os.path.realpath(os.environ['FIXTURE_OLD_NODE']): sys.exit(2)
        print('v'+os.environ['FIXTURE_NODE_VERSION']); sys.exit(0)
    if name=='rustup' and sys.argv[1:3]==['target','list']: print('wasm32-unknown-unknown'); sys.exit(0)
if name=='python3': os.execv(%r,[%r,*sys.argv[1:]])
if '--version' in sys.argv or 'version' in sys.argv: print('fixture version')
''' % (sys.argv[2], sys.argv[2], sys.argv[2])
for name in ['git','python3','make','curl','jq','openssl','node','npm','cargo','rustc','rustup','cmake','go','docker','spacetime','wasm-opt','tailscale','tailscaled','id','sudo','dpkg-deb','apt-get','xz','sshd','java','javac','keytool','sdkmanager','adb','unzip','bzip2','cpp','rg','nc','expect','getconf']:
    tool=directory/name
    tool.write_text(program)
    tool.chmod(0o755)
PY
chmod 0755 "$fixture/bin/uname"
ln -s "$(command -v sha256sum)" "$fixture/bin/sha256sum"
export OPS_FUTURE_RUNTIME_SECRET='disposable-future-runtime-marker' OPS_TICKET_SESSION_TOKEN='disposable-session-marker'
export ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN='disposable-service-event-marker'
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
  assert_no_install_temp "$recipe"
  "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" "$recipe" <<'PY'
import json, pathlib, sys
calls=[json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
if sys.argv[2]=='setup':
    assert any(call[0:2]==['npm','ci'] for call in calls) and any(call[0:3]==['go','mod','download'] for call in calls), 'Setup did not reach dependency tools'
else:
    assert any(call[0]=='make' and 'web-client-build' in call for call in calls) and ['npm','test'] in calls, 'Checks did not reach build/test tools'
PY
done
# A failed disposable database must report its cause before cleanup removes it.
tuvuma_status=0
HOME="$fixture/home" PATH="$fixture/bin:$PATH" \
  bash "$fixture/tools/cloud/check.sh" tuvuma > "$fixture/tuvuma-startup.log" 2>&1 || tuvuma_status=$?
[[ "$tuvuma_status" == 1 ]] || { echo 'Disposable database startup failure was accepted.' >&2; exit 1; }
! compgen -G "$TMPDIR/ops-tuvuma-check.*" >/dev/null || { echo 'Disposable database startup left temporary state.' >&2; exit 1; }
"$python_binary" -S - "$fixture/tuvuma-startup.log" <<'PY'
import os,pathlib,re,sys
output=pathlib.Path(sys.argv[1]).read_text()
failure=re.search(r'Synthetic database startup exception pid=(\d+)',output)
assert failure, 'Disposable database startup diagnostic or key isolation failed: '+output
try: os.kill(int(failure[1]),0)
except ProcessLookupError: pass
else: raise AssertionError('Disposable database process was left running')
PY
# Ordinary Makefiles must retain tools already selected by the cloud environment.
make_binary="$(command -v make)"
mkdir -p "$fixture/selected-tools" "$fixture/stale-home/.local/bin" "$fixture/stale-home/.local/share/ops-cloud/node/bin"
for tool in spacetime npm node; do
  printf '#!/bin/sh\nexit 97\n' > "$fixture/stale-home/.local/bin/$tool"
  printf '#!/bin/sh\nexit 0\n' > "$fixture/selected-tools/$tool"
done
printf '#!/bin/sh\nnode --version\n' > "$fixture/selected-tools/npm"
cp "$fixture/stale-home/.local/bin/node" "$fixture/stale-home/.local/share/ops-cloud/node/bin/node"
chmod 0755 "$fixture/stale-home/.local/bin/"* "$fixture/stale-home/.local/share/ops-cloud/node/bin/node" "$fixture/selected-tools/"*
for workload in ticket-remote tuvuma; do
  mkdir -p "$fixture/workloads/$workload/spacetimedb"
  cp "$(dirname "$source_env")/../../workloads/$workload/Makefile" "$fixture/workloads/$workload/Makefile"
  touch "$fixture/workloads/$workload/spacetimedb/"{package.json,package-lock.json,tsconfig.json}
  if ! HOME="$fixture/stale-home" PATH="$fixture/selected-tools:/usr/bin:/bin" \
    cloud_public_tool "$make_binary" -C "$fixture/workloads/$workload" spacetime-build > "$fixture/selected-$workload.log" 2>&1; then
    cat "$fixture/selected-$workload.log" >&2
    echo 'The ordinary Makefile replaced the selected public tools with obsolete HOME tools.' >&2
    exit 1
  fi
done
# A no-sudo Linux host with cached tools must prepare only the selected workload.
printf '#!/bin/bash\ncase "$1" in -m) echo x86_64 ;; *) echo Linux ;; esac\n' > "$fixture/bin/uname"
export FIXTURE_PYTHON_VERSION="$CLOUD_PYTHON_VERSION" FIXTURE_TAILSCALE_VERSION="$CLOUD_TAILSCALE_VERSION" \
  FIXTURE_SPACETIME_VERSION="$CLOUD_SPACETIME_VERSION" FIXTURE_BINARYEN_VERSION="$CLOUD_BINARYEN_VERSION" \
  FIXTURE_NODE_VERSION="$CLOUD_NODE_VERSION" FIXTURE_GO_VERSION="$CLOUD_GO_VERSION"
mkdir -p "$fixture/home/example/share/ops-cloud/python-$CLOUD_PYTHON_VERSION/bin" \
  "$fixture/workloads/qbittorrent-housekeeper" "$fixture/workloads/operational-logging/spacetimedb" \
  "$fixture/workloads/operational-logging/reporter" "$fixture/workloads/tuvuma/web-client" "$fixture/workloads/tuvuma/server" \
  "$fixture/workloads/tuvuma/spacetimedb" "$fixture/workloads/satiksme-bot/web-client" \
  "$fixture/workloads/satiksme-bot/spacetimedb" "$fixture/workloads/shared-go"
ln -s "$fixture/bin/python3" "$fixture/home/example/share/ops-cloud/python-$CLOUD_PYTHON_VERSION/bin/python3"
mkdir -p "$fixture/home/example/share/ops-cloud/brave"
ln -s "$fixture/bin/git" "$fixture/home/example/share/ops-cloud/brave/brave"
for profile in housekeeper automation infra logging ticket tuvuma satiksme; do
  rm -f "$fixture/bin/cmake"
  : > "$FIXTURE_COMMAND_REPORT"
  status=0
  HOME="$fixture/home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 \
    bash "$fixture/tools/cloud/setup.sh" "$profile" > "$fixture/linux-$profile.log" 2>&1 || status=$?
  if [[ "$status" != 0 ]]; then
    printf 'No-sudo Linux setup failed for %s.\n' "$profile" >&2
    cat "$fixture/linux-$profile.log" >&2
    exit 1
  fi
  assert_no_install_temp "linux-$profile"
  "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" "$profile" <<'PY'
import json, pathlib, sys
calls=[json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
profile=sys.argv[2]
assert not any(call[0]=='apt-get' for call in calls), 'No-sudo setup attempted package installation'
assert not any(call[0] in ('curl','sudo','dpkg-deb') for call in calls), 'Cached setup tried administrator access or downloads'
assert not any(call[0] in ('cargo','rustc','rustup','cmake') for call in calls), 'An active profile provisioned retired Rust/CMake prerequisites'
if profile in ('housekeeper','infra','logging','satiksme','tuvuma'):
    assert any(call[0]=='go' for call in calls), 'Required Go prerequisite was omitted'
if profile in ('housekeeper','infra'):
    assert [call for call in calls if call[0]=='spacetime']==[['spacetime','--version']], 'A non-module profile provisioned Spacetime'
    assert not any(call[0:3]==['rustup','target','list'] for call in calls), 'A non-module profile provisioned WASM'
if profile in ('logging','tuvuma','satiksme'):
    assert not any(call[0:3]==['rustup','target','list'] for call in calls), 'TypeScript profile provisioned WASM'
    assert any(call[0:2]==['npm','ci'] for call in calls), 'Locked TypeScript module dependencies were omitted'
if profile in ('ticket','satiksme'):
    assert any(call[0:2]==['npm','ci'] for call in calls), 'TypeScript dependencies were not prepared'
    assert not any(call[0] in ('cmake','wasm-opt') or call[0:3]==['rustup','target','list'] for call in calls), 'TypeScript workload provisioned retired compiler prerequisites'
PY
done
# A protected prepared-image tool directory must not prevent a native Go build.
# All installer destinations and inherited Go caches stay inside this fixture.
fallback_home="$fixture/fallback-home"
mkdir -p "$fallback_home/.local"
printf 'retained tool parent\n' > "$fallback_home/.local/share"
printf 'retained build cache parent\n' > "$fallback_home/.cache"
printf 'retained module cache parent\n' > "$fallback_home/go"
export FIXTURE_BASE_PYTHON="$fixture/bin/python3" FIXTURE_OLD_GO="$fixture/bin/go" FIXTURE_OLD_NODE="$fixture/bin/node" FIXTURE_OLD_SPACETIME="$fixture/bin/spacetime" \
  FIXTURE_OLD_JAVA="$fixture/bin/java" FIXTURE_OLD_JAVAC="$fixture/bin/javac"
fallback_downloads="$("$python_binary" -S - "$fixture" <<'PYGO'
import hashlib, io, json, pathlib, tarfile, sys, zipfile
root=pathlib.Path(sys.argv[1]); payload=(root/'bin/go').read_bytes()
archive=root/'go-fixture.tar.gz'
with tarfile.open(archive,'w:gz') as output:
    entry=tarfile.TarInfo('go/bin/go'); entry.mode=0o755; entry.size=len(payload)
    output.addfile(entry,io.BytesIO(payload))
recipe=root/'tools/cloud/setup.sh'; source=recipe.read_text()
source=source.replace('ffb5f8de10c62550dfddab66b36b57030721e0a44a3218e9e1181d7b59f121ca',hashlib.sha256(archive.read_bytes()).hexdigest())
recipe.write_text(source)
node=root/'node-fixture.tar.xz'
with tarfile.open(node,'w:xz') as output:
    for name in ('node','npm'):
        payload=(root/'bin'/name).read_bytes()
        entry=tarfile.TarInfo('node/bin/'+name); entry.mode=0o755; entry.size=len(payload)
        output.addfile(entry,io.BytesIO(payload))
checksums=root/'node-checksums'; checksums.write_text(hashlib.sha256(node.read_bytes()).hexdigest()+'  node-v26.12.1-linux-x64.tar.xz\n')
spacetime=root/'spacetime-fixture.tar.gz'; payload=(root/'bin/spacetime').read_bytes()
with tarfile.open(spacetime,'w:gz') as output:
    for name in ('spacetimedb-cli','spacetimedb-standalone'):
        entry=tarfile.TarInfo(name); entry.mode=0o755; entry.size=len(payload)
        output.addfile(entry,io.BytesIO(payload))
jdk=root/'jdk-fixture.tar.gz'
with tarfile.open(jdk,'w:gz') as output:
    for name in ('java','javac','keytool'):
        payload=(root/'bin'/name).read_bytes()
        entry=tarfile.TarInfo('jdk-17/bin/'+name); entry.mode=0o755; entry.size=len(payload)
        output.addfile(entry,io.BytesIO(payload))
android=root/'android-fixture.zip'
with zipfile.ZipFile(android,'w') as output:
    output.writestr('cmdline-tools/bin/sdkmanager',(root/'bin/sdkmanager').read_bytes())
brave=root/'brave-fixture.zip'
with zipfile.ZipFile(brave,'w') as output:
    entry=zipfile.ZipInfo('brave'); entry.external_attr=0o100755 << 16
    output.writestr(entry,(root/'bin/git').read_bytes())
    output.writestr('resources',b'fixture Brave resources')
broken_brave=root/'brave-extraction.zip'
broken_brave.write_bytes(brave.read_bytes().replace(b'fixture Brave resources',b'damaged Brave resources'))
invalid_brave=root/'brave-version.zip'
with zipfile.ZipFile(invalid_brave,'w') as output:
    output.writestr(entry,b'#!/bin/sh\nexit 17\n')
for package in (brave,broken_brave,invalid_brave):
    package.with_suffix('.sha256').write_text(hashlib.sha256(package.read_bytes()).hexdigest()+'  brave-browser-1.2.3-linux-amd64.zip\n')
brave_checksum=brave.with_suffix('.sha256')
source=recipe.read_text().replace('0c94cbb54325c40dcf026143eb621562017db5525727f2d9131a11250f72c450',hashlib.sha256(jdk.read_bytes()).hexdigest())
source=source.replace('4e4c464f145a7512b57d088ac6c278c03c9eea610886b35a5e0804e74eedf583',hashlib.sha256(android.read_bytes()).hexdigest())
# Simulated Linux must not accept the real Mac application.
source=source.replace('[[ "$system" != Linux ]] || provision_linux','require_brave() { [[ -x "${TICKET_BRAVE_BIN:-/usr/bin/brave-browser}" ]]; }\n[[ "$system" != Linux ]] || provision_linux')
recipe.write_text(source)
print(json.dumps({'https://go.dev/dl/go1.26.10.linux-amd64.tar.gz':str(archive),
 'https://nodejs.org/dist/v26.12.1/node-v26.12.1-linux-x64.tar.xz':str(node),
 'https://nodejs.org/dist/v26.12.1/SHASUMS256.txt':str(checksums),
 'https://github.com/clockworklabs/SpacetimeDB/releases/download/v2.6.0/spacetime-x86_64-unknown-linux-gnu.tar.gz':str(spacetime),
 'https://github.com/brave/brave-browser/releases/download/v1.2.3/brave-browser-1.2.3-linux-amd64.zip':str(brave),
 'https://github.com/brave/brave-browser/releases/download/v1.2.3/brave-browser-1.2.3-linux-amd64.zip.sha256':str(brave_checksum),
 'https://github.com/adoptium/temurin17-binaries/releases/download/jdk-17.0.18%2B8/OpenJDK17U-jdk_x64_linux_hotspot_17.0.18_8.tar.gz':str(jdk),
 'https://dl.google.com/android/repository/commandlinetools-linux-15859902_latest.zip':str(android)}))
PYGO
)"
: > "$FIXTURE_COMMAND_REPORT"
if ! HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_GO=1 FIXTURE_DOWNLOADS="$fallback_downloads" \
  bash "$fixture/tools/cloud/setup.sh" tuvuma > "$fixture/fallback-setup.log" 2>&1; then
  echo 'Native setup did not use the available workspace tool directory.' >&2
  cat "$fixture/fallback-setup.log" >&2
  exit 1
fi
HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_GO=1 \
  bash -euc 'source "$1"; [[ "$OPS_FUTURE_RUNTIME_SECRET" == disposable-future-runtime-marker ]];
    for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done; unset ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN;
    [[ "$(command -v go)" == "$2/.artifacts/ops-cloud/go/bin/go" ]] || { echo "Tuvuma setup omitted its required Go toolchain." >&2; exit 1; };
    [[ "$(go version)" == "go version go$CLOUD_GO_VERSION linux/amd64" ]];
    [[ "$GOCACHE" == "$2/.artifacts/ops-cloud/go-build" && "$GOMODCACHE" == "$2/.artifacts/ops-cloud/go-mod" ]];
    [[ "$CLOUD_PYTHON_ENV" == "$2/.artifacts/ops-cloud/python-$CLOUD_PYTHON_VERSION" ]]' \
  _ "$fixture/tools/cloud/env.sh" "$fixture"
"$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
calls=[json.loads(line) for line in open(sys.argv[1])]
downloads=[call[2] for call in calls if call[0]=='curl']
assert downloads==['https://go.dev/dl/go1.26.10.linux-amd64.tar.gz'], ('A prepared interpreter or unrelated tool was downloaded',downloads)
PY
[[ "$(< "$fallback_home/.local/share")" == 'retained tool parent' && "$(< "$fallback_home/.cache")" == 'retained build cache parent' && "$(< "$fallback_home/go")" == 'retained module cache parent' ]]
: > "$FIXTURE_COMMAND_REPORT"
HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_NODE=1 FIXTURE_DOWNLOADS="$fallback_downloads" \
  bash "$fixture/tools/cloud/setup.sh" infra > "$fixture/node-fallback.log" 2>&1
HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_NODE=1 \
  bash -euc 'source "$1"; [[ "$(command -v node)" == "$2/.artifacts/ops-cloud/node/bin/node" ]]' _ "$fixture/tools/cloud/env.sh" "$fixture"
"$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
downloads=[json.loads(line)[2] for line in open(sys.argv[1]) if json.loads(line)[0]=='curl']
assert downloads==['https://nodejs.org/dist/v26.12.1/node-v26.12.1-linux-x64.tar.xz','https://nodejs.org/dist/v26.12.1/SHASUMS256.txt'], downloads
PY
# Public module tooling cannot require a writable HOME install or npm cache.
rm -rf "$fallback_home/.npm"
printf 'retained npm cache parent\n' > "$fallback_home/.npm"
: > "$FIXTURE_COMMAND_REPORT"
if ! HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_SPACETIME=1 FIXTURE_DOWNLOADS="$fallback_downloads" \
  bash "$fixture/tools/cloud/setup.sh" logging > "$fixture/spacetime-fallback.log" 2>&1; then
  echo 'Module setup did not use the available workspace tool and npm directories.' >&2
  cat "$fixture/spacetime-fallback.log" >&2
  exit 1
fi
HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_SPACETIME=1 \
  bash -euc 'source "$1"; [[ "$OPS_FUTURE_RUNTIME_SECRET" == disposable-future-runtime-marker ]];
    [[ "$(command -v spacetime)" == "$2/.artifacts/ops-cloud/spacetime-$CLOUD_SPACETIME_VERSION/spacetime" ]];
    [[ "$(cloud_public_tool spacetime --version)" == "spacetime tool version $CLOUD_SPACETIME_VERSION;" ]];
    [[ "$npm_config_cache" == "$2/.artifacts/ops-cloud/npm" ]]
    cloud_public_tool npm ci' _ "$fixture/tools/cloud/env.sh" "$fixture"
for tool in spacetimedb-cli spacetimedb-standalone; do
  [[ -x "$fixture/.artifacts/ops-cloud/spacetime-$CLOUD_SPACETIME_VERSION/$tool" ]]
  cmp "$fixture/bin/spacetime" "$fixture/.artifacts/ops-cloud/spacetime-$CLOUD_SPACETIME_VERSION/$tool"
done
"$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
downloads=[json.loads(line)[2] for line in open(sys.argv[1]) if json.loads(line)[0]=='curl']
assert downloads==['https://github.com/clockworklabs/SpacetimeDB/releases/download/v2.6.0/spacetime-x86_64-unknown-linux-gnu.tar.gz'], downloads
PY
[[ "$(< "$fallback_home/.npm")" == 'retained npm cache parent' ]]
for failure in extraction version; do
  failed_downloads="${fallback_downloads//brave-fixture/brave-$failure}"
  status=0
  HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_DOWNLOADS="$failed_downloads" TICKET_BRAVE_BIN="$fixture/missing-brave" \
    bash "$fixture/tools/cloud/setup.sh" ticket > "$fixture/brave-$failure.log" 2>&1 || status=$?
  if [[ "$failure" == extraction ]]; then
    [[ "$status" == 1 ]]
    grep -Fq 'Bad CRC-32' "$fixture/brave-$failure.log"
  else
    [[ "$status" == 17 ]]
  fi
  [[ ! -e "$fixture/.artifacts/ops-cloud/brave/brave" ]] || { echo 'Failed Brave installation became discoverable.' >&2; exit 1; }
  ! compgen -G "$fixture/.artifacts/ops-cloud/brave.??????" >/dev/null || { echo 'Failed Brave installation left staging files.' >&2; exit 1; }
  assert_no_install_temp "brave-$failure"
done
: > "$FIXTURE_COMMAND_REPORT"
if ! HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_DOWNLOADS="$fallback_downloads" TICKET_BRAVE_BIN= \
  bash "$fixture/tools/cloud/setup.sh" ticket > "$fixture/brave-fallback.log" 2>&1; then
  echo 'Ticket setup did not use the available workspace Brave directory.' >&2
  cat "$fixture/brave-fallback.log" >&2
  exit 1
fi
assert_no_install_temp brave-fallback
cmp "$fixture/bin/git" "$fixture/.artifacts/ops-cloud/brave/brave"
chmod -R a-w "$fixture/.artifacts/ops-cloud/brave"
HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 TICKET_BRAVE_BIN= \
  bash -euc 'source "$1"; [[ "$TICKET_BRAVE_BIN" == "$2/.artifacts/ops-cloud/brave/brave" && -x "$TICKET_BRAVE_BIN" ]];
    export TICKET_BRAVE_BIN="$2/bin/git"; source "$1"; [[ "$TICKET_BRAVE_BIN" == "$2/bin/git" ]]' _ "$fixture/tools/cloud/env.sh" "$fixture"
chmod -R u+w "$fixture/.artifacts/ops-cloud/brave"
"$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
calls=[json.loads(line) for line in open(sys.argv[1])]
downloads=[next(arg for arg in call if arg.startswith('https://')) for call in calls if call[0]=='curl']
assert downloads==['https://github.com/brave/brave-browser/releases/latest',
 'https://github.com/brave/brave-browser/releases/download/v1.2.3/brave-browser-1.2.3-linux-amd64.zip',
 'https://github.com/brave/brave-browser/releases/download/v1.2.3/brave-browser-1.2.3-linux-amd64.zip.sha256'], downloads
assert any(call[:2]==['npm','ci'] for call in calls) and any(call[:3]==['go','mod','download'] for call in calls), 'Ticket setup did not finish ordinary dependency preparation'
PY
[[ "$(< "$fallback_home/.local/share")" == 'retained tool parent' ]]
for boundary in cache logs; do
  npm_cache="$fixture/npm-$boundary"
  mkdir -p "$npm_cache/_cacache"
  if [[ "$boundary" == cache ]]; then blocked_npm="$npm_cache/_cacache/tmp"; else blocked_npm="$npm_cache/_logs"; fi
  printf 'retained npm obstruction\n' > "$blocked_npm"
  HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 NPM_CONFIG_CACHE="$npm_cache" \
    bash -euc 'source "$1";
      if [[ "$3" == cache ]]; then [[ "$npm_config_cache" == "$2/.artifacts/ops-cloud/npm" ]];
      else [[ "$npm_config_cache" == "$2/npm-logs" && "$npm_config_logs_dir" == "$2/.artifacts/ops-cloud/npm/_logs" ]]; fi
      cloud_public_tool npm ci' _ "$fixture/tools/cloud/env.sh" "$fixture" "$boundary"
  [[ "$(< "$blocked_npm")" == 'retained npm obstruction' ]]
done
mkdir -p "$fixture/pixel/tools/go" "$fixture/pixel/android"
cp "$fixture/bin/make" "$fixture/pixel/android/gradlew"
# Keep nc and expect genuinely absent, including the host's system copies.
mkdir -p "$fixture/apk-bin"
for tool in "$fixture/bin/"*; do
  case "${tool##*/}" in nc|expect) continue ;; esac
  ln -s "$tool" "$fixture/apk-bin/${tool##*/}"
done
for tool in bash cat chmod cmp cp dirname grep head ln mkdir mktemp mv ps rm scp sort ssh ssh-agent tar; do
  ln -s "$(command -v "$tool")" "$fixture/apk-bin/$tool"
done
: > "$FIXTURE_COMMAND_REPORT"
chmod 0555 "$fallback_home"
if ! HOME="$fallback_home" PATH="$fixture/apk-bin" FIXTURE_LINUX=1 FIXTURE_MISSING_JAVA=1 FIXTURE_DOWNLOADS="$fallback_downloads" \
  ANDROID_HOME= ANDROID_SDK_ROOT= JAVA_HOME= bash "$fixture/tools/cloud/setup.sh" pixel-android > "$fixture/android-fallback.log" 2>&1; then
  echo 'Android setup did not use the available workspace JDK and SDK directories.' >&2
  cat "$fixture/android-fallback.log" >&2
  exit 1
fi
[[ ! -e "$fallback_home/.android" ]] || { echo 'Android setup wrote to the protected user directory.' >&2; exit 1; }
[[ -f "$fixture/.artifacts/ops-cloud/android-user/cache/manifest" && -f "$fixture/.artifacts/ops-cloud/android-user/gradle-preferences" ]] || exit 1
mkdir -p "$fixture/inherited-android/.android"
printf 'retained Android preferences\n' > "$fixture/inherited-android/retained"
HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_JAVA=1 ANDROID_HOME= ANDROID_SDK_ROOT= JAVA_HOME= \
  bash -euc 'source "$1"; pixel_environment;
    [[ "$JAVA_HOME" == "$2/.artifacts/ops-cloud/jdk" && "$ANDROID_HOME" == "$2/.artifacts/ops-cloud/android-sdk" ]];
    [[ "$ANDROID_USER_HOME" == "$2/.artifacts/ops-cloud/android-user" && "$(cloud_public_tool javac -version)" == "javac 17.0.18" ]];
    for selector in ANDROID_USER_HOME ANDROID_PREFS_ROOT ANDROID_SDK_HOME TEST_TMPDIR XDG_CONFIG_HOME; do
      (
        unset ANDROID_USER_HOME
        export "$selector=$2/inherited-android"
        pixel_environment
        [[ "${!selector}" == "$2/inherited-android" ]]
        [[ "$selector" == ANDROID_USER_HOME || -z "${ANDROID_USER_HOME+x}" ]]
      )
    done
    for setting in JAVA_TOOL_OPTIONS:ANDROID_USER_HOME _JAVA_OPTIONS:ANDROID_PREFS_ROOT JDK_JAVA_OPTIONS:ANDROID_SDK_HOME JDK_JAVA_OPTIONS:user.home; do
      (
        unset ANDROID_USER_HOME
        variable="${setting%%:*}"
        value="-D${setting#*:}=\"$2/inherited Android\" -Dfixture.keep=yes"
        export "$variable=$value"
        pixel_environment
        [[ "${!variable}" == "$value" && -z "${ANDROID_USER_HOME+x}" ]]
      )
    done
    export ANDROID_USER_HOME="$2/inherited-android" ANDROID_PREFS_ROOT="$2/conflicting-android"
    pixel_environment
    [[ "$ANDROID_USER_HOME" == "$2/inherited-android" && "$ANDROID_PREFS_ROOT" == "$2/conflicting-android" ]]' \
    _ "$fixture/tools/cloud/env.sh" "$fixture"
chmod 0755 "$fallback_home"
[[ "$(< "$fixture/inherited-android/retained")" == 'retained Android preferences' && ! -e "$fixture/.artifacts/ops-cloud/android-user/retained" ]] || exit 1
if [[ "$(id -u)" != 0 ]]; then
  mkdir -p "$fixture/readonly-android/.android"
  printf 'retained Android state\n' > "$fixture/readonly-android/.android/retained"
  chmod 0555 "$fixture/readonly-android/.android"
  if HOME="$fixture/readonly-android" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 \
    bash -euc 'source "$1"; pixel_environment' _ "$fixture/tools/cloud/env.sh" > "$fixture/android-preservation.log" 2>&1; then
    echo 'Existing read-only Android state was silently replaced.' >&2
    exit 1
  fi
  [[ "$(< "$fixture/readonly-android/.android/retained")" == 'retained Android state' ]] || exit 1
  chmod 0755 "$fixture/readonly-android/.android"
fi
"$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
calls=[json.loads(line) for line in open(sys.argv[1])]
downloads=[call[2] for call in calls if call[0]=='curl']
assert len(downloads)==2 and any('OpenJDK17U' in url for url in downloads) and any('commandlinetools-linux' in url for url in downloads), downloads
assert any(call[0]=='sdkmanager' and 'platforms;android-35' in call for call in calls), 'Required SDK packages were omitted'
assert not any(arg.startswith('ndk;') for call in calls for arg in call), 'Ordinary Android setup installed the access-only NDK'
assert ['make','-C','pixel/tools/go','build'] in calls and any(call[0]=='gradlew' for call in calls), 'APK setup did not reach its Go and Gradle owners'
assert not any(call[0] in ('nc','expect','getconf','apt-get') for call in calls), 'APK setup required unused transport tools'
PY
: > "$FIXTURE_COMMAND_REPORT"
if HOME="$fallback_home" PATH="$fixture/apk-bin" FIXTURE_LINUX=1 \
  bash "$fixture/tools/cloud/setup.sh" pixel-runtime > "$fixture/transport-required.log" 2>&1; then
  echo 'Phone runtime setup accepted missing transport tools.' >&2
  exit 1
fi
grep -Fq "$fallback_home/.local/share" "$fixture/transport-required.log"
"$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
calls=[json.loads(line) for line in open(sys.argv[1])]
assert not any(call[0] in ('curl','make','gradlew') for call in calls), 'Phone runtime setup continued after its required tools failed'
PY
mkdir -p "$fixture/stale-home/.local/share/ops-cloud/jdk/bin"
cp "$fixture/bin/java" "$fixture/stale-home/.local/share/ops-cloud/jdk/bin/java"
cp "$fixture/bin/javac" "$fixture/stale-home/.local/share/ops-cloud/jdk/bin/javac"
HOME="$fixture/stale-home" PATH="$fixture/stale-home/.local/share/ops-cloud/jdk/bin:$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_JAVA=1 \
  FIXTURE_OLD_JAVA="$fixture/stale-home/.local/share/ops-cloud/jdk/bin/java" FIXTURE_OLD_JAVAC="$fixture/stale-home/.local/share/ops-cloud/jdk/bin/javac" \
  ANDROID_HOME= ANDROID_SDK_ROOT= JAVA_HOME= bash -euc 'source "$1"; pixel_environment;
    [[ "$JAVA_HOME" == "$2/.artifacts/ops-cloud/jdk" && "$(cloud_public_tool javac -version)" == "javac 17.0.18" ]]' _ "$fixture/tools/cloud/env.sh" "$fixture"
caller_sdk="$fixture/caller-sdk"
mkdir -p "$caller_sdk/platforms/android-$CLOUD_ANDROID_PLATFORM"
printf 'retained partial SDK\n' > "$caller_sdk/retained"
for profile in pixel-android pixel-access; do
  : > "$FIXTURE_COMMAND_REPORT"
  HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_DOWNLOADS="$fallback_downloads" \
    ANDROID_HOME="$caller_sdk" ANDROID_SDK_ROOT= JAVA_HOME= bash "$fixture/tools/cloud/setup.sh" "$profile" > "$fixture/caller-$profile.log" 2>&1
  [[ "$(< "$caller_sdk/retained")" == 'retained partial SDK' ]]
  "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" "$profile" "$caller_sdk" <<'PY'
import json,sys
calls=[json.loads(line) for line in open(sys.argv[1])]
assert all('--sdk_root='+sys.argv[3] in call for call in calls if call[0]=='sdkmanager'), 'The writable caller SDK was replaced'
assert any(arg.startswith('ndk;') for call in calls for arg in call)==(sys.argv[2]=='pixel-access'), 'NDK provisioning escaped its access-only profile'
assert not any(call[0]=='curl' and 'OpenJDK17U' in call[2] for call in calls), 'A prepared Java compiler was downloaded again'
PY
done
if [[ "$(id -u)" != 0 ]]; then
  # A prepared read-only interpreter is reusable; missing packages need a new venv.
  readonly_home="$fixture/readonly-home"
  readonly_tools="$readonly_home/.local/share/ops-cloud"
  mkdir -p "$readonly_tools/python-$CLOUD_PYTHON_VERSION/bin" "$readonly_tools/go/bin" "$readonly_tools/node/bin" "$readonly_tools/spacetime-$CLOUD_SPACETIME_VERSION"
  for tool in python3 go node; do
    case "$tool" in python3) destination="python-$CLOUD_PYTHON_VERSION" ;; *) destination="$tool" ;; esac
    cp "$fixture/bin/$tool" "$readonly_tools/$destination/bin/$tool"
  done
  cp "$fixture/bin/spacetime" "$readonly_tools/spacetime-$CLOUD_SPACETIME_VERSION/spacetimedb-cli"
  cp "$fixture/bin/spacetime" "$readonly_tools/spacetime-$CLOUD_SPACETIME_VERSION/spacetimedb-standalone"
  ln -s spacetimedb-cli "$readonly_tools/spacetime-$CLOUD_SPACETIME_VERSION/spacetime"
  chmod -R a-w "$readonly_tools"
  rm -rf "$fixture/.artifacts/ops-cloud/python-$CLOUD_PYTHON_VERSION"
  : > "$FIXTURE_COMMAND_REPORT"
  HOME="$readonly_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_SPACETIME=1 \
    GOCACHE="$fixture/working-build" GOMODCACHE="$fixture/working-mod" NPM_CONFIG_CACHE="$fixture/working-npm" NPM_CONFIG_LOGS_DIR="$fixture/working-npm-logs" \
    bash "$fixture/tools/cloud/setup.sh" logging > "$fixture/prepared-reuse.log" 2>&1
  HOME="$readonly_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_SPACETIME=1 \
    GOCACHE="$fixture/working-build" GOMODCACHE="$fixture/working-mod" NPM_CONFIG_CACHE="$fixture/working-npm" NPM_CONFIG_LOGS_DIR="$fixture/working-npm-logs" \
    bash -euc 'source "$1"; [[ "$(command -v go)" == "$3/go/bin/go" && "$(command -v node)" == "$3/node/bin/node" ]];
      [[ "$(command -v spacetime)" == "$3/spacetime-$CLOUD_SPACETIME_VERSION/spacetime" ]];
      [[ "$CLOUD_PYTHON_ENV" == "$3/python-$CLOUD_PYTHON_VERSION" && "$GOCACHE" == "$2/working-build" && "$GOMODCACHE" == "$2/working-mod" ]];
      [[ "$npm_config_cache" == "$2/working-npm" && "$NPM_CONFIG_LOGS_DIR" == "$2/working-npm-logs" ]]' \
    _ "$fixture/tools/cloud/env.sh" "$fixture" "$readonly_tools"
  "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
assert not any(json.loads(line)[0]=='curl' for line in open(sys.argv[1])), 'Valid prepared tools were downloaded again'
PY
  : > "$FIXTURE_COMMAND_REPORT"
  HOME="$readonly_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_READONLY_PYTHON="$readonly_tools/python-$CLOUD_PYTHON_VERSION/bin/python3" \
    bash "$fixture/tools/cloud/setup.sh" infra > "$fixture/python-overlay.log" 2>&1
  "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
calls=[json.loads(line) for line in open(sys.argv[1])]
assert not any(call[0]=='curl' for call in calls), 'Missing Python packages redownloaded the interpreter'
assert any(call[:4]==['python3','-m','pip','install'] and any(arg.startswith('requests==') for arg in call) for call in calls), 'Missing Python package was not installed'
PY
  for tool in python3 go node; do
    case "$tool" in python3) destination="python-$CLOUD_PYTHON_VERSION" ;; *) destination="$tool" ;; esac
    cmp "$fixture/bin/$tool" "$readonly_tools/$destination/bin/$tool"
    [[ ! -w "$readonly_tools/$destination/bin/$tool" ]]
  done
fi
rm -rf "$fixture/.artifacts/ops-cloud"
printf 'retained workspace blocker\n' > "$fixture/.artifacts/ops-cloud"
: > "$FIXTURE_COMMAND_REPORT"
if HOME="$fallback_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_MISSING_GO=1 FIXTURE_DOWNLOADS="$fallback_downloads" \
  bash "$fixture/tools/cloud/setup.sh" housekeeper > "$fixture/fallback-denied.log" 2>&1; then
  echo 'Native setup accepted two unavailable installation directories.' >&2; exit 1
fi
"$python_binary" -S - "$FIXTURE_COMMAND_REPORT" <<'PY'
import json,sys
assert not any(json.loads(line)[0]=='curl' for line in open(sys.argv[1])), 'Unavailable storage reached a download'
PY
[[ "$(< "$fixture/.artifacts/ops-cloud")" == 'retained workspace blocker' ]]
rm -f "$fixture/.artifacts/ops-cloud"
cp "$(dirname "$source_env")/setup.sh" "$fixture/tools/cloud/setup.sh"
unset FIXTURE_BASE_PYTHON FIXTURE_OLD_GO FIXTURE_OLD_NODE FIXTURE_OLD_SPACETIME
# Without a usable sshd, setup extracts the pinned official server privately;
# the apt double rejects installing the server package and its maintainer scripts.
cp "$fixture/bin/git" "$fixture/bin/cmake"
rm -f "$fixture/bin/sshd"
sshd_root="$fixture/home/example/share/ops-cloud/openssh-server-9.6p1-3ubuntu13.19"
sshd_launcher="$fixture/home/example/bin/sshd"
export FIXTURE_DOWNLOADS
FIXTURE_DOWNLOADS=$("$python_binary" -S - "$fixture" "$fixture/tools/cloud/setup.sh" <<'PYSSHD'
import hashlib, json, pathlib, sys, zipfile
fixture, recipe = map(pathlib.Path, sys.argv[1:3])
base = 'https://archive.ubuntu.com/ubuntu/pool/main/'
packages = {
    'o/openssh/openssh-server_9.6p1-3ubuntu13.19_amd64.deb': ('openssh-server', '1:9.6p1-3ubuntu13.19',
        'dae4c1ee35cc57555f4e594805845c280350e2d40f0fecf84c6e8bb245848581', 'usr/sbin/sshd',
        '#!/bin/sh\ncase "$0" in /*) ;; *) exit 8 ;; esac\n[ -f "${LD_LIBRARY_PATH%%:*}/libwrap.so.0" ] || exit 7\n'
        '[ -z "$FIXTURE_SSHD_FAIL" ] || exit 9\n[ "$1" = -V ] || exit 1\necho "fixture sshd $0" >&2\n'),
    't/tcp-wrappers/libwrap0_7.6.q-33_amd64.deb': ('libwrap0', '7.6.q-33',
        '36118b862539868408ee056411d6e470068d14c46e5296b29bfb744770f5d2ce', 'usr/lib/x86_64-linux-gnu/libwrap.so.0', 'disposable library'),
}
downloads, text = {}, recipe.read_text()
for path, (name, version, pin, member, content) in packages.items():
    package = fixture / (name + '.zip')
    with zipfile.ZipFile(package, 'w') as archive:
        archive.writestr('package.json', json.dumps({'Package': name, 'Version': version, 'Architecture': 'amd64'}))
        archive.writestr(member, content)
    # Substitute only the fixture's public package pin; SHA verification stays real.
    assert text.count(pin) == 1
    text = text.replace(pin, hashlib.sha256(package.read_bytes()).hexdigest())
    downloads[base + path] = str(package)
recipe.write_text(text)
print(json.dumps(downloads))
PYSSHD
)
# Signals during a download inside the install temporary leave no temporary behind.
for signal in TERM INT; do
  rm -f "$fixture/curl-blocked"
  signal_status=0
  HOME="$fixture/home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_CURL_WITNESS="$fixture/curl-blocked" \
    "$python_binary" -S - "$fixture/tools/cloud/setup.sh" "$fixture/curl-blocked" "$signal" > "$fixture/signal-$signal.log" 2>&1 <<'PY' || signal_status=$?
import os, signal, subprocess, sys, time
setup, witness, name = sys.argv[1:4]
child = subprocess.Popen(['bash', setup, 'infra'], start_new_session=True,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
try:
    deadline = time.monotonic() + 20
    while not os.path.exists(witness) and child.poll() is None and time.monotonic() < deadline: time.sleep(0.05)
    if not os.path.exists(witness): sys.exit('Setup never blocked in its download')
    os.killpg(child.pid, getattr(signal, 'SIG' + name))
    status = child.wait(timeout=20)
finally:
    try: os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError: pass
    child.wait(timeout=10)
expected = {'TERM': 143, 'INT': 130}[name]
assert status == expected, (name, status)
PY
  assert_no_install_temp "signal-$signal"
  [[ "$signal_status" == 0 ]] || { cat "$fixture/signal-$signal.log" >&2; exit 1; }
done
sshd_snapshot() {
  "$python_binary" -S - "$sshd_root" "$sshd_launcher" <<'PY'
import hashlib, os, pathlib, sys
root, launcher = map(pathlib.Path, sys.argv[1:3])
def entry(path):
    meta = os.lstat(path)
    if path.is_symlink():
        return [oct(meta.st_mode), os.readlink(path), entry(path.resolve())]
    return [oct(meta.st_mode), hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else '']
print([entry(launcher)] + [[str(path), entry(path)] for path in sorted(root.rglob('*'))])
PY
}
for boundary in install cache changed checksum identity host administrator extract staged linked; do
  : > "$FIXTURE_COMMAND_REPORT"
  status=0 corrupt=0 os='ubuntu 24.04' admin=0 identity='' extract_fail='' sshd_fail='' before=''
  case "$boundary" in
    checksum) corrupt=1 ;; identity) identity=openssh-server ;; host) os='debian 13' ;; administrator) admin=1 ;;
    changed) printf 'changed' >> "$sshd_root/usr/sbin/sshd" ;;
    extract) extract_fail=libwrap0 ;; staged) sshd_fail=1 ;;
    linked) printf 'caller sshd' > "$fixture/caller-sshd"; ln -sfn "$fixture/caller-sshd" "$sshd_launcher" ;;
  esac
  [[ "$boundary" != checksum ]] || rm -rf "$sshd_root" "$sshd_launcher"
  case "$boundary" in
    extract|staged|linked)
      # Invalidate the receipt to force a rebuild; the previous install must survive a failed one.
      printf '%064d  usr/sbin/sshd\n' 0 > "$sshd_root/.sha256"
      before="$(sshd_snapshot)" ;;
  esac
  HOME="$fixture/home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_CORRUPT="$corrupt" FIXTURE_OS="$os" \
    FIXTURE_ADMIN="$admin" FIXTURE_WRONG_IDENTITY="$identity" FIXTURE_EXTRACT_FAIL="$extract_fail" FIXTURE_SSHD_FAIL="$sshd_fail" \
    bash "$fixture/tools/cloud/setup.sh" infra > "$fixture/sshd-$boundary.log" 2>&1 || status=$?
  assert_no_install_temp "sshd-$boundary"
  "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" "$boundary" "$status" <<'PY'
import json, pathlib, sys
calls=[json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
boundary, status=sys.argv[2],int(sys.argv[3])
downloads=[call[2] for call in calls if call[0]=='curl']
extracts=[call for call in calls if call[0:2]==['dpkg-deb','-x']]
assert not any(call[0]=='apt-get' and 'openssh-server' in call for call in calls), 'Setup installed a server package: '+boundary
if boundary in ('install','changed','administrator'):
    assert status==0 and len(downloads)==2 and len(extracts)==2, (boundary, status, downloads)
elif boundary=='cache':
    assert status==0 and not downloads and not extracts, 'A valid user-local sshd was not reused'
elif boundary in ('extract','staged'):
    assert status!=0 and len(downloads)==2 and len(extracts)==2, (boundary, status, downloads)
elif boundary=='linked':
    assert status!=0 and not downloads and not extracts, 'A linked launcher reached download or extraction'
else:
    assert status!=0 and not extracts, 'Invalid sshd inputs reached extraction: '+boundary
    assert bool(downloads)==(boundary!='host'), 'Failure occurred at the wrong boundary: '+boundary
PY
  [[ -z "$before" || "$(sshd_snapshot)" == "$before" ]] || { echo "A failed sshd rebuild changed the previous install: $boundary" >&2; exit 1; }
  case "$boundary" in
    checksum) grep -Eq 'checksum|FAILED' "$fixture/sshd-$boundary.log" || exit 1 ;;
    identity) grep -Fq 'sshd package identity does not match' "$fixture/sshd-$boundary.log" || exit 1 ;;
    host) grep -Fq 'User-local sshd requires Ubuntu 24.04 x86_64' "$fixture/sshd-$boundary.log" || exit 1 ;;
    staged) grep -Fq 'The extracted sshd cannot run on this host.' "$fixture/sshd-$boundary.log" || exit 1 ;;
    linked) grep -Fq 'Refusing to replace a linked or non-regular' "$fixture/sshd-$boundary.log" || exit 1 ;;
  esac
  if [[ -z "$before" && "$status" == 0 ]]; then
    [[ "$("$sshd_launcher" -V 2>&1)" == "fixture sshd $sshd_root/usr/sbin/sshd" ]] || { echo 'User-local sshd launcher is unusable.' >&2; exit 1; }
    (cd "$sshd_root" && sha256sum --check --status .sha256) || exit 1
  elif [[ -z "$before" && "$boundary" != host ]]; then
    [[ ! -e "$sshd_launcher" && ! -e "$sshd_root" ]] || { echo 'Rejected sshd inputs left an executable.' >&2; exit 1; }
  fi
  ! compgen -G "$sshd_root.*" >/dev/null && ! compgen -G "$sshd_launcher.*" >/dev/null ||
    { echo "sshd staging remained: $boundary" >&2; exit 1; }
done
if [[ "$(id -u)" != 0 ]]; then
  managed_home="$fixture/managed-home"
  managed_tools="$managed_home/.local/share/ops-cloud"
  managed_sdk="$managed_tools/android-sdk"
  mkdir -p "$managed_tools/jdk/bin" "$managed_tools/python-$CLOUD_PYTHON_VERSION/bin" \
    "$managed_sdk/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin" "$managed_sdk/platform-tools" \
    "$managed_sdk/platforms/android-$CLOUD_ANDROID_PLATFORM" "$managed_sdk/build-tools/$CLOUD_ANDROID_BUILD_TOOLS"
  for tool in java javac keytool; do cp "$fixture/bin/$tool" "$managed_tools/jdk/bin/$tool"; done
  cp "$fixture/bin/python3" "$managed_tools/python-$CLOUD_PYTHON_VERSION/bin/python3"
  cp "$fixture/bin/sdkmanager" "$managed_sdk/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin/sdkmanager"
  cp "$fixture/bin/adb" "$managed_sdk/platform-tools/adb"
  printf 'system trust\nproxy=old-proxy' > "$managed_tools/java-cacerts"
  printf 'system trust\n' > "$fixture/system-java-cacerts"
  printf '{}\n' > "$fixture/managed-network-policy.json"
  "$python_binary" -S - "$fixture" <<'PY'
import pathlib,sys
root=pathlib.Path(sys.argv[1])
for name in ('env.sh','setup.sh'):
    path=root/'tools/cloud'/name
    path.write_text(path.read_text().replace('/etc/codex/network-policy.json',str(root/'managed-network-policy.json'))
        .replace('/etc/ssl/certs/java/cacerts',str(root/'system-java-cacerts')))
PY
  chmod -R a-w "$managed_tools"
  for phase in initial reuse refresh independent; do
    certificate=current-proxy
    [[ "$phase" != refresh && "$phase" != independent ]] || certificate=next-proxy
    printf '%s' "$certificate" > "$fixture/managed-proxy.crt"
    trust="$managed_tools/java-cacerts"
    [[ "$phase" != refresh ]] || trust="$fixture/.artifacts/ops-cloud/java-cacerts"
    [[ "$phase" != independent ]] || trust="$fixture/independent-java-cacerts"
    : > "$FIXTURE_COMMAND_REPORT"
    HOME="$managed_home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 \
      ANDROID_HOME= ANDROID_SDK_ROOT= JAVA_HOME= CODEX_PROXY_CERT="$fixture/managed-proxy.crt" \
      JAVA_TOOL_OPTIONS="-Xmx128m -Dfixture.keep=\"two words\" -Djavax.net.ssl.trustStore=$trust" \
      _JAVA_OPTIONS="-Djavax.net.ssl.trustStore=$trust" JDK_JAVA_OPTIONS="-Djavax.net.ssl.trustStore=$trust" \
      bash "$fixture/tools/cloud/setup.sh" pixel-android > "$fixture/managed-$phase.log" 2>&1
    "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" "$phase" "$fixture" "$managed_tools" "$certificate" <<'PY'
import json,pathlib,sys
calls=[json.loads(line) for line in open(sys.argv[1])]
phase,root,prepared,certificate=sys.argv[2:]
assert not any(call[0]=='curl' for call in calls), 'Prepared read-only Java/SDK tools were downloaded again'
imports=[call for call in calls if call[0]=='keytool' and '-importcert' in call]
assert len(imports)==int(phase in ('initial','refresh')), (phase,imports)
store=pathlib.Path(root)/'.artifacts/ops-cloud/java-cacerts'
assert store.read_bytes().endswith(b'proxy=next-proxy' if phase=='independent' else ('proxy='+certificate).encode()), 'Managed trust did not refresh the effective store'
if phase in ('reuse','refresh'):
    exports=[call for call in calls if call[0]=='keytool' and '-exportcert' in call]
    assert exports and all(call[call.index('-keystore')+1]==str(store) for call in exports), 'The stale HOME store shadowed the effective workspace store'
assert pathlib.Path(prepared,'java-cacerts').read_bytes()==b'system trust\nproxy=old-proxy', 'Prepared HOME trust changed'
PY
  done
fi
[[ "$OPS_FUTURE_RUNTIME_SECRET" == disposable-future-runtime-marker && "$OPS_TICKET_SESSION_TOKEN" == disposable-session-marker ]] || exit 1
[[ "$ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN" == disposable-service-event-marker ]] || exit 1
[[ "$HTTP_PROXY" == http://fixture.invalid:8123 && "$SSH_AUTH_SOCK" == "$FIXTURE_AGENT" && "$GIT_CONFIG_COUNT" == 0 ]] || exit 1
[[ "$failed" == 0 ]] || exit 1

echo 'Cloud environment checks passed: installed Brave reuse/fallback/overrides, native cache reuse/fallback, preservation, Mac behavior, no-sudo Linux profile prerequisites and runtime-input isolation at setup/build tools.'

# Real pixel-android entrypoint: one provenance is shared by Gradle and the JVM fixture.
repo_root="$(cd "$(dirname "$source_env")/../.." && pwd)"
provenance_repo="$fixture/provenance-repo"
git clone --shared --no-checkout --quiet "$repo_root" "$provenance_repo"
mkdir -p "$provenance_repo/tools/cloud" "$provenance_repo/pixel/tools" "$provenance_repo/pixel/android"
cp "$repo_root/tools/cloud/check.sh" "$provenance_repo/tools/cloud/check.sh"
cp "$repo_root/pixel/tools/build_orchestrator_apk.sh" "$provenance_repo/pixel/tools/build_orchestrator_apk.sh"
cat > "$provenance_repo/tools/cloud/env.sh" <<'ENV'
#!/usr/bin/env bash
cloud_components() {
  case "${1:-all}" in
    pixel-android) printf '%s\n' "$1" ;;
    *) printf 'fixture component rejected\n' >&2; return 2 ;;
  esac
}
pixel_environment() { :; }
ENV
mkdir -p "$fixture/provenance-bin"
printf '0\n' > "$fixture/provenance.clock"
cat > "$fixture/provenance-bin/date" <<'DATE'
#!/bin/bash
if [[ "${1-}" != -u ]]; then
  echo 'unexpected date invocation' >&2
  exit 1
fi
tick=0
[[ -f "${PROVENANCE_CLOCK}" ]] && tick="$(< "$PROVENANCE_CLOCK")"
case "${2-}" in
  '+%Y%m%dT%H%M%SZ')
    if [[ "$tick" == 0 ]]; then printf '20260101T000000Z\n'; else printf '20260101T000001Z\n'; fi ;;
  '+%Y-%m-%dT%H:%M:%SZ')
    if [[ "$tick" == 0 ]]; then printf '2026-01-01T00:00:00Z\n'; else printf '2026-01-01T00:00:01Z\n'; fi ;;
  *) echo 'unexpected date invocation' >&2; exit 1 ;;
esac
DATE
chmod 0755 "$fixture/provenance-bin/date"
cat > "$provenance_repo/pixel/android/gradlew" <<'GRADLE'
#!/bin/bash
if [[ " $* " == *" --rerun-tasks "* ]]; then
  echo 'Gradle received --rerun-tasks.' >&2
  exit 1
fi
{
  printf 'CHILD gradle\n'
  printf 'RELEASE %s\n' "${ORCHESTRATOR_RELEASE_ID-UNSET}"
  printf 'COMMIT %s\n' "${ORCHESTRATOR_SOURCE_COMMIT-UNSET}"
  printf 'DIRTY %s\n' "${ORCHESTRATOR_SOURCE_DIRTY-UNSET}"
  printf 'TIME %s\n' "${ORCHESTRATOR_BUILD_TIME-UNSET}"
  if [[ -n "${OPS_TICKET_SESSION_TOKEN+x}${OPS_ANDROID_KEYSTORE_FILE+x}${OPS_SPACETIME_PUBLISH_TOKEN+x}${ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN+x}" ]]; then
    printf 'CREDENTIAL present\n'
  else
    printf 'CREDENTIAL absent\n'
  fi
  printf 'ARGS %s\n' "$*"
} >> "$PROVENANCE_LOG"
tick=0
[[ -f "$PROVENANCE_CLOCK" ]] && tick="$(< "$PROVENANCE_CLOCK")"
printf '%s\n' "$((tick + 1))" > "$PROVENANCE_CLOCK"
GRADLE
chmod 0755 "$provenance_repo/pixel/android/gradlew"
cat > "$fixture/provenance-bin/python3" <<'JVM'
#!/bin/bash
[[ $# == 1 && "$1" == pixel/tools/tests/test_control_code_cleanup_handoff.py ]] || {
  echo 'Unexpected JVM fixture invocation.' >&2
  exit 2
}
{
  printf 'CHILD control-code\n'
  printf 'RELEASE %s\n' "${ORCHESTRATOR_RELEASE_ID-UNSET}"
  printf 'COMMIT %s\n' "${ORCHESTRATOR_SOURCE_COMMIT-UNSET}"
  printf 'DIRTY %s\n' "${ORCHESTRATOR_SOURCE_DIRTY-UNSET}"
  printf 'TIME %s\n' "${ORCHESTRATOR_BUILD_TIME-UNSET}"
  if [[ -n "${OPS_TICKET_SESSION_TOKEN+x}${OPS_ANDROID_KEYSTORE_FILE+x}${OPS_SPACETIME_PUBLISH_TOKEN+x}${ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN+x}" ]]; then
    printf 'CREDENTIAL present\n'
  else
    printf 'CREDENTIAL absent\n'
  fi
  printf 'ARGS %s\n' "$*"
} >> "$PROVENANCE_LOG"
JVM
chmod 0755 "$fixture/provenance-bin/python3"
git -C "$provenance_repo" add -A
git -C "$provenance_repo" -c user.email='user@example.invalid' -c user.name='provenance' commit --quiet --no-gpg-sign -m 'Disposable provenance fixture'
provenance_log="$fixture/provenance.log"
run_provenance_check() {
  : > "$provenance_log"
  env -u ORCHESTRATOR_RELEASE_ID -u ORCHESTRATOR_SOURCE_COMMIT -u ORCHESTRATOR_SOURCE_DIRTY -u ORCHESTRATOR_BUILD_TIME \
    HOME="$fixture/home" PATH="$fixture/provenance-bin:/usr/bin:/bin" PROVENANCE_LOG="$provenance_log" \
    PROVENANCE_CLOCK="$fixture/provenance.clock" \
    OPS_TICKET_SESSION_TOKEN='disposable-session-marker' \
    OPS_ANDROID_KEYSTORE_FILE="$fixture/keystore" \
    OPS_SPACETIME_PUBLISH_TOKEN='disposable-publisher-marker' \
    ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN='disposable-service-event-marker' \
    "$@" \
    bash "$provenance_repo/tools/cloud/check.sh" pixel-android
}
assert_same_provenance() {
  local expected_commit="$1" expected_dirty="$2" expected_release="${3:-}" expected_time="${4:-}"
  "$python_binary" -S - "$provenance_log" "$expected_commit" "$expected_dirty" "$expected_release" "$expected_time" <<'PY'
import pathlib, sys
log, commit, dirty, release, time = sys.argv[1:6]
text=pathlib.Path(log).read_text().splitlines()
args=[line[5:] for line in text if line.startswith('ARGS ')]
fields=('RELEASE','COMMIT','DIRTY','TIME')
rows=[]
current={}
for line in text:
    kind, value = line.split(' ', 1)
    if kind=='CHILD':
        if current: rows.append(current)
        current={'child': value}
    elif kind in (*fields, 'CREDENTIAL') and kind in current:
        raise SystemExit('duplicate provenance field in one child: '+kind)
    else:
        current[kind]=value
if current: rows.append(current)
if [row['child'] for row in rows]!=['gradle', 'control-code']:
    raise SystemExit('provenance children were missing or reordered: '+repr([row['child'] for row in rows]))
first={field: rows[0][field] for field in fields}
if any(row[field]!=first[field] for row in rows for field in fields):
    raise SystemExit('provenance changed between children')
if any(value in ('', 'UNSET') for value in first.values()):
    raise SystemExit('provenance field was missing')
if first['COMMIT']!=commit or first['DIRTY']!=dirty:
    raise SystemExit('provenance did not follow Git truth')
if release and first['RELEASE']!=release or time and first['TIME']!=time:
    raise SystemExit('provenance release or time differed from the expected clock or override')
if any(row['CREDENTIAL']!='absent' for row in rows):
    raise SystemExit('credential reached a provenance child')
expected='--no-daemon test :app:assembleDebug :app:assembleDebugAndroidTest --console=plain'
if args!=[expected, 'pixel/tools/tests/test_control_code_cleanup_handoff.py']:
    raise SystemExit('Android build or JVM fixture arguments changed: '+repr(args))
PY
}
run_provenance_check
clean_commit="$(git -C "$provenance_repo" rev-parse HEAD)"
assert_same_provenance "$clean_commit" false local-20260101T000000Z 2026-01-01T00:00:00Z
[[ "$(< "$fixture/provenance.clock")" != 0 ]] || { echo 'Gradle did not advance the fixture clock.' >&2; exit 1; }
run_provenance_check
assert_same_provenance "$clean_commit" false local-20260101T000001Z 2026-01-01T00:00:01Z
printf 'untracked\n' > "$provenance_repo/pixel/untracked-provenance"
run_provenance_check
assert_same_provenance "$clean_commit" true
rm -f "$provenance_repo/pixel/untracked-provenance"
override_release='rel id=kept'
override_commit='commit value'
override_time='2020-01-02T03:04:05Z'
run_provenance_check \
  ORCHESTRATOR_RELEASE_ID="$override_release" \
  ORCHESTRATOR_SOURCE_COMMIT="$override_commit" \
  ORCHESTRATOR_SOURCE_DIRTY='false' \
  ORCHESTRATOR_BUILD_TIME="$override_time"
assert_same_provenance "$override_commit" false "$override_release" "$override_time"
: > "$provenance_log"
if run_provenance_check ORCHESTRATOR_SOURCE_DIRTY='not-a-boolean'; then
  echo 'Invalid dirty-state provenance reached a child.' >&2
  exit 1
fi
[[ ! -s "$provenance_log" ]] || { echo 'Invalid dirty-state provenance started a child.' >&2; exit 1; }
run_provenance_check \
  ORCHESTRATOR_RELEASE_ID= \
  ORCHESTRATOR_SOURCE_COMMIT= \
  ORCHESTRATOR_SOURCE_DIRTY= \
  ORCHESTRATOR_BUILD_TIME=
assert_same_provenance "$clean_commit" false

# A syntax error must stop the copied runner before its cleanup trap can mask exit 0.
syntax_root="$fixture/syntax-repo"
syntax_entry="$fixture/syntax-entry"
syntax_drain="$fixture/syntax-drain"
mkdir -p "$syntax_root/tools/cloud" "$syntax_root/automation/task-executor/scripts"
cp "$repo_root/tools/cloud/check.sh" "$syntax_root/tools/cloud/check.sh"
cat > "$syntax_root/tools/cloud/env.sh" <<'ENV'
#!/usr/bin/env bash
cloud_components() {
  case "${1:-all}" in
    automation) printf '%s\n' automation ;;
    *) printf 'fixture component rejected\n' >&2; return 2 ;;
  esac
}
ENV
cat > "$syntax_root/tools/cloud/test_env.sh" <<'EOF'
#!/bin/bash
trap 'exit 0' EXIT
printf 'entered\n' > "$SYNTAX_ENTRY"
FIXTURE_DOWNLOADS="$(
EOF
cat > "$syntax_root/automation/task-executor/scripts/drain_runner_smoke_test.sh" <<'EOF'
#!/bin/bash
printf 'drain\n' > "$SYNTAX_DRAIN"
EOF
if bash -c 'source "$1"; cloud_components infra' _ "$syntax_root/tools/cloud/env.sh"; then
  echo 'syntax shim accepted another profile' >&2
  exit 1
fi
[[ "$(bash -c 'source "$1"; cloud_components automation' _ "$syntax_root/tools/cloud/env.sh")" == automation ]]
guard='      bash -n "$ROOT/tools/cloud/test_env.sh" || exit $?'
[[ "$(grep -cF "$guard" "$syntax_root/tools/cloud/check.sh")" == 1 ]]
grep -vF "$guard" "$syntax_root/tools/cloud/check.sh" > "$syntax_root/tools/cloud/check-old.sh"
removed="$(diff "$syntax_root/tools/cloud/check.sh" "$syntax_root/tools/cloud/check-old.sh" | grep '^<' || true)"
[[ "$removed" == "< $guard" ]]
rm -f "$syntax_entry" "$syntax_drain"
new_status=0
new_out="$(SYNTAX_ENTRY="$syntax_entry" SYNTAX_DRAIN="$syntax_drain" bash "$syntax_root/tools/cloud/check.sh" automation)" || new_status=$?
[[ "$new_status" == 2 ]]
[[ ! -e "$syntax_entry" && ! -e "$syntax_drain" ]]
[[ "$new_out" != *'Selected source checks passed'* ]]
rm -f "$syntax_entry" "$syntax_drain"
old_status=0
old_out="$(SYNTAX_ENTRY="$syntax_entry" SYNTAX_DRAIN="$syntax_drain" bash "$syntax_root/tools/cloud/check-old.sh" automation)" || old_status=$?
[[ "$old_status" == 0 ]]
[[ "$(< "$syntax_entry")" == entered && "$(< "$syntax_drain")" == drain ]]
[[ "$old_out" == *'Selected source checks passed'* ]]
