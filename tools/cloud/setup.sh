#!/usr/bin/env bash
set -euo pipefail
# Installation and dependency programs must never receive task deployment secrets.
for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done
unset runtime_input ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN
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
  local sshd_needed=0 openssl_local=0 native=0 cmake_needed=0 module_needed=0 typescript_module_needed=0 openssl_needed=0 pixel_needed=0 pixel_runtime_needed=0 pixel_tools_local=0 container_needed=0 web=0 go_needed=0 brave=0 cmake_local=0 java_local=0 java_trust_owned=0 managed_codex=0 packages=()
  [[ ! -f /etc/codex/network-policy.json ]] || managed_codex=1
  for component in $components; do
    case "$component" in
      automation|ticket-web) ;;
      housekeeper|train|ticket|logging) go_needed=1 ;;
      pixel-keyboard-container) container_needed=1 ;;
      infra) native=1; container_needed=1; go_needed=1 ;;
      pixel-android|pixel-access) pixel_needed=1; pixel_runtime_needed=1; go_needed=1 ;;
      pixel-runtime|pixel-tools) pixel_runtime_needed=1; go_needed=1 ;;
      *) native=1 ;;
    esac
    case "$component" in ticket-web|ticket|train|satiksme|tuvuma|logging|infra) web=1 ;; esac
    case "$component" in satiksme|tuvuma) module_needed=1 ;; ticket-web|ticket|train|logging) typescript_module_needed=1 ;; esac
    case "$component" in satiksme|tuvuma|infra) cmake_needed=1 ;; esac
    case "$component" in tuvuma) openssl_needed=1 ;; esac
    case "$component" in ticket|train|satiksme|pixel-access|logging) go_needed=1 ;; esac
    case "$component" in ticket-web|ticket) brave=1 ;; esac
    case "$component" in infra) sshd_needed=1 ;; esac
  done
  for pair in git:git python3:python3 make:make curl:curl jq:jq tar:tar xz:xz-utils openssl:openssl ssh:openssh-client ssh-agent:openssh-client scp:openssh-client; do
    command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
  done
  if [[ "$brave" == 1 && "$managed_codex" == 1 ]] && ! command -v certutil >/dev/null; then packages+=(libnss3-tools); fi
  if [[ "$container_needed" == 1 ]] && ! command -v docker >/dev/null; then packages+=(docker.io); fi
  if [[ "$managed_codex" == 1 ]] && ! command -v socat >/dev/null; then
    local installer="${RUNTIME_SKILL_DIR:+$RUNTIME_SKILL_DIR/scripts/ensure-socat.sh}" candidate
    if [[ -z "$installer" ]]; then
      for candidate in "${CODEX_HOME:-$HOME/.codex}"/plugins/cache/openai-curated-remote/cloud-environment/*/skills/runtime/scripts/ensure-socat.sh; do
        if [[ -f "$candidate" ]]; then installer="$candidate"; break; fi
      done
    fi
    # Resource-only Codex sessions have no plugin filesystem to discover.
    [[ -n "$installer" ]] || installer="$ROOT/tools/cloud/ensure-socat.sh"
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
  fi
  if [[ "$native" == 1 ]]; then
    for pair in cc:build-essential ar:binutils pkg-config:pkg-config; do
      command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
    done
  fi
  if [[ "$cmake_needed" == 1 ]]; then
    if ! command -v cmake >/dev/null; then
      if can_apt_install; then packages+=(cmake); else cmake_local=1; fi
    fi
  fi
  if [[ "$openssl_needed" == 1 ]] && ! dpkg-query -W -f='${Status}' libssl-dev 2>/dev/null | grep -q 'install ok installed'; then
    if can_apt_install; then packages+=(libssl-dev); else openssl_local=1; fi
  fi
  if [[ "$pixel_runtime_needed" == 1 ]]; then
    for pair in rg:ripgrep ps:procps; do
      command -v "${pair%%:*}" >/dev/null || packages+=("${pair#*:}")
    done
    for pair in nc:netcat-openbsd expect:expect; do
      if ! command -v "${pair%%:*}" >/dev/null; then
        if can_apt_install; then packages+=("${pair#*:}"); else pixel_tools_local=1; fi
      fi
    done
  fi
  if [[ "$pixel_needed" == 1 ]]; then
    [[ "$(uname -m)" == x86_64 ]] || { echo 'Pixel Android SDK builds require an x86_64 Linux host.' >&2; exit 1; }
    for pair in unzip:unzip bzip2:bzip2 cpp:cpp; do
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
  fi
  [[ "${#packages[@]}" == 0 ]] || apt_install ca-certificates "${packages[@]}"
  if [[ "$container_needed" == 1 ]]; then
    require_tool docker
    [[ "$components" != pixel-keyboard-container ]] || require_tool dockerd
    # Reuse an offered engine; deployments must not create a replacement daemon.
    if [[ "$components" != pixel-keyboard-container ]] && ! docker buildx version >/dev/null 2>&1; then
      if apt-cache show docker-buildx >/dev/null 2>&1; then apt_install docker-buildx
      elif apt-cache show docker-buildx-plugin >/dev/null 2>&1; then apt_install docker-buildx-plugin
      else echo 'Local artifact builds require the Docker Buildx plugin in the Linux base image.' >&2; exit 1; fi
    fi
    if [[ "$(id -u)" != 0 ]] && ! docker info >/dev/null 2>&1 && ! id -Gn "$(id -un)" | tr ' ' '\n' | grep -qx docker; then
      can_apt_install || { echo 'Docker group access requires supported administrator access in the Linux base image.' >&2; exit 1; }
      local privilege=(sudo -n)
      "${privilege[@]}" groupadd -f docker
      "${privilege[@]}" usermod -aG docker "$(id -un)"
    fi
  fi
  local cache arch target go_arch go_hash
  cache="$(mktemp -d "${TMPDIR:-/tmp}/ops-cloud-install.XXXXXX")"
  # Function locals are gone when an errexit EXIT trap runs.
  trap "rm -rf -- $(printf '%q' "$cache")" EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  mkdir -p "$HOME/.local/bin" "$HOME/.local/share/ops-cloud"
  trap 'rm -rf "$cache"' RETURN
  case "$(uname -m)" in
    x86_64) arch=x64; target=x86_64-unknown-linux-gnu; go_arch=amd64; go_hash=ffb5f8de10c62550dfddab66b36b57030721e0a44a3218e9e1181d7b59f121ca ;;
    aarch64|arm64) arch=arm64; target=aarch64-unknown-linux-gnu; go_arch=arm64; go_hash=5a4ec883379d51ee9ce1040d5e87f8d35e20387574dd8c947feb01eabc3c1b37 ;;
    *) echo 'Supported Linux architectures: x86_64 or aarch64.' >&2; exit 1 ;;
  esac
  if [[ "$("$CLOUD_PYTHON_ENV/bin/python3" --version 2>/dev/null || true)" != "Python $CLOUD_PYTHON_VERSION" ]] ||
     ! "$CLOUD_PYTHON_ENV/bin/python3" -m pip --version >/dev/null 2>&1 ||
     ! "$CLOUD_PYTHON_ENV/bin/python3" -c 'import ssl, venv, ensurepip, unicodedata' >/dev/null 2>&1; then
    local python_root="$HOME/.local/share/ops-cloud/cpython-$CLOUD_PYTHON_VERSION" python_executable python_hash python_file pip_wheels
    python_executable="$(python3 -c 'import sys, ssl, venv, ensurepip, unicodedata; print(sys._base_executable)' 2>/dev/null || true)"
    if [[ "$python_executable" == "$python_root/"* || "$("$python_executable" --version 2>/dev/null || true)" != "Python $CLOUD_PYTHON_VERSION" ]]; then
      if [[ "$("$python_root/bin/python3" --version 2>/dev/null || true)" != "Python $CLOUD_PYTHON_VERSION" ]] ||
         ! "$python_root/bin/python3" -c 'import ssl, venv, ensurepip, unicodedata' >/dev/null 2>&1 ||
         ! "$python_root/bin/python3" -m venv "$cache/python-check" >/dev/null 2>&1; then
        case "$arch" in
          x64) python_hash=0023aa5e9930a70585e1b639055f4928f76080b2e1dcc2458453b595155a50ee ;;
          arm64) python_hash=89e2cfba1b1ca974a8d2b7aa054d8c32a9301b1168fde2bf1c9a5270488c018f ;;
        esac
        # The maintained distribution used by uv; no extra installer is needed.
        python_file="cpython-$CLOUD_PYTHON_VERSION+20260310-$target-install_only_stripped.tar.gz"
        curl -fsSL "https://github.com/astral-sh/python-build-standalone/releases/download/20260310/$python_file" -o "$cache/$python_file"
        (cd "$cache" && printf '%s  %s\n' "$python_hash" "$python_file" | sha256sum --check -)
        mkdir -p "$python_root"
        tar -xzf "$cache/$python_file" --strip-components=1 -C "$python_root"
      fi
      python_executable="$python_root/bin/python3"
    fi
    # A versioned recipe-owned environment preserves the previous cached venv.
    "$python_executable" -m venv "$CLOUD_PYTHON_ENV"
    if ! "$CLOUD_PYTHON_ENV/bin/python3" -m pip --version >/dev/null 2>&1; then
      "$python_executable" -m venv "$cache/pip-repair"
      pip_wheels="$("$python_executable" -c 'import ensurepip, pathlib; print(pathlib.Path(ensurepip.__file__).with_name("_bundled"))')"
      "$cache/pip-repair/bin/python3" -m pip --python "$CLOUD_PYTHON_ENV/bin/python3" install --no-index --force-reinstall --find-links "$pip_wheels" pip
    fi
    [[ "$("$CLOUD_PYTHON_ENV/bin/python3" --version)" == "Python $CLOUD_PYTHON_VERSION" ]] || {
      echo 'The recipe Python environment does not match its pinned interpreter.' >&2; exit 1;
    }
    hash -r
  fi
  if [[ "$openssl_local" == 1 && ! -d "$CLOUD_OPENSSL_ROOT" ]]; then
    cloud_openssl_host || { echo 'User-local OpenSSL requires Ubuntu 24.04 x86_64; use supported administrator provisioning on other hosts.' >&2; exit 1; }
    require_tool dpkg-deb
    local openssl_file="libssl-dev_${CLOUD_OPENSSL_VERSION}_amd64.deb"
    curl -fsSL "https://security.ubuntu.com/ubuntu/pool/main/o/openssl/$openssl_file" -o "$cache/$openssl_file"
    (cd "$cache" && printf '%s  %s\n' "$CLOUD_OPENSSL_SHA256" "$openssl_file" | sha256sum --check -)
    [[ "$(dpkg-deb -f "$cache/$openssl_file" Package Version Architecture)" == $'Package: libssl-dev\nVersion: '"$CLOUD_OPENSSL_VERSION"$'\nArchitecture: amd64' ]] || {
      echo 'The OpenSSL development package identity does not match this recipe.' >&2; exit 1;
    }
    (
      stage="$(mktemp -d "$CLOUD_OPENSSL_ROOT.XXXXXX")"
      trap 'rm -rf "$stage"' EXIT
      dpkg-deb -x "$cache/$openssl_file" "$stage"
      # openssl-sys accepts one include path; retain the package's generated headers.
      cp "$stage/usr/include/x86_64-linux-gnu/openssl/"{opensslconf,configuration}.h "$stage/usr/include/openssl/"
      (cd "$stage" && sha256sum usr/include/openssl/*.h \
        usr/lib/x86_64-linux-gnu/lib{ssl,crypto}.a > .sha256)
      printf '%s\n' "$CLOUD_OPENSSL_SHA256" > "$stage/.package-sha256"
      python3 -c 'import os, sys; os.rename(sys.argv[1], sys.argv[2])' "$stage" "$CLOUD_OPENSSL_ROOT"
    )
    cloud_openssl_environment
  fi
  if [[ "$pixel_tools_local" == 1 ]]; then
    require_tool dpkg-deb
    local glibc_version tool_root package_path package_hash package_file tool
    glibc_version="$(getconf GNU_LIBC_VERSION)"
    glibc_version="${glibc_version##* }"
    [[ "$(printf '%s\n' 2.38 "$glibc_version" | sort -V | head -n 1)" == 2.38 ]] || {
      echo 'User-local Pixel test tools require glibc 2.38 or newer.' >&2; exit 1;
    }
    tool_root="$HOME/.local/share/ops-cloud/pixel-test-tools"
    mkdir -p "$tool_root"
    # Debian 13 supplies the tools and their libraries; system libc is retained.
    while IFS=$'\t' read -r package_path package_hash; do
      package_file="${package_path##*/}"
      curl -fsSL "https://deb.debian.org/debian/pool/main/$package_path" -o "$cache/$package_file"
      (cd "$cache" && printf '%s  %s\n' "$package_hash" "$package_file" | sha256sum --check -)
      dpkg-deb -x "$cache/$package_file" "$tool_root"
    done <<'PACKAGES'
