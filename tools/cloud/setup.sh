#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
source tools/cloud/env.sh
components="$(cloud_components "${1:-all}")"
system="$(uname -s)"
[[ "$system" == Darwin || "$system" == Linux ]] || { echo 'Supported hosts: macOS or Linux.' >&2; exit 1; }

apt_install() {
  command -v apt-get >/dev/null || { echo 'Linux provisioning requires Ubuntu/Debian apt-get.' >&2; exit 1; }
  local privilege=()
  if [[ "$(id -u)" != 0 ]]; then require_tool sudo; privilege=(sudo -n); fi
  "${privilege[@]}" apt-get update -qq
  "${privilege[@]}" env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$@"
}

provision_linux() {
  local native=0 web=0 go_needed=0 brave=0 packages=()
  for component in $components; do
    case "$component" in automation) ;; *) native=1 ;; esac
    case "$component" in ticket-web|ticket|train|satiksme|tuvuma|infra) web=1 ;; esac
    case "$component" in ticket|train|satiksme) go_needed=1 ;; esac
    case "$component" in ticket-web|ticket) brave=1 ;; esac
  done
  for pair in git:git python3:python3 make:make curl:curl jq:jq tar:tar xz:xz-utils openssl:openssl; do
    command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
  done
  if [[ "$native" == 1 ]]; then
    for pair in cc:build-essential pkg-config:pkg-config cmake:cmake; do
      command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
    done
    dpkg-query -W -f='${Status}' libssl-dev 2>/dev/null | grep -q 'install ok installed' || packages+=(libssl-dev)
    dpkg-query -W -f='${Status}' libgomp1 2>/dev/null | grep -q 'install ok installed' || packages+=(libgomp1)
  fi
  [[ "${#packages[@]}" == 0 ]] || apt_install ca-certificates "${packages[@]}"
  local cache arch target go_arch go_hash
  cache="$(mktemp -d "${TMPDIR:-/tmp}/ops-cloud-install.XXXXXX")"
  mkdir -p "$HOME/.local/bin" "$HOME/.local/share/ops-cloud"
  trap 'rm -rf "$cache"' RETURN
  case "$(uname -m)" in
    x86_64) arch=x64; target=x86_64-unknown-linux-gnu; go_arch=amd64; go_hash=ffb5f8de10c62550dfddab66b36b57030721e0a44a3218e9e1181d7b59f121ca ;;
    aarch64|arm64) arch=arm64; target=aarch64-unknown-linux-gnu; go_arch=arm64; go_hash=5a4ec883379d51ee9ce1040d5e87f8d35e20387574dd8c947feb01eabc3c1b37 ;;
    *) echo 'Supported Linux architectures: x86_64 or aarch64.' >&2; exit 1 ;;
  esac
  if [[ "$web" == 1 && "$(node --version 2>/dev/null || true)" != "v$CLOUD_NODE_VERSION" ]]; then
    local node_file="node-v$CLOUD_NODE_VERSION-linux-$arch.tar.xz"
    curl -fsSL "https://nodejs.org/dist/v$CLOUD_NODE_VERSION/$node_file" -o "$cache/$node_file"
    curl -fsSL "https://nodejs.org/dist/v$CLOUD_NODE_VERSION/SHASUMS256.txt" -o "$cache/node-checksums"
    (cd "$cache" && grep "  $node_file$" node-checksums | sha256sum --check -)
    mkdir -p "$HOME/.local/share/ops-cloud/node"
    tar -xJf "$cache/$node_file" --strip-components=1 -C "$HOME/.local/share/ops-cloud/node"
  fi
  if [[ "$native" == 1 ]]; then
    if ! command -v rustup >/dev/null; then
      curl -fsSL https://sh.rustup.rs -o "$cache/rustup.sh"
      sh "$cache/rustup.sh" -y --no-modify-path --profile minimal --default-toolchain "$CLOUD_RUST_VERSION"
    fi
    rustup toolchain install "$CLOUD_RUST_VERSION" --profile minimal --component rustfmt --component clippy
    rustup target add wasm32-unknown-unknown --toolchain "$CLOUD_RUST_VERSION"
    if ! spacetime --version 2>/dev/null | grep -q "tool version $CLOUD_SPACETIME_VERSION;"; then
      local spacetime_dir="$HOME/.local/share/spacetime/bin/$CLOUD_SPACETIME_VERSION"
      mkdir -p "$spacetime_dir"
      curl -fsSL "https://github.com/clockworklabs/SpacetimeDB/releases/download/v$CLOUD_SPACETIME_VERSION/spacetime-$target.tar.gz" -o "$cache/spacetime.tar.gz"
      tar -xzf "$cache/spacetime.tar.gz" -C "$spacetime_dir"
      curl -fsSL "https://github.com/clockworklabs/SpacetimeDB/releases/download/v$CLOUD_SPACETIME_VERSION/spacetimedb-update-$target" -o "$cache/spacetime"
      install -m 0755 "$cache/spacetime" "$HOME/.local/bin/spacetime"
      spacetime version use "$CLOUD_SPACETIME_VERSION"
    fi
  fi
  if [[ "$go_needed" == 1 && "$(go version 2>/dev/null || true)" != *"go$CLOUD_GO_VERSION "* ]]; then
    local go_file="go$CLOUD_GO_VERSION.linux-$go_arch.tar.gz"
    curl -fsSL "https://go.dev/dl/$go_file" -o "$cache/$go_file"
    (cd "$cache" && printf '%s  %s\n' "$go_hash" "$go_file" | sha256sum --check -)
    tar -xzf "$cache/$go_file" -C "$HOME/.local/share/ops-cloud"
  fi
  if [[ "$brave" == 1 ]] && ! command -v brave-browser >/dev/null; then
    local privilege=()
    if [[ "$(id -u)" != 0 ]]; then privilege=(sudo -n); fi
    curl -fsSL https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg -o "$cache/brave-keyring.gpg"
    curl -fsSL https://brave-browser-apt-release.s3.brave.com/brave-browser.sources -o "$cache/brave-browser.sources"
    "${privilege[@]}" install -m 0644 "$cache/brave-keyring.gpg" /usr/share/keyrings/brave-browser-archive-keyring.gpg
    "${privilege[@]}" install -m 0644 "$cache/brave-browser.sources" /etc/apt/sources.list.d/brave-browser.sources
    apt_install brave-browser
  fi
  rm -rf "$cache"
  trap - RETURN
}

