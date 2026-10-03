#!/usr/bin/env bash
set -euo pipefail
# Installation and dependency programs must never receive task deployment secrets.
unset OPS_DEPLOY_SSH_KEY_B64 OPS_DEPLOY_KNOWN_HOSTS_B64 OPS_TAILSCALE_OAUTH_SECRET \
  OPS_ANDROID_KEYSTORE_B64 OPS_ANDROID_KEYSTORE_FILE OPS_ANDROID_KEYSTORE_PASSWORD \
  OPS_ANDROID_KEY_ALIAS OPS_ANDROID_KEY_PASSWORD
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
source tools/cloud/env.sh
components="$(cloud_components "${1:-all}")"
system="$(uname -s)"
[[ "$system" == Darwin || "$system" == Linux ]] || { echo 'Supported hosts: macOS or Linux.' >&2; exit 1; }

can_apt_install() {
  [[ "$(id -u)" == 0 ]] || { command -v sudo >/dev/null && sudo -n true 2>/dev/null; }
}
apt_install() {
  command -v apt-get >/dev/null || { echo 'Linux provisioning requires Ubuntu/Debian apt-get.' >&2; exit 1; }
  can_apt_install || { printf 'Missing Linux packages: %s. This host has no supported administrator access; add them to its base image.\n' "$*" >&2; exit 1; }
  local privilege=()
  if [[ "$(id -u)" != 0 ]]; then require_tool sudo; privilege=(sudo -n); fi
  "${privilege[@]}" apt-get update -qq
  "${privilege[@]}" env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$@"
}

