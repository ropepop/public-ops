#!/usr/bin/env bash
# Source before running workload commands in a new cloud shell. Mac tools stay native.
CLOUD_NODE_VERSION=26.12.1
CLOUD_GO_VERSION=1.26.10
CLOUD_SPACETIME_VERSION=2.6.0
CLOUD_BINARYEN_VERSION=130
CLOUD_PYTHON_VERSION=3.14.3
CLOUD_PLAYWRIGHT_VERSION=1.62.0
CLOUD_REQUESTS_VERSION=2.32.3
CLOUD_TAILSCALE_VERSION=1.102.4
CLOUD_JAVA_VERSION=17.0.18
CLOUD_JAVA_BUILD=8
CLOUD_ANDROID_COMMAND_TOOLS=15859902
CLOUD_ANDROID_PLATFORM=35
CLOUD_ANDROID_BUILD_TOOLS=34.0.0
CLOUD_ANDROID_NDK=27.1.12297006
CLOUD_ENV_DIR="${BASH_SOURCE[0]%/*}"; [[ "$CLOUD_ENV_DIR" != "${BASH_SOURCE[0]}" ]] || CLOUD_ENV_DIR=.
# Ordinary native children never receive a Cursor deployment lock descriptor.
ops_native() (
  [[ ! "${ops_cursor_lock_fd:-}" =~ ^[0-9]+$ ]] || eval "exec ${ops_cursor_lock_fd}>&-"
  unset ops_cursor_lock_fd OPS_CLOUD_CURSOR_LOCK_FD
  "$@"
)
cloud_public_tool() (
  local runtime_input
  for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done
  unset ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN
  ops_native "$@"
)
cloud_writable_directory() {
  local directory probe
  for directory in "$@"; do
    if { [[ ! -L "$directory" ]] && cloud_public_tool mkdir -p "$directory" && probe="$(cloud_public_tool mktemp "$directory/.ops-write-check.XXXXXX")"; } 2>/dev/null; then
      cloud_public_tool rm -f "$probe" || return
      printf '%s\n' "$directory"
      return 0
    fi
  done
  echo 'Public tool storage needs a writable user or workspace directory.' >&2
  return 1
}
cloud_go_caches() {
  local locations build_cache module_cache
  locations="$(GOTOOLCHAIN=local GOENV=off cloud_public_tool go env GOHOSTOS GOCACHE GOMODCACHE 2>/dev/null)" || return 0
  [[ "$locations" == linux$'\n'* ]] || return 0
  locations="${locations#*$'\n'}"
  build_cache="${locations%%$'\n'*}"; module_cache="${locations#*$'\n'}"
  [[ "$build_cache" == /* && "$module_cache" == /* && "$module_cache" != *$'\n'* ]] || return 0
  GOCACHE="$(cloud_writable_directory "$build_cache" "$CLOUD_WORKSPACE_TOOLS/go-build")" || return
  module_cache="$(cloud_writable_directory "$module_cache/cache/download" "$CLOUD_WORKSPACE_TOOLS/go-mod/cache/download")" || return
  export GOCACHE GOMODCACHE="${module_cache%/cache/download}"
}
cloud_npm_cache() {
  local locations cache logs writable
  locations="$(cloud_public_tool npm config get cache logs-dir)" || return
  [[ "$locations" == cache=/*$'\n'logs-dir=* ]] || { echo 'npm did not report its cache and log directories.' >&2; return 1; }
  cache="${locations%%$'\n'*}"; cache="${cache#cache=}"
  logs="${locations#*$'\n'logs-dir=}"
  [[ "$logs" == null || ( "$logs" == /* && "$logs" != *$'\n'* ) ]] || { echo 'npm needs an absolute log directory.' >&2; return 1; }
  writable="$(cloud_writable_directory "$cache/_cacache/tmp" "$CLOUD_WORKSPACE_TOOLS/npm/_cacache/tmp")" || return
  export npm_config_cache="${writable%/_cacache/tmp}"
  [[ "$logs" != null ]] || logs="$npm_config_cache/_logs"
  writable="$(cloud_writable_directory "$logs" "$CLOUD_WORKSPACE_TOOLS/npm/_logs")" || return
  [[ "$writable" == "$logs" ]] || export npm_config_logs_dir="$writable"
}
cloud_ubuntu_amd64_host() (
  local runtime_input
  for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done
  [[ "$(ops_native uname -m)" == x86_64 && "$(ops_native python3 -c 'import platform; r=platform.freedesktop_os_release(); print(r.get("ID", ""), r.get("VERSION_ID", ""))')" == 'ubuntu 24.04' ]]
)
CLOUD_PYTHON_ENV="$HOME/.local/share/ops-cloud/python"
CLOUD_HOME_TOOLS="$HOME/.local/share/ops-cloud"
CLOUD_WORKSPACE_TOOLS="$(cd "$CLOUD_ENV_DIR/../.." && pwd)/.artifacts/ops-cloud"
CLOUD_CREDENTIALS_DIR="$(cd "$CLOUD_ENV_DIR" && pwd)/credentials"
if [[ "$(ops_native uname -s)" == Linux ]]; then
  CLOUD_PYTHON_ENV="$HOME/.local/share/ops-cloud/python-$CLOUD_PYTHON_VERSION"
  export PATH="$CLOUD_PYTHON_ENV/bin:$HOME/.local/share/ops-cloud/node/bin:$HOME/.local/share/ops-cloud/go/bin:$HOME/.local/share/ops-cloud/binaryen/bin:$HOME/.local/share/ops-cloud/tailscale:$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
  # Workspace installs supplement prepared tools; a read-only cache is still useful.
  if [[ -x "$CLOUD_WORKSPACE_TOOLS/python-$CLOUD_PYTHON_VERSION/bin/python3" ]] &&
     [[ "$(cloud_public_tool "$CLOUD_WORKSPACE_TOOLS/python-$CLOUD_PYTHON_VERSION/bin/python3" --version 2>/dev/null)" == "Python $CLOUD_PYTHON_VERSION" ]]; then
    CLOUD_PYTHON_ENV="$CLOUD_WORKSPACE_TOOLS/python-$CLOUD_PYTHON_VERSION"
    export PATH="$CLOUD_PYTHON_ENV/bin:$PATH"
  fi
  if [[ -x "$CLOUD_WORKSPACE_TOOLS/node/bin/node" && "$(cloud_public_tool node --version 2>/dev/null || true)" != "v$CLOUD_NODE_VERSION" ]]; then
    export PATH="$CLOUD_WORKSPACE_TOOLS/node/bin:$PATH"
  fi
  if [[ -x "$CLOUD_WORKSPACE_TOOLS/go/bin/go" && "$(cloud_public_tool go version 2>/dev/null || true)" != *"go$CLOUD_GO_VERSION "* ]]; then
    export PATH="$CLOUD_WORKSPACE_TOOLS/go/bin:$PATH"
  fi
  if [[ -x "$CLOUD_HOME_TOOLS/spacetime-$CLOUD_SPACETIME_VERSION/spacetime" || -x "$CLOUD_WORKSPACE_TOOLS/spacetime-$CLOUD_SPACETIME_VERSION/spacetime" ]] &&
     [[ "$(cloud_public_tool spacetime --version 2>/dev/null || true)" != *"tool version $CLOUD_SPACETIME_VERSION;"* ]]; then
    for spacetime_dir in "$CLOUD_HOME_TOOLS/spacetime-$CLOUD_SPACETIME_VERSION" "$CLOUD_WORKSPACE_TOOLS/spacetime-$CLOUD_SPACETIME_VERSION"; do
      if [[ -x "$spacetime_dir/spacetime" && -x "$spacetime_dir/spacetimedb-standalone" &&
            "$(cloud_public_tool "$spacetime_dir/spacetime" --version 2>/dev/null || true)" == *"tool version $CLOUD_SPACETIME_VERSION;"* ]]; then
        export PATH="$spacetime_dir:$PATH"
        break
      fi
    done
    unset spacetime_dir
  fi
  if [[ -x "$CLOUD_WORKSPACE_TOOLS/go/bin/go" || -d "$CLOUD_WORKSPACE_TOOLS/go-build" || -d "$CLOUD_WORKSPACE_TOOLS/go-mod" ]]; then
    cloud_go_caches || return
  fi
  [[ ! -d "$CLOUD_WORKSPACE_TOOLS/npm" ]] || cloud_npm_cache || return
  if [[ -z "${TICKET_BRAVE_BIN:-}" ]]; then
    if command -v brave-browser >/dev/null 2>&1; then
      export TICKET_BRAVE_BIN="$(command -v brave-browser)"
    elif [[ -x "$HOME/.local/share/ops-cloud/brave/brave" ]]; then
      export TICKET_BRAVE_BIN="$HOME/.local/share/ops-cloud/brave/brave"
    elif [[ -x "$CLOUD_WORKSPACE_TOOLS/brave/brave" ]]; then
      export TICKET_BRAVE_BIN="$CLOUD_WORKSPACE_TOOLS/brave/brave"
    fi
  fi
  if [[ -f /etc/codex/network-policy.json ]]; then
    export PLAYWRIGHT_BROWSERS_PATH="${PLAYWRIGHT_BROWSERS_PATH:-$(cd "$CLOUD_ENV_DIR/../.." && pwd)/.artifacts/playwright}"
  fi
else
  export PATH="$CLOUD_PYTHON_ENV/bin:$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
fi
export OPS_BROWSER_PYTHON="$CLOUD_PYTHON_ENV/bin/python3"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"

# This access prerequisite must work without profile provisioning or private inputs.
# Its optional private argument is a same-description copy of a held deployment
# lock; only the installer Python receives it, and ordinary children close it.
ops_ensure_tailscale() (
  set +x
  local ops_cursor_lock_fd="${1:-}"
  for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done
  [[ "$(ops_native uname -s)" == Linux && ! -f /etc/codex/network-policy.json ]] || return 0
  require_tool python3 || return
  python3 - "$CLOUD_TAILSCALE_VERSION" "${BASH_SOURCE[0]}" "$(ops_native uname -m)" "$ops_cursor_lock_fd" <<'PY'
import fcntl, os, pathlib, shutil, signal, stat, subprocess, sys, tempfile, time
version = sys.argv[1]
repo = pathlib.Path(sys.argv[2]).resolve().parents[2]
home = pathlib.Path.home()
cache = home / '.local/share/ops-cloud/tailscale'
lock_dir = home / '.local/state/ops-cloud/tailscale'
os.umask(0o077)
def stop(signum, frame):
    raise SystemExit(128 + signum)
for signum in (signal.SIGTERM, signal.SIGHUP):
    signal.signal(signum, stop)

def ready(directory=None):
    for name in ('tailscale', 'tailscaled'):
        executable = str(directory / name) if directory else shutil.which(name)
        if not executable:
            return False
        try:
            result = subprocess.run([executable, '--version'], capture_output=True, text=True, timeout=5)
            if result.returncode or result.stdout.split()[0] != version:
                return False
        except (OSError, IndexError, subprocess.TimeoutExpired):
            return False
    return True

# A supplied lock is adopted before any child process; standalone keeps its early exit.
if not sys.argv[4] and ready():
    raise SystemExit(0)

def owned_directory(path, private=False):
    if os.path.commonpath([path.resolve(), repo]) == str(repo):
        raise SystemExit('Tailscale installation and lock must be outside the repository.')
    if path.is_symlink():
        raise SystemExit('Tailscale installation cannot use linked directories.')
    path.mkdir(exist_ok=True, mode=0o700)
    if not path.is_dir() or path.stat().st_uid != os.getuid():
        raise SystemExit('Tailscale installation directory has another owner or type.')
    if private:
        path.chmod(0o700)

for path in (home / '.local', home / '.local/state', lock_dir.parent, lock_dir):
    owned_directory(path, private=path in (lock_dir.parent, lock_dir))
def acquire_lock():
    text = sys.argv[4]
    lock = lock_dir / 'runner.lock'
    if text:
        if not text.isdigit() or str(int(text)) != text or int(text) <= 2:
            raise SystemExit('Tailscale installation lock is unavailable.')
        src = int(text)
        try:
            meta, held = os.lstat(lock), os.fstat(src)
            if (not stat.S_ISREG(meta.st_mode) or meta.st_uid != os.getuid() or stat.S_IMODE(meta.st_mode) != 0o600
                    or (held.st_dev, held.st_ino) != (meta.st_dev, meta.st_ino)):
                raise ValueError()
            # The caller must already hold it: a fresh description sees contention,
            # while the supplied same-description copy does not.
            probe = os.open(lock, os.O_RDONLY | os.O_NOFOLLOW)
            try:
                fcntl.flock(probe, fcntl.LOCK_EX | fcntl.LOCK_NB)
                raise ValueError()
            except BlockingIOError:
                pass
            finally:
                os.close(probe)
            fcntl.flock(src, fcntl.LOCK_EX | fcntl.LOCK_NB)
            # The kernel chooses a free close-on-exec number; caller descriptors stay intact.
            fd = fcntl.fcntl(src, fcntl.F_DUPFD_CLOEXEC, 3)
        except (OSError, ValueError):
            raise SystemExit('Tailscale installation lock is unavailable.')
        os.close(src)
        return fd
    if lock.exists() or lock.is_symlink():
        if lock.is_symlink() or not lock.is_file() or lock.stat().st_uid != os.getuid():
            raise SystemExit('Tailscale installation lock is not a private regular file.')
    fd = os.open(lock, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    os.fchmod(fd, 0o600)
    os.set_inheritable(fd, False)
    deadline = time.monotonic() + 30
    while True:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            return fd
        except BlockingIOError:
            if time.monotonic() >= deadline:
                os.close(fd)
                raise SystemExit('Tailscale installation lock deadline expired.')
            time.sleep(0.1)
held_fd = acquire_lock()
try:
    if ready():
        raise SystemExit(0)
    for name in ('curl', 'tar', 'sha256sum'):
        if not shutil.which(name):
            raise SystemExit('Missing prerequisite: ' + name)
    arch = sys.argv[3]
    pins = {
        'x86_64': ('amd64', '50748df1045e60b5b695f19f4c56b0da36c019948b440fb456b6584a50f0d8b9'),
        'aarch64': ('arm64', '9dd1e6a592a014bbaea0103167ffe299adeda4ba14e078ce9c2895364f6c4c3f'),
        'arm64': ('arm64', '9dd1e6a592a014bbaea0103167ffe299adeda4ba14e078ce9c2895364f6c4c3f'),
    }
    if arch not in pins:
        raise SystemExit('Supported Linux architectures: x86_64 or aarch64.')
    architecture, checksum = pins[arch]
    for path in (home / '.local/share', cache.parent, cache):
        owned_directory(path, private=path in (cache.parent, cache))
    for name in ('tailscale', 'tailscaled'):
        destination = cache / name
        if destination.exists() or destination.is_symlink():
            if destination.is_symlink() or not destination.is_file() or destination.stat().st_uid != os.getuid():
                raise SystemExit('Tailscale cache executable has another owner or type.')
    with tempfile.TemporaryDirectory(prefix='.tailscale-install-', dir=cache.parent) as temporary:
        stage = pathlib.Path(temporary)
        archive = stage / f'tailscale_{version}_{architecture}.tgz'
        def run(command, message, **options):
            try:
                subprocess.run(command, check=True, capture_output=True, timeout=65, **options)
            except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
                raise SystemExit(message)
        run(['curl', '-fsSL', '--connect-timeout', '10', '--max-time', '60',
             'https://pkgs.tailscale.com/stable/' + archive.name, '-o', str(archive)],
            'Tailscale download failed.')
        run(['sha256sum', '--check', '-'], 'Tailscale archive checksum failed.',
            input=f'{checksum}  {archive}\n'.encode())
        run(['tar', '-xzf', str(archive), '--strip-components=1', '-C', str(stage)],
            'Tailscale archive extraction failed.')
        if not ready(stage):
            raise SystemExit('Tailscale archive executables do not match the pinned version.')
        # Publish verified executables atomically while the access lock excludes users.
        for name in ('tailscale', 'tailscaled'):
            executable = stage / name
            if executable.is_symlink() or not stat.S_ISREG(executable.stat().st_mode):
                raise SystemExit('Tailscale archive executable is not a regular file.')
            executable.chmod(0o755)
            os.replace(executable, cache / name)
finally:
    os.close(held_fd)
PY
)

# Explicit consumers only: setup/check must never load private credentials.
# One raw plaintext file per scalar; existing runtime variables remain fallback.
ops_select_credential_file() {
  local pointer="${1}_FILE" file="$CLOUD_CREDENTIALS_DIR/$1"
  if [[ -z "${!pointer:-}" && ( -e "$file" || -L "$file" ) ]]; then
    [[ -f "$file" && ! -L "$file" && -r "$file" && -s "$file" ]] || {
      echo "Unreadable credential file for $1" >&2; return 1;
    }
    ops_native chmod 0600 "$file" || return
    export "$pointer=$file"
  fi
}

ops_load_credential() {
  set +x
  local name="$1" pointer="${1}_FILE" file value
  ops_select_credential_file "$name" || return
  file="${!pointer:-$HOME/.config/ops/$name}"
  if [[ -n "${!pointer:-}" || -e "$file" || -L "$file" ]]; then
    [[ -f "$file" && ! -L "$file" && -r "$file" ]] || {
      echo "Unreadable credential file for $name" >&2; return 1;
    }
    value="$(< "$file")"
    [[ -n "$value" ]] || { echo "Empty credential file for $name" >&2; return 1; }
    export "$name=$value"
  fi
}

cloud_components() {
  case "${1:-all}" in
    all) printf '%s\n' ticket train satiksme tuvuma housekeeper logging infra automation pixel-android pixel-runtime pixel-access pixel-tools ;;
    pixel) printf '%s\n' pixel-android pixel-runtime pixel-access pixel-tools ;;
    ticket-web|ticket|train|satiksme|tuvuma|housekeeper|logging|infra|automation|pixel-android|pixel-runtime|pixel-access|pixel-tools|pixel-keyboard-container) printf '%s\n' "$1" ;;
    *) printf 'Usage: %s [all|ticket-web|ticket|train|satiksme|tuvuma|housekeeper|logging|infra|automation|pixel|pixel-android|pixel-runtime|pixel-access|pixel-tools|pixel-keyboard-container]\n' "$0" >&2; return 2 ;;
  esac
}

pixel_environment() {
  if [[ "$(ops_native uname -s)" == Darwin ]]; then
    export JAVA_HOME="$(ops_native /usr/libexec/java_home -v 17)"
    export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
  else
    local jdk jdk_version gradle_home directory probe android_home selected_sdk=''
    gradle_home="${GRADLE_USER_HOME:-$HOME/.gradle}"
    # Prepared cloud caches can be readable but unavailable for wrapper locks.
    for directory in "$gradle_home" "$gradle_home"/wrapper/dists/*/*; do
      [[ "$directory" == "$gradle_home" || -d "$directory" ]] || continue
      if ! { ops_native mkdir -p "$directory" && probe="$(ops_native mktemp "$directory/.ops-write-check.XXXXXX")"; } 2>/dev/null; then
        export GRADLE_USER_HOME="$(cd "$CLOUD_ENV_DIR/../.." && pwd)/.gradle"
        if ! { ops_native mkdir -p "$GRADLE_USER_HOME" && probe="$(ops_native mktemp "$GRADLE_USER_HOME/.ops-write-check.XXXXXX")"; } 2>/dev/null; then
          echo 'Gradle needs a writable user cache; the existing cache and workspace cache are unavailable.' >&2
          return 1
        fi
        ops_native rm -f "$probe"
        echo 'Using the native Gradle cache in the workspace; the inherited cache remains intact.'
        break
      fi
      ops_native rm -f "$probe"
    done
    for jdk in "${JAVA_HOME:-}" "$CLOUD_HOME_TOOLS/jdk" "$CLOUD_WORKSPACE_TOOLS/jdk" /usr/lib/jvm/java-17-openjdk-* /usr/lib/jvm/temurin-17-*; do
      if [[ -n "$jdk" && -x "$jdk/bin/java" && -x "$jdk/bin/javac" ]] &&
         jdk_version="$(cloud_public_tool "$jdk/bin/javac" -version 2>&1)" && [[ "$jdk_version" =~ (^|$'\n')javac\ 17\. ]]; then
        export JAVA_HOME="$jdk"; break
      fi
    done
    android_home="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$CLOUD_HOME_TOOLS/android-sdk}}"
    for directory in "$android_home" "$CLOUD_HOME_TOOLS/android-sdk" "$CLOUD_WORKSPACE_TOOLS/android-sdk"; do
      if { [[ -x "$directory/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin/sdkmanager" &&
              -d "$directory/platforms/android-$CLOUD_ANDROID_PLATFORM" &&
              -d "$directory/build-tools/$CLOUD_ANDROID_BUILD_TOOLS" &&
              ( "${1:-0}" == 0 || -d "$directory/ndk/$CLOUD_ANDROID_NDK/toolchains" ) &&
              -x "$directory/platform-tools/adb" ]] ||
           { [[ -d "$directory" ]] && cloud_writable_directory "$directory" >/dev/null; }; } 2>/dev/null; then
        selected_sdk="$directory"; break
      fi
    done
    [[ -n "$selected_sdk" ]] || selected_sdk="$(cloud_writable_directory "$android_home" "$CLOUD_HOME_TOOLS/android-sdk" "$CLOUD_WORKSPACE_TOOLS/android-sdk")" || return
    export ANDROID_HOME="$selected_sdk"
    local java_network_options option_variable option java_trust="$CLOUD_HOME_TOOLS/java-cacerts"
    [[ ! -f "$CLOUD_WORKSPACE_TOOLS/java-cacerts" ]] || java_trust="$CLOUD_WORKSPACE_TOOLS/java-cacerts"
    java_network_options="$(cloud_public_tool python3 - "$java_trust" "$CLOUD_HOME_TOOLS/java-cacerts" "$CLOUD_WORKSPACE_TOOLS/java-cacerts" <<'PY'
import os
import shlex
import sys
from urllib.parse import urlsplit

names = ('JAVA_TOOL_OPTIONS', '_JAVA_OPTIONS', 'JDK_JAVA_OPTIONS')
try:
    options = {name: shlex.split(os.environ.get(name, '')) for name in names}
except ValueError:
    raise SystemExit('Malformed inherited Java options.')
existing = [option for values in options.values() for option in values]
def has_property(name):
    return any(option == f'-D{name}' or option.startswith(f'-D{name}=') for option in existing)
android_selectors = ('ANDROID_USER_HOME', 'ANDROID_PREFS_ROOT', 'ANDROID_SDK_HOME')
if not any(name in os.environ for name in (*android_selectors, 'TEST_TMPDIR', 'XDG_CONFIG_HOME')) and not any(has_property(name) for name in (*android_selectors, 'user.home', 'XDG_CONFIG_HOME')):
    print('ANDROID_USER_HOME\t' + os.path.join(os.environ['HOME'], '.android'))
if not os.path.isfile('/etc/codex/network-policy.json'):
    raise SystemExit
for scheme in ('http', 'https'):
    if has_property(f'{scheme}.proxyHost'):
        continue
    value = os.environ.get(f'{scheme.upper()}_PROXY') or os.environ.get(f'{scheme}_proxy') or os.environ.get('HTTP_PROXY') or os.environ.get('http_proxy')
    if value:
        try:
            proxy = urlsplit(value)
            port = proxy.port or (443 if proxy.scheme == 'https' else 80)
        except ValueError:
            raise SystemExit('Managed Java requires a valid inherited HTTP proxy URL.')
        if proxy.scheme not in ('http', 'https') or not proxy.hostname or any(c.isspace() or ord(c) in (34, 39) for c in proxy.hostname):
            raise SystemExit('Managed Java requires a valid inherited HTTP proxy URL.')
        print(f'JAVA_TOOL_OPTIONS\t-D{scheme}.proxyHost={proxy.hostname}')
        if not has_property(f'{scheme}.proxyPort'):
            print(f'JAVA_TOOL_OPTIONS\t-D{scheme}.proxyPort={port}')
trust = sys.argv[1]
prefix = '-Djavax.net.ssl.trustStore='
owned = {prefix + path for path in sys.argv[2:]}
properties = [option for option in existing if option == prefix[:-1] or option.startswith(prefix)]
if os.path.isfile(trust) and all(option in owned for option in properties):
    selected = prefix + trust
    if not properties:
        print('JAVA_TOOL_OPTIONS\t' + shlex.quote(selected))
    else:
        for name, values in options.items():
            configured = [option for option in values if option in owned]
            if configured and configured[-1] != selected:
                print(name + '\t' + shlex.quote(selected))
PY
)" || return
    if [[ -n "$java_network_options" ]]; then
      while IFS=$'\t' read -r option_variable option; do
        if [[ "$option_variable" == ANDROID_USER_HOME ]]; then
          # Never switch away from an existing Android identity directory.
          if [[ -e "$option" || -L "$option" ]]; then
            option="$(cloud_writable_directory "$option")" || return
          else
            option="$(umask 077; cloud_writable_directory "$option" "$CLOUD_WORKSPACE_TOOLS/android-user")" || return
          fi
          export ANDROID_USER_HOME="$option"
        else
          export "$option_variable=${!option_variable:-} $option"
        fi
      done <<< "$java_network_options"
    fi
  fi
  export ANDROID_SDK_ROOT="$ANDROID_HOME"
  export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$CLOUD_ANDROID_NDK"
  export PATH="${JAVA_HOME:+$JAVA_HOME/bin:}$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin:$ANDROID_HOME/platform-tools:$PATH"
  if [[ "$(ops_native uname -s)" == Darwin && ! -x "$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin/sdkmanager" ]]; then
    local candidate
    for candidate in "$ANDROID_HOME"/cmdline-tools/*/bin/sdkmanager; do
      if [[ -x "$candidate" ]]; then export PATH="$(ops_native dirname "$candidate"):$PATH"; break; fi
    done
  fi
}

require_tool() {
  command -v "$1" >/dev/null || { printf 'Missing prerequisite: %s\n' "$1" >&2; return 1; }
}

require_brave() {
  [[ -x "${TICKET_BRAVE_BIN:-/usr/bin/brave-browser}" ]] ||
    [[ -x '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser' ]] ||
    { echo 'Missing prerequisite: Brave (required for Ticket loopback browser checks).' >&2; return 1; }
}
