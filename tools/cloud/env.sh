#!/usr/bin/env bash
# Source before running workload commands in a new cloud shell. Mac tools stay native.
CLOUD_NODE_VERSION=26.9.0
CLOUD_RUST_VERSION=1.94.0
CLOUD_GO_VERSION=1.26.7
CLOUD_SPACETIME_VERSION=2.6.0
CLOUD_CMAKE_VERSION=4.3.2
CLOUD_TAILSCALE_VERSION=1.102.4
CLOUD_ANDROID_COMMAND_TOOLS=15859902
CLOUD_ANDROID_PLATFORM=35
CLOUD_ANDROID_BUILD_TOOLS=34.0.0
CLOUD_ANDROID_NDK=27.1.12297006
export PATH="$HOME/.local/share/ops-cloud/python/bin:$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
if [[ "$(uname -s)" == Linux ]]; then
  export PATH="$HOME/.local/share/ops-cloud/node/bin:$HOME/.local/share/ops-cloud/go/bin:$HOME/.local/share/ops-cloud/cmake/bin:$HOME/.local/share/ops-cloud/tailscale:$PATH"
  export RUSTUP_TOOLCHAIN="$CLOUD_RUST_VERSION"
  if [[ -z "${TICKET_BRAVE_BIN:-}" && -x "$HOME/.local/share/ops-cloud/brave/brave" ]]; then
    export TICKET_BRAVE_BIN="$HOME/.local/share/ops-cloud/brave/brave"
  fi
fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"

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
    local jdk
    for jdk in /usr/lib/jvm/java-17-openjdk-* /usr/lib/jvm/temurin-17-*; do
      if [[ -x "$jdk/bin/java" ]]; then export JAVA_HOME="$jdk"; break; fi
    done
    export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/.local/share/ops-cloud/android-sdk}}"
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