n/netcat-openbsd/netcat-openbsd_1.229-1_amd64.deb	d24b18012d4567e9b8fce551293a2373c2bfea5373d012d7f7e81bf5bf17b13e
e/expect/expect_5.45.4-4_amd64.deb	44c89a2f2b35d7e43ab7aaa60789cb8fe60957ded4c630670366ea853627a65c
e/expect/tcl-expect_5.45.4-4_amd64.deb	2b942529987394969cded635d93d8d024793d1e936e9ac638ec359eb972b3125
t/tcl8.6/libtcl8.6_8.6.16+dfsg-1_amd64.deb	7cfa070ca822e572a91bf1719f6ac7d9b464dc8da4142ea68cbd31aeac2fc52a
t/tcl8.6/tcl8.6_8.6.16+dfsg-1_amd64.deb	3b8d5f3ade3b2365c1dd78e7d5b42183d73f0e67893729bd0624b043cdd2b627
libb/libbsd/libbsd0_0.12.2-2_amd64.deb	e5a85986fa6bec3307ab1bc860736b478b331882bc45e17675a7bdf88eecb43a
libm/libmd/libmd0_1.1.0-2+b1_amd64.deb	7244ec3839b61fac0c1884fe08aaa040f26e8f1f35f1f5d3482eacefd30d1b44
PACKAGES
    for tool in nc expect; do
      if ! command -v "$tool" >/dev/null; then
        cat > "$HOME/.local/bin/$tool" <<'LAUNCHER'
