#!/usr/bin/env bash
set -euo pipefail
# Source checks and upstream build programs must not receive deployment credentials.
for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done
unset runtime_input ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN
# Disposable fixture files use their canonical public modes on every host.
umask 022
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
source tools/cloud/env.sh
# Disposable local fixtures must not use a Mac system proxy or a cloud proxy.
export NO_PROXY="127.0.0.1,localhost,::1${NO_PROXY:+,$NO_PROXY}${no_proxy:+,$no_proxy}"
export no_proxy="$NO_PROXY"
components="$(cloud_components "${1:-all}")"
shared_web_check() {
  if [[ "${TRANSIT_WEB_CHECKED:-0}" != 1 ]]; then
    export TRANSIT_WEB_CHECKED=1
    node --test --test-isolation=none workloads/shared-web/transit.test.js
  fi
}
if [[ "${1:-all}" == all || "${1:-all}" == pixel ]]; then
  failed=()
  if [[ "${1:-all}" == all ]] && ! shared_web_check; then failed+=(shared-web); fi
  for component in $components; do
    if ! bash "$ROOT/tools/cloud/check.sh" "$component"; then failed+=("$component"); fi
  done
  if [[ "${#failed[@]}" != 0 ]]; then
    printf 'Source checks failed: %s\n' "${failed[*]}" >&2
    exit 1
  fi
  echo 'Selected active component source checks passed. The Pixel keyboard container gate, live deployment, signed-in sessions and phone behavior require separate verification.'
  exit 0