[[ "$system" != Linux ]] || provision_linux
for tool in git python3 make curl jq openssl; do require_tool "$tool"; done
npm_prepare() { require_tool node; require_tool npm; (cd "$1" && npm ci --ignore-scripts --no-audit --no-fund); }
cargo_prepare() {
  for tool in cargo rustc rustup cc pkg-config cmake; do require_tool "$tool"; done
  cargo fetch --locked --manifest-path "$1/Cargo.toml"
}
module_prepare() {
  require_tool spacetime
  spacetime --version | grep -q "tool version $CLOUD_SPACETIME_VERSION;" || { echo "Requires SpacetimeDB CLI $CLOUD_SPACETIME_VERSION." >&2; exit 1; }
  require_tool rustup
  rustup target list --installed | grep -qx wasm32-unknown-unknown || { echo 'Missing prerequisite: rustup wasm32-unknown-unknown target.' >&2; exit 1; }
  cargo_prepare "$1"
}
for component in $components; do
  printf 'Preparing %s dependencies\n' "$component"
  case "$component" in
    ticket-web|ticket)
      require_brave
      npm_prepare workloads/ticket-remote/web-client
      module_prepare workloads/ticket-remote/spacetimedb
      if [[ "$component" == ticket ]]; then
        require_tool go # Frozen Go comparisons remain part of native-test.
        npm_prepare workloads/ticket-remote/spacetimedb
        cargo_prepare workloads/ticket-remote/rust
        cargo_prepare workloads/ticket-remote/spacetime-sidecar
      fi ;;
    train|satiksme)
      require_tool go # Train's current operator tests compare frozen Go commands.
      case "$component" in train) workload=train-bot ;; satiksme) workload=satiksme-bot ;; esac
      npm_prepare "workloads/$workload/web-client"
      npm_prepare "workloads/$workload/spacetimedb"
      cargo_prepare "workloads/$workload/rust"
      module_prepare "workloads/$workload/spacetimedb-rust"
      if [[ "$component" == satiksme ]]; then
        require_tool go
        (cd workloads/satiksme-bot && go mod download)
        (cd workloads/shared-go && go mod download)
      fi ;;
    tuvuma)
      npm_prepare workloads/tuvuma/web-client
      npm_prepare workloads/tuvuma/server
      (cd workloads/tuvuma/server && node --input-type=module -e 'import sharp from "sharp"; await sharp({create:{width:1,height:1,channels:3,background:"black"}}).png().toBuffer();')
      cargo_prepare workloads/tuvuma/server
      module_prepare workloads/tuvuma/spacetimedb ;;
    housekeeper) cargo_prepare workloads/qbittorrent-housekeeper ;;
    logging)
      module_prepare workloads/operational-logging/spacetimedb
      cargo_prepare workloads/operational-logging/reporter ;;
    infra)
      npm_prepare infra/example.invalid/netdata/web-client
      cargo_prepare infra/example.invalid/tiny-vless/rust
      cargo_prepare tools/example.invalid/rust
      cargo_prepare workloads/shared-rust/telegramweb ;;
    automation) ;;
  esac
done
printf 'Dependencies ready for %s; no Git sync, generated source, private config, deployment or phone operation.\n' "${1:-all}"
if command -v node >/dev/null; then node --version; fi
if command -v cargo >/dev/null; then cargo --version; fi
if command -v go >/dev/null; then go version; fi
if command -v spacetime >/dev/null; then spacetime --version; fi