#!/bin/sh
tool_root="$HOME/.local/share/ops-cloud/pixel-test-tools"
export LD_LIBRARY_PATH="$tool_root/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
if [ "${0##*/}" = expect ]; then
  export TCL_LIBRARY="$tool_root/usr/share/tcltk/tcl8.6"
  exec "$tool_root/usr/bin/expect" "$@"
fi
exec "$tool_root/usr/bin/nc.openbsd" "$@"
LAUNCHER
        chmod 0755 "$HOME/.local/bin/$tool"
      fi
    done
  fi
  if [[ "$sshd_needed" == 1 ]]; then
    # The deployment fixture runs a loopback sshd it owns. Without a usable one,
    # extract the official server privately: no maintainer scripts, service,
    # account or system SSH configuration change.
    local sshd_version=1:9.6p1-3ubuntu13.19 sshd_root sshd_launcher="$HOME/.local/bin/sshd" sshd_found
    sshd_root="$HOME/.local/share/ops-cloud/openssh-server-${sshd_version#*:}"
    sshd_found="$(command -v sshd || true)"
    if [[ -n "$sshd_found" && "$sshd_found" != "$sshd_launcher" ]] && sshd -V >/dev/null 2>&1; then
      :
    elif [[ -f "$sshd_root/.sha256" && -f "$sshd_launcher" && ! -L "$sshd_launcher" ]] &&
      (cd "$sshd_root" && sha256sum --check --status .sha256) && "$sshd_launcher" -V >/dev/null 2>&1; then
      :
    else
      cloud_openssl_host || { echo 'User-local sshd requires Ubuntu 24.04 x86_64; provide a usable sshd on PATH on other hosts.' >&2; exit 1; }
      [[ ! -L "$sshd_launcher" && ( ! -e "$sshd_launcher" || -f "$sshd_launcher" ) ]] || {
        echo 'Refusing to replace a linked or non-regular ~/.local/bin/sshd.' >&2; exit 1;
      }
      require_tool dpkg-deb
      local sshd_path sshd_hash sshd_package sshd_package_version sshd_file sshd_files=()
      while IFS=$'\t' read -r sshd_path sshd_hash sshd_package sshd_package_version; do
        sshd_file="${sshd_path##*/}"
        curl -fsSL "https://archive.ubuntu.com/ubuntu/pool/main/$sshd_path" -o "$cache/$sshd_file"
        (cd "$cache" && printf '%s  %s\n' "$sshd_hash" "$sshd_file" | sha256sum --check -)
        [[ "$(dpkg-deb -f "$cache/$sshd_file" Package Version Architecture)" == "Package: $sshd_package"$'\nVersion: '"$sshd_package_version"$'\nArchitecture: amd64' ]] || {
          echo 'The sshd package identity does not match this recipe.' >&2; exit 1;
        }
        sshd_files+=("$cache/$sshd_file")
      done <<PACKAGES