fi
fixture_history() {
  local revision
  for revision in "$@"; do
    git cat-file -e "$revision^{commit}" 2>/dev/null || git fetch --no-tags origin "$revision"
  done
}
pixel_history() {
  fixture_history 2dc90853ac48a5f2a55cfc7c119bc3b62c2dc496 85fa84f5a9cc56a1c3d38aa89444b24cd7376e49 d953ff9946f7cc2325fa69161d225176298c6869 3ec2e937ff853c7d6fcc69ce8afb3fc0f0f0cd08 ea2e6df935807aa15a6f20f2d99dff499d9ff69b dd41627b4b99b873c8923ed2cc2bb897a61d23fb d6a6bbbf9f605b7110ff6c3613c52d65cf3ac3b2 c66dc93b63306f948fa3b2276d6c6e70ce78db0b 9d1aa2142b456996f498e4bf74256e2d8aa0a71e b4a66c24979136be2b95f8e923568e64a80bb945 62d10237733b7e81e07706990e06a2f466e44988 076d0ffc3b7684d5a013f2be04257c071af2e93d
}
tuvuma_integration() (
  local temporary database_pid='' port ready=0
  temporary="$(mktemp -d "${TMPDIR:-/tmp}/ops-tuvuma-check.XXXXXX")"
  trap 'if [[ -n "$database_pid" ]]; then kill "$database_pid" 2>/dev/null || true; wait "$database_pid" 2>/dev/null || true; fi; rm -rf "$temporary"' EXIT
  port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')"
  (umask 077 && : > "$temporary/cli.toml")
  spacetime --config-path "$temporary/cli.toml" start --listen-addr "127.0.0.1:$port" --data-dir "$temporary/database" --non-interactive >"$temporary/database.log" 2>&1 &
  database_pid=$!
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
      make -C workloads/ticket-remote test spacetime-build SPACETIME="$(command -v spacetime)" ;;
    train)
      shared_web_check
      fixture_history 95a32f5d46060c5e6020879ea708d283197369b9 cb71307f943eaac3250cb4099dd2ebd5a09c6f74 429965af750a7c7a2395f95de614c5081007bfc3
      mkdir -p output/rust-migration
      make -C workloads/train-bot spacetime-build test build runtime-test SPACETIME="$(command -v spacetime)"
      (cd workloads/train-bot/web-client && npm run build:arrow) ;;
    satiksme)
      shared_web_check
      fixture_history e8c59de862f7d835958537d44edfdcaa0605565f
      make -C workloads/satiksme-bot test live-client-build
      (cd workloads/satiksme-bot/web-client && npm run build:arrow)
      cargo test --locked --manifest-path workloads/satiksme-bot/spacetimedb-rust/Cargo.toml ;;
    tuvuma)
      if [[ -z "${TUVUMA_BASELINE_WASM:-}" ]]; then fixture_history 2e63151e8835890e5df02b0ec52af573ded7b4ef; fi
      make -j2 -C workloads/tuvuma check
      cargo test --locked --manifest-path workloads/tuvuma/server/Cargo.toml
      cargo test --locked --manifest-path workloads/tuvuma/spacetimedb/Cargo.toml
      spacetime build --module-path workloads/tuvuma/spacetimedb
      tuvuma_integration ;;
    housekeeper) make -j2 -C workloads/qbittorrent-housekeeper check ;;
    logging)
      fixture_history f5d84eab6a0ec4e9446977b02764eb5e8073a9da
      make -C workloads/operational-logging test build ;;
    infra)
      make -C tools/example.invalid/go test build-linux
      if [[ -L infra || -L infra/example.invalid || -L infra/example.invalid/host-mirror ]]; then
        echo 'Private host-mirror permissions require local, non-symlink directories.' >&2
        exit 1
      fi
      bash tools/example.invalid/host-mirror.sh permissions --profile example.invalid --mirror-root infra/example.invalid/host-mirror
      python3 tools/cloud/test_deploy_env.py
      fixture_history d55acc394facf7456afef71197426b61e47eadee
      python3 tools/example.invalid/rust/tests/deployment_archive_e2e.py
      python3 tools/example.invalid/test_deployment_failure_propagation.py
      fixture_history 16f37b6c3bcc9b9502fd6e0000bc13cffd399433 bebfb8c9659a132a0e089ecf673b310a49a95fe2 2bb58075c1b537676b9ee3c1d71831ce68d08937
      fixture_history 8589d879a351b09d7ab8c164443e9735e1308b79 2cb5a13795c8acd1e01564b223c17ec5ea23f7b9 01caa654b79c42ba62e8aed5340ee53d0be20fd6 e51fae56f9adf2334c5ab4640970ecf6d8b1b670 af78e96f2882d51e0d96a18b202cd2bb0954c5ef cb71307f943eaac3250cb4099dd2ebd5a09c6f74 2762d220045464de79d2c1e9fe20f8439b9aa2b5 ab1aab551cf5cd7924c38cca339c17620c1fb4cf 7d8d7f8e007696c42d77d2ca70724cc61f4c76c9
      cargo test --locked --manifest-path tools/example.invalid/rust/Cargo.toml
      cargo build --locked --release --manifest-path tools/example.invalid/rust/Cargo.toml --bins
      python3 tools/example.invalid/rust/tests/deployment_artifacts_e2e.py
      python3 tools/example.invalid/rust/tests/config_e2e.py
      python3 tools/example.invalid/rust/tests/config_policy_e2e.py
      python3 tools/example.invalid/rust/tests/netdata_e2e.py
      python3 tools/example.invalid/rust/tests/deployment_validate_e2e.py --native tools/example.invalid/go/bin/arbuzas-deployment-validate-native --candidate-deploy tools/example.invalid/deploy.sh
      python3 tools/example.invalid/rust/tests/meshcentral_validate_e2e.py --native tools/example.invalid/go/bin/arbuzas-deployment-validate-native --candidate tools/example.invalid/deploy.sh
      python3 tools/example.invalid/rust/tests/deployment_service_plan_e2e.py
      python3 tools/example.invalid/rust/tests/deployment_pure_policy_e2e.py tools/example.invalid/go/bin/arbuzas-deployment-validate-native
      python3 tools/example.invalid/rust/tests/qbittorrent_runtime_e2e.py
      python3 tools/example.invalid/rust/tests/tailscale_route_e2e.py
      cargo test --locked --manifest-path workloads/shared-rust/telegramweb/Cargo.toml --all-features
      cargo test --locked --manifest-path infra/example.invalid/tiny-vless/rust/Cargo.toml
      cargo build --locked --release --manifest-path infra/example.invalid/tiny-vless/rust/Cargo.toml
      python3 infra/example.invalid/tiny-vless/test_rate_limit.py
      python3 infra/example.invalid/tiny-vless/test_host_policy.py
      (cd infra/example.invalid/netdata/web-client && npm test && npm run build)
      python3 tools/example.invalid/rust/tests/release_source_e2e.py
      python3 tools/example.invalid/test_compose_rollback.py
      bash tools/example.invalid/test_host_mirror_secret_policy.sh
      python3 tools/example.invalid/rust/tests/release_env_e2e.py
      bash tools/example.invalid/test_satiksme_analyzer_secret_migration.sh ;;
    automation)
      bash -n "$ROOT/tools/cloud/test_env.sh" || exit $?
      bash tools/cloud/test_env.sh
      bash automation/task-executor/scripts/drain_runner_smoke_test.sh ;;
    pixel-android)
      pixel_environment
      provenance_status=0
      provenance_output="$(bash "$ROOT/pixel/tools/build_orchestrator_apk.sh" --print-provenance)" || provenance_status=$?
      if (( provenance_status != 0 )); then
        exit "$provenance_status"
      fi
      provenance_count=0
      while IFS='=' read -r provenance_field provenance_value || [[ -n "$provenance_field" ]]; do
        case "$provenance_field" in
          '') continue ;;
          ORCHESTRATOR_RELEASE_ID|ORCHESTRATOR_SOURCE_COMMIT|ORCHESTRATOR_SOURCE_DIRTY|ORCHESTRATOR_BUILD_TIME)
            [[ -n "$provenance_value" ]] || { echo 'Incomplete orchestrator provenance.' >&2; exit 1; }
            export "$provenance_field=$provenance_value"
            provenance_count=$((provenance_count + 1))
            ;;
          *)
            echo 'Incomplete orchestrator provenance.' >&2
            exit 1
            ;;
        esac
      done <<<"$provenance_output"
      if (( provenance_count != 4 )); then
        echo 'Incomplete orchestrator provenance.' >&2
        exit 1
      fi
      pixel_history
      if [[ "${PIXEL_HEALTH_MEASURE:-0}" == 1 || "${PIXEL_MEDIA_MEASURE:-0}" == 1 || "${PIXEL_STORE_MEASURE:-0}" == 1 || "${PIXEL_SUPERVISOR_MEASURE:-0}" == 1 || "${PIXEL_VISUAL_MEASURE:-0}" == 1 ]]; then
        (cd pixel/android && ./gradlew test :app:assembleDebug :app:assembleDebugAndroidTest --console=plain)
        for parity in pixel/android/pixel-health/tests/run-*.sh; do
          printf 'Checking Pixel JNI parity: %s\n' "${parity##*/}"
          PIXEL_PARITY_PREPARE_ONLY=0 bash "$parity"
        done
      else
        parity_inits=()
        parity_status=0
        for parity in pixel/android/pixel-health/tests/run-*.sh; do
          printf 'Checking Pixel JNI parity: %s\n' "${parity##*/}"
          parity_output="$(PIXEL_PARITY_PREPARE_ONLY=1 bash "$parity")" || parity_status=$?
          parity_count=0
          parity_init=""
          if [[ -n "$parity_output" ]]; then
            while IFS= read -r parity_line || [[ -n "$parity_line" ]]; do
              case "$parity_line" in
                PIXEL_PARITY_INIT_SCRIPT=*)
                  parity_count=$((parity_count + 1))
                  parity_init="${parity_line#PIXEL_PARITY_INIT_SCRIPT=}"
                  ;;
                *)
                  printf '%s\n' "$parity_line"
                  ;;
              esac
            done <<<"$parity_output"
          fi
          if (( parity_status != 0 )); then
            echo "Parity prepare failed for ${parity##*/}." >&2
            break
          fi
          if (( parity_count != 1 )) || [[ "$parity_init" != /* || -L "$parity_init" || ! -f "$parity_init" || ! -r "$parity_init" ]]; then
            echo "Parity prepare for ${parity##*/} did not emit exactly one readable init script." >&2
            parity_status=1
            break
          fi
          parity_inits+=("--init-script" "$parity_init")
        done
        if (( parity_status == 0 )); then
          for parity_init in "${parity_inits[@]}"; do
            [[ "$parity_init" == --init-script ]] && continue
            if [[ "$parity_init" != /* || -L "$parity_init" || ! -f "$parity_init" || ! -r "$parity_init" ]]; then
              echo 'A parity init script changed before Gradle.' >&2
              parity_status=1
              break
            fi
          done
        fi
        if (( parity_status == 0 )); then
          (cd pixel/android && ./gradlew "${parity_inits[@]}" test :app:assembleDebug :app:assembleDebugAndroidTest :app:visualVerifyRestartIdentity --console=plain) || parity_status=$?
        fi
        if (( parity_status != 0 )); then
          exit "$parity_status"
        fi
      fi ;;
    pixel-runtime)
      pixel_environment
      pixel_history
      cargo test --locked --manifest-path pixel/android/pixel-health/Cargo.toml --all-features
      cargo build --locked --release --manifest-path pixel/android/pixel-health/Cargo.toml --features ticket-health-monitor,workspace-cleanup --bins
      for fixture in pixel/android/runtime-tests/test_*.sh; do
        printf 'Checking Pixel runtime fixture: %s\n' "${fixture##*/}"
        if [[ "${fixture##*/}" == test_pixel_management_health_contract.sh ]]; then
          PIXEL_MANAGEMENT_HEALTH_EXECUTABLE="$ROOT/pixel/android/pixel-health/target/release/pixel-runtime-cleanup" bash "$fixture"
        else
          bash "$fixture"
        fi
      done
      python3 pixel/android/pixel-health/tests/runtime_cleanup_e2e.py pixel/android/pixel-health/target/release/pixel-runtime-cleanup
      ;;
    pixel-access)
      pixel_environment
      bash pixel/tools/test_transport.sh
      python3 pixel/tools/test_mirror_pull.py
      python3 pixel/tools/test_adb_boot.py
      bash pixel/tools/build_dropbear_android_prebuilt.sh --ndk-root "$ANDROID_NDK_HOME" --out-dir "$ROOT/pixel/.artifacts/access/dropbear/2025.89"
      bash pixel/tools/build_tailscale_android_bundle.sh --version v1.80.3 --out-dir "$ROOT/pixel/.artifacts/access/tailscale/v1.80.3" ;;
    pixel-tools)
      pixel_environment
      pixel_history
      python3 pixel/tools/sync_component_registry.py --check
      python3 pixel/tools/validate_contracts.py
      python3 pixel/tools/tests/test_ticket_health_monitor_rust.py
      python3 pixel/tools/tests/test_workspace_cleanup_rust.py
      python3 pixel/tools/tests/test_control_code_cleanup_handoff.py ;;
    pixel-keyboard-container)
      require_tool docker
      docker info >/dev/null
      docker run --rm --init --network none --cpus=1 --memory=1g --memory-swap=1g \
        -v "$ROOT/pixel/android/ticket-root-keyboard:/input:ro" -w /work "rust:$CLOUD_RUST_VERSION-bookworm" \
        bash -c 'cp -R /input/. /work/ && cargo build --locked --offline --release && python3 tests/process_contract.py target/release/ticket-root-keyboard' ;;
  esac
done
echo 'Selected source checks passed. Builds can refresh tracked generated assets; inspect the diff before saving. Live deployment, signed-in sessions and phone behavior require separate verification.'
