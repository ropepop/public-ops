#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
source tools/cloud/env.sh
# Disposable local fixtures must not use a Mac system proxy or a cloud proxy.
export NO_PROXY="127.0.0.1,localhost,::1${NO_PROXY:+,$NO_PROXY}${no_proxy:+,$no_proxy}"
export no_proxy="$NO_PROXY"
components="$(cloud_components "${1:-all}")"
if [[ "${1:-all}" == all ]]; then
  failed=()
  for component in $components; do
    if ! bash "$ROOT/tools/cloud/check.sh" "$component"; then failed+=("$component"); fi
  done
  if [[ "${#failed[@]}" != 0 ]]; then
    printf 'Source checks failed: %s\n' "${failed[*]}" >&2
    exit 1
  fi
  echo 'All active component source checks passed. Live deployment, signed-in sessions and phone behavior require separate verification.'
  exit 0
fi
fixture_history() {
  local revision
  for revision in "$@"; do
    git cat-file -e "$revision^{commit}" 2>/dev/null || git fetch --no-tags origin "$revision"
  done
}
tuvuma_integration() (
  local temporary database_pid port ready=0
  temporary="$(mktemp -d "${TMPDIR:-/tmp}/ops-tuvuma-check.XXXXXX")"
  port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')"
  spacetime start --listen-addr "127.0.0.1:$port" --data-dir "$temporary/database" --non-interactive >"$temporary/database.log" 2>&1 &
  database_pid=$!
  trap 'kill "$database_pid" 2>/dev/null || true; wait "$database_pid" 2>/dev/null || true; rm -rf "$temporary"' EXIT
  for attempt in {1..100}; do
    if curl -fsS "http://127.0.0.1:$port/v1/ping" >/dev/null 2>&1; then ready=1; break; fi
    kill -0 "$database_pid" 2>/dev/null || break
    sleep 0.1
  done
  [[ "$ready" == 1 ]] || { echo 'Disposable Tuvuma database failed to start.' >&2; return 1; }
  SPACETIME_URL="http://127.0.0.1:$port" make -C workloads/tuvuma integration-test
)
for component in $components; do
  printf 'Checking %s source and disposable fixtures\n' "$component"
  case "$component" in
    ticket-web)
      require_brave
      make -C workloads/ticket-remote web-client-build SPACETIME="$(command -v spacetime)"
      (cd workloads/ticket-remote/web-client && npm test) ;;
    ticket)
      fixture_history 645ca9031b4a89ad3848591127fbae060bac72d5
      require_brave
      make -C workloads/ticket-remote test spacetime-build web-client-build SPACETIME="$(command -v spacetime)" ;;
    train)
      fixture_history 95a32f5d46060c5e6020879ea708d283197369b9 cb71307f943eaac3250cb4099dd2ebd5a09c6f74
      make -C workloads/train-bot spacetime-build test build runtime-test SPACETIME="$(command -v spacetime)"
      (cd workloads/train-bot/web-client && npm run build:arrow) ;;
    satiksme)
      fixture_history e8c59de862f7d835958537d44edfdcaa0605565f
      make -C workloads/satiksme-bot test spacetime-build live-client-build
      (cd workloads/satiksme-bot/web-client && npm run build:arrow)
      cargo test --locked --manifest-path workloads/satiksme-bot/spacetimedb-rust/Cargo.toml ;;
    tuvuma)
      make -C workloads/tuvuma check
      cargo test --locked --manifest-path workloads/tuvuma/server/Cargo.toml
      cargo test --locked --manifest-path workloads/tuvuma/spacetimedb/Cargo.toml
      spacetime build --module-path workloads/tuvuma/spacetimedb
      tuvuma_integration ;;
    housekeeper) make -C workloads/qbittorrent-housekeeper check ;;
    logging)
      fixture_history f5d84eab6a0ec4e9446977b02764eb5e8073a9da
      make -C workloads/operational-logging test build ;;
    infra)
      fixture_history 16f37b6c3bcc9b9502fd6e0000bc13cffd399433 bebfb8c9659a132a0e089ecf673b310a49a95fe2 2bb58075c1b537676b9ee3c1d71831ce68d08937
      cargo test --locked --manifest-path tools/example.invalid/rust/Cargo.toml
      cargo test --locked --manifest-path workloads/shared-rust/telegramweb/Cargo.toml --all-features
      cargo test --locked --manifest-path infra/example.invalid/tiny-vless/rust/Cargo.toml
      cargo build --locked --release --manifest-path infra/example.invalid/tiny-vless/rust/Cargo.toml
      python3 infra/example.invalid/tiny-vless/test_rate_limit.py
      python3 infra/example.invalid/tiny-vless/test_host_policy.py
      (cd infra/example.invalid/netdata/web-client && npm test && npm run build)
      python3 infra/example.invalid/jellyfin/test_bootstrap.py
      python3 tools/example.invalid/test_compose_rollback.py
      bash tools/example.invalid/test_deployment_reporting.sh
      bash tools/example.invalid/test_host_mirror_secret_policy.sh
      bash tools/example.invalid/test_release_env_permissions.sh
      bash tools/example.invalid/test_satiksme_analyzer_secret_migration.sh ;;
    automation) bash automation/task-executor/scripts/drain_runner_smoke_test.sh ;;
  esac
done
echo 'Selected source checks passed. Builds can refresh tracked generated assets; inspect the diff before saving. Live deployment, signed-in sessions and phone behavior require separate verification.'