o/openssh/openssh-server_${sshd_version#*:}_amd64.deb	dae4c1ee35cc57555f4e594805845c280350e2d40f0fecf84c6e8bb245848581	openssh-server	$sshd_version
t/tcp-wrappers/libwrap0_7.6.q-33_amd64.deb	36118b862539868408ee056411d6e470068d14c46e5296b29bfb744770f5d2ce	libwrap0	7.6.q-33
PACKAGES
      (
        stage="" launcher=""
        trap 'rm -rf -- ${stage:+"$stage"} ${launcher:+"$launcher"}' EXIT
        stage="$(mktemp -d "$sshd_root.XXXXXX")"
        for sshd_file in "${sshd_files[@]}"; do dpkg-deb -x "$sshd_file" "$stage"; done
        # sshd re-executes itself and needs its absolute path.
        LD_LIBRARY_PATH="$stage/usr/lib/x86_64-linux-gnu" "$stage/usr/sbin/sshd" -V >/dev/null 2>&1 || {
          echo 'The extracted sshd cannot run on this host.' >&2; exit 1;
        }
        (cd "$stage" && sha256sum usr/sbin/sshd usr/lib/x86_64-linux-gnu/libwrap.so.0 > .sha256)
        launcher="$(mktemp "$sshd_launcher.XXXXXX")"
        printf '#!/bin/sh\nexport LD_LIBRARY_PATH=%q${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}\nexec %q "$@"\n' \
          "$sshd_root/usr/lib/x86_64-linux-gnu" "$sshd_root/usr/sbin/sshd" > "$launcher"
        chmod 0755 "$launcher"
        rm -rf "$sshd_root"
        python3 -c 'import os, sys; os.rename(sys.argv[1], sys.argv[2])' "$stage" "$sshd_root"
        python3 -c 'import os, sys; os.replace(sys.argv[1], sys.argv[2])' "$launcher" "$sshd_launcher"
      )
      "$sshd_launcher" -V >/dev/null 2>&1 || { echo 'The user-local sshd cannot run on this host.' >&2; exit 1; }
    fi
  fi
  if [[ "$module_needed" == 1 ]] && ! wasm-opt --version 2>/dev/null | grep -Eq "^wasm-opt version $CLOUD_BINARYEN_VERSION([[:space:]]|$)"; then
    local binaryen_arch binaryen_hash binaryen_file
    case "$arch" in
      x64) binaryen_arch=x86_64; binaryen_hash=0a18362361ad05465118cd8eeb72edaeec89de6894bc283576ef4e07aa3babcc ;;
      arm64) binaryen_arch=aarch64; binaryen_hash=e6ae6e09ac40f4e14bc5be6f687c58e2995c84170013975fa641809dd3b480a0 ;;
    esac
    binaryen_file="binaryen-version_${CLOUD_BINARYEN_VERSION}-${binaryen_arch}-linux.tar.gz"
    curl -fsSL "https://github.com/WebAssembly/binaryen/releases/download/version_$CLOUD_BINARYEN_VERSION/$binaryen_file" -o "$cache/$binaryen_file"
    (cd "$cache" && printf '%s  %s\n' "$binaryen_hash" "$binaryen_file" | sha256sum --check -)
    mkdir -p "$HOME/.local/share/ops-cloud/binaryen"
    tar -xzf "$cache/$binaryen_file" --strip-components=1 -C "$HOME/.local/share/ops-cloud/binaryen" "binaryen-version_$CLOUD_BINARYEN_VERSION/bin/wasm-opt"
  fi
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
    # Prepared images may expose this installed store read-only. Reuse it only
    # while its proxy certificate matches the current managed connection.
    if [[ -r "$HOME/.local/share/ops-cloud/java-cacerts" ]] &&
      "$JAVA_HOME/bin/keytool" -exportcert -alias ops-cloud-proxy \
        -keystore "$HOME/.local/share/ops-cloud/java-cacerts" -storepass changeit > "$cache/saved-proxy.der" 2>/dev/null &&
      openssl x509 -in "$CODEX_PROXY_CERT" -outform DER -out "$cache/current-proxy.der" &&
      cmp -s "$cache/saved-proxy.der" "$cache/current-proxy.der"; then
      echo 'Managed Java proxy trust is current; reusing the installed store.'
    else
      cp /etc/ssl/certs/java/cacerts "$cache/java-cacerts"
      "$JAVA_HOME/bin/keytool" -importcert -noprompt -trustcacerts -alias ops-cloud-proxy \
        -file "$CODEX_PROXY_CERT" -keystore "$cache/java-cacerts" -storepass changeit >/dev/null
      mv "$cache/java-cacerts" "$HOME/.local/share/ops-cloud/java-cacerts"
    fi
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
    if ! { rustup run "$CLOUD_RUST_VERSION" rustc --version >/dev/null 2>&1 &&
      rustup run "$CLOUD_RUST_VERSION" cargo --version >/dev/null 2>&1 &&
      rustup run "$CLOUD_RUST_VERSION" rustfmt --version >/dev/null 2>&1 &&
      rustup run "$CLOUD_RUST_VERSION" clippy-driver --version >/dev/null 2>&1; }; then
      rustup toolchain install "$CLOUD_RUST_VERSION" --profile minimal --component rustfmt --component clippy
    fi
  fi
  if [[ "$module_needed" == 1 ]]; then
    rustup target list --installed --toolchain "$CLOUD_RUST_VERSION" | grep -qx wasm32-unknown-unknown ||
      rustup target add wasm32-unknown-unknown --toolchain "$CLOUD_RUST_VERSION"
  fi
  if [[ "$module_needed" == 1 || "$typescript_module_needed" == 1 ]]; then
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
  ops_ensure_tailscale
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
  trap - RETURN EXIT INT TERM
}