provision_linux() {
  local native=0 server_native=0 pixel_needed=0 web=0 go_needed=0 brave=0 cmake_local=0 java_local=0 java_trust_owned=0 managed_codex=0 packages=()
  [[ ! -f /etc/codex/network-policy.json ]] || managed_codex=1
  for component in $components; do
    case "$component" in
      automation|pixel-keyboard-container) ;;
      pixel-*) native=1; pixel_needed=1 ;;
      *) native=1; server_native=1 ;;
    esac
    case "$component" in ticket-web|ticket|train|satiksme|tuvuma|infra) web=1 ;; esac
    case "$component" in ticket|train|satiksme|pixel-access) go_needed=1 ;; esac
    case "$component" in ticket-web|ticket) brave=1 ;; esac
  done
  for pair in git:git python3:python3 make:make curl:curl jq:jq tar:tar xz:xz-utils openssl:openssl ssh:openssh-client ssh-agent:openssh-client scp:openssh-client; do
    command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
  done
  if ! command -v socat >/dev/null; then
    if [[ "$managed_codex" == 1 ]]; then
      local installer="${RUNTIME_SKILL_DIR:+$RUNTIME_SKILL_DIR/scripts/ensure-socat.sh}" candidate
      if [[ -z "$installer" ]]; then
        for candidate in "${CODEX_HOME:-$HOME/.codex}"/plugins/cache/openai-curated-remote/cloud-environment/*/skills/runtime/scripts/ensure-socat.sh; do
          if [[ -f "$candidate" ]]; then installer="$candidate"; break; fi
        done
      fi
      if [[ -f "$installer" ]]; then
        local socat_executable
        socat_executable="$(bash "$installer")"
        mkdir -p "$HOME/.local/bin"
        # The provided wrapper resolves its libraries relative to its own path.
        rm -f "$HOME/.local/bin/socat"
        printf '#!/usr/bin/env bash\nexec %q "$@"\n' "$socat_executable" > "$HOME/.local/bin/socat"
        chmod 0755 "$HOME/.local/bin/socat"
      else
        echo 'Managed Codex TCP deployment requires the runtime socat installer at deployment preflight.'
      fi
    else
      packages+=(socat)
    fi
  fi
  if [[ "$native" == 1 ]]; then
    for pair in cc:build-essential ar:binutils pkg-config:pkg-config; do
      command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
    done
  fi
  if [[ "$server_native" == 1 ]]; then
    if ! command -v cmake >/dev/null; then
      if can_apt_install; then packages+=(cmake); else cmake_local=1; fi
    fi
    dpkg-query -W -f='${Status}' libssl-dev 2>/dev/null | grep -q 'install ok installed' || packages+=(libssl-dev)
    dpkg-query -W -f='${Status}' libgomp1 2>/dev/null | grep -q 'install ok installed' || packages+=(libgomp1)
  fi
  if [[ "$pixel_needed" == 1 ]]; then
    [[ "$(uname -m)" == x86_64 ]] || { echo 'Pixel Android SDK/NDK builds require an x86_64 Linux host.' >&2; exit 1; }
    for pair in unzip:unzip bzip2:bzip2 rg:ripgrep ps:procps; do
      command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
    done
    if [[ "$managed_codex" == 1 ]]; then
      java_trust_owned="$(python3 - <<'PY'
import os, shlex
try:
    options = shlex.split(' '.join(os.environ.get(name, '') for name in ('JAVA_TOOL_OPTIONS', '_JAVA_OPTIONS', 'JDK_JAVA_OPTIONS')))
except ValueError:
    raise SystemExit('Malformed inherited Java options.')
owned = '-Djavax.net.ssl.trustStore=' + os.path.expanduser('~/.local/share/ops-cloud/java-cacerts')
print(int(any((option == '-Djavax.net.ssl.trustStore' or option.startswith('-Djavax.net.ssl.trustStore=')) and option != owned for option in options)))
PY
)"
    fi
    pixel_environment
    if ! javac -version 2>&1 | grep -q '^javac 17\.'; then
      if can_apt_install; then packages+=(openjdk-17-jdk-headless); else java_local=1; fi
    fi
    if ! python3 -c 'import yaml, jsonschema' >/dev/null 2>&1; then
      dpkg-query -W -f='${Status}' python3-venv 2>/dev/null | grep -q 'install ok installed' || packages+=(python3-venv)
    fi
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
  if [[ "$java_local" == 1 ]]; then
    local java_file="OpenJDK17U-jdk_x64_linux_hotspot_${CLOUD_JAVA_VERSION}_${CLOUD_JAVA_BUILD}.tar.gz"
    curl -fsSL "https://github.com/adoptium/temurin17-binaries/releases/download/jdk-${CLOUD_JAVA_VERSION}%2B${CLOUD_JAVA_BUILD}/$java_file" -o "$cache/$java_file"
    (cd "$cache" && printf '%s  %s\n' 0c94cbb54325c40dcf026143eb621562017db5525727f2d9131a11250f72c450 "$java_file" | sha256sum --check -)
    mkdir -p "$HOME/.local/share/ops-cloud/jdk"
    tar -xzf "$cache/$java_file" --strip-components=1 -C "$HOME/.local/share/ops-cloud/jdk"
    pixel_environment
  fi
  if [[ "$managed_codex" == 1 && "$pixel_needed" == 1 && "$java_trust_owned" == 0 ]]; then
    pixel_environment
    [[ -r "${CODEX_PROXY_CERT:-}" && -r /etc/ssl/certs/java/cacerts ]] || {
      echo 'Managed Java requires the provided proxy certificate and readable system Java trust store.' >&2; exit 1;
    }
    cp /etc/ssl/certs/java/cacerts "$cache/java-cacerts"
    "$JAVA_HOME/bin/keytool" -importcert -noprompt -trustcacerts -alias ops-cloud-proxy \
      -file "$CODEX_PROXY_CERT" -keystore "$cache/java-cacerts" -storepass changeit >/dev/null
    mv "$cache/java-cacerts" "$HOME/.local/share/ops-cloud/java-cacerts"
    pixel_environment
  fi
  if [[ "$cmake_local" == 1 ]]; then
    local cmake_file="cmake-$CLOUD_CMAKE_VERSION-linux-${target%%-*}.tar.gz"
    curl -fsSL "https://github.com/Kitware/CMake/releases/download/v$CLOUD_CMAKE_VERSION/$cmake_file" -o "$cache/$cmake_file"
    curl -fsSL "https://github.com/Kitware/CMake/releases/download/v$CLOUD_CMAKE_VERSION/cmake-$CLOUD_CMAKE_VERSION-SHA-256.txt" -o "$cache/cmake-checksums"
    (cd "$cache" && grep "  $cmake_file$" cmake-checksums | sha256sum --check -)
    mkdir -p "$HOME/.local/share/ops-cloud/cmake"
    tar -xzf "$cache/$cmake_file" --strip-components=1 -C "$HOME/.local/share/ops-cloud/cmake"
  fi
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
  fi
  if [[ "$server_native" == 1 ]]; then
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
  # Codex owns VPN access in its sidecar; only other Linux hosts install this runtime.
  if [[ "$managed_codex" == 0 ]] && { ! command -v tailscale >/dev/null || ! command -v tailscaled >/dev/null; }; then
    local tailscale_file="tailscale_${CLOUD_TAILSCALE_VERSION}_${go_arch}.tgz" tailscale_hash
    case "$go_arch" in
      amd64) tailscale_hash=50748df1045e60b5b695f19f4c56b0da36c019948b440fb456b6584a50f0d8b9 ;;
      arm64) tailscale_hash=9dd1e6a592a014bbaea0103167ffe299adeda4ba14e078ce9c2895364f6c4c3f ;;
    esac
    curl -fsSL "https://pkgs.tailscale.com/stable/$tailscale_file" -o "$cache/$tailscale_file"
    (cd "$cache" && printf '%s  %s\n' "$tailscale_hash" "$tailscale_file" | sha256sum --check -)
    mkdir -p "$HOME/.local/share/ops-cloud/tailscale"
    tar -xzf "$cache/$tailscale_file" --strip-components=1 -C "$HOME/.local/share/ops-cloud/tailscale"
  fi
  if [[ "$go_needed" == 1 && "$(go version 2>/dev/null || true)" != *"go$CLOUD_GO_VERSION "* ]]; then
    local go_file="go$CLOUD_GO_VERSION.linux-$go_arch.tar.gz"
    curl -fsSL "https://go.dev/dl/$go_file" -o "$cache/$go_file"
    (cd "$cache" && printf '%s  %s\n' "$go_hash" "$go_file" | sha256sum --check -)
    tar -xzf "$cache/$go_file" -C "$HOME/.local/share/ops-cloud"
  fi
  if [[ "$brave" == 1 ]] && ! require_brave >/dev/null 2>&1; then
    if can_apt_install; then
      local privilege=()
      if [[ "$(id -u)" != 0 ]]; then privilege=(sudo -n); fi
      curl -fsSL https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg -o "$cache/brave-keyring.gpg"
      curl -fsSL https://brave-browser-apt-release.s3.brave.com/brave-browser.sources -o "$cache/brave-browser.sources"
      "${privilege[@]}" install -m 0644 "$cache/brave-keyring.gpg" /usr/share/keyrings/brave-browser-archive-keyring.gpg
      "${privilege[@]}" install -m 0644 "$cache/brave-browser.sources" /etc/apt/sources.list.d/brave-browser.sources
      apt_install brave-browser
    else
      local brave_release brave_version brave_file
      brave_release="$(curl -fsSL --output /dev/null --write-out '%{url_effective}' https://github.com/brave/brave-browser/releases/latest)"
      brave_version="${brave_release##*/v}"
      [[ "$brave_version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Could not resolve the official Brave stable release.' >&2; exit 1; }
      brave_file="brave-browser-$brave_version-linux-$go_arch.zip"
      curl -fsSL "https://github.com/brave/brave-browser/releases/download/v$brave_version/$brave_file" -o "$cache/$brave_file"
      curl -fsSL "https://github.com/brave/brave-browser/releases/download/v$brave_version/$brave_file.sha256" -o "$cache/brave-checksum"
      (cd "$cache" && sha256sum --check brave-checksum)
      # ZIP extraction needs the publisher's executable permission bits too.
      python3 - "$cache/$brave_file" "$HOME/.local/share/ops-cloud/brave" <<'PY'
import pathlib, stat, sys, zipfile
destination = pathlib.Path(sys.argv[2])
with zipfile.ZipFile(sys.argv[1]) as archive:
    for entry in archive.infolist():
        path = pathlib.Path(archive.extract(entry, destination))
        mode = stat.S_IMODE(entry.external_attr >> 16) & 0o777
        if mode:
            path.chmod(mode)
PY
      export TICKET_BRAVE_BIN="$HOME/.local/share/ops-cloud/brave/brave"
      "$TICKET_BRAVE_BIN" --version
    fi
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
pixel_prepare() {
  pixel_environment
  for tool in java javac cargo rustc rustup cc unzip bzip2 rg; do require_tool "$tool"; done
  java -version 2>&1 | grep -q 'version "17\.' || { echo 'Pixel builds require the existing Java 17 installation.' >&2; return 1; }
  local sdkmanager="$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin/sdkmanager" cache package hash
  if [[ "$system" == Darwin && ! -x "$sdkmanager" ]]; then
    local candidate
    for candidate in "$ANDROID_HOME"/cmdline-tools/*/bin/sdkmanager; do
      if [[ -x "$candidate" ]]; then sdkmanager="$candidate"; break; fi
    done
  fi
  if [[ ! -x "$sdkmanager" ]]; then
    case "$system:$(uname -m)" in
      Linux:x86_64) package=linux; hash=4e4c464f145a7512b57d088ac6c278c03c9eea610886b35a5e0804e74eedf583 ;;
      Darwin:arm64) package=mac_arm64; hash=835b62a26162b229b441d1f6d4680383815a270809eb33522c0d480fa5002c4e ;;
      Darwin:x86_64) package=mac_x86_64; hash=c5a6378ab5cf7e0d5701921405115befff13e9ff7417fb588389338f8bd050f3 ;;
      *) echo 'Unsupported Android command-tools host.' >&2; return 1 ;;
    esac
    cache="$(mktemp -d "${TMPDIR:-/tmp}/ops-android-install.XXXXXX")"
    trap 'rm -rf "$cache"' RETURN
    curl -fsSL "https://dl.google.com/android/repository/commandlinetools-${package}-${CLOUD_ANDROID_COMMAND_TOOLS}_latest.zip" -o "$cache/tools.zip"
    python3 - "$cache/tools.zip" "$hash" <<'PY'
import hashlib, pathlib, sys
if hashlib.sha256(pathlib.Path(sys.argv[1]).read_bytes()).hexdigest() != sys.argv[2]:
    raise SystemExit('Android command-tools checksum mismatch')
PY
    unzip -q "$cache/tools.zip" -d "$cache"
    mkdir -p "$ANDROID_HOME/cmdline-tools"
    # An interrupted extraction may leave this exact version incomplete.
    rm -rf "$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS"
    mv "$cache/cmdline-tools" "$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS"
    rm -rf "$cache"
    trap - RETURN
  fi
  export PATH="$(dirname "$sdkmanager"):$PATH"
  local missing=()
  [[ -d "$ANDROID_HOME/platforms/android-$CLOUD_ANDROID_PLATFORM" ]] || missing+=("platforms;android-$CLOUD_ANDROID_PLATFORM")
  [[ -d "$ANDROID_HOME/build-tools/$CLOUD_ANDROID_BUILD_TOOLS" ]] || missing+=("build-tools;$CLOUD_ANDROID_BUILD_TOOLS")
  [[ -d "$ANDROID_NDK_HOME/toolchains" ]] || missing+=("ndk;$CLOUD_ANDROID_NDK")
  [[ -x "$ANDROID_HOME/platform-tools/adb" ]] || missing+=(platform-tools)
  if [[ "${#missing[@]}" != 0 ]]; then
    printf 'y\n%.0s' {1..100} | "$sdkmanager" --sdk_root="$ANDROID_HOME" --licenses >/dev/null
    "$sdkmanager" --sdk_root="$ANDROID_HOME" "${missing[@]}"
  fi
  if ! python3 -c 'import yaml, jsonschema' >/dev/null 2>&1; then
    python3 -m venv "$HOME/.local/share/ops-cloud/python"
    "$HOME/.local/share/ops-cloud/python/bin/python3" -m pip install --disable-pip-version-check 'PyYAML==6.0.3' 'jsonschema==4.26.0'
    export PATH="$HOME/.local/share/ops-cloud/python/bin:$PATH"
  fi
  rustup target list --installed | grep -qx aarch64-linux-android || rustup target add aarch64-linux-android
  cargo fetch --locked --manifest-path pixel/android/pixel-health/Cargo.toml
  cargo fetch --locked --manifest-path pixel/android/ticket-root-keyboard/Cargo.toml
  cargo build --locked --release --manifest-path pixel/android/pixel-health/Cargo.toml --features ticket-health-monitor,workspace-cleanup --bins
  (cd pixel/android && ./gradlew --refresh-dependencies test :app:assembleDebug :app:assembleDebugAndroidTest --console=plain)
}
pixel_prepared=0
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
    pixel-android|pixel-runtime|pixel-access|pixel-tools)
      if [[ "$pixel_prepared" == 0 ]]; then pixel_prepare; pixel_prepared=1; fi
      if [[ "$component" == pixel-access ]]; then require_tool go; fi ;;
    pixel-keyboard-container) require_tool docker ;;
  esac
done
printf 'Dependencies ready for %s; no Git sync, generated source, private config, deployment or phone operation.\n' "${1:-all}"
if command -v node >/dev/null; then node --version; fi
if command -v cargo >/dev/null; then cargo --version; fi
if command -v go >/dev/null; then go version; fi
if command -v spacetime >/dev/null; then spacetime --version; fi
