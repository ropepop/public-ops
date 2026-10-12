#!/usr/bin/env bash
set -euo pipefail
source_env="${1:-$(dirname "${BASH_SOURCE[0]}")/env.sh}"
system="$(uname -s)"
fixture="$(mktemp -d "${TMPDIR:-/tmp}/ops-cloud-env.XXXXXX")"
fixture="$(cd "$fixture" && pwd)"
trap 'chmod -R u+rwX "$fixture"; rm -rf "$fixture"' EXIT
mkdir -p "$fixture/tmp"
export TMPDIR="$fixture/tmp"
assert_no_install_temp() {
  ! compgen -G "$TMPDIR/ops-cloud-install.*" >/dev/null && ! compgen -G "$TMPDIR/ops-android-install.*" >/dev/null ||
    { echo "Setup left an install temporary: $1" >&2; exit 1; }
}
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
with open(os.environ['FIXTURE_COMMAND_REPORT'], 'a') as report:
    report.write(json.dumps([name,*sys.argv[1:]])+'\\n')
if os.environ.get('FIXTURE_LINUX')=='1':
    if name=='sudo':
        if os.environ.get('FIXTURE_ADMIN')!='1': sys.exit(1)
        if sys.argv[1:]==['-n','true']: sys.exit(0)
        os.execvp(sys.argv[2],sys.argv[2:])
    if name=='dpkg-query': sys.exit(1)
    if name=='apt-get' and 'openssh-server' in sys.argv: sys.exit('Unsafe server package installation')
    if name=='apt-get': sys.exit(0 if os.environ.get('FIXTURE_ADMIN')=='1' else 'Unexpected package installation')
    if name=='id': print('1000'); sys.exit(0)
    if name=='curl':
        if os.environ.get('FIXTURE_CURL_WITNESS'):
            import time
            open(os.environ['FIXTURE_CURL_WITNESS'], 'w').close()
            time.sleep(30)
        source=json.loads(os.environ.get('FIXTURE_DOWNLOADS','{}')).get(sys.argv[2])
        if source is None:
            assert sys.argv[2]=='https://security.ubuntu.com/ubuntu/pool/main/o/openssl/libssl-dev_'+os.environ['FIXTURE_OPENSSL_VERSION']+'_amd64.deb', 'Unexpected download'
            source=os.environ['FIXTURE_OPENSSL_PACKAGE']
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
    if name=='python3' and sys.argv[1:]==['-m','pip','--version']: sys.exit(0)
    if name=='python3' and sys.argv[1:2]==['-c']:
        if 'platform.freedesktop_os_release' in sys.argv[2]: print(os.environ.get('FIXTURE_OS','ubuntu 24.04')); sys.exit(0)
        if 'importlib.metadata' in sys.argv[2]: sys.exit(0)
    if name=='go': print('go version go'+os.environ['FIXTURE_GO_VERSION']+' linux/amd64'); sys.exit(0)
    if name=='python3' and sys.argv[1:]==['--version']: print('Python '+os.environ['FIXTURE_PYTHON_VERSION']); sys.exit(0)
    if name in ('tailscale','tailscaled'): print(os.environ['FIXTURE_TAILSCALE_VERSION']); sys.exit(0)
    if name=='spacetime': print('spacetime tool version '+os.environ['FIXTURE_SPACETIME_VERSION']+';'); sys.exit(0)
    if name=='wasm-opt': print('wasm-opt version '+os.environ['FIXTURE_BINARYEN_VERSION']); sys.exit(0)
    if name=='node': print('v'+os.environ['FIXTURE_NODE_VERSION']); sys.exit(0)
    if name=='rustup' and sys.argv[1:3]==['target','list']: print('wasm32-unknown-unknown'); sys.exit(0)