[[ "$system" != Linux ]] || provision_linux
for tool in git python3 make curl jq openssl; do require_tool "$tool"; done
# Git does not retain private-file modes; restore them before dependency programs.
if [[ -L infra || -L infra/example.invalid || -L infra/example.invalid/host-mirror ]]; then
  echo 'Private host-mirror permissions require local, non-symlink directories.' >&2
  exit 1
fi
bash tools/example.invalid/host-mirror.sh permissions --profile example.invalid --mirror-root infra/example.invalid/host-mirror
if [[ -d pixel/access && ! -L pixel && ! -L pixel/access ]]; then
  chmod 0700 pixel/access
  for identity in pixel/access/pixel_ssh pixel/access/adbkey; do
    [[ ! -f "$identity" || -L "$identity" ]] || chmod 0600 "$identity"
  done
fi
npm_prepare() { require_tool node; require_tool npm; (cd "$1" && npm ci --ignore-scripts --no-audit --no-fund); }
cargo_prepare() {
  for tool in cargo rustc rustup cc pkg-config; do require_tool "$tool"; done
  cargo fetch --locked --manifest-path "$1/Cargo.toml"
}
module_prepare() {
  require_tool wasm-opt
  require_tool spacetime
  spacetime --version | grep -q "tool version $CLOUD_SPACETIME_VERSION;" || { echo "Requires SpacetimeDB CLI $CLOUD_SPACETIME_VERSION." >&2; exit 1; }
  require_tool rustup
  rustup target list --installed | grep -qx wasm32-unknown-unknown || { echo 'Missing prerequisite: rustup wasm32-unknown-unknown target.' >&2; exit 1; }
  cargo_prepare "$1"
}
requests_prepare() {
  local probe='import importlib.metadata, requests, sys; sys.exit(importlib.metadata.version("requests") != sys.argv[1])'
  if ! "$CLOUD_PYTHON_ENV/bin/python3" -c "$probe" "$CLOUD_REQUESTS_VERSION" >/dev/null 2>&1; then
    [[ -x "$CLOUD_PYTHON_ENV/bin/python3" ]] || python3 -m venv "$CLOUD_PYTHON_ENV"
    "$CLOUD_PYTHON_ENV/bin/python3" -m pip install --disable-pip-version-check --force-reinstall "requests==$CLOUD_REQUESTS_VERSION"
    "$CLOUD_PYTHON_ENV/bin/python3" -c "$probe" "$CLOUD_REQUESTS_VERSION" >/dev/null 2>&1 || {
      echo 'Pinned requests import or version check failed after install.' >&2
      exit 1
    }
  fi
}
browser_prepare() {
  if ! "$OPS_BROWSER_PYTHON" -c 'import importlib.metadata, sys; sys.exit(importlib.metadata.version("playwright") != sys.argv[1])' "$CLOUD_PLAYWRIGHT_VERSION" >/dev/null 2>&1; then
    [[ -x "$OPS_BROWSER_PYTHON" ]] || python3 -m venv "$CLOUD_PYTHON_ENV"
    "$OPS_BROWSER_PYTHON" -m pip install --disable-pip-version-check "playwright==$CLOUD_PLAYWRIGHT_VERSION"
  fi
  if [[ "$system" == Linux && -f /etc/codex/network-policy.json ]]; then
    require_tool certutil
    if can_apt_install && ! "$OPS_BROWSER_PYTHON" -m playwright install-deps --dry-run firefox; then
      "$OPS_BROWSER_PYTHON" -m playwright install-deps firefox
    fi
    [[ -r "${CODEX_PROXY_CERT:-}" ]] || { echo 'Codex Firefox setup requires the provided public proxy certificate.' >&2; return 1; }
    NODE_EXTRA_CA_CERTS="$CODEX_PROXY_CERT" "$OPS_BROWSER_PYTHON" -m playwright install firefox
  fi
}
pixel_prepare() {
  local pixel_sdk=0 pixel_ndk=0 component
  for component in $components; do
    case "$component" in pixel-android|pixel-access) pixel_sdk=1 ;; esac
    [[ "$component" != pixel-access ]] || pixel_ndk=1
  done
  for tool in go rg nc expect; do require_tool "$tool"; done
  if [[ "$pixel_sdk" == 1 ]]; then
    pixel_environment "$pixel_ndk"
    for tool in java javac unzip bzip2; do require_tool "$tool"; done
    java -version 2>&1 | grep -q 'version "17\.' || { echo 'Pixel builds require the existing Java 17 installation.' >&2; return 1; }
    local sdkmanager="$ANDROID_HOME/cmdline-tools/$CLOUD_ANDROID_COMMAND_TOOLS/bin/sdkmanager" package hash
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
      (
        cache="$(mktemp -d "${TMPDIR:-/tmp}/ops-android-install.XXXXXX")"
        trap 'rm -rf "$cache"' EXIT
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
      )
    fi
    export PATH="$(dirname "$sdkmanager"):$PATH"
    local missing=()
    [[ -d "$ANDROID_HOME/platforms/android-$CLOUD_ANDROID_PLATFORM" ]] || missing+=("platforms;android-$CLOUD_ANDROID_PLATFORM")
    [[ -d "$ANDROID_HOME/build-tools/$CLOUD_ANDROID_BUILD_TOOLS" ]] || missing+=("build-tools;$CLOUD_ANDROID_BUILD_TOOLS")
    [[ "$pixel_ndk" == 0 || -d "$ANDROID_NDK_HOME/toolchains" ]] || missing+=("ndk;$CLOUD_ANDROID_NDK")
    [[ -x "$ANDROID_HOME/platform-tools/adb" ]] || missing+=(platform-tools)
    if [[ "${#missing[@]}" != 0 ]]; then
      printf 'y\n%.0s' {1..100} | "$sdkmanager" --sdk_root="$ANDROID_HOME" --licenses >/dev/null
      "$sdkmanager" --sdk_root="$ANDROID_HOME" "${missing[@]}"
    fi
  fi
  if ! python3 -c 'import yaml, jsonschema' >/dev/null 2>&1; then
    python3 -m venv "$CLOUD_PYTHON_ENV"
    "$CLOUD_PYTHON_ENV/bin/python3" -m pip install --disable-pip-version-check 'PyYAML==6.0.3' 'jsonschema==4.26.0'
    export PATH="$CLOUD_PYTHON_ENV/bin:$PATH"
  fi
  make -C pixel/tools/go build
  if [[ "$pixel_sdk" == 1 ]]; then
    (cd pixel/android && ./gradlew --no-daemon \
      :app:checkDebugAarMetadata :app:checkDebugAndroidTestAarMetadata --console=plain)
  fi
}
pixel_prepared=0
for component in $components; do
  printf 'Preparing %s dependencies\n' "$component"
  case "$component" in satiksme|tuvuma|infra) require_tool cmake ;; esac
  case "$component" in
    ticket-web|ticket)
      require_brave
      browser_prepare
      npm_prepare workloads/ticket-remote/web-client
      require_tool spacetime
      spacetime --version | grep -q "tool version $CLOUD_SPACETIME_VERSION;" || { echo "Requires SpacetimeDB CLI $CLOUD_SPACETIME_VERSION." >&2; exit 1; }
      npm_prepare workloads/ticket-remote/spacetimedb
      if [[ "$component" == ticket ]]; then
        require_tool go
        (cd workloads/ticket-remote && GOENV=off GOFLAGS= GOWORK=off GOTOOLCHAIN=go1.26.7 go mod download)
        npm_prepare workloads/ticket-remote/spacetime-sidecar
      fi ;;
    train)
      require_tool go
      require_tool spacetime
      spacetime --version | grep -q "tool version $CLOUD_SPACETIME_VERSION;" || { echo "Requires SpacetimeDB CLI $CLOUD_SPACETIME_VERSION." >&2; exit 1; }
      npm_prepare workloads/train-bot/web-client
      npm_prepare workloads/train-bot/spacetimedb
      (cd workloads/train-bot && GOENV=off GOFLAGS= GOWORK=off GOTOOLCHAIN=go1.26.7 go mod download)
      (cd workloads/shared-go && GOENV=off GOFLAGS= GOWORK=off GOTOOLCHAIN=go1.26.7 go mod download) ;;
    satiksme)
      requests_prepare
      require_tool go
      workload=satiksme-bot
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
    housekeeper) require_tool go ;;
    logging)
      require_tool go
      require_tool spacetime
      spacetime --version | grep -q "tool version $CLOUD_SPACETIME_VERSION;" || { echo "Requires SpacetimeDB CLI $CLOUD_SPACETIME_VERSION." >&2; exit 1; }
      npm_prepare workloads/operational-logging/spacetimedb
      (cd tools/example.invalid/go && GOENV=off GOFLAGS= GOWORK=off GOTOOLCHAIN=go1.26.7 go mod download) ;;
    infra)
      require_tool go
      (cd tools/example.invalid/go && GOENV=off GOFLAGS= GOWORK=off GOTOOLCHAIN=go1.26.7 go mod download)
      require_tool docker
      docker buildx version >/dev/null || { echo 'Docker Buildx is unavailable.' >&2; exit 1; }
      docker image save --help | grep -Fq -- '--platform' || { echo 'Local image artifacts require a Docker client with image save --platform support.' >&2; exit 1; }
      requests_prepare
      npm_prepare infra/example.invalid/netdata/web-client
      cargo_prepare infra/example.invalid/tiny-vless/rust
      cargo_prepare workloads/shared-rust/telegramweb ;;
    automation) ;;
    pixel-android|pixel-runtime|pixel-access|pixel-tools)
      if [[ "$pixel_prepared" == 0 ]]; then pixel_prepare; pixel_prepared=1; fi
      if [[ "$component" == pixel-access ]]; then require_tool go; fi ;;
    pixel-keyboard-container) require_tool docker ;;
  esac
done
printf 'Dependencies ready for %s; no Git sync, generated source, private config, deployment or phone operation.\n' "${1:-all}"
python3 --version
if command -v node >/dev/null; then node --version; fi
if command -v cargo >/dev/null; then cargo --version; fi
if command -v go >/dev/null; then go version; fi
if command -v spacetime >/dev/null; then spacetime --version; fi
