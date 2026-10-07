#!/usr/bin/env bash
# Source before running workload commands in a new cloud shell. Mac tools stay native.
CLOUD_NODE_VERSION=26.9.0
CLOUD_RUST_VERSION=1.94.0
CLOUD_GO_VERSION=1.26.7
CLOUD_SPACETIME_VERSION=2.6.0
CLOUD_CMAKE_VERSION=4.3.2
CLOUD_BINARYEN_VERSION=130
CLOUD_PYTHON_VERSION=3.14.3
CLOUD_PLAYWRIGHT_VERSION=1.62.0
CLOUD_TAILSCALE_VERSION=1.102.4
CLOUD_JAVA_VERSION=17.0.18
CLOUD_JAVA_BUILD=8
CLOUD_ANDROID_COMMAND_TOOLS=15859902
CLOUD_ANDROID_PLATFORM=35
CLOUD_ANDROID_BUILD_TOOLS=34.0.0
CLOUD_ANDROID_NDK=27.1.12297006
CLOUD_PYTHON_ENV="$HOME/.local/share/ops-cloud/python"
CLOUD_CREDENTIALS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/credentials"
if [[ "$(uname -s)" == Linux ]]; then
  CLOUD_PYTHON_ENV="$HOME/.local/share/ops-cloud/python-$CLOUD_PYTHON_VERSION"
  export PATH="$CLOUD_PYTHON_ENV/bin:$HOME/.local/share/ops-cloud/node/bin:$HOME/.local/share/ops-cloud/go/bin:$HOME/.local/share/ops-cloud/cmake/bin:$HOME/.local/share/ops-cloud/binaryen/bin:$HOME/.local/share/ops-cloud/tailscale:$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
  export RUSTUP_TOOLCHAIN="$CLOUD_RUST_VERSION"
  if [[ -z "${TICKET_BRAVE_BIN:-}" ]]; then
    if command -v brave-browser >/dev/null 2>&1; then
      export TICKET_BRAVE_BIN="$(command -v brave-browser)"
    elif [[ -x "$HOME/.local/share/ops-cloud/brave/brave" ]]; then
      export TICKET_BRAVE_BIN="$HOME/.local/share/ops-cloud/brave/brave"
    fi
  fi
  if [[ -f /etc/codex/network-policy.json ]]; then
    export PLAYWRIGHT_BROWSERS_PATH="${PLAYWRIGHT_BROWSERS_PATH:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/.artifacts/playwright}"
  fi
else
  export PATH="$CLOUD_PYTHON_ENV/bin:$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
fi
export OPS_BROWSER_PYTHON="$CLOUD_PYTHON_ENV/bin/python3"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"

# Explicit consumers only: setup/check must never load private credentials.
# One raw plaintext file per scalar; existing runtime variables remain fallback.
ops_select_credential_file() {
  local pointer="${1}_FILE" file="$CLOUD_CREDENTIALS_DIR/$1"
  if [[ -z "${!pointer:-}" && ( -e "$file" || -L "$file" ) ]]; then
    [[ -f "$file" && ! -L "$file" && -r "$file" && -s "$file" ]] || {
      echo "Unreadable credential file for $1" >&2; return 1;
    }
    chmod 0600 "$file" || return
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
  if [[ "$(uname -s)" == Darwin ]]; then
    export JAVA_HOME="$(/usr/libexec/java_home -v 17)"
    export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
  else
    local jdk gradle_home directory probe
    gradle_home="${GRADLE_USER_HOME:-$HOME/.gradle}"
    # Prepared cloud caches can be readable but unavailable for wrapper locks.
    for directory in "$gradle_home" "$gradle_home"/wrapper/dists/*/*; do
      [[ "$directory" == "$gradle_home" || -d "$directory" ]] || continue
      if ! { mkdir -p "$directory" && probe="$(mktemp "$directory/.ops-write-check.XXXXXX")"; } 2>/dev/null; then
        export GRADLE_USER_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/.gradle"
        if ! { mkdir -p "$GRADLE_USER_HOME" && probe="$(mktemp "$GRADLE_USER_HOME/.ops-write-check.XXXXXX")"; } 2>/dev/null; then
          echo 'Gradle needs a writable user cache; the existing cache and workspace cache are unavailable.' >&2
          return 1
        fi
        rm -f "$probe"
        echo 'Using the native Gradle cache in the workspace; the inherited cache remains intact.'
        break
      fi
      rm -f "$probe"
    done
    for jdk in "$HOME/.local/share/ops-cloud/jdk" /usr/lib/jvm/java-17-openjdk-* /usr/lib/jvm/temurin-17-*; do
      if [[ -x "$jdk/bin/java" ]]; then export JAVA_HOME="$jdk"; break; fi
    done
    export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/.local/share/ops-cloud/android-sdk}}"
    if [[ ! -w "$ANDROID_HOME" ]] &&
       { [[ ! -x "$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin/sdkmanager" ]] ||
         [[ ! -d "$ANDROID_HOME/platforms/android-$CLOUD_ANDROID_PLATFORM" ]] ||
         [[ ! -d "$ANDROID_HOME/build-tools/$CLOUD_ANDROID_BUILD_TOOLS" ]] ||
         [[ ! -d "$ANDROID_HOME/ndk/$CLOUD_ANDROID_NDK/toolchains" ]] ||
         [[ ! -x "$ANDROID_HOME/platform-tools/adb" ]]; }; then
      export ANDROID_HOME="$HOME/.local/share/ops-cloud/android-sdk"
    fi
    if [[ -f /etc/codex/network-policy.json ]]; then
      local java_network_options
      java_network_options="$(python3 - <<'PY'
import os
import shlex
from urllib.parse import urlsplit

try:
    existing = shlex.split(' '.join(os.environ.get(name, '') for name in ('JAVA_TOOL_OPTIONS', '_JAVA_OPTIONS', 'JDK_JAVA_OPTIONS')))
except ValueError:
    raise SystemExit('Malformed inherited Java options.')
def has_property(name):
    return any(option == f'-D{name}' or option.startswith(f'-D{name}=') for option in existing)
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
        print(f'-D{scheme}.proxyHost={proxy.hostname}')
        if not has_property(f'{scheme}.proxyPort'):
            print(f'-D{scheme}.proxyPort={port}')
trust = os.path.expanduser('~/.local/share/ops-cloud/java-cacerts')
if not has_property('javax.net.ssl.trustStore') and os.path.isfile(trust):
    print(f'-Djavax.net.ssl.trustStore={trust}')
PY
)" || return
      if [[ -n "$java_network_options" ]]; then
        export JAVA_TOOL_OPTIONS="${JAVA_TOOL_OPTIONS:-} ${java_network_options//$'\n'/ }"
      fi
    fi
  fi
  export ANDROID_SDK_ROOT="$ANDROID_HOME"
  export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$CLOUD_ANDROID_NDK"
  export PATH="${JAVA_HOME:+$JAVA_HOME/bin:}$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin:$ANDROID_HOME/platform-tools:$PATH"
  if [[ "$(uname -s)" == Darwin && ! -x "$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin/sdkmanager" ]]; then
    local candidate
    for candidate in "$ANDROID_HOME"/cmdline-tools/*/bin/sdkmanager; do
      if [[ -x "$candidate" ]]; then export PATH="$(dirname "$candidate"):$PATH"; break; fi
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
