#!/usr/bin/env bash
# Source before running workload commands in a new cloud shell. Mac tools stay native.
CLOUD_NODE_VERSION=26.9.0
CLOUD_RUST_VERSION=1.94.0
CLOUD_GO_VERSION=1.26.7
CLOUD_SPACETIME_VERSION=2.6.0
CLOUD_CMAKE_VERSION=4.3.2
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
if [[ "$(uname -s)" == Linux ]]; then
  export PATH="$HOME/.local/share/ops-cloud/node/bin:$HOME/.local/share/ops-cloud/go/bin:$HOME/.local/share/ops-cloud/cmake/bin:$PATH"
  export RUSTUP_TOOLCHAIN="$CLOUD_RUST_VERSION"
  if [[ -z "${TICKET_BRAVE_BIN:-}" && -x "$HOME/.local/share/ops-cloud/brave/brave" ]]; then
    export TICKET_BRAVE_BIN="$HOME/.local/share/ops-cloud/brave/brave"
  fi
fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"

cloud_components() {
  case "${1:-all}" in
    all) printf '%s\n' ticket train satiksme tuvuma housekeeper logging infra automation ;;
    ticket-web|ticket|train|satiksme|tuvuma|housekeeper|logging|infra|automation) printf '%s\n' "$1" ;;
    *) printf 'Usage: %s [all|ticket-web|ticket|train|satiksme|tuvuma|housekeeper|logging|infra|automation]\n' "$0" >&2; return 2 ;;
  esac
}

require_tool() {
  command -v "$1" >/dev/null || { printf 'Missing prerequisite: %s\n' "$1" >&2; return 1; }
}

require_brave() {
  [[ -x "${TICKET_BRAVE_BIN:-/usr/bin/brave-browser}" ]] ||
    [[ -x '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser' ]] ||
    { echo 'Missing prerequisite: Brave (required for Ticket loopback browser checks).' >&2; return 1; }
}