if name=='python3': os.execv(%r,[%r,*sys.argv[1:]])
if '--version' in sys.argv or 'version' in sys.argv: print('fixture version')
''' % (sys.argv[2], sys.argv[2], sys.argv[2])
for name in ['git','python3','make','curl','jq','openssl','node','npm','cargo','rustc','rustup','cc','ar','pkg-config','cmake','go','spacetime','wasm-opt','tailscale','tailscaled','id','sudo','dpkg-query','dpkg-deb','apt-get','xz','sshd']:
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
    assert any(call[0:2]==['npm','ci'] for call in calls) and any(call[0:2]==['cargo','fetch'] for call in calls), 'Setup did not reach dependency tools'
else:
    assert any(call[0]=='make' and 'web-client-build' in call for call in calls) and ['npm','test'] in calls, 'Checks did not reach build/test tools'
PY
done
# A no-sudo Linux host with cached tools must prepare only the selected workload.
printf '#!/bin/bash\ncase "$1" in -m) echo x86_64 ;; *) echo Linux ;; esac\n' > "$fixture/bin/uname"
export FIXTURE_PYTHON_VERSION="$CLOUD_PYTHON_VERSION" FIXTURE_TAILSCALE_VERSION="$CLOUD_TAILSCALE_VERSION" \
  FIXTURE_SPACETIME_VERSION="$CLOUD_SPACETIME_VERSION" FIXTURE_BINARYEN_VERSION="$CLOUD_BINARYEN_VERSION" \
  FIXTURE_NODE_VERSION="$CLOUD_NODE_VERSION" FIXTURE_GO_VERSION="$CLOUD_GO_VERSION"
mkdir -p "$fixture/home/example/share/ops-cloud/python-$CLOUD_PYTHON_VERSION/bin" \
  "$fixture/workloads/qbittorrent-housekeeper" "$fixture/workloads/operational-logging/spacetimedb" \
  "$fixture/workloads/operational-logging/reporter" "$fixture/workloads/tuvuma/web-client" "$fixture/workloads/tuvuma/server"
ln -s "$fixture/bin/python3" "$fixture/home/example/share/ops-cloud/python-$CLOUD_PYTHON_VERSION/bin/python3"
mkdir -p "$fixture/home/example/share/ops-cloud/brave"
ln -s "$fixture/bin/git" "$fixture/home/example/share/ops-cloud/brave/brave"
export FIXTURE_OPENSSL_PACKAGE="$fixture/openssl-package.zip" FIXTURE_OPENSSL_VERSION="$CLOUD_OPENSSL_VERSION"
"$python_binary" -S - "$FIXTURE_OPENSSL_PACKAGE" "$fixture/tools/cloud/env.sh" "$CLOUD_OPENSSL_VERSION" "$CLOUD_OPENSSL_SHA256" <<'PYSSL'
import hashlib, json, pathlib, sys, zipfile
package, recipe = map(pathlib.Path, sys.argv[1:3])
with zipfile.ZipFile(package, 'w') as archive:
    archive.writestr('package.json', json.dumps({'Package':'libssl-dev','Version':sys.argv[3],'Architecture':'amd64'}))
    for name in ('usr/include/openssl/ssl.h', 'usr/include/openssl/opensslv.h',
                 'usr/include/x86_64-linux-gnu/openssl/opensslconf.h', 'usr/include/x86_64-linux-gnu/openssl/configuration.h',
                 'usr/lib/x86_64-linux-gnu/libssl.a', 'usr/lib/x86_64-linux-gnu/libcrypto.a'):
        archive.writestr(name, 'disposable '+name)
# Substitute only the fixture's public package pin; SHA verification stays real.
recipe.write_text(recipe.read_text().replace('CLOUD_OPENSSL_SHA256='+sys.argv[4], 'CLOUD_OPENSSL_SHA256='+hashlib.sha256(package.read_bytes()).hexdigest()))
PYSSL
for profile in housekeeper automation infra logging ticket tuvuma; do
  rm -f "$fixture/bin/cmake"
  case "$profile" in infra|ticket|tuvuma) cp "$fixture/bin/cc" "$fixture/bin/cmake" ;; esac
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
if profile=='ticket':
    assert any(call[0]=='dpkg-deb' and call[1]=='-x' for call in calls), 'Missing compiler libraries were not extracted'
elif profile=='tuvuma':
    assert not any(call[0] in ('curl','dpkg-deb') for call in calls), 'Complete compiler cache was not reused'
else:
    assert not any(call[0] in ('curl','sudo') for call in calls), 'Cached setup tried administrator access or downloads'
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
done
# Fresh shells select only complete caches and retain caller-owned OpenSSL settings.
(
  export HOME="$fixture/home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1
  unset -f uname
  # Direct env.sh sourcing bypasses the setup/check boundary that removes this binding.
  unset ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN
  unset OPENSSL_DIR OPENSSL_LIB_DIR OPENSSL_INCLUDE_DIR OPENSSL_STATIC OPENSSL_LIBS
  source "$fixture/tools/cloud/env.sh"
  [[ "$OPENSSL_STATIC" == 1 && "$OPENSSL_LIB_DIR" == "$CLOUD_OPENSSL_ROOT/usr/lib/x86_64-linux-gnu" &&
     "$OPENSSL_INCLUDE_DIR" == "$CLOUD_OPENSSL_ROOT/usr/include" ]] || exit 1
  unset OPENSSL_LIB_DIR OPENSSL_INCLUDE_DIR OPENSSL_STATIC
  export X86_64_UNKNOWN_LINUX_GNU_OPENSSL_DIR="$fixture/caller-openssl"
  source "$fixture/tools/cloud/env.sh"
  [[ "$X86_64_UNKNOWN_LINUX_GNU_OPENSSL_DIR" == "$fixture/caller-openssl" && -z "${OPENSSL_LIB_DIR:-}" ]] || exit 1
  unset X86_64_UNKNOWN_LINUX_GNU_OPENSSL_DIR
  export OPENSSL_STATIC=0
  source "$fixture/tools/cloud/env.sh"
  [[ "$OPENSSL_STATIC" == 0 && -z "${OPENSSL_LIB_DIR:-}" ]] || exit 1
  unset OPENSSL_STATIC
  printf 'changed archive' >> "$CLOUD_OPENSSL_ROOT/usr/lib/x86_64-linux-gnu/libssl.a"
  if source "$fixture/tools/cloud/env.sh" > "$fixture/cache-failure.log" 2>&1; then
    echo 'Changed OpenSSL cache was selected.' >&2; exit 1
  fi
  grep -Fq 'cache is incomplete or changed' "$fixture/cache-failure.log" || exit 1
  rm -rf "$CLOUD_OPENSSL_ROOT"
)
for boundary in checksum host administrator; do
  : > "$FIXTURE_COMMAND_REPORT"
  status=0
  corrupt=0 os='ubuntu 24.04' admin=0
  case "$boundary" in checksum) corrupt=1 ;; host) os='debian 13' ;; administrator) admin=1 ;; esac
  HOME="$fixture/home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 \
    FIXTURE_CORRUPT="$corrupt" FIXTURE_OS="$os" FIXTURE_ADMIN="$admin" \
    bash "$fixture/tools/cloud/setup.sh" tuvuma > "$fixture/ssl-$boundary.log" 2>&1 || status=$?
  assert_no_install_temp "ssl-$boundary"
  "$python_binary" -S - "$FIXTURE_COMMAND_REPORT" "$boundary" "$status" <<'PY'
import json, pathlib, sys
calls=[json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
boundary, status=sys.argv[2],int(sys.argv[3])
if boundary=='administrator':
    assert status==0 and any(call[0]=='apt-get' and 'libssl-dev' in call for call in calls), 'Administrator provisioning was not retained'
    assert not any(call[0]=='dpkg-deb' for call in calls), 'Administrator provisioning used the local archive'
else:
    assert status!=0 and not any(call[0:2]==['cargo','fetch'] for call in calls), 'Rejected compiler inputs reached dependency preparation'
    assert not any(call[0]=='dpkg-deb' for call in calls), 'Invalid package or unsupported host reached extraction'
    assert any(call[0]=='curl' for call in calls)==(boundary=='checksum'), 'Failure occurred at the wrong boundary'
PY
  if [[ "$boundary" == checksum ]]; then grep -Eq 'checksum|FAILED' "$fixture/ssl-$boundary.log" || exit 1; fi
  if [[ "$boundary" == host ]]; then grep -Fq 'requires Ubuntu 24.04 x86_64' "$fixture/ssl-$boundary.log" || exit 1; fi
done
# Signals during a download inside the install temporary leave no temporary behind.
for signal in TERM INT; do
  rm -f "$fixture/curl-blocked"
  signal_status=0
  HOME="$fixture/home" PATH="$fixture/bin:/usr/bin:/bin" FIXTURE_LINUX=1 FIXTURE_CURL_WITNESS="$fixture/curl-blocked" \
    "$python_binary" -S - "$fixture/tools/cloud/setup.sh" "$fixture/curl-blocked" "$signal" > "$fixture/signal-$signal.log" 2>&1 <<'PY' || signal_status=$?
import os, signal, subprocess, sys, time
setup, witness, name = sys.argv[1:4]
child = subprocess.Popen(['bash', setup, 'tuvuma'], start_new_session=True,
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
# Without a usable sshd, setup extracts the pinned official server privately;
# the apt double rejects installing the server package and its maintainer scripts.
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
[[ "$OPS_FUTURE_RUNTIME_SECRET" == disposable-future-runtime-marker && "$OPS_TICKET_SESSION_TOKEN" == disposable-session-marker ]] || exit 1
[[ "$ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN" == disposable-service-event-marker ]] || exit 1
[[ "$HTTP_PROXY" == http://fixture.invalid:8123 && "$SSH_AUTH_SOCK" == "$FIXTURE_AGENT" && "$GIT_CONFIG_COUNT" == 0 ]] || exit 1
[[ "$failed" == 0 ]] || exit 1

echo 'Cloud environment checks passed: installed Brave reuse/fallback/overrides, native cache reuse/fallback, preservation, Mac behavior, no-sudo Linux profile prerequisites and runtime-input isolation at setup/build tools.'

# Real pixel-android entrypoint: one provenance is shared by Gradle and every parity child.
repo_root="$(cd "$(dirname "$source_env")/../.." && pwd)"
provenance_repo="$fixture/provenance-repo"
git clone --shared --no-checkout --quiet "$repo_root" "$provenance_repo"
mkdir -p "$provenance_repo/tools/cloud" "$provenance_repo/pixel/tools" "$provenance_repo/pixel/android/pixel-health/tests"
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
mkdir -p "$fixture/provenance-inits"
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
rm -f "$provenance_repo"/pixel/android/pixel-health/tests/run-*.sh
for parity_name in run-first-parity.sh run-second-parity.sh; do
  cat > "$provenance_repo/pixel/android/pixel-health/tests/$parity_name" <<'PARITY'
#!/bin/bash
{
  printf 'CHILD %s\n' "$(basename "$0")"
  printf 'RELEASE %s\n' "${ORCHESTRATOR_RELEASE_ID-UNSET}"
  printf 'COMMIT %s\n' "${ORCHESTRATOR_SOURCE_COMMIT-UNSET}"
  printf 'DIRTY %s\n' "${ORCHESTRATOR_SOURCE_DIRTY-UNSET}"
  printf 'TIME %s\n' "${ORCHESTRATOR_BUILD_TIME-UNSET}"
  if [[ -n "${OPS_TICKET_SESSION_TOKEN+x}${OPS_ANDROID_KEYSTORE_FILE+x}${OPS_SPACETIME_PUBLISH_TOKEN+x}${ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN+x}" ]]; then
    printf 'CREDENTIAL present\n'
  else
    printf 'CREDENTIAL absent\n'
  fi
  if [[ "${PIXEL_PARITY_PREPARE_ONLY:-0}" == 1 ]]; then printf 'MODE prepare\n'; else printf 'MODE standalone\n'; fi
} >> "$PROVENANCE_LOG"
tick=0
[[ -f "$PROVENANCE_CLOCK" ]] && tick="$(< "$PROVENANCE_CLOCK")"
printf '%s\n' "$((tick + 1))" > "$PROVENANCE_CLOCK"
if [[ "${PIXEL_PARITY_PREPARE_ONLY:-0}" == 1 ]]; then
  init="$PROVENANCE_INIT_DIR/$(basename "$0").gradle"
  rm -f "$init"
  printf 'gradle.projectsEvaluated {}\n' > "$init"
  case "${PROVENANCE_PREPARE_MODE:-one}:$(basename "$0")" in
    missing:run-second-parity.sh) ;;
    duplicate:run-second-parity.sh)
      printf 'PIXEL_PARITY_INIT_SCRIPT=%s\n' "$init"
      printf 'PIXEL_PARITY_INIT_SCRIPT=%s\n' "$init"
      ;;
    malformed:run-second-parity.sh)
      ln -sfn "$PROVENANCE_INIT_DIR/cached.gradle" "$init"
      printf 'PIXEL_PARITY_INIT_SCRIPT=%s\n' "$init"
      ;;
    *) printf 'PIXEL_PARITY_INIT_SCRIPT=%s\n' "$init" ;;
  esac
fi
PARITY
  chmod 0755 "$provenance_repo/pixel/android/pixel-health/tests/$parity_name"
done
git -C "$provenance_repo" add -A
git -C "$provenance_repo" -c user.email='user@example.invalid' -c user.name='provenance' commit --quiet --no-gpg-sign -m 'Disposable provenance fixture'
provenance_log="$fixture/provenance.log"
run_provenance_check() {
  : > "$provenance_log"
  env -u ORCHESTRATOR_RELEASE_ID -u ORCHESTRATOR_SOURCE_COMMIT -u ORCHESTRATOR_SOURCE_DIRTY -u ORCHESTRATOR_BUILD_TIME \
    -u PIXEL_PARITY_PREPARE_ONLY -u PIXEL_HEALTH_MEASURE -u PIXEL_MEDIA_MEASURE -u PIXEL_STORE_MEASURE \
    -u PIXEL_SUPERVISOR_MEASURE -u PIXEL_VISUAL_MEASURE \
    HOME="$fixture/home" PATH="$fixture/provenance-bin:/usr/bin:/bin" PROVENANCE_LOG="$provenance_log" \
    PROVENANCE_CLOCK="$fixture/provenance.clock" \
    PROVENANCE_INIT_DIR="$fixture/provenance-inits" \
    OPS_TICKET_SESSION_TOKEN='disposable-session-marker' \
    OPS_ANDROID_KEYSTORE_FILE="$fixture/keystore" \
    OPS_SPACETIME_PUBLISH_TOKEN='disposable-publisher-marker' \
    ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN='disposable-service-event-marker' \
    "$@" \
    bash "$provenance_repo/tools/cloud/check.sh" pixel-android
}
assert_same_provenance() {
  local expected_commit="$1" expected_dirty="$2" expected_names="${3:-run-first-parity.sh run-second-parity.sh gradle}" route="${4:-aggregate}"
  local expected_release="${5:-}" expected_time="${6:-}"
  "$python_binary" -S - "$provenance_log" "$expected_commit" "$expected_dirty" "$expected_names" "$route" "$fixture/provenance-inits" "$expected_release" "$expected_time" <<'PY'
import os, pathlib, sys
log, commit, dirty, names, route, init_dir, release, time = sys.argv[1:9]
if route not in ('aggregate', 'standalone'):
    raise SystemExit('unknown provenance route: '+route)
text=pathlib.Path(log).read_text().splitlines()
args=[line[5:] for line in text if line.startswith('ARGS ')]
modes=[line[5:] for line in text if line.startswith('MODE ')]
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
if [row['child'] for row in rows]!=names.split():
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
if route=='aggregate':
    first_init=os.path.join(init_dir, 'run-first-parity.sh.gradle')
    second_init=os.path.join(init_dir, 'run-second-parity.sh.gradle')
    expected=(f'--init-script {first_init} --init-script {second_init} test :app:assembleDebug '
              ':app:assembleDebugAndroidTest :app:visualVerifyRestartIdentity --console=plain')
    if args!=[expected] or '--rerun-tasks' in expected:
        raise SystemExit('aggregate gradle arguments changed: '+repr(args))
    if modes!=['prepare', 'prepare']:
        raise SystemExit('prepare-only was not used for both observers: '+repr(modes))
    for path in (first_init, second_init):
        if os.path.islink(path) or not os.path.isfile(path) or not os.access(path, os.R_OK) or os.path.getsize(path)==0:
            raise SystemExit('tagged init was not a readable regular file')
    if 'cached.gradle' in args[0]:
        raise SystemExit('cached init was selected')
else:
    expected='test :app:assembleDebug :app:assembleDebugAndroidTest --console=plain'
    if args!=[expected] or modes!=['standalone', 'standalone']:
        raise SystemExit('standalone gradle arguments changed: '+repr(args)+' '+repr(modes))
PY
}
printf 'cached init\n' > "$fixture/provenance-inits/cached.gradle"
run_provenance_check
clean_commit="$(git -C "$provenance_repo" rev-parse HEAD)"
assert_same_provenance "$clean_commit" false '' '' local-20260101T000000Z 2026-01-01T00:00:00Z
[[ "$(< "$fixture/provenance.clock")" != 0 ]] || { echo 'Parity did not run after the fixture clock advanced.' >&2; exit 1; }
run_provenance_check
assert_same_provenance "$clean_commit" false '' '' local-20260101T000001Z 2026-01-01T00:00:01Z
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
assert_same_provenance "$override_commit" false '' '' "$override_release" "$override_time"
: > "$provenance_log"
if run_provenance_check ORCHESTRATOR_SOURCE_DIRTY='not-a-boolean'; then
  echo 'Invalid dirty-state provenance reached a child.' >&2
  exit 1
fi
[[ ! -s "$provenance_log" ]] || { echo 'Invalid dirty-state provenance started a child.' >&2; exit 1; }
for prepare_mode in missing duplicate malformed; do
  : > "$provenance_log"
  if run_provenance_check "PROVENANCE_PREPARE_MODE=$prepare_mode"; then
    echo "A $prepare_mode parity init was accepted." >&2
    exit 1
  fi
  if grep -q '^CHILD gradle$' "$provenance_log"; then
    echo "A $prepare_mode parity init still launched Gradle." >&2
    exit 1
  fi
done
run_provenance_check \
  ORCHESTRATOR_RELEASE_ID= \
  ORCHESTRATOR_SOURCE_COMMIT= \
  ORCHESTRATOR_SOURCE_DIRTY= \
  ORCHESTRATOR_BUILD_TIME= \
  PIXEL_HEALTH_MEASURE=0 PIXEL_MEDIA_MEASURE=0 PIXEL_STORE_MEASURE=0 \
  PIXEL_SUPERVISOR_MEASURE=0 PIXEL_VISUAL_MEASURE=0
assert_same_provenance "$clean_commit" false
for measure_flag in PIXEL_HEALTH_MEASURE PIXEL_MEDIA_MEASURE PIXEL_STORE_MEASURE PIXEL_SUPERVISOR_MEASURE PIXEL_VISUAL_MEASURE; do
  if [[ "$measure_flag" == PIXEL_HEALTH_MEASURE ]]; then
    run_provenance_check "$measure_flag=1" PIXEL_PARITY_PREPARE_ONLY=1
  else
    run_provenance_check "$measure_flag=1"
  fi
  assert_same_provenance "$clean_commit" false 'gradle run-first-parity.sh run-second-parity.sh' standalone
done
helper_init="$fixture/helper-init.gradle"
printf 'gradle.projectsEvaluated {}\n' > "$helper_init"
helper_out="$(PIXEL_PARITY_PREPARE_ONLY=1 PIXEL_HEALTH_PARITY_SAMPLE='/tmp/custom sample.json' \
  bash -c 'set -euo pipefail; source "$1"; init="$2"; set -- historical-ref; pixel_parity_finish "$init" --tests sentinel; printf "REF %s\n" "$1"; printf "SAMPLE %s\n" "$PIXEL_HEALTH_PARITY_SAMPLE"' \
  _ "$repo_root/pixel/android/pixel-health/tests/parity-tail.sh" "$helper_init")"
"$python_binary" -S - "$helper_out" "$helper_init" <<'PY'
import pathlib, sys
text, init = sys.argv[1], sys.argv[2]
rows=dict(line.split(' ', 1) for line in text.splitlines() if ' ' in line and not line.startswith('PIXEL_PARITY_INIT_SCRIPT='))
tag=[line.split('=',1)[1] for line in text.splitlines() if line.startswith('PIXEL_PARITY_INIT_SCRIPT=')]
if len(tag)!=1 or rows.get('REF')!='historical-ref' or rows.get('SAMPLE')!='/tmp/custom sample.json':
    raise SystemExit('prepare-only shifted the historical ref or custom sample: '+text)
emitted, init_path = pathlib.Path(tag[0]), pathlib.Path(init)
if not emitted.is_absolute() or emitted.is_symlink() or not emitted.is_file() or emitted.resolve()!=init_path.resolve():
    raise SystemExit('prepare-only shifted the historical ref or custom sample: '+text)
if init_path.read_text()!='gradle.projectsEvaluated {}\n':
    raise SystemExit('prepare-only rewrote the init script')
PY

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

# Native source handoff: real history survives, private objects stay absent, and
# missing admitted source fails before the authentication boundary.
"$python_binary" - "$repo_root" "$fixture" <<'SERVER_HANDOFF_TEST'
import ast, hashlib, io, json, os, pathlib, shlex, shutil, signal, subprocess, sys, tarfile, time
root, fixture = map(pathlib.Path,sys.argv[1:])
control=fixture/'server-handoff'; control.mkdir(mode=0o700)
environment={'PATH':os.environ['PATH'],'HOME':os.environ['HOME'],'LC_ALL':'C',
    'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_REPLACE_OBJECTS':'1',
    'GIT_TERMINAL_PROMPT':'0'}
def run(arguments, env=None, data=None, good=True):
    process=subprocess.Popen(arguments,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,env=env or environment,start_new_session=True,close_fds=True)
    try: output,error=process.communicate(data,timeout=120)
    except BaseException:
        try: os.killpg(process.pid,signal.SIGTERM)
        except ProcessLookupError: pass
        try: process.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            try: os.killpg(process.pid,signal.SIGKILL)
            except ProcessLookupError: pass
            try: process.communicate(timeout=3)
            except subprocess.TimeoutExpired:
                raise AssertionError('Private server-source controller cleanup failed') from None
        raise
    if good and process.returncode: raise AssertionError(error.decode(errors='replace'))
    return process.returncode,output,error
def git(repo,*args,data=None,good=True):
    return run(['git','-c','core.hooksPath=/dev/null','-C',str(repo),*args],data=data,good=good)
def capture(repo,name,interrupt=False,ignore_term=False):
    case=control/name;case.mkdir(mode=0o700)
    temporary=case/'temporary';temporary.mkdir(mode=0o700)
    adapter=case/'check.sh'
    source=(root/'tools/cloud/check.sh').read_text()
    anchor='ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"'
    assert source.count(anchor)==1,'Source owner anchor is ambiguous'
    adapter.write_text(source.replace(anchor,'ROOT='+shlex.quote(str(repo))))
    boundary=case/'boundary.sh'
    boundary.write_text('''bash() {
  if [[ "$1" == */tools/cloud/deploy-env.sh ]]; then
    [[ "$3" == server && "$4" == -- && "$5" == python3 && "$#" == 7 ]] || return 91
    cp "$7" "$SERVER_CAPTURE/payload.tar" || return
    printf 'boundary entered\\n' > "$SERVER_CAPTURE/admitted"
    if [[ -f "$SERVER_CAPTURE/hold" ]]; then
      [[ ! -f "$SERVER_CAPTURE/ignore-term" ]] || trap '' TERM
      python3 -c 'import os,pathlib; (pathlib.Path(os.environ["SERVER_CAPTURE"])/"group").write_text(str(os.getpgrp()))'
      sleep 60
    fi
    return 23
  fi
  command bash "$@"
}
exec() {
  if [[ "$1" == bash ]]; then
    [[ "$2" == */tools/cloud/deploy-env.sh ]] || return 92
    shift
    bash "$@"
    return $?
  fi
  builtin exec "$@"
}
''')
    env=environment|{'BASH_ENV':str(boundary),'SERVER_CAPTURE':str(case),'TMPDIR':str(temporary)}
    command=['/bin/bash',str(adapter),'--server','housekeeper']
    if interrupt:
        (case/'hold').touch()
        if ignore_term: (case/'ignore-term').touch()
        process=subprocess.Popen(command,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
        group=None
        try:
            deadline=time.monotonic()+60
            while not (case/'group').exists():
                assert process.poll() is None and time.monotonic()<deadline,'Owned boundary was never reached'
                time.sleep(.05)
            group=int((case/'group').read_text())
            os.kill(process.pid,signal.SIGTERM)
            output,error=process.communicate(timeout=10);status=process.returncode
            deadline=time.monotonic()+2
            while True:
                try: os.killpg(group,0)
                except ProcessLookupError: break
                assert time.monotonic()<deadline,'Owned command group survived cancellation'
                time.sleep(.05)
        finally:
            for pid in (group,process.pid):
                if pid is not None:
                    try: os.killpg(pid,signal.SIGKILL)
                    except ProcessLookupError: pass
            process.communicate(timeout=3)
    else: status,output,error=run(command,env=env,good=False)
    assert not list(temporary.iterdir()),'Source owner left its private temporary runtime'
    return case,status,output,error
def receive(case,name):
    payload=case/name;payload.mkdir(mode=0o700)
    with tarfile.open(case/'payload.tar') as archive:
        members=archive.getmembers()
        expected={'source.py','metadata.bundle','public.pack','overlay.tar','manifest.json','attributes','Dockerfile'}
        assert {m.name for m in members}==expected and len(members)==len(expected)
        for member in members:
            assert member.isreg()
            with (payload/member.name).open('xb') as output: shutil.copyfileobj(archive.extractfile(member),output)
    repo=payload/'repo'
    run([sys.executable,str(payload/'source.py'),'receive',str(repo),'housekeeper',str(payload)])
    return payload,repo
source_head=git(root,'rev-parse','HEAD')[1].decode().strip()
first,status,_,error=capture(root,'clean')
assert status==23 and (first/'admitted').is_file(),error.decode(errors='replace')
payload,repo=receive(first,'received')
assert git(repo,'rev-parse','HEAD')[1].decode().strip()==source_head
readme='workloads/qbittorrent-housekeeper/README.md'
dockerfile='workloads/qbittorrent-housekeeper/Dockerfile'
assert (repo/readme).read_bytes()==(root/readme).read_bytes()
assert (repo/dockerfile).stat().st_mode & 0o777 == (root/dockerfile).stat().st_mode & 0o777
assert git(repo,'diff','--quiet','HEAD','--',readme,dockerfile,good=False)[0]==0
oracle='2e7e783984128799c77bc9f897f7dbee2a2f20f7:orchestrator/scripts/android/deploy_orchestrator_apk.sh'
assert git(repo,'show',oracle)[1]==git(root,'show',oracle)[1]
assert git(repo,'ls-tree','2e7e783984128799c77bc9f897f7dbee2a2f20f7','--','orchestrator/scripts/android/deploy_orchestrator_apk.sh')[1].startswith(b'100755 blob ')
credentials=git(root,'ls-tree','-r','--name-only',source_head,'--','tools/cloud/credentials')[1].decode().splitlines()
private=[p for p in credentials if pathlib.PurePosixPath(p).name.startswith('OPS_')]
assert len(private)==9,'Credential metadata inventory changed; public admission needs review'
for path in private: assert git(repo,'cat-file','-e',source_head+':'+path,good=False)[0]!=0
legacy='e8c59de862f7d835958537d44edfdcaa0605565f'
assert git(repo,'cat-file','-e',legacy+':workloads/satiksme-bot/.env',good=False)[0]!=0
archive=git(repo,'archive','--format=tar',legacy,'--','workloads/satiksme-bot')[1]
with tarfile.open(fileobj=io.BytesIO(archive)) as native:
    assert 'workloads/satiksme-bot/.env' not in native.getnames()
    assert native.extractfile('workloads/satiksme-bot/go.mod').read()==git(root,'show',legacy+':workloads/satiksme-bot/go.mod')[1]
assert not git(repo,'remote')[1] and not (repo/'.git/objects/info/alternates').exists()
clone=control/'fixture-clone'
run(['git','clone','--shared','--no-checkout','--quiet',str(repo),str(clone)])
assert git(clone,'rev-parse','HEAD')[1].decode().strip()==source_head
assert not (clone/'tools/cloud/credentials').exists()
(clone/'public-fixture.txt').write_text('disposable native fixture\n')
git(clone,'add','public-fixture.txt')
git(clone,'-c','user.email=user@example.invalid','-c','user.name=fixture','commit','--no-gpg-sign','--quiet','-m','Disposable receiver fixture')
assert git(clone,'rev-parse','HEAD^')[1].decode().strip()==source_head
expected=(repo/readme).read_bytes()+b'\nPublic dirty overlay control.\n'
(repo/readme).write_bytes(expected);(repo/dockerfile).unlink()
git(repo,'add','-u','--',readme,dockerfile)
link='workloads/qbittorrent-housekeeper/example.invalid.md'
(repo/link).symlink_to('README.md')
dirty,status,_,error=capture(repo,'dirty')
assert status==23 and (dirty/'admitted').is_file(),error.decode(errors='replace')
_,changed=receive(dirty,'received')
assert git(changed,'rev-parse','HEAD')[1].decode().strip()==source_head
assert (changed/readme).read_bytes()==expected and not (changed/dockerfile).exists()
assert (changed/link).is_symlink() and os.readlink(changed/link)=='README.md'
state=git(changed,'status','--porcelain','--',readme,dockerfile,link)[1].decode().splitlines()
assert 'M  '+readme in state and 'D  '+dockerfile in state and '?? '+link in state,state
expected_ignore=(repo/'.gitignore').read_bytes()+b'\npublic-overlay-control.tmp\n'
(repo/'.gitignore').write_bytes(expected_ignore)
(repo/'.gitattributes').write_text('*.txt text\n')
attributes,status,_,error=capture(repo,'root-attributes')
assert status==23,error.decode(errors='replace')
_,changed_attributes=receive(attributes,'received')
assert (changed_attributes/'.gitignore').read_bytes()==expected_ignore
assert (changed_attributes/'.gitattributes').read_bytes()==b'*.txt text\n'
unsafe='workloads/qbittorrent-housekeeper/README.index.md'
(repo/unsafe).symlink_to('../../site-notifications/.env')
git(repo,'add','--sparse','--',unsafe)
(repo/unsafe).unlink();(repo/unsafe).write_text('public working file\n')
assert git(repo,'ls-files','--stage','--',unsafe)[1].startswith(b'120000 ')
refused,status,_,error=capture(repo,'unsafe-index-link')
assert status==1 and b'Public source link leaves the admitted tree' in error,error.decode(errors='replace')
assert not (refused/'admitted').exists() and not (refused/'payload.tar').exists()
git(repo,'reset','--quiet','--',unsafe);(repo/unsafe).unlink()
missing=control/'missing';missing.mkdir(mode=0o700)
git(missing,'init','--quiet')
git(missing,'bundle','unbundle',str(payload/'metadata.bundle'))
oid=git(repo,'rev-parse',oracle)[1].decode().strip()
inventory=git(repo,'cat-file','--batch-all-objects','--batch-check=%(objectname) %(objecttype)')[1].decode().splitlines()
public=[line.split()[0] for line in inventory if line.endswith(' blob') and not line.startswith(oid+' ')]
pack=git(repo,'pack-objects','--no-reuse-delta','--stdout',data=('\n'.join(public)+'\n').encode())[1]
git(missing,'index-pack','--stdin',data=pack)
git(missing,'update-ref','HEAD',source_head)
(missing/'tools/cloud').mkdir(parents=True)
shutil.copyfile(root/'tools/cloud/env.sh',missing/'tools/cloud/env.sh')
assert git(missing,'cat-file','-e',oracle,good=False)[0]!=0
negative,status,_,error=capture(missing,'missing-public')
assert status==1 and b'Missing admitted public object' in error,error.decode(errors='replace')
assert not (negative/'admitted').exists() and not (negative/'payload.tar').exists()
cancelled,status,_,error=capture(repo,'cancelled',interrupt=True,ignore_term=True)
assert status==143,error.decode(errors='replace')
print('Native server-source controls passed: real current/history bytes and modes, nine private blobs absent, genuine partial clone/fixture commit, dirty staged deletion/link, pre-auth missing-public failure, original failure/cancellation status and private runtime/group cleanup.')

# Real processes, not Git/SSH/Docker receipts: private launch/clock adapters reach
# each cleanup owner without authentication, Linux admission or a live server.
owner=(root/'tools/cloud/check.sh').read_text().split("<<'SERVER_SOURCE'\n",1)[1].split('\nSERVER_SOURCE',1)[0]
tree=ast.parse(owner)
dispatcher=next(n.args[0].value for n in ast.walk(tree) if isinstance(n,ast.Call) and
    isinstance(n.func,ast.Attribute) and n.func.attr=='write_text' and n.args and
    isinstance(n.args[0],ast.Constant) and isinstance(n.args[0].value,str) and
    n.args[0].value.startswith('import os, pathlib, shlex'))
remote=next(n.value.value for n in ast.parse(dispatcher).body if isinstance(n,ast.Assign) and
    any(isinstance(t,ast.Name) and t.id=='remote' for t in n.targets))

# Exercise the real framed receive and archive boundary, not a transport receipt
# supplied by a fake SSH command. The input pipe stays open for complete data.
def source_transfer_controls(remote_source,label,before=False):
    parsed=ast.parse(remote_source)
    statements=next(n.body for n in parsed.body if isinstance(n,ast.Try))
    start=next(i for i,n in enumerate(statements) if isinstance(n,ast.Assign) and
        any(isinstance(t,ast.Name) and t.id=='payload' for t in n.targets))
    finish=next(i for i,n in enumerate(statements) if isinstance(n,ast.Assign) and
        any(isinstance(t,ast.Name) and t.id=='manifest' for t in n.targets))
    body=ast.Module(body=statements[start:finish],type_ignores=[])
    alarms=[n for n in ast.walk(body) if isinstance(n,ast.Call) and
        isinstance(n.func,ast.Attribute) and isinstance(n.func.value,ast.Name) and
        n.func.value.id=='signal' and n.func.attr=='alarm' and n.args and
        isinstance(n.args[0],ast.Constant) and n.args[0].value==60]
    assert len(alarms)==1,'Receive deadline owner is ambiguous'
    alarms[0].args[0]=ast.Constant(2) # Private copy only; production retains sixty seconds.
    stop=next(n for n in parsed.body if isinstance(n,ast.FunctionDef) and n.name=='stop')
    handlers=next(n for n in parsed.body if isinstance(n,ast.For) and any(
        isinstance(call,ast.Call) and isinstance(call.func,ast.Attribute) and
        call.func.attr=='signal' for call in ast.walk(n)))
    program=ast.unparse(ast.Module(body=[parsed.body[0],stop,handlers],type_ignores=[]))+'\n'
    program+='task=pathlib.Path(__file__).parent/"task"\nos.umask(0o077)\n'
    program+=ast.unparse(body)+'\n(task/"setup-marker").write_text("receive complete\\n")\n'
    expected_names=('source.py','metadata.bundle','public.pack','overlay.tar','manifest.json','attributes','Dockerfile')
    witness=b'public transport witness\n'
    def archive(extra=False):
        output=io.BytesIO()
        with tarfile.open(fileobj=output,mode='w') as wire:
            for name in (*expected_names,*(['unexpected'] if extra else [])):
                entry=tarfile.TarInfo(name);entry.size=len(witness);entry.mode=0o600
                wire.addfile(entry,io.BytesIO(witness))
        return output.getvalue()
    data=archive(); digest=hashlib.sha256(data).hexdigest()
    corrupt=bytes([data[0]^1])+data[1:]
    cases=[('complete-held',data,len(data),digest,True,142 if before else 0,None)]
    if not before:
        extra=archive(True)
        cases += [
            ('short',data[:-1],len(data),digest,False,1,b'Incomplete public source payload'),
            ('corrupt',corrupt,len(data),digest,True,1,b'Public source payload receipt mismatch'),
            ('over-cap',b'',80*1024**2+1,digest,True,1,b'Public source payload exceeds its transport limit'),
            ('unexpected-member',extra,len(extra),hashlib.sha256(extra).hexdigest(),True,1,b'Unexpected public source payload member'),
        ]
    results=[]; deadline=time.monotonic()+15
    for name,wire,length,sha,held,expected_status,reason in cases:
        case=control/(label+'-'+name);case.mkdir(mode=0o700)
        task=case/'task';task.mkdir(mode=0o700)
        executable=case/'receive.py';executable.write_text(program);executable.chmod(0o600)
        process=subprocess.Popen([sys.executable,str(executable),str(length),sha],stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=environment,start_new_session=True,close_fds=True)
        t0=time.monotonic(); pipe_held=False
        try:
            if wire: process.stdin.write(wire);process.stdin.flush()
            if not held: process.stdin.close();process.stdin=None
            status=process.wait(timeout=min(3,max(.001,deadline-time.monotonic())))
            pipe_held=bool(held and process.stdin is not None and not process.stdin.closed)
            if process.stdin is not None: process.stdin.close();process.stdin=None
            output,error=process.communicate(timeout=min(.5,max(.001,deadline-time.monotonic())))
            assert status==expected_status,(name,status,error.decode(errors='replace'))
            if reason: assert reason in error,(name,error.decode(errors='replace'))
            marker=(task/'setup-marker').exists()
            assert marker==(expected_status==0),(name,'Unexpected post-receive setup boundary')
            if held: assert pipe_held,'Input EOF was supplied before the owner returned'
            if expected_status==0:
                assert not (task/'payload.tar').exists()
                assert {p.name for p in task.iterdir()}==set(expected_names)|{'setup-marker'}
                assert all((task/p).read_bytes()==witness and (task/p).stat().st_mode&0o777==0o600 for p in expected_names)
            results.append({'case':name,'status':status,'input_pipe_held_at_exit':pipe_held,
                'post_receive_marker':marker,'elapsed_seconds':time.monotonic()-t0})
        finally:
            if process.stdin is not None: process.stdin.close();process.stdin=None
            if process.poll() is None:
                try: os.killpg(process.pid,signal.SIGTERM)
                except ProcessLookupError: pass
                try: process.communicate(timeout=.5)
                except subprocess.TimeoutExpired:
                    try: os.killpg(process.pid,signal.SIGKILL)
                    except ProcessLookupError: pass
                    process.communicate(timeout=.5)
            else: process.communicate(timeout=.5)
            try: os.killpg(process.pid,0)
            except ProcessLookupError: pass
            else: raise AssertionError('Private source-receive group survived reap')
    return results
transfer_outcomes=source_transfer_controls(remote,'transfer')
print('Server framed transfer controls passed: '+json.dumps(transfer_outcomes))
witness='''import os,pathlib,signal,sys,time
signal.signal(signal.SIGTERM,signal.SIG_IGN)
(pathlib.Path(sys.argv[1])/'witness.pid').write_text(str(os.getpid()))
time.sleep(30)
'''
def process_control(label,body,call):
    case=control/label;case.mkdir(mode=0o700)
    program=case/'owner.py'
    program.write_text('import os,pathlib,shlex,signal,subprocess,sys,time\n'
        +'witness='+repr(witness)+'\ncase=pathlib.Path(sys.argv[1])\n'
        +'env='+repr(environment)+'\n'+body+'\n'+call+'\n')
    t0=time.monotonic()
    try:
        status,_,error=run([sys.executable,str(program),str(case)],good=False)
        assert time.monotonic()-t0<4,'Cleanup outlived its private shortened controller bound'
        pid=int((case/'witness.pid').read_text())
        try: os.kill(pid,0)
        except ProcessLookupError: pass
        else: raise AssertionError('TERM-ignored process survived cleanup')
        return status,error
    finally:
        if (case/'witness.pid').exists():
            try: os.killpg(int((case/'witness.pid').read_text()),signal.SIGKILL)
            except ProcessLookupError: pass
git_owner=ast.unparse(next(n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name=='git'))
launch="command = ['git', '-c', 'core.hooksPath=/dev/null', '-c', 'core.fsmonitor=false', *args]"
assert git_owner.count(launch)==1
git_owner=git_owner.replace(launch,"command = [sys.executable, '-c', witness, str(case)]")
git_owner=git_owner.replace('timeout=60','timeout=0.2').replace('timeout=3','timeout=0.15').replace('time.monotonic() + 2','time.monotonic() + 0.5')
status,error=process_control('git-term-ignored',git_owner,'git(case,[])')
assert status!=0 and b'TimeoutExpired' in error,error.decode(errors='replace')
remote_owner=ast.unparse(next(n for n in ast.parse(remote).body if isinstance(n,ast.FunctionDef) and n.name=='run'))
# The resource branch is outside this process-lifetime control; it stays intact in production.
remote_tree=ast.parse(remote_owner)
resource=remote_tree.body[0].body[3].body[0].body[1]
assert isinstance(resource,ast.If)
resource.test=ast.Constant(False)
remote_owner=ast.unparse(remote_tree).replace('timeout=1','timeout=0.05').replace('timeout=3','timeout=0.15').replace('time.monotonic() + 2','time.monotonic() + 0.5')
status,error=process_control('remote-term-ignored',remote_owner,"run([sys.executable,'-c',witness,str(case)],0.2)")
assert status!=0 and b'Server development stage exceeded its deadline' in error,error.decode(errors='replace')
ssh_tree=ast.parse(dispatcher)
for node in ast.walk(ssh_tree):
    if isinstance(node,ast.Call) and isinstance(node.func,ast.Attribute) and node.func.attr=='Popen':
        node.args[0]=ast.parse("[sys.executable,'-c',witness,str(case)]",mode='eval').body
ssh_owner=ast.unparse(ssh_tree).replace('timeout=2880','timeout=0.2').replace('timeout=5','timeout=0.15').replace('timeout=3','timeout=0.15').replace('time.monotonic() + 2','time.monotonic() + 0.5')
status,error=process_control('ssh-term-ignored',"(case/'payload').write_text('public process control\\n')\nsys.argv=[sys.argv[0],str(case/'payload')]\n"+ssh_owner,'')
assert status==124 and b'Server development SSH stage timed out' in error,error.decode(errors='replace')
print('Native TERM-ignored cleanup controls passed for source Git, remote command and local SSH owners; no transport or resource acceptance is implied.')

# The daemon's error status is not an absence receipt. Execute the actual
# remote finally with a private CLI double; it never reaches a Docker daemon.
def docker_cleanup_controls(remote_source,label):
    final=next(n.finalbody for n in ast.parse(remote_source).body if isinstance(n,ast.Try))
    body=ast.unparse(ast.Module(body=final,type_ignores=[]))
    outcomes=[]
    for scenario in ('absent','inspect-daemon','remove-failed'):
        case=control/(label+'-'+scenario);case.mkdir(mode=0o700)
        task=case/'task';task.mkdir(mode=0o700);(task/'evidence').write_text('owned recovery evidence\n')
        bins=case/'bin';bins.mkdir(mode=0o700)
        docker=bins/'docker'
        docker.write_text('#!'+sys.executable+'\n'+"""import json,os,pathlib,sys
case=pathlib.Path(os.environ['SERVER_DOCKER_CASE'])
with (case/'calls').open('a') as output:
    output.write(json.dumps({'argv':sys.argv[1:],'pid':os.getpid(),'pgid':os.getpgrp()})+'\\n')
scenario=os.environ['SERVER_DOCKER_SCENARIO']
if sys.argv[1:3]==['rm','--force']:
    if scenario=='remove-failed': print('Docker removal failed',file=sys.stderr);sys.exit(7)
    sys.exit(0)
if sys.argv[1:3]==['container','inspect']:
    message='Cannot connect to the Docker daemon' if scenario=='inspect-daemon' else 'Error response from daemon: No such container: '+sys.argv[3]
    print(message,file=sys.stderr);sys.exit(1)
sys.exit(92)
""")
        docker.chmod(0o700)
        lock=case/'owner.lock'
        program=case/'cleanup.py'
        program.write_text('import os,pathlib,shutil,subprocess,sys\n'
            +'task=pathlib.Path('+repr(str(task))+')\ncontainer="owned-cleanup"\n'
            +'lock=os.open('+repr(str(lock))+',os.O_CREAT|os.O_RDWR,0o600)\n'+body+'\n')
        env=environment|{'PATH':str(bins)+os.pathsep+environment['PATH'],
            'SERVER_DOCKER_CASE':str(case),'SERVER_DOCKER_SCENARIO':scenario}
        status,_,error=run([sys.executable,str(program)],env=env,good=False)
        calls=[json.loads(row) for row in (case/'calls').read_text().splitlines()]
        assert [row['argv'][:2] for row in calls]==[['rm','--force'],['container','inspect']],calls
        for row in calls:
            try: os.kill(row['pid'],0)
            except ProcessLookupError: pass
            else: raise AssertionError('Private Docker command survived cleanup')
        assert lock.is_file(),'Cleanup removed its private owner-lock evidence'
        retained=(task/'evidence').is_file()
        outcomes.append({'case':scenario,'status':status,'retained':retained})
        if scenario=='absent': assert status==0 and not task.exists(),error.decode(errors='replace')
    return outcomes
cleanup_outcomes=docker_cleanup_controls(remote,'cleanup')
assert all(result['status']!=0 and result['retained'] for result in cleanup_outcomes[1:]),cleanup_outcomes
print('Server cleanup status controls passed: '+json.dumps(cleanup_outcomes))
SERVER_HANDOFF_TEST
