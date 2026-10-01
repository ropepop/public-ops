#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCRIPT_PATH="${REPO_ROOT}/tools/example.invalid/deploy.sh"
COMPOSE_PATH="${REPO_ROOT}/infra/example.invalid/docker/compose.yml"
TRAIN_DOCKERFILE_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/train-bot.Dockerfile"
SATIKSME_DOCKERFILE_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/satiksme-bot.Dockerfile"
TICKET_PHONE_BRIDGE_DOCKERFILE_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/ticket-phone-bridge.Dockerfile"
TICKET_PHONE_BRIDGE_NATIVE_SOURCE_PATH="${REPO_ROOT}/tools/example.invalid/rust/src/ticket_phone_bridge.rs"
ARBUZAS_EXAMPLE_ENV_PATH="${REPO_ROOT}/infra/example.invalid/docker/env/example.invalid.example.env"
QBITTORRENT_DOCKERFILE_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/qbittorrent.Dockerfile"
QBITTORRENT_ENTRYPOINT_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/qbittorrent-entrypoint.sh"
QBITTORRENT_MEMORY_HEALTH_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/qbittorrent-memory-health.sh"
QBITTORRENT_STORAGE_INSTALLER_PATH="${REPO_ROOT}/infra/example.invalid/qbittorrent/install-storage.sh"
QBITTORRENT_CONFIG_RECONCILER_PATH="${REPO_ROOT}/tools/example.invalid/rust/src/qbittorrent_config.rs"
QBITTORRENT_MOUNT_UNIT_PATH="${REPO_ROOT}/infra/example.invalid/qbittorrent/etc/systemd/system/srv-arbuzas-qbittorrent-storage.mount"
QBITTORRENT_LOOP_MODULE_PATH="${REPO_ROOT}/infra/example.invalid/host-security/modules-load/arbuzas-qbittorrent-loop.conf"
QBITTORRENT_LOOP_ORDERING_PATH="${REPO_ROOT}/infra/example.invalid/host-security/systemd/srv-arbuzas-qbittorrent-storage.mount.d/10-loop-module-ordering.conf"
QBITTORRENT_RUNBOOK_PATH="${REPO_ROOT}/docs/runbooks/QBITTORRENT_TAILSCALE.md"
JELLYFIN_BOOTSTRAP_PATH="${REPO_ROOT}/tools/example.invalid/rust/src/jellyfin_bootstrap.rs"
TINY_VLESS_ROOT="${REPO_ROOT}/infra/example.invalid/tiny-vless"
TINY_VLESS_COMPOSE_PATH="${TINY_VLESS_ROOT}/docker-compose.yml"
TINY_VLESS_MANAGER_PATH="${TINY_VLESS_ROOT}/rust/src/manager.rs"
TINY_VLESS_CLEARNET_INSTALLER_PATH="${REPO_ROOT}/tools/example.invalid/configure_tiny_vless_clearnet_sub.py"
TINY_VLESS_MOBILITY_CONFIGURATOR_PATH="${REPO_ROOT}/tools/example.invalid/configure_tiny_vless_mobility.py"
TINY_VLESS_KARING_CONFIGURATOR_PATH="${REPO_ROOT}/tools/example.invalid/configure_tiny_vless_karing_compat.py"
TINY_VLESS_MOBILITY_TEST_PATH="${REPO_ROOT}/tools/example.invalid/test_tiny_vless_mobility.py"
TINY_VLESS_SUSTAINED_TEST_PATH="${REPO_ROOT}/tools/example.invalid/test_tiny_vless_sustained.py"
TINY_VLESS_RATE_LIMIT_TEST_PATH="${TINY_VLESS_ROOT}/test_rate_limit.py"
HOST_MIRROR_PATH="${REPO_ROOT}/tools/example.invalid/host-mirror.sh"
HOST_MIRROR_MANIFEST_PATH="${REPO_ROOT}/infra/example.invalid/host-mirror/.host-mirror-manifest.json"
ACTIVE_PHONE_BROKER_WORKLOAD_PATH="${REPO_ROOT}/workloads/phone-broker"
ACTIVE_CHATGPT_WORKLOAD_PATH="${REPO_ROOT}/workloads/chatgpt-broker"
CHATGPT_BROKER_DOCKERFILE_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/chatgpt-broker.Dockerfile"
CHATGPT_BOT_DOCKERFILE_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/chatgpt-bot.Dockerfile"
CHATGPT_HOST_ENV_PATH="${REPO_ROOT}/infra/example.invalid/host-mirror/etc/example.invalid/env/chatgpt-broker.env"
ACTIVE_SUBSCRIPTION_WORKLOAD_PATH="${REPO_ROOT}/workloads/subscription-bot"
SUBSCRIPTION_DOCKERFILE_PATH="${REPO_ROOT}/infra/example.invalid/docker/images/subscription-bot.Dockerfile"
SUBSCRIPTION_MODULE_RUNBOOK_PATH="${REPO_ROOT}/docs/runbooks/MODULE_SUBSCRIPTION_BOT.md"
SUBSCRIPTION_HOST_ENV_PATH="${REPO_ROOT}/infra/example.invalid/host-mirror/etc/example.invalid/env/subscription-bot.env"
SUBSCRIPTION_TUNNEL_CREDENTIAL_PATH="${REPO_ROOT}/infra/example.invalid/host-mirror/etc/example.invalid/cloudflared/subscription-bot.json"
SUBSCRIPTION_TUNNEL_CONFIG_PATH="${REPO_ROOT}/infra/example.invalid/host-mirror/etc/example.invalid/cloudflared/subscription-bot.yml"
CURRENT_RELEASE_ENV_PATH="${REPO_ROOT}/infra/example.invalid/host-mirror/etc/example.invalid/current/release.env"
MESHCENTRAL_CONFIG_PATH="${REPO_ROOT}/infra/example.invalid/host-mirror/etc/example.invalid/env/meshcentral-config.json"
TRAIN_LDFLAGS_PATH="${REPO_ROOT}/workloads/train-bot/scripts/ldflags.sh"
SATIKSME_LDFLAGS_PATH="${REPO_ROOT}/workloads/satiksme-bot/scripts/ldflags.sh"
MEMORY_REPORT_PATH="${REPO_ROOT}/tools/example.invalid/rust/src/memory_report.rs"
LOCAL_RELEASE_GC_PATH="${REPO_ROOT}/tools/example.invalid/local_release_gc.sh"
MEMORY_REPORT_DEFAULT_PATH="${REPO_ROOT}/infra/example.invalid/memory-report/etc/default/arbuzas-memory-report"
MEMORY_REPORT_SERVICE_PATH="${REPO_ROOT}/infra/example.invalid/memory-report/etc/systemd/system/arbuzas-memory-report.service"
MEMORY_REPORT_TIMER_PATH="${REPO_ROOT}/infra/example.invalid/memory-report/etc/systemd/system/arbuzas-memory-report.timer"
NETDATA_CONFIG_PATH="${REPO_ROOT}/infra/example.invalid/netdata/netdata.conf"
NETDATA_DOCKER_CONFIG_PATH="${REPO_ROOT}/infra/example.invalid/netdata/go.d/docker.conf"
NETDATA_DOCKER_SD_CONFIG_PATH="${REPO_ROOT}/infra/example.invalid/netdata/go.d/sd/docker.conf"
NETDATA_SYSTEMD_CONFIG_PATH="${REPO_ROOT}/infra/example.invalid/netdata/go.d/systemdunits.conf"
NETDATA_DASHBOARD_PATH="${REPO_ROOT}/infra/example.invalid/netdata/dashboards/kitty-gration-operations.json"
NETDATA_DASHBOARD_WEB_CLIENT_ROOT="${REPO_ROOT}/infra/example.invalid/netdata/web-client"
NETDATA_DASHBOARD_WEB_ROOT="${REPO_ROOT}/infra/example.invalid/netdata/web/example.invalid"
NETDATA_NATIVE_DASHBOARD_ROOT="${REPO_ROOT}/infra/example.invalid/netdata/native-dashboard"
NETDATA_NATIVE_DASHBOARD_SERVICE_PATH="${NETDATA_NATIVE_DASHBOARD_ROOT}/arbuzas-netdata-native-dashboard.service"
NETDATA_NATIVE_DASHBOARD_DROPIN_PATH="${NETDATA_NATIVE_DASHBOARD_ROOT}/netdata-native-dashboard.conf"
THINKPAD_FAN_DEFAULT_PATH="${REPO_ROOT}/infra/example.invalid/thinkpad-fan/etc/default/arbuzas-thinkpad-fan"
THINKPAD_FAN_MODPROBE_PATH="${REPO_ROOT}/infra/example.invalid/thinkpad-fan/etc/modprobe.d/arbuzas-thinkpad-fan.conf"
THINKPAD_FAN_SERVICE_PATH="${REPO_ROOT}/infra/example.invalid/thinkpad-fan/etc/systemd/system/arbuzas-thinkpad-fan.service"
THINKPAD_FAN_SCRIPT_PATH="${REPO_ROOT}/infra/example.invalid/thinkpad-fan/usr/local/libexec/arbuzas-thinkpad-fan.py"

if [[ ! -f "${SCRIPT_PATH}" ]]; then
  echo "FAIL: missing example.invalid deploy script at ${SCRIPT_PATH}" >&2
  exit 1
fi

for tiny_vless_file in \
  "${TINY_VLESS_COMPOSE_PATH}" \
  "${TINY_VLESS_MANAGER_PATH}" \
  "${TINY_VLESS_ROOT}/rust/Cargo.toml" \
  "${TINY_VLESS_ROOT}/rust/Cargo.lock" \
  "${TINY_VLESS_CLEARNET_INSTALLER_PATH}" \
  "${TINY_VLESS_MOBILITY_CONFIGURATOR_PATH}" \
  "${TINY_VLESS_KARING_CONFIGURATOR_PATH}" \
  "${TINY_VLESS_MOBILITY_TEST_PATH}" \
  "${TINY_VLESS_SUSTAINED_TEST_PATH}" \
  "${TINY_VLESS_RATE_LIMIT_TEST_PATH}" \
  "${TINY_VLESS_ROOT}/host/tiny-vless-abuse-blocks" \
  "${TINY_VLESS_ROOT}/host/tiny-vless-abuse-blocks.service" \
  "${TINY_VLESS_ROOT}/host/tiny-vless-rate-limit" \
  "${TINY_VLESS_ROOT}/host/tiny-vless-rate-limit.service" \
  "${TINY_VLESS_ROOT}/host/tiny-vless-rate-limit.timer"; do
  if [[ ! -f "${tiny_vless_file}" ]]; then
    echo "FAIL: missing managed tiny-VLESS file at ${tiny_vless_file}" >&2
    exit 1
  fi
done

cargo build --locked --release --manifest-path "${TINY_VLESS_ROOT}/rust/Cargo.toml" \
  --bin tiny-vless-manager --bin tiny-vless-host-policy -j1

python3 - "${SCRIPT_PATH}" "${COMPOSE_PATH}" "${TINY_VLESS_COMPOSE_PATH}" "${TINY_VLESS_MANAGER_PATH}" "${TINY_VLESS_CLEARNET_INSTALLER_PATH}" "${TINY_VLESS_MOBILITY_CONFIGURATOR_PATH}" "${TINY_VLESS_KARING_CONFIGURATOR_PATH}" "${TINY_VLESS_MOBILITY_TEST_PATH}" "${TINY_VLESS_SUSTAINED_TEST_PATH}" <<'PY_TINY_VLESS_CONTRACT'
from pathlib import Path
import subprocess
import sys
import tomllib

script = Path(sys.argv[1]).read_text(encoding="utf-8")
main_compose = Path(sys.argv[2]).read_text(encoding="utf-8")
tiny_compose = Path(sys.argv[3]).read_text(encoding="utf-8")
tiny_root = Path(sys.argv[3]).parent
native_manager = tiny_root / "rust/target/release/tiny-vless-manager"
clearnet_installer = Path(sys.argv[5]).read_text(encoding="utf-8")
mobility_configurator = Path(sys.argv[6]).read_text(encoding="utf-8")
karing_configurator = Path(sys.argv[7]).read_text(encoding="utf-8")
mobility_test = Path(sys.argv[8]).read_text(encoding="utf-8")
sustained_test = Path(sys.argv[9]).read_text(encoding="utf-8")
manifest = tomllib.loads((tiny_root / "rust/Cargo.toml").read_text())
if {item["name"]: item["path"] for item in manifest["bin"]} != {
    "tiny-vless-manager": "src/manager.rs", "tiny-vless-host-policy": "src/main.rs",
}:
    raise SystemExit("tiny-VLESS source bundle does not build both native owners")
for action, label in (("rate-limit", "tiny-vless-rate-limit"), ("abuse-blocks", "tiny-vless-abuse-blocks")):
    launcher = tiny_root / "host" / label
    if launcher.read_text() != f'#!/bin/sh\nexec /usr/local/libexec/tiny-vless-host-policy {action} "$@"\n':
        raise SystemExit("tiny-VLESS native launcher contract is invalid")
help_result = subprocess.run([native_manager, "--help"], capture_output=True, text=True, check=True)
for option in ("adopt", "deploy", "validate", "rollback", "abort", "commit", "default 18081"):
    if option not in help_result.stdout:
        raise SystemExit("tiny-VLESS native CLI contract is incomplete")
for arguments, expected in ((["validate", "--level", "invalid"], 2), (["validate", "--clearnet-port", "-1"], 1), (["validate", "--source-dir", "--help"], 2)):
    result = subprocess.run([native_manager, *arguments], capture_output=True)
    if result.returncode != expected:
        raise SystemExit("tiny-VLESS native CLI accepted invalid options")
# Populated SQLite, HTTP and transaction contracts are exercised at the
# process boundary in rust/tests/manager_e2e.py. Linux artifact admission is
# exercised by manager_cache_e2e.py.


digest = "ghcr.io/mhsanaei/3x-ui@sha256:e0f90c10902e0e74f947d5a9efe017b273804477430233bbfc4918542ffe366c"
for required in (
    digest,
    "container_name: tiny-vless-3xui",
    "/opt/tiny-vless/db:/etc/x-ui",
    "/etc/example.invalid/secrets/tiny-vless/cert:/root/cert",
    "ipv4_address: 192.0.2.1",
    'cpus: "1.50"',
    "mem_limit: 1g",
    "memswap_limit: 1g",
    "pids_limit: 256",
):
    if required not in tiny_compose:
        raise SystemExit(f"tiny-VLESS Compose contract is missing: {required}")
if "3x-ui:latest" in tiny_compose:
    raise SystemExit("tiny-VLESS image must be pinned by digest")
if "tiny-vless-3xui" in main_compose or "  tiny_vless:" in main_compose:
    raise SystemExit("tiny-VLESS was incorrectly merged into the main Compose project")
if '"0.0.0.0:8447:8447/udp"' not in tiny_compose:
    raise SystemExit("tiny-VLESS Compose does not publish dedicated Hysteria UDP/8447")
if '"${PUBLIC_VLESS_ADDRESS:-192.0.2.1}:18448:18448/tcp"' not in tiny_compose:
    raise SystemExit("tiny-VLESS Compose does not publish dedicated H2 recovery TCP/18448")
if ":443:443/tcp" in tiny_compose or ":443:443/udp" in tiny_compose:
    raise SystemExit("tiny-VLESS Compose still publishes a standard VPN port")
for retired_mapping in ('8444:8444/udp', '8445:8445/udp'):
    if retired_mapping in tiny_compose:
        raise SystemExit(f"tiny-VLESS Compose still publishes retired mapping: {retired_mapping}")

if "DEFAULT_PUBLIC_PORT = 18081" not in clearnet_installer:
    raise SystemExit("clearnet installer does not default to port 18081")
if "HYSTERIA_PORT = 8447" not in mobility_configurator or "H2_RECOVERY_PORT = 18448" not in mobility_configurator:
    raise SystemExit("mobility configurator does not create the niche-port profiles")
if "STANDARD_HYSTERIA_PORT" in mobility_configurator or "mobility-hy2-standard-443" in mobility_configurator:
    raise SystemExit("mobility configurator still creates the retired Hysteria A/B profile")
for retired_profile in ("mobility-h3", "mobility-mkcp", "VLESS XHTTP H3", "VMess mKCP"):
    if retired_profile in mobility_configurator:
        raise SystemExit(f"mobility configurator still creates retired profile: {retired_profile}")
for required in (
    '"subSortIndex": 5',
    'counts != {"clients": 5, "inbounds": 5, "attachments": 5}',
    "counts != (4, 4, 4)",
    "len(links) != 5",
    'print("subscription_profiles=5")',
):
    if required not in karing_configurator:
        raise SystemExit(f"Karing configurator does not enforce the five-profile reroll: {required}")
if "EXPECTED_HYSTERIA_PORTS = (8447,)" not in mobility_test or '"--hysteria-port"' not in mobility_test:
    raise SystemExit("mobility test does not enforce Hysteria UDP/8447")
if "EXPECTED_PROFILE_COUNT = 5" not in mobility_test:
    raise SystemExit("mobility test does not enforce the five-profile subscription")
for retired_label in ("mobility-vless-xhttp-h3", "mobility-vmess-mkcp"):
    if retired_label in mobility_test or retired_label in sustained_test:
        raise SystemExit(f"VPN test still expects retired profile: {retired_label}")
if (
    '"--rebind-min-payload-seconds"' not in mobility_test
    or "payload_elapsed >= min_payload_seconds" not in mobility_test
    or "if args.rebind_min_payload_seconds and not args.simulate_udp_rebind" not in mobility_test
    or "first_payload_at" not in mobility_test
):
    raise SystemExit("mobility test does not enforce sustained rebind payload duration")
for required in (
    "MIN_PAYLOAD_SECONDS = 60.0",
    "MAX_CHUNKED_PAYLOAD_SECONDS = 120.0",
    "A completely new core process proves the required fresh",
    "successful_bytes",
    'raise RunnerError("stage_provider_instability")',
    'print("monitor=ready cadence=1hz"',
    'STAGE_KINDS = ("stream", "download", "upload")',
    "PROFILE_COUNT = len(EXPECTED_LABELS)",
    "STAGE_COUNT = PROFILE_COUNT * len(STAGE_KINDS)",
    "/{STAGE_COUNT}",
):
    if required not in sustained_test:
        raise SystemExit(f"sustained mobility test contract is missing: {required}")
for required in (
    "  tiny_vless\n",
    "tiny_vless_deployment_selected()",
    "run_remote_tiny_vless_manager_at_source()",
    "adopt_remote_tiny_vless()",
    "deploy_remote_tiny_vless()",
    "commit_remote_tiny_vless()",
    "rollback_remote_tiny_vless()",
    "abort_remote_tiny_vless()",
    "validate_remote_tiny_vless_workload_health()",
    'copy_tree_into_release "infra/example.invalid/tiny-vless"',
    'copy_tree_into_fast_release_overlay "infra/example.invalid/tiny-vless"',
    "run_timed_phase adopt_tiny_vless adopt_remote_tiny_vless",
    "run_timed_phase restart_tiny_vless deploy_remote_tiny_vless",
    "run_timed_phase commit_tiny_vless commit_remote_tiny_vless",
    "run_timed_phase rollback_tiny_vless rollback_remote_tiny_vless",
    "prepare_remote_tiny_vless_config_rollback()",
    "restore_remote_tiny_vless_config_rollback()",
):
    if required not in script:
        raise SystemExit(f"shared deploy umbrella is missing tiny-VLESS wiring: {required}")

# The actual frozen/native fixture below proves Tiny-only main Compose isolation.
selection = script.split("resolve_requested_services() {", 1)[1].split("populate_current_diagnostic_services() {", 1)[0]
if "service-plan" not in selection:
    raise SystemExit("shared deploy does not use the native service selection owner")

config_apply = script.split("deploy_config_from_mirror() {", 1)[1].split("\n}\n\nwhile (( $# > 0 ));", 1)[0]
if '[[ "${service_name}" == "tiny_vless" ]]' not in config_apply:
    raise SystemExit("deploy-config does not split tiny_vless from main Compose services")
if "run_remote_tiny_vless_manager_at_source" not in config_apply:
    raise SystemExit("deploy-config does not apply tiny-VLESS through its external component manager")
for transaction_step in (
    "prepare_remote_tiny_vless_config_rollback",
    "restore_remote_tiny_vless_config_rollback",
    "abort",
    "commit",
):
    if transaction_step not in config_apply:
        raise SystemExit(f"deploy-config tiny-VLESS transaction is missing: {transaction_step}")
PY_TINY_VLESS_CONTRACT

python3 "${TINY_VLESS_RATE_LIMIT_TEST_PATH}"
python3 "${TINY_VLESS_ROOT}/test_host_policy.py"

# The primary fixture executes frozen selectors and actual candidate callers.
# It covers Tiny-only empty arrays on macOS Bash3, fast Ticket, ordered scopes,
# build/pull/tunnels, invalid plans before effects and the Tuvuma budget gate.
cargo build --locked --release --manifest-path "${REPO_ROOT}/tools/example.invalid/rust/Cargo.toml" \
  --bin arbuzas-deployment-validate -j 1
python3 -B "${REPO_ROOT}/tools/example.invalid/rust/tests/deployment_service_plan_e2e.py" \
  --native "${REPO_ROOT}/tools/example.invalid/rust/target/release/arbuzas-deployment-validate" \
  --candidate-deploy "${SCRIPT_PATH}"

# A housekeeper update must not rebuild, stop, configure, or republish qBittorrent.
bash -s -- "${SCRIPT_PATH}" <<'BASH_HOUSEKEEPER_SCOPE'
set -euo pipefail
script_path="$1"
SCRIPT_DIR="$(dirname "${script_path}")"
action=deploy
require_cmd() { command -v "$1" >/dev/null; }
# The shared native helper was built by the primary fixture immediately above.
cargo() { return 0; }
for function_name in array_contains append_unique resolve_requested_services compose_service_args \
  compose_target_service_args_without_tunnels compose_target_tunnel_service_args compose_all_service_args \
  compose_build_service_args targeted_service_selected qbittorrent_deployment_selected \
  prepare_remote_qbittorrent_runtime publish_remote_qbittorrent_tailscale \
  build_remote_release_images activate_remote_release_services validate_remote_selected_workload_health; do
  eval "$(awk -v start="${function_name}() {" '
    $0 == start { copying = 1; print; next }
    copying && /^[a-zA-Z_][a-zA-Z0-9_]*\(\) \{/ { exit }
    copying { print }
  ' "${script_path}")"
done
tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-housekeeper-scope.XXXXXX")"
trap 'rm -rf "${tmp_dir}"' EXIT
export SCOPE_COMMANDS="${tmp_dir}/commands"
REMOTE_RELEASES_ROOT="${tmp_dir}/releases"
REMOTE_CURRENT_LINK="${tmp_dir}/current"
ARBUZAS_RELEASE_ID=candidate
mkdir -p "${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
docker() { printf '%s\n' "$*" >> "${SCOPE_COMMANDS}"; }
sudo() { [[ "$1" == -n ]] && shift; "$@"; }
export -f docker sudo
remote_root_shell() { bash -eu -c "$1"; }
remote_shell() { echo 'unexpected qBittorrent mutation' >&2; return 90; }
remote_inline_shell() { echo 'unexpected qBittorrent preparation or ingress' >&2; return 91; }
validate_remote_qbittorrent_workload_health() { validation_calls=$((validation_calls + 1)); }

for profile in fast standard full; do
  for selection in qbittorrent_housekeeper qbittorrent; do
    VALIDATION_PROFILE="${profile}"
    TARGETED_MODE=0
    COMPOSE_TARGET_SERVICES=()
    DIAGNOSTIC_SERVICES=()
    REQUESTED_SERVICES=("${selection}")
    VALIDATE_TRAIN=0 VALIDATE_SATIKSME=0 VALIDATE_TICKET_PHONE_BRIDGE=0 VALIDATE_QBITTORRENT=0
    VALIDATE_JELLYFIN=0 VALIDATE_MESHCENTRAL=0 VALIDATE_TICKET_REMOTE=0 VALIDATE_TINY_VLESS=0 VALIDATE_TUVUMA=0
    resolve_requested_services
    expected="qbittorrent qbittorrent_housekeeper"
    if [[ "${selection}" == qbittorrent_housekeeper ]]; then
      expected=qbittorrent_housekeeper
      prepare_remote_qbittorrent_runtime
      publish_remote_qbittorrent_tailscale
    else
      qbittorrent_deployment_selected
    fi
    validation_calls=0
    validate_remote_selected_workload_health "${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}"
    [[ "${validation_calls}" == 1 ]]
    : > "${SCOPE_COMMANDS}"
    build_remote_release_images
    activate_remote_release_services
    expected_prefix="compose --project-name example.invalid --env-file ${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/release.env -f ${REMOTE_RELEASES_ROOT}/${ARBUZAS_RELEASE_ID}/infra/example.invalid/docker/compose.yml"
    expected_commands="${expected_prefix} build ${expected}
compose --project-name example.invalid --env-file ${REMOTE_CURRENT_LINK}/release.env -f ${REMOTE_CURRENT_LINK}/infra/example.invalid/docker/compose.yml up -d --pull never --force-recreate --no-deps ${expected}"
    [[ "$(cat "${SCOPE_COMMANDS}")" == "${expected_commands}" ]] || {
      echo "FAIL: ${selection}/${profile} built or recreated unexpected services" >&2
      cat "${SCOPE_COMMANDS}" >&2
      exit 1
    }
  done
done
REQUESTED_SERVICES=()
resolve_requested_services
qbittorrent_deployment_selected
case "$(compose_build_service_args) " in *' qbittorrent qbittorrent_housekeeper '*) ;; *) exit 1 ;; esac
BASH_HOUSEKEEPER_SCOPE

# The native framing owner retains the conflicting-policy negative controls.
# The existing actual CLI fixture executes generated wrappers, checks service
# selection/argv/shell syntax/retry delivery, and denies absent native helpers.
cargo test --locked --manifest-path "${REPO_ROOT}/tools/example.invalid/rust/Cargo.toml" \
  --bin arbuzas-public-validate framing_rejects_conflicting_telegram_policies
cargo build --locked --release --manifest-path "${REPO_ROOT}/tools/example.invalid/rust/Cargo.toml" \
  --bin arbuzas-public-validate
python3 -B "${REPO_ROOT}/tools/example.invalid/rust/tests/public_validate_e2e.py" \
  "${REPO_ROOT}/tools/example.invalid/rust/target/release/arbuzas-public-validate" --deploy "${SCRIPT_PATH}"

for ssh_known_hosts_contract in \
  'ARBUZAS_SSH_KNOWN_HOSTS_FILE="${ARBUZAS_SSH_KNOWN_HOSTS_FILE:-}"' \
  '--ssh-known-hosts-file PATH' \
  'StrictHostKeyChecking=yes' \
  'UserKnownHostsFile=${ARBUZAS_SSH_KNOWN_HOSTS_FILE}' \
  'args+=(--ssh-known-hosts-file "${ARBUZAS_SSH_KNOWN_HOSTS_FILE}")'; do
  if ! grep -Fq -- "${ssh_known_hosts_contract}" "${SCRIPT_PATH}"; then
    echo "FAIL: explicit known_hosts deploy contract is missing: ${ssh_known_hosts_contract}" >&2
    exit 1
  fi
done

for mirror_profile_contract in \
  'HOST_MIRROR_PROFILE="${ARBUZAS_HOST_MIRROR_PROFILE:-arbuzas}"' \
  '--profile "${HOST_MIRROR_PROFILE}"'; do
  if ! grep -Fq -- "${mirror_profile_contract}" "${SCRIPT_PATH}"; then
    echo "FAIL: selectable host-mirror profile contract is missing: ${mirror_profile_contract}" >&2
    exit 1
  fi
done

if [[ ! -f "${COMPOSE_PATH}" ]]; then
  echo "FAIL: missing example.invalid compose file at ${COMPOSE_PATH}" >&2
  exit 1
fi

for qbittorrent_file in \
  "${QBITTORRENT_DOCKERFILE_PATH}" \
  "${QBITTORRENT_ENTRYPOINT_PATH}" \
  "${QBITTORRENT_MEMORY_HEALTH_PATH}" \
  "${QBITTORRENT_STORAGE_INSTALLER_PATH}" \
  "${QBITTORRENT_CONFIG_RECONCILER_PATH}" \
  "${QBITTORRENT_MOUNT_UNIT_PATH}" \
  "${QBITTORRENT_LOOP_MODULE_PATH}" \
  "${QBITTORRENT_LOOP_ORDERING_PATH}" \
  "${QBITTORRENT_RUNBOOK_PATH}"; do
  if [[ ! -f "${qbittorrent_file}" ]]; then
    echo "FAIL: missing qBittorrent deployment file at ${qbittorrent_file}" >&2
    exit 1
  fi
done

for qbittorrent_compose_contract in \
  '  qbittorrent:' \
  '  qbittorrent_housekeeper:' \
  'source: /srv/example.invalid/qbittorrent/storage/config' \
  'source: /srv/example.invalid/qbittorrent/storage/payload' \
  'create_host_path: false' \
  'host_ip: 127.0.0.1' \
  'SOFT_CAP_BYTES: "25769803776"' \
  'MIN_COMPLETED_AGE: 168h' \
  'MIN_RATIO: "1.0"' \
  'mem_limit: 768m' \
  'mem_reservation: 384m' \
  'memswap_limit: 768m' \
  '/usr/local/bin/qbittorrent-memory-health' \
  'memswap_limit: 128m' \
  "grep -Fx '134217728' /sys/fs/cgroup/memory.max" \
  'subnet: 192.0.2.1/28' \
  'gateway: 192.0.2.1'; do
  if ! grep -F -- "${qbittorrent_compose_contract}" "${COMPOSE_PATH}" >/dev/null; then
    echo "FAIL: qBittorrent Compose contract is missing: ${qbittorrent_compose_contract}" >&2
    exit 1
  fi
done

if ! grep -F 'qbittorrent-memory-health.sh' "${QBITTORRENT_DOCKERFILE_PATH}" >/dev/null; then
  echo "FAIL: qBittorrent image does not install its memory health check" >&2
  exit 1
fi
if ! grep -Fx 'exec /usr/local/bin/arbuzas-qbittorrent-runtime memory-health "$@"' "${QBITTORRENT_MEMORY_HEALTH_PATH}" >/dev/null; then
  echo 'FAIL: qBittorrent memory health does not preserve its native exec interface' >&2
  exit 1
fi
# Complete frozen old/native memory admission and marker/init/exec behavior is
# exercised by rust/tests/qbittorrent_runtime_e2e.py (37 actual CLI cases) and
# rust/tests/qbittorrent_entrypoint_e2e.py (12 disposable namespace cases).

# Capped-image/mount/permission/refusal policy is exercised at the actual CLI
# by tools/example.invalid/rust/tests/qbittorrent_storage_e2e.py.

if ! grep -Fx 'loop' "${QBITTORRENT_LOOP_MODULE_PATH}" >/dev/null; then
  echo "FAIL: qBittorrent boot policy does not load the loop driver" >&2
  exit 1
fi
for qbittorrent_mount_contract in \
  'Wants=systemd-modules-load.service' \
  'After=systemd-modules-load.service'; do
  if ! grep -F -- "${qbittorrent_mount_contract}" "${QBITTORRENT_LOOP_ORDERING_PATH}" >/dev/null; then
    echo "FAIL: qBittorrent mount ordering contract is missing: ${qbittorrent_mount_contract}" >&2
    exit 1
  fi
done

python3 - "${SCRIPT_PATH}" "${COMPOSE_PATH}" <<'PY'
import sys
from pathlib import Path

script = Path(sys.argv[1]).read_text(encoding="utf-8")
compose = Path(sys.argv[2]).read_text(encoding="utf-8")

required = (
    'copy_tree_into_release "infra/example.invalid/qbittorrent"',
    'copy_tree_into_release "infra/example.invalid/host-security"',
    'copy_tree_into_release "workloads/qbittorrent-housekeeper"',
    "tailscale serve --bg --yes",
    "--https '${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}'",
    "QBITTORRENT_SERVE_ADDED=\"${serve_was_absent}\"",
    'rollback_release_before_qbittorrent "${previous_release_id}" owned-only',
    'rollback_release_before_qbittorrent "${requested_release_id}" force-managed',
    'prepare_remote_qbittorrent_runtime "${previous_release_id}" 1',
    'prepare_remote_qbittorrent_runtime "${requested_release_id}" 1',
    "\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' pre qbittorrent",
    "\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' post qbittorrent",
    "\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' remove qbittorrent",
    'docker exec \\"\\${container_id}\\" /usr/local/bin/qbittorrent-memory-health',
)
for snippet in required:
    if snippet not in script:
        raise SystemExit(f"missing qBittorrent deploy contract: {snippet}")

if "tailscale serve reset" in script:
    raise SystemExit("qBittorrent deployment must not reset unrelated Tailscale Serve routes")

publish = script.split("publish_remote_qbittorrent_tailscale() {", 1)[1].split(
    "previous_release_has_qbittorrent() {", 1
)[0]
mutation = publish.index("tailscale serve --bg --yes")
ownership = publish.index('# Mark ownership immediately after Serve succeeds')
postcheck = publish.index("\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' post qbittorrent")
if not mutation < ownership < postcheck:
    raise SystemExit("qBittorrent Serve ownership is not recorded before post-checks")

health_block = script.split(
    'validate_remote_probe "${remote_release_dir}" "qBittorrent containers are healthy"', 1
)[1].split(
    'validate_remote_host_probe "${remote_release_dir}" "qBittorrent capped storage and managed preferences"', 1
)[0]
for snippet in (
    "deadline=\\$((SECONDS + 180))",
    "container_id=\\$(compose ps -q",
    'health_status=\\$(docker inspect --format',
    "(( all_healthy == 1 ))",
):
    if snippet not in health_block:
        raise SystemExit(f"qBittorrent health wait is missing: {snippet}")
if "wait_until_ok" in health_block or "sh -lc" in health_block:
    raise SystemExit("qBittorrent health wait escapes the Compose-aware remote shell")

rollback = script.split("rollback_release_before_qbittorrent() {", 1)[1].split(
    "validate_release_before_qbittorrent_recovery() {", 1
)[0]
if rollback.index("# Recover the prior application release") > rollback.index(
    "# Automatic recovery removes only a route"
):
    raise SystemExit("pre-qBittorrent rollback changes ingress before recovering Compose")
for mode in ("owned-only", "force-managed"):
    if mode not in rollback:
        raise SystemExit(f"pre-qBittorrent rollback omits cleanup mode: {mode}")

deploy_case = script.split("  deploy)\n", 1)[1].split("  validate)\n", 1)[0]
if deploy_case.index("render_tunnels") > deploy_case.index("prepare_qbittorrent"):
    raise SystemExit("qBittorrent is stopped before fallible tunnel rendering")
if deploy_case.index("preflight_private_configuration") > deploy_case.index("prepare_qbittorrent"):
    raise SystemExit("qBittorrent is stopped before fallible image/configuration preflight")

qbittorrent_slice = compose.split("  qbittorrent:\n", 1)[1].split("  jellyfin:\n", 1)[0]
if qbittorrent_slice.count("create_host_path: false") != 3:
    raise SystemExit("every qBittorrent bind must refuse automatic host-path creation")
if 'published: "443"' in compose:
    raise SystemExit("qBittorrent must not publish standard HTTPS port 443")
PY

if [[ ! -f "${JELLYFIN_BOOTSTRAP_PATH}" ]]; then
  echo "FAIL: missing Jellyfin bootstrap helper at ${JELLYFIN_BOOTSTRAP_PATH}" >&2
  exit 1
fi

python3 - "${SCRIPT_PATH}" "${COMPOSE_PATH}" "${JELLYFIN_BOOTSTRAP_PATH}" "${QBITTORRENT_STORAGE_INSTALLER_PATH}" <<'PY'
import pathlib
import re
import sys

script_path, compose_path, bootstrap_path, storage_path = map(pathlib.Path, sys.argv[1:])
script = script_path.read_text(encoding="utf-8")
compose = compose_path.read_text(encoding="utf-8")
storage = storage_path.read_text(encoding="utf-8")


def block_between(source: str, start: str, end: str) -> str:
    start_index = source.index(start)
    end_index = source.index(end, start_index)
    return source[start_index:end_index]


def compose_service(name: str) -> str:
    marker = f"\n  {name}:\n"
    start = compose.index(marker) + 1
    match = re.search(r"(?m)^  [A-Za-z0-9_-]+:\s*$", compose[start + len(marker) - 1 :])
    if match is None:
        raise SystemExit(f"could not isolate Compose service {name}")
    return compose[start : start + len(marker) - 1 + match.start()]


jellyfin = compose_service("jellyfin")
expected_image = (
    "image: jellyfin/jellyfin:12.1@sha256:"
    "78d3ea1207d1322471fcac39a614f004f2ccf7e878f95ab2977d752f07e4dd7e"
)
for snippet in (
    expected_image,
    'user: "${ARBUZAS_JELLYFIN_PUID}:${ARBUZAS_JELLYFIN_PGID}"',
    "cpus: 0.75",
    "mem_limit: 512m",
    "mem_reservation: 128m",
    "memswap_limit: 512m",
    "pids_limit: 256",
    "read_only: true",
    "cap_drop:\n      - ALL",
    "no-new-privileges:true",
    "target: ${ARBUZAS_JELLYFIN_INTERNAL_PORT}",
    'published: "${ARBUZAS_JELLYFIN_HOST_PORT}"',
    "host_ip: 127.0.0.1",
    "jellyfin_private:\n        ipv4_address: 192.0.2.1",
):
    if snippet not in jellyfin:
        raise SystemExit(f"missing Jellyfin Compose contract: {snippet}")

if "tmpfs:" in jellyfin:
    raise SystemExit("Jellyfin temporary/transcode storage must be disk-backed, not tmpfs")
if "/etc/example.invalid/secrets/jellyfin" in jellyfin:
    raise SystemExit("the root-only Jellyfin administrator secret must not be mounted")
for forbidden in ("0.0.0.0", "7359", "1900", "8920", 'published: "443"'):
    if forbidden in jellyfin:
        raise SystemExit(f"Jellyfin exposes a forbidden public/discovery contract: {forbidden}")

ports = block_between(jellyfin, "    ports:\n", "    volumes:\n")
if ports.count("      - target:") != 1:
    raise SystemExit("Jellyfin must publish exactly one loopback-only TCP port")

binds = (
    ("/srv/example.invalid/jellyfin/config", "/config", False),
    ("/srv/example.invalid/jellyfin/cache", "/cache", False),
    ("/srv/example.invalid/jellyfin/tmp", "/tmp", False),
    ("/srv/example.invalid/jellyfin/transcodes", "/transcodes", False),
    ("/srv/example.invalid/qbittorrent/storage/payload", "/media", True),
)
for source, target, must_be_read_only in binds:
    start = jellyfin.index(f"        source: {source}")
    next_bind = jellyfin.find("      - type: bind", start + 1)
    segment = jellyfin[start : next_bind if next_bind != -1 else len(jellyfin)]
    if f"        target: {target}" not in segment:
        raise SystemExit(f"Jellyfin bind {source} does not target {target}")
    if "create_host_path: false" not in segment:
        raise SystemExit(f"Jellyfin bind {source} permits accidental host-path creation")
    if must_be_read_only and "read_only: true" not in segment:
        raise SystemExit("Jellyfin torrent media mount is not read-only")

for snippet in (
    "  jellyfin_private:",
    'com.docker.network.bridge.enable_icc: "false"',
    "subnet: 192.0.2.1/28",
    "gateway: 192.0.2.1",
):
    if snippet not in compose:
        raise SystemExit(f"missing dedicated Jellyfin network contract: {snippet}")
if "qbittorrent_private:" in jellyfin:
    raise SystemExit("Jellyfin must not join the writable qBittorrent network")

# Capped storage, Media ignore safety and no-swap effect order are exercised
# by the executable root/private-mount-namespace storage comparison.

# Full setup, HTTP redaction and secret admission are exercised at the actual
# CLI boundary by tools/example.invalid/rust/tests/jellyfin_e2e.py.

required_deploy = (
    'JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE="/etc/example.invalid/secrets/jellyfin/admin-password.secret"',
    'ARBUZAS_JELLYFIN_HOST_PORT="${ARBUZAS_JELLYFIN_HOST_PORT:-18096}"',
    'ARBUZAS_JELLYFIN_INTERNAL_PORT="${ARBUZAS_JELLYFIN_INTERNAL_PORT:-8096}"',
    'ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT="${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT:-29096}"',
    "validate_jellyfin_fixed_parameters()",
    "VALIDATE_JELLYFIN=0",
    "JELLYFIN_SERVE_ADDED=0",
    'copy_tree_into_release "infra/example.invalid/jellyfin"',
    'copy_tree_into_fast_release_overlay "infra/example.invalid/jellyfin"',
    'copy_tree_into_fast_release_overlay "infra/example.invalid/qbittorrent"',
    "prepare_remote_jellyfin_runtime()",
    "bootstrap_remote_jellyfin()",
    "publish_remote_jellyfin_tailscale()",
    "previous_release_has_jellyfin()",
    "jellyfin_only_deployment_selected()",
    "rollback_release_before_jellyfin()",
    "remove_remote_jellyfin_tailscale_route()",
    "validate_release_before_jellyfin_recovery()",
    "validate_remote_jellyfin_workload_health()",
    "--https '${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}'",
    "'http://127.0.0.1:${ARBUZAS_JELLYFIN_HOST_PORT}'",
)
for snippet in required_deploy:
    if snippet not in script:
        raise SystemExit(f"missing Jellyfin deployment contract: {snippet}")
if "tailscale serve reset" in script:
    raise SystemExit("deployment must never reset unrelated Tailscale Serve routes")

prepare = block_between(
    script, "prepare_remote_jellyfin_runtime() {", "bootstrap_remote_jellyfin() {"
)
for snippet in (
    "'${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' create-password '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' jellyfin-password '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'",
    "native Jellyfin bootstrap needs password creation; run install-config-tools first",
    "'0:0:600'",
    "secret_created=1",
    "run_host_mirror pull",
    "${JELLYFIN_REMOTE_ROOT}/config",
    "${JELLYFIN_REMOTE_ROOT}/cache",
    "${JELLYFIN_REMOTE_ROOT}/tmp",
    "${JELLYFIN_REMOTE_ROOT}/transcodes",
    "prepare-media --uid '${jellyfin_uid}' --gid '${jellyfin_gid}'",
):
    if snippet not in prepare:
        raise SystemExit(f"Jellyfin runtime/secret preparation is missing: {snippet}")
if " install --uid '${jellyfin_uid}'" in prepare:
    raise SystemExit("Jellyfin-only preparation must not reload the qBittorrent mount unit")

bootstrap = block_between(
    script, "bootstrap_remote_jellyfin() {", "publish_remote_qbittorrent_tailscale() {"
)
if bootstrap.count("--admin-password-file '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'") != 2:
    raise SystemExit("Jellyfin bootstrap/check do not both receive the root-only password path")
if "remote_root_command" not in bootstrap:
    raise SystemExit("Jellyfin bootstrap cannot read its root-only administrator secret")
if "$(cat" in bootstrap or "${admin_password}" in bootstrap:
    raise SystemExit("Jellyfin administrator password must not enter a command line")

publish = block_between(
    script, "publish_remote_jellyfin_tailscale() {", "previous_release_has_qbittorrent() {"
)
for snippet in (
    "\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' pre jellyfin",
    "\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' post jellyfin",
    "Refusing to overwrite existing Tailscale Serve",
    'JELLYFIN_SERVE_ADDED="${serve_was_absent}"',
    "https://${ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME}:${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}",
    "https://${ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME}:${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}/health",
):
    if snippet not in publish:
        raise SystemExit(f"Jellyfin safe Tailscale publish is missing: {snippet}")
if "funnel" in publish.lower() or "--https '443'" in publish:
    raise SystemExit("Jellyfin publication must stay Tailscale-only on niche HTTPS port 29096")
mutation = publish.index("tailscale serve --bg --yes")
ownership = publish.index('JELLYFIN_SERVE_ADDED="${serve_was_absent}"')
postcheck = publish.index("\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' post jellyfin")
if not mutation < ownership < postcheck:
    raise SystemExit("Jellyfin Serve ownership is not recorded before post-checks")

remove_route = block_between(
    script,
    "remove_remote_jellyfin_tailscale_route() {",
    "validate_release_before_jellyfin_recovery() {",
)
for snippet in (
    "owned-only",
    "force-managed",
    "\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' classify",
    "\'${TAILSCALE_ROUTE_REMOTE_TOOL}\' remove jellyfin",
    "refusing to remove conflicting Tailscale Serve",
    "tailscale serve --yes --https='${ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT}' off",
):
    if snippet not in remove_route:
        raise SystemExit(f"Jellyfin safe Tailscale rollback is missing: {snippet}")

pre_jellyfin_rollback = block_between(
    script,
    "rollback_release_before_jellyfin() {",
    "validate_release_before_jellyfin_recovery() {",
)
for snippet in (
    "if jellyfin_only_deployment_selected; then",
    "label=com.docker.compose.service=jellyfin",
    'docker rm -f \\"\\${container_id}\\"',
    "up -d --remove-orphans",
):
    if snippet not in pre_jellyfin_rollback:
        raise SystemExit(f"Jellyfin-only rollback isolation is missing: {snippet}")

live_validation = block_between(
    script,
    "validate_remote_jellyfin_workload_health() {",
    "validate_remote_ticket_remote_workload_health() {",
)
for snippet in (
    "validate_remote_running_services",
    "536870912",
    "127.0.0.1",
    "arbuzas_jellyfin_private",
    "${JELLYFIN_BOOTSTRAP_REMOTE_TOOL}' check",
    "--admin-password-file '${JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE}'",
    "ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT",
):
    if snippet not in live_validation:
        raise SystemExit(f"Jellyfin live validation is missing: {snippet}")

fast_smoke = block_between(
    script,
    "validate_remote_selected_smoke_health() {",
    "validate_remote_workload_health() {",
)
for snippet in (
    'case \\" \\${running} \\" in *\' jellyfin \'*)',
    '[[ -n \\"\\${container_id}\\" ]]',
    "docker inspect --format '{{.State.Health.Status}}' \\\"\\${container_id}\\\"",
    '[[ \\"\\${health_status}\\" == healthy ]]',
):
    if snippet not in fast_smoke:
        raise SystemExit(f"Jellyfin fast smoke shell quoting is missing: {snippet}")

deploy = block_between(script, "  deploy)\n", "  validate)\n")
for snippet in (
    "run_timed_phase prepare_jellyfin prepare_remote_jellyfin_runtime",
    "run_timed_phase bootstrap_jellyfin bootstrap_remote_jellyfin",
    "run_timed_phase publish_jellyfin publish_remote_jellyfin_tailscale",
    "rollback_release_before_jellyfin \"${previous_release_id}\" owned-only",
    "validate_release_before_jellyfin_recovery \"${previous_release_id}\" owned-only",
):
    if snippet not in deploy:
        raise SystemExit(f"Jellyfin deploy/rollback wiring is missing: {snippet}")
if not (
    deploy.index("prepare_remote_jellyfin_runtime")
    < deploy.index("build_remote_release_images")
    < deploy.index("activate_remote_release_services")
    < deploy.index("bootstrap_remote_jellyfin")
    < deploy.index("publish_remote_jellyfin_tailscale")
):
    raise SystemExit("Jellyfin must be prepared, started, bootstrapped, then privately published")

rollback = block_between(script, "  rollback)\n", "  cleanup-docker)\n")
for snippet in (
    'if qbittorrent_deployment_selected && ! previous_release_has_qbittorrent "${requested_release_id}"; then',
    'if qbittorrent_deployment_selected && previous_release_has_qbittorrent "${requested_release_id}"; then',
    'if jellyfin_deployment_selected && ! previous_release_has_jellyfin "${requested_release_id}"; then',
    'if jellyfin_deployment_selected && previous_release_has_jellyfin "${requested_release_id}"; then',
    "rollback_release_before_jellyfin \"${requested_release_id}\" force-managed",
    "validate_release_before_jellyfin_recovery \"${requested_release_id}\" force-managed",
    "bootstrap_remote_jellyfin \"${requested_release_id}\" 1",
    "publish_remote_jellyfin_tailscale",
):
    if snippet not in rollback:
        raise SystemExit(f"explicit Jellyfin rollback wiring is missing: {snippet}")

if "/etc/example.invalid/secrets/jellyfin/admin-password.secret" in compose:
    raise SystemExit("Jellyfin secret path leaked into Compose")
PY

for release_identity_file in \
  "${TRAIN_DOCKERFILE_PATH}" \
  "${SATIKSME_DOCKERFILE_PATH}" \
  "${TRAIN_LDFLAGS_PATH}" \
  "${SATIKSME_LDFLAGS_PATH}"; do
  if [[ ! -f "${release_identity_file}" ]]; then
    echo "FAIL: missing release identity build file at ${release_identity_file}" >&2
    exit 1
  fi
done

if [[ ! -f "${TICKET_PHONE_BRIDGE_NATIVE_SOURCE_PATH}" ]]; then
  echo "FAIL: missing ticket phone bridge native owner at ${TICKET_PHONE_BRIDGE_NATIVE_SOURCE_PATH}" >&2
  exit 1
fi

if [[ ! -f "${MEMORY_REPORT_PATH}" ]]; then
  echo "FAIL: missing example.invalid memory reporter at ${MEMORY_REPORT_PATH}" >&2
  exit 1
fi

if [[ ! -f "${LOCAL_RELEASE_GC_PATH}" ]]; then
  echo "FAIL: missing example.invalid local release cleanup helper at ${LOCAL_RELEASE_GC_PATH}" >&2
  exit 1
fi

for memory_report_file in \
  "${MEMORY_REPORT_DEFAULT_PATH}" \
  "${MEMORY_REPORT_SERVICE_PATH}" \
  "${MEMORY_REPORT_TIMER_PATH}"; do
  if [[ ! -f "${memory_report_file}" ]]; then
    echo "FAIL: missing example.invalid memory report service file at ${memory_report_file}" >&2
    exit 1
  fi
done

for ticket_phone_bridge_image_snippet in \
  "curl" \
  "android-tools-adb" \
  "socat" \
  "--bin arbuzas-ticket-phone-bridge" \
  "/usr/local/bin/ticket-phone-bridge-loop" \
  "ln -s ticket-phone-bridge-loop /usr/local/bin/ticket-phone-bridge-health" \
  "USER 1002:1002" \
  "ENV HOME=/home/ticketbridge"; do
  if ! grep -F -- "${ticket_phone_bridge_image_snippet}" "${TICKET_PHONE_BRIDGE_DOCKERFILE_PATH}" >/dev/null; then
    echo "FAIL: ticket phone bridge image must include health tooling: ${ticket_phone_bridge_image_snippet}" >&2
    exit 1
  fi
done

for ticket_phone_bridge_compose_snippet in \
  "TICKET_PHONE_HEALTH_INTERVAL" \
  "/usr/local/bin/ticket-phone-bridge-health >/dev/null" \
  'user: "1002:1002"' \
  "read_only: true" \
  "no-new-privileges:true" \
  "/home/example/.android/adbkey:ro"; do
  if ! grep -F "${ticket_phone_bridge_compose_snippet}" "${COMPOSE_PATH}" >/dev/null; then
    echo "FAIL: ticket_phone_bridge compose healthcheck is missing or incomplete: ${ticket_phone_bridge_compose_snippet}" >&2
    exit 1
  fi
done

if grep -Eq '^  phone_broker:' "${COMPOSE_PATH}"; then
  echo "FAIL: retired phone_broker service remains in compose.yml" >&2
  exit 1
fi
if [[ -e "${ACTIVE_PHONE_BROKER_WORKLOAD_PATH}" ]]; then
  echo "FAIL: retired phone broker remains under active workloads" >&2
  exit 1
fi

for retired_chatgpt_service in chatgpt_broker chatgpt_bot; do
  if grep -Eq "^  ${retired_chatgpt_service}:" "${COMPOSE_PATH}"; then
    echo "FAIL: retired ${retired_chatgpt_service} service remains in compose.yml" >&2
    exit 1
  fi
done
for retired_chatgpt_path in \
  "${ACTIVE_CHATGPT_WORKLOAD_PATH}" \
  "${CHATGPT_BROKER_DOCKERFILE_PATH}" \
  "${CHATGPT_BOT_DOCKERFILE_PATH}" \
  "${CHATGPT_HOST_ENV_PATH}"; do
  if [[ -e "${retired_chatgpt_path}" ]]; then
    echo "FAIL: retired ChatGPT deployment path remains: ${retired_chatgpt_path}" >&2
    exit 1
  fi
done
for active_chatgpt_config in "${ARBUZAS_EXAMPLE_ENV_PATH}" "${CURRENT_RELEASE_ENV_PATH}"; do
  if grep -E 'ARBUZAS_CHATGPT|CHATGPT_BROKER' "${active_chatgpt_config}" >/dev/null; then
    echo "FAIL: retired ChatGPT settings remain in active deployment configuration: ${active_chatgpt_config}" >&2
    exit 1
  fi
done
for retired_subscription_service in subscription_bot subscription_tunnel; do
  if grep -Eq "^  ${retired_subscription_service}:" "${COMPOSE_PATH}"; then
    echo "FAIL: retired ${retired_subscription_service} service remains in compose.yml" >&2
    exit 1
  fi
done
for retired_subscription_path in \
  "${ACTIVE_SUBSCRIPTION_WORKLOAD_PATH}" \
  "${SUBSCRIPTION_DOCKERFILE_PATH}" \
  "${SUBSCRIPTION_MODULE_RUNBOOK_PATH}" \
  "${SUBSCRIPTION_HOST_ENV_PATH}" \
  "${SUBSCRIPTION_TUNNEL_CREDENTIAL_PATH}" \
  "${SUBSCRIPTION_TUNNEL_CONFIG_PATH}"; do
  if [[ -e "${retired_subscription_path}" ]]; then
    echo "FAIL: retired Subscription deployment path remains: ${retired_subscription_path}" >&2
    exit 1
  fi
done
for active_subscription_config in "${ARBUZAS_EXAMPLE_ENV_PATH}" "${HOST_MIRROR_PATH}" "${HOST_MIRROR_MANIFEST_PATH}"; do
  if grep -E 'ARBUZAS_SUBSCRIPTION|subscription[_-](bot|tunnel)' "${active_subscription_config}" >/dev/null; then
    echo "FAIL: retired Subscription settings remain in active deployment configuration: ${active_subscription_config}" >&2
    exit 1
  fi
done
for retired_phone_broker_config in \
  "${ARBUZAS_EXAMPLE_ENV_PATH}" \
  "${HOST_MIRROR_PATH}"; do
  if grep -E 'phone_broker|ARBUZAS_PHONE_BROKER_PORT' "${retired_phone_broker_config}" >/dev/null; then
    echo "FAIL: retired phone broker remains in active deployment configuration: ${retired_phone_broker_config}" >&2
    exit 1
  fi
done

python3 - "${HOST_MIRROR_PATH}" <<'PY'
import pathlib
import subprocess
import sys
import tempfile
command = sys.argv[1]
with tempfile.TemporaryDirectory() as raw:
    root = pathlib.Path(raw)
    remote, mirror = root / "remote", root / "mirror"
    snapshot = remote / "etc/example.invalid/current/release.env"
    snapshot.parent.mkdir(parents=True)
    snapshot.write_text("release=disposable")
    args = ["--profile", "example.invalid", "--remote-root", str(remote), "--mirror-root", str(mirror)]
    subprocess.run([command, "pull", *args], check=True, stdout=subprocess.DEVNULL)
    (mirror / "etc/example.invalid/current/release.env").write_text("must not push")
    blocked = subprocess.run([command, "push", *args], capture_output=True, text=True)
    if blocked.returncode != 3 or snapshot.read_text() != "release=disposable":
        raise SystemExit("active release.env must remain a pull-only snapshot")
    expected = {
        "etc/example.invalid/env/ticket-remote.env": {"ticket_remote_spacetime_sidecar", "ticket_remote"},
        "etc/example.invalid/secrets/ticket-remote/sidecar-write-token.secret": {"ticket_remote_spacetime_sidecar", "ticket_remote"},
        "etc/example.invalid/secrets/ticket-remote/spacetime-jwt-private-key.pem": {"ticket_remote_spacetime_sidecar"},
    }
    changed = root / "changed"
    for path, required in expected.items():
        changed.write_text(path + "\n")
        actual = subprocess.check_output([command, "affected", "--profile", "example.invalid", "--changed-paths-file", str(changed)], text=True).splitlines()
        if set(actual) != required:
            raise SystemExit(f"host mirror restart mapping differs for {path}: {actual}")
PY

if ! grep -F 'ARBUZAS_TRAIN_BOT_HOSTNAME="${ARBUZAS_TRAIN_BOT_HOSTNAME:-vilciens.kontrole.info}"' "${SCRIPT_PATH}" >/dev/null; then
  echo "FAIL: example.invalid train tunnel default must use vilciens.kontrole.info" >&2
  exit 1
fi

for train_public_base_snippet in \
  "TRAIN_WEB_PUBLIC_BASE_URL: https://\${ARBUZAS_TRAIN_BOT_HOSTNAME}" \
  "export TRAIN_WEB_PUBLIC_BASE_URL=\"https://\${ARBUZAS_TRAIN_BOT_HOSTNAME}\"" \
  "TRAIN_WEB_TEST_LOGIN_ENABLED: \"false\"" \
  "export TRAIN_WEB_TEST_LOGIN_ENABLED=\"false\""; do
  if ! grep -F "${train_public_base_snippet}" "${COMPOSE_PATH}" >/dev/null; then
    echo "FAIL: train_bot production web setting is missing or misaligned: ${train_public_base_snippet}" >&2
    exit 1
  fi
done

for satiksme_public_base_snippet in \
  "SATIKSME_WEB_PUBLIC_BASE_URL: https://\${ARBUZAS_SATIKSME_BOT_HOSTNAME}" \
  "export SATIKSME_WEB_PUBLIC_BASE_URL=\"https://\${ARBUZAS_SATIKSME_BOT_HOSTNAME}\""; do
  if ! grep -F "${satiksme_public_base_snippet}" "${COMPOSE_PATH}" >/dev/null; then
    echo "FAIL: satiksme_bot production web setting is missing or misaligned: ${satiksme_public_base_snippet}" >&2
    exit 1
  fi
done

for satiksme_live_viewer_snippet in \
  "SATIKSME_WEB_LIVE_VIEWER_HEARTBEAT_ENABLED: \"true\"" \
  "export SATIKSME_WEB_LIVE_VIEWER_HEARTBEAT_ENABLED=\"true\""; do
  if ! grep -F "${satiksme_live_viewer_snippet}" "${COMPOSE_PATH}" >/dev/null; then
    echo "FAIL: satiksme_bot live map heartbeat setting is missing or misaligned: ${satiksme_live_viewer_snippet}" >&2
    exit 1
  fi
done
for satiksme_analyzer_boundary_snippet in \
  'SATIKSME_CHAT_ANALYZER_ENABLED: "false"' \
  'if [ "$${SATIKSME_CHAT_ANALYZER_ENABLED:-}" != "false" ]; then' \
  'Satiksme chat analyzer must stay disabled in the public container' \
  'export SATIKSME_CHAT_ANALYZER_ENABLED="false"' \
  "unset \\" \
  "SATIKSME_CHAT_ANALYZER_PHONE" \
  "SATIKSME_CHAT_ANALYZER_PASSWORD" \
  "SATIKSME_CHAT_ANALYZER_SESSION_FILE" \
  "SATIKSME_CHAT_ANALYZER_API_ID_FILE" \
  "SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY" \
  "SATIKSME_CHAT_ANALYZER_MODEL_TIMEOUT" \
  "SATIKSME_CHAT_ANALYZER_RETRY_BASE_DELAY" \
  "SATIKSME_CHAT_ANALYZER_RETRY_MAX_DELAY"; do
  if ! grep -F "${satiksme_analyzer_boundary_snippet}" "${COMPOSE_PATH}" >/dev/null; then
    echo "FAIL: satiksme public analyzer boundary is missing: ${satiksme_analyzer_boundary_snippet}" >&2
    exit 1
  fi
done
if grep -F "model-api-key.secret" "${COMPOSE_PATH}" >/dev/null; then
  echo "FAIL: Google analyzer still carries the redundant model-key secret path" >&2
  exit 1
fi

python3 - \
  "${SCRIPT_PATH}" \
  "${COMPOSE_PATH}" \
  "${ARBUZAS_EXAMPLE_ENV_PATH}" \
  "${MESHCENTRAL_CONFIG_PATH}" \
  "${HOST_MIRROR_PATH}" <<'PY_PUBLIC_CONTAINER_SECURITY'
import importlib.util
import json
import pathlib
import re
import sys

script_path, compose_path, env_path, mesh_config_path, mirror_path = map(pathlib.Path, sys.argv[1:])
script = script_path.read_text(encoding="utf-8")
compose = compose_path.read_text(encoding="utf-8")
environment = env_path.read_text(encoding="utf-8")
mesh_config = json.loads(mesh_config_path.read_text(encoding="utf-8"))


def compose_service(name: str) -> str:
    marker = f"\n  {name}:\n"
    start = compose.index(marker) + 1
    tail = compose[start + len(marker) - 1 :]
    match = re.search(r"(?m)^  [A-Za-z0-9_-]+:\s*$", tail)
    if match is None:
        raise SystemExit(f"could not isolate Compose service {name}")
    return compose[start : start + len(marker) - 1 + match.start()]


apps = {
    "train_bot": {
        "root": "train-bot",
        "network": "train_ingress",
        "tmp_size": "32m",
        "mount_count": 6,
        "secrets": (
            "train-bot-spacetime.key",
            "train-bot-web-session-secret",
        ),
        "forbidden": ("train-bot-test-ticket.secret",),
    },
    "satiksme_bot": {
        "root": "satiksme-bot",
        "network": "satiksme_ingress",
        "tmp_size": "16m",
        "mount_count": 8,
        "secrets": (
            "satiksme-bot-spacetime.key",
            "satiksme-bot-web-session-secret",
            "satiksme-telegram-client.secret",
        ),
        "forbidden": ("satiksme-chat-analyzer/",),
    },
}
for name, expected in apps.items():
    service = compose_service(name)
    for snippet in (
        'user: "1001:1001"',
        "read_only: true",
        "cap_drop:\n      - ALL",
        "no-new-privileges:true",
        "pids_limit: 128",
        'max-size: "10m"',
        'max-file: "3"',
        f"/tmp:rw,noexec,nosuid,nodev,size={expected['tmp_size']},mode=1777",
        f"/srv/{expected['root']}/run:rw,noexec,nosuid,nodev",
        f"networks:\n      - {expected['network']}",
    ):
        if snippet not in service:
            raise SystemExit(f"{name} containment contract is missing: {snippet}")
    volumes = service.split("    volumes:\n", 1)[1].split("    networks:\n", 1)[0]
    if volumes.count("create_host_path: false") != expected["mount_count"]:
        raise SystemExit(f"{name} does not refuse automatic creation for every bind")
    if "/etc/example.invalid/secrets:/etc/example.invalid/secrets" in volumes:
        raise SystemExit(f"{name} still receives the complete production secret tree")
    for secret in expected["secrets"]:
        if f"source: /etc/example.invalid/secrets/{secret}" not in volumes:
            raise SystemExit(f"{name} omits its required narrowly mounted secret: {secret}")
    for forbidden in expected["forbidden"]:
        if forbidden in volumes:
            raise SystemExit(f"{name} receives a disabled or unrelated credential: {forbidden}")

satiksme = compose_service("satiksme_bot")
satiksme_environment = satiksme.split("    environment:\n", 1)[1].split("    command:\n", 1)[0]
analyzer_environment = [
    line.strip()
    for line in satiksme_environment.splitlines()
    if line.strip().startswith("SATIKSME_CHAT_ANALYZER_")
]
if analyzer_environment != ['SATIKSME_CHAT_ANALYZER_ENABLED: "false"']:
    raise SystemExit(f"public Satiksme service receives analyzer configuration: {analyzer_environment!r}")
for forbidden in (
    "/srv/example.invalid/satiksme-chat-analyzer",
    "chat-analyzer.session",
):
    if forbidden in satiksme.split("    volumes:\n", 1)[1].split("    networks:\n", 1)[0]:
        raise SystemExit(f"public Satiksme service receives restricted analyzer state: {forbidden}")

train = compose_service("train_bot")
for snippet in ("mem_limit: 512m", "memswap_limit: 512m", "cpus: 1.0"):
    if snippet not in train:
        raise SystemExit(f"train_bot resource containment is missing: {snippet}")

for name, network in (("train_tunnel", "train_ingress"), ("satiksme_tunnel", "satiksme_ingress")):
    tunnel = compose_service(name)
    for snippet in (
        'user: "501:50"',
        "read_only: true",
        "cap_drop:\n      - ALL",
        "no-new-privileges:true",
        "pids_limit: 64",
        'max-size: "10m"',
        'max-file: "3"',
        f"networks:\n      - {network}",
    ):
        if snippet not in tunnel:
            raise SystemExit(f"{name} containment contract is missing: {snippet}")
    if tunnel.count("create_host_path: false") != 2:
        raise SystemExit(f"{name} does not fail closed for both bind mounts")

mesh = compose_service("meshcentral")
mesh_digest = (
    "ghcr.io/ylianst/meshcentral:1.2.6-slim@sha256:"
    "48f9cb31bd1e9209b043f30c2a70a0eac1595d330b1a71ab04551eefc03347e3"
)
cloudflared_digest = (
    "cloudflare/cloudflared@sha256:"
    "12ff5c6992a9863db4da270746af7c244bcaee49353039af8104268a18d6c4f0"
)
for source, label in ((script, "deploy script"), (environment, "example environment")):
    if mesh_digest not in source or cloudflared_digest not in source:
        raise SystemExit(f"{label} does not pin the external security images")
for snippet in (
    'user: "0:0"',
    "entrypoint:\n      - /bin/bash\n      - -lc\n      - umask 077; exec /bin/bash /opt/meshcentral/entrypoint.sh",
    "read_only: true",
    "cap_drop:\n      - ALL",
    "no-new-privileges:true",
    "pids_limit: 256",
    'max-size: "10m"',
    'max-file: "3"',
    "networks:\n      - meshcentral_private",
):
    if snippet not in mesh:
        raise SystemExit(f"MeshCentral containment contract is missing: {snippet}")
if mesh.count("create_host_path: false") != 7:
    raise SystemExit("MeshCentral does not fail closed for every bind mount")
if "/run/meshcentral-secrets" in mesh:
    raise SystemExit("MeshCentral still receives the full certificate/token directory")
for network_contract in (
    "  train_ingress:\n",
    "  satiksme_ingress:\n",
    "  meshcentral_private:\n",
):
    if network_contract not in compose:
        raise SystemExit(f"dedicated network contract is missing: {network_contract.strip()}")

settings = mesh_config.get("settings", {})
domain = mesh_config.get("domains", {}).get("", {})
passwords = domain.get("passwordRequirements", {})
if mesh_config.get("$schema") != "https://raw.githubusercontent.com/Ylianst/MeshCentral/1.2.6/meshcentral-config-schema.json":
    raise SystemExit("MeshCentral configuration schema is not release-pinned")
for key, expected in {
    "tlsOffload": False,
    "allowFraming": False,
    "allowLoginToken": False,
    "sessionTime": 60,
    "maxInvalidLogin": {"time": 10, "count": 5, "coolofftime": 30},
    "maxInvalid2fa": {"time": 10, "count": 5, "coolofftime": 30},
}.items():
    if settings.get(key) != expected:
        raise SystemExit(f"MeshCentral security setting {key} is {settings.get(key)!r}")
if domain.get("newAccounts") is not False or domain.get("userSessionIdleTimeout") != 30:
    raise SystemExit("MeshCentral account/session containment is missing")
if passwords != {
    "min": 14,
    "force2factor": False,
    "otp2factor": True,
    "loginTokens": False,
}:
    raise SystemExit(f"MeshCentral password/MFA policy is unexpected: {passwords!r}")

# Prove private modes through the actual command, not a copied helper policy.
import subprocess
import tempfile
with tempfile.TemporaryDirectory() as raw:
    root = pathlib.Path(raw)
    remote, mirror = root / "remote", root / "mirror"
    for name in ("meshcentral.env", "meshcentral-config.json"):
        path = remote / "etc/example.invalid/env" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("disposable")
        path.chmod(0o644)
    subprocess.run([str(mirror_path), "pull", "--profile", "example.invalid", "--remote-root", str(remote), "--mirror-root", str(mirror)], check=True, stdout=subprocess.DEVNULL)
    for name in ("meshcentral.env", "meshcentral-config.json"):
        if (mirror / "etc/example.invalid/env" / name).stat().st_mode & 0o777 != 0o600:
            raise SystemExit(f"host mirror does not protect {name} as mode 0600")

app_validator = script.split("validate_remote_public_app_container_boundary() {", 1)[1].split(
    "validate_remote_train_workload_health() {", 1
)[0]
mesh_validator = script.split("validate_remote_meshcentral_workload_health() {", 1)[1].split(
    "validate_remote_ticket_remote_workload_health() {", 1
)[0]
# Execute the actual frozen/native Mesh container caller, including the real
# PID1 mask gate; private-root ownership/policy cases run in Linux namespaces.
repo = script_path.parents[2]
manifest = repo / "tools/example.invalid/rust/Cargo.toml"
native = repo / "tools/example.invalid/rust/target/release/arbuzas-deployment-validate"
subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path", str(manifest),
                "--bin", "arbuzas-deployment-validate"], check=True)
subprocess.run([sys.executable, "-B", str(repo / "tools/example.invalid/rust/tests/meshcentral_validate_e2e.py"),
                "--native", str(native), "--deploy", str(script_path)], check=True,
               stdout=subprocess.DEVNULL)

for validator_contract in (
    "validate_remote_public_app_container_boundary",
    "MeshCentral private state and policy",
    "MeshCentral process umask is",
):
    if validator_contract not in script:
        raise SystemExit(f"live containment validation is missing: {validator_contract}")
for mesh_transport_contract in (
    "MeshCentral direct HTTPS endpoint",
    'https://${ARBUZAS_MESHCENTRAL_HOSTNAME}:${ARBUZAS_MESHCENTRAL_HOST_PORT}/',
    "'0077'",
    'validate_remote_root_probe "${remote_release_dir}" "MeshCentral private state and policy"',
):
    if mesh_transport_contract not in mesh_validator:
        raise SystemExit(f"MeshCentral transport/root boundary is missing: {mesh_transport_contract}")

permission_prep = script.split("prepare_remote_ticket_runtime_permissions() {", 1)[1].split(
    "prepare_remote_host_layout() {", 1
)[0]
satiksme_directory_guard = permission_prep.split(
    "if (( ${satiksme_selected} == 1 )); then", 1
)[1].split("install -d -o root -g root -m 0700", 1)[0]
for snippet in (
    r'if [[ -e \"\${path}\" || -L \"\${path}\" ]]; then',
    r'[[ -d \"\${path}\" && ! -L \"\${path}\" ]] || {',
    r'echo \"refusing unsafe Satiksme analyzer directory: \${path}\" >&2',
):
    if snippet not in satiksme_directory_guard:
        raise SystemExit(f"Satiksme directory guard is not safely quoted inside the remote command: {snippet}")
for snippet in (
    "'/etc/example.invalid/env/train-bot.env'",
    "'/etc/example.invalid/env/satiksme-bot.env'",
    "'/etc/example.invalid/cloudflared/train-bot.json'",
    "'/etc/example.invalid/cloudflared/satiksme-bot.json'",
    "'1001:1001'",
    "'501:50'",
    "refusing symbolic link inside Train application state directory",
    "refusing symbolic link inside Satiksme application state directory",
    "refusing unsafe Satiksme analyzer session",
    "Satiksme analyzer session migration must stay on one filesystem",
    "refusing to overwrite a different restricted Satiksme analyzer session",
    "mv -f",
    "refusing symbolic link inside MeshCentral state directory",
    "-exec chmod 0700",
    "-exec chmod 0600",
):
    if snippet not in permission_prep:
        raise SystemExit(f"runtime permission preparation is missing: {snippet}")
PY_PUBLIC_CONTAINER_SECURITY


for release_build_arg in \
  "ARBUZAS_RELEASE_ID" \
  "ARBUZAS_RELEASE_SOURCE_COMMIT" \
  "ARBUZAS_RELEASE_SOURCE_DIRTY" \
  "ARBUZAS_RELEASE_SOURCE_SHA256"; do
  compose_count="$(grep -F "${release_build_arg}: \${${release_build_arg}}" "${COMPOSE_PATH}" || true)"
  compose_count="$(printf '%s\n' "${compose_count}" | sed '/^$/d' | wc -l | tr -d ' ')"
  if [[ "${compose_count}" -lt 2 ]]; then
    echo "FAIL: train_bot and satiksme_bot builds must receive ${release_build_arg}" >&2
    exit 1
  fi
  for dockerfile_path in "${TRAIN_DOCKERFILE_PATH}" "${SATIKSME_DOCKERFILE_PATH}"; do
    if ! grep -F "ARG ${release_build_arg}" "${dockerfile_path}" >/dev/null; then
      echo "FAIL: $(basename "${dockerfile_path}") must declare ${release_build_arg}" >&2
      exit 1
    fi
  done
done

for ldflags_path in "${TRAIN_LDFLAGS_PATH}" "${SATIKSME_LDFLAGS_PATH}"; do
  metadata_owner="$(dirname "${ldflags_path}")/../rust/build.rs"
  for ldflags_snippet in \
    "ARBUZAS_RELEASE_ID" \
    "ARBUZAS_RELEASE_SOURCE_COMMIT" \
    "ARBUZAS_RELEASE_SOURCE_DIRTY" \
    "ARBUZAS_RELEASE_SOURCE_SHA256"; do
    if ! grep -F "${ldflags_snippet}" "${metadata_owner}" >/dev/null; then
      echo "FAIL: $(basename "${metadata_owner}") must stamp ${ldflags_snippet}" >&2
      exit 1
    fi
  done
done

# Docker ARG values are inherited by RUN; the Rust launcher must preserve all
# supplied provenance fields across its real exec boundary.
if ! grep -F '../scripts/ldflags.sh --rust cargo build --locked --release' "${TRAIN_DOCKERFILE_PATH}" >/dev/null; then
  echo 'FAIL: Train image must build through its Rust provenance launcher' >&2
  exit 1
fi
stamp="$(ARBUZAS_RELEASE_ID=contract-release ARBUZAS_RELEASE_SOURCE_COMMIT=contract-commit \
  ARBUZAS_RELEASE_SOURCE_DIRTY=clean ARBUZAS_RELEASE_SOURCE_SHA256=contract-sha \
  bash "${TRAIN_LDFLAGS_PATH}" --rust sh -c 'printf "%s|%s|%s|%s" "$TRAIN_RELEASE_ID" "$TRAIN_COMMIT" "$TRAIN_DIRTY" "$TRAIN_SOURCE_SHA256"')"
[[ "${stamp}" == 'contract-release|contract-commit|clean|contract-sha' ]] || {
  echo 'FAIL: Train Rust executable must receive exact release provenance' >&2; exit 1;
}
if ! grep -F 'bash ../scripts/ldflags.sh --rust cargo build --locked --release' "${SATIKSME_DOCKERFILE_PATH}" >/dev/null; then
  echo 'FAIL: Satiksme image must build through its Rust provenance launcher' >&2
  exit 1
fi
stamp="$(ARBUZAS_RELEASE_ID=contract-release ARBUZAS_RELEASE_SOURCE_COMMIT=contract-commit \
  ARBUZAS_RELEASE_SOURCE_DIRTY=clean ARBUZAS_RELEASE_SOURCE_SHA256=contract-sha \
  bash "${SATIKSME_LDFLAGS_PATH}" --rust sh -c 'printf "%s|%s|%s|%s" "$SATIKSME_RELEASE_ID" "$SATIKSME_COMMIT" "$SATIKSME_DIRTY" "$SATIKSME_SOURCE_SHA256"')"
[[ "${stamp}" == 'contract-release|contract-commit|clean|contract-sha' ]] || {
  echo 'FAIL: Satiksme Rust executable must receive exact release provenance' >&2; exit 1;
}

for ticket_remote_runtime_snippet in \
  'export TICKET_REMOTE_AUTH_MODE="$${TICKET_REMOTE_AUTH_MODE:-spacetime}"' \
  'export TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN="$${TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN:-}"' \
  'export TICKET_REMOTE_CF_ACCESS_AUDIENCE="$${TICKET_REMOTE_CF_ACCESS_AUDIENCE:-}"'; do
  if ! grep -F "${ticket_remote_runtime_snippet}" "${COMPOSE_PATH}" >/dev/null; then
    echo "FAIL: ticket_remote auth env must be resolved at container runtime, not during Compose rendering: ${ticket_remote_runtime_snippet}" >&2
    exit 1
  fi
done

if [[ ! -f "${NETDATA_CONFIG_PATH}" ]]; then
  echo "FAIL: missing example.invalid Netdata config at ${NETDATA_CONFIG_PATH}" >&2
  exit 1
fi

for netdata_override in "${NETDATA_DOCKER_CONFIG_PATH}" "${NETDATA_DOCKER_SD_CONFIG_PATH}"; do
  if [[ ! -f "${netdata_override}" ]]; then
    echo "FAIL: missing example.invalid Netdata Docker override at ${netdata_override}" >&2
    exit 1
  fi
  if ! grep -F "disabled: yes" "${netdata_override}" >/dev/null; then
    echo "FAIL: example.invalid Netdata Docker overrides must stay disabled" >&2
    exit 1
  fi
done

if ! grep -F "[web]" "${NETDATA_CONFIG_PATH}" >/dev/null || ! grep -F "bind to = localhost:19999" "${NETDATA_CONFIG_PATH}" >/dev/null; then
  echo "FAIL: example.invalid Netdata config must keep the dashboard bound to localhost:19999" >&2
  exit 1
fi

for netdata_dashboard_contract in \
  "hostname = example.invalid" \
  "dbengine tier 0 retention size = 512MiB" \
  "environment = production" \
  "role = application-host" \
  "stack = example.invalid" \
  "access = tailscale-private"; do
  if ! grep -F "${netdata_dashboard_contract}" "${NETDATA_CONFIG_PATH}" >/dev/null; then
    echo "FAIL: example.invalid Netdata dashboard organization is missing: ${netdata_dashboard_contract}" >&2
    exit 1
  fi
done

if [[ ! -f "${NETDATA_SYSTEMD_CONFIG_PATH}" ]] || \
   ! grep -F "name: kitty-gration-core" "${NETDATA_SYSTEMD_CONFIG_PATH}" >/dev/null || \
   ! grep -F "docker.service" "${NETDATA_SYSTEMD_CONFIG_PATH}" >/dev/null || \
   ! grep -F "tailscaled.service" "${NETDATA_SYSTEMD_CONFIG_PATH}" >/dev/null; then
  echo "FAIL: example.invalid Netdata core-service dashboard config is incomplete" >&2
  exit 1
fi

for native_dashboard_file in \
  "${NETDATA_NATIVE_DASHBOARD_SERVICE_PATH}" \
  "${NETDATA_NATIVE_DASHBOARD_DROPIN_PATH}"; do
  if [[ ! -f "${native_dashboard_file}" || ! -r "${native_dashboard_file}" ]]; then
    echo "FAIL: missing native Netdata dashboard mobile adaptation: ${native_dashboard_file}" >&2
    exit 1
  fi
done

for native_service_contract in \
  'Before=netdata.service' \
  'ExecStart=/usr/local/libexec/arbuzas-netdata-native-dashboard.py apply --web-root /usr/share/netdata/web --manifest /usr/share/netdata/web/example.invalid/build.json --best-effort' \
  'ProtectSystem=strict' \
  'ReadWritePaths=/usr/share/netdata/web'; do
  if ! grep -F "${native_service_contract}" "${NETDATA_NATIVE_DASHBOARD_SERVICE_PATH}" >/dev/null; then
    echo "FAIL: native Netdata dashboard update hook is missing: ${native_service_contract}" >&2
    exit 1
  fi
done
for native_dropin_contract in \
  'Wants=arbuzas-netdata-native-dashboard.service' \
  'After=arbuzas-netdata-native-dashboard.service'; do
  if ! grep -F "${native_dropin_contract}" "${NETDATA_NATIVE_DASHBOARD_DROPIN_PATH}" >/dev/null; then
    echo "FAIL: Netdata does not retain the native dashboard update hook: ${native_dropin_contract}" >&2
    exit 1
  fi
done

if ! python3 - "${NETDATA_DASHBOARD_PATH}" <<'PY'
import json
import sys
from pathlib import Path

path = Path(sys.argv[1])
if not path.is_file():
    raise SystemExit(f"missing reusable Netdata dashboard export: {path}")

payload = json.loads(path.read_text(encoding="utf-8"))
if payload.get("name") != "example.invalid Operations":
    raise SystemExit("unexpected reusable Netdata dashboard name")

cards = list(payload.get("cards", {}).values())
if len(cards) != 17:
    raise SystemExit(f"unexpected reusable Netdata dashboard card count: {len(cards)}")
if not any(card.get("type") == "text" and card.get("text") == "example.invalid Health" for card in cards):
    raise SystemExit("reusable Netdata dashboard is missing its health heading")

contexts = {
    context
    for card in cards
    if card.get("type") == "chart"
    for context in card.get("contextScope", [])
}
expected_contexts = {
    "system.cpu",
    "system.ram",
    "system.net",
    "system.load",
    "disk.io",
    "disk.util",
    "disk.space",
    "systemd.service_unit_state",
}
if contexts != expected_contexts:
    raise SystemExit(
        f"reusable Netdata dashboard contexts differ: {sorted(contexts)}"
    )
PY
then
  echo "FAIL: reusable example.invalid Netdata dashboard export is invalid" >&2
  exit 1
fi

if ! python3 - "${NETDATA_DASHBOARD_WEB_CLIENT_ROOT}" "${NETDATA_DASHBOARD_WEB_ROOT}" <<'PY'
import json
import re
import sys
from pathlib import Path

client_root = Path(sys.argv[1])
web_root = Path(sys.argv[2])
required_source_files = {
    "package.json",
    "package-lock.json",
    "build.mjs",
    "src/index.html",
    "src/app.js",
    "src/app.css",
    "src/metrics.js",
    "src/native-mobile.js",
    "src/native-mobile.css",
    "test/metrics.test.mjs",
}
for relative in required_source_files:
    path = client_root / relative
    if not path.is_file() or not path.stat().st_mode & 0o444:
        raise SystemExit(f"missing or unreadable dashboard source file: {path}")

build_source = (client_root / "build.mjs").read_text(encoding="utf-8")
for marker in ("outputParent", "previousDir", "renameSync(previousDir, outputDir)"):
    if marker not in build_source:
        raise SystemExit(f"dashboard build does not preserve its last good cross-filesystem-safe output: {marker}")
if "os.tmpdir" in build_source:
    raise SystemExit("dashboard build scratch must stay beside the output so atomic rename cannot fail with EXDEV")

app_source = (client_root / "src/app.js").read_text(encoding="utf-8")
for marker in ("Promise.allSettled", "failures.add", "metricIsDelayed", "counts.warning || counts.unknown"):
    if marker not in app_source:
        raise SystemExit(f"dashboard source is missing partial-data safety: {marker}")
metrics_source = (client_root / "src/metrics.js").read_text(encoding="utf-8")
for marker in ('number(Array.isArray(cell) ? cell[0] : cell, null)', 'return amount === null ? "—"'):
    if marker not in metrics_source:
        raise SystemExit(f"dashboard source still risks rendering missing samples as zero: {marker}")
native_mobile_source = (client_root / "src/native-mobile.js").read_text(encoding="utf-8")
for marker in (
    'meta[name="viewport"]',
    '#main > [data-testid="collapsible"]',
    '[data-testid="sidebar-tabs"]',
    '[data-testid="sidebarHeader-icon"]',
    'dataset.kittyMobileDrawer',
    'autoCollapsed',
    'MutationObserver',
):
    if marker not in native_mobile_source:
        raise SystemExit(f"native Netdata mobile shim is missing stable behavior: {marker}")
native_mobile_styles = (client_root / "src/native-mobile.css").read_text(encoding="utf-8")
for marker in (
    '@media (max-width: 700px)',
    'data-kitty-netdata-mobile="active"',
    '[data-testid="dashboard-list"]',
    '[data-menuid]',
    'scroll-snap-type: x mandatory',
    '[data-testid="chart"][data-chartid]',
):
    if marker not in native_mobile_styles:
        raise SystemExit(f"native Netdata mobile stylesheet is missing stable layout behavior: {marker}")

package = json.loads((client_root / "package.json").read_text(encoding="utf-8"))
if package.get("dependencies") != {"@arrow-js/core": "1.0.6"}:
    raise SystemExit("example.invalid dashboard must pin ArrowJS 1.0.6")
if package.get("devDependencies") != {"esbuild": "0.25.12"}:
    raise SystemExit("example.invalid dashboard must pin its deterministic esbuild version")
serialized_package = json.dumps(package).lower()
for forbidden in ("react", "vue", "jquery"):
    if forbidden in serialized_package:
        raise SystemExit(f"forbidden dashboard framework dependency: {forbidden}")

lock = json.loads((client_root / "package-lock.json").read_text(encoding="utf-8"))
locked_arrow = lock.get("packages", {}).get("node_modules/@arrow-js/core", {})
if locked_arrow.get("version") != "1.0.6" or not locked_arrow.get("integrity"):
    raise SystemExit("dashboard package lock does not pin and verify ArrowJS 1.0.6")

manifest_path = web_root / "build.json"
if not manifest_path.is_file():
    raise SystemExit("missing built example.invalid dashboard manifest")
manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
if manifest.get("dashboard") != "example.invalid Operations":
    raise SystemExit("unexpected built dashboard name")
if manifest.get("ui") != "arrow" or manifest.get("api") != "netdata-v3":
    raise SystemExit("built dashboard does not declare ArrowJS and Netdata v3")
if not re.fullmatch(r"[0-9a-f]{16}", str(manifest.get("buildId", ""))):
    raise SystemExit("built dashboard has an invalid deterministic build id")

assets = manifest.get("assets")
if not isinstance(assets, list) or len(assets) != 4:
    raise SystemExit("built dashboard must contain its dashboard and native-mobile hashed assets")
native_mobile = manifest.get("nativeMobile")
if not isinstance(native_mobile, dict) or set(native_mobile) != {"script", "stylesheet", "viewport"}:
    raise SystemExit("built dashboard is missing its exact nativeMobile contract")
native_script = native_mobile.get("script")
native_stylesheet = native_mobile.get("stylesheet")
if not re.fullmatch(r"native-mobile\.[A-Z0-9]{8}\.js", str(native_script)):
    raise SystemExit("built native Netdata mobile JavaScript is not content-hashed")
if not re.fullmatch(r"native-mobile\.[A-Z0-9]{8}\.css", str(native_stylesheet)):
    raise SystemExit("built native Netdata mobile stylesheet is not content-hashed")
if native_mobile.get("viewport") != "width=device-width, initial-scale=1, viewport-fit=cover":
    raise SystemExit("built native Netdata mobile viewport is unexpected")
if native_script not in assets or native_stylesheet not in assets:
    raise SystemExit("built native Netdata mobile files are absent from the asset list")
if len(set(assets)) != len(assets):
    raise SystemExit("built dashboard manifest repeats an asset")
for asset in assets:
    if not re.fullmatch(r"(?:app|native-mobile)\.[A-Z0-9]{8}\.(?:js|css)", str(asset)):
        raise SystemExit(f"built dashboard has an unsafe asset name: {asset}")
expected_files = {"index.html", "build.json", *assets}
actual_files = {path.name for path in web_root.iterdir() if path.is_file()}
if actual_files != expected_files:
    raise SystemExit(
        f"built dashboard files differ: expected={sorted(expected_files)}, actual={sorted(actual_files)}"
    )
if not any(re.fullmatch(r"app\.[A-Z0-9]+\.js", asset) for asset in assets):
    raise SystemExit("built dashboard JavaScript is not content-hashed")
if not any(re.fullmatch(r"app\.[A-Z0-9]+\.css", asset) for asset in assets):
    raise SystemExit("built dashboard stylesheet is not content-hashed")

index = (web_root / "index.html").read_text(encoding="utf-8")
for asset in assets:
    if asset.startswith("app.") and "./" + asset not in index:
        raise SystemExit(f"built dashboard index does not reference its app asset: {asset}")
script = "\n".join(
    (web_root / asset).read_text(encoding="utf-8")
    for asset in assets
    if asset.endswith(".js")
)
stylesheet = "\n".join(
    (web_root / asset).read_text(encoding="utf-8")
    for asset in assets
    if asset.endswith(".css")
)
for marker in ("example.invalid Operations", "data-dashboard-build=", "dashboard-root"):
    if marker not in index:
        raise SystemExit(f"built dashboard index is missing: {marker}")
for marker in (
    "netdataDashboardUi",
    "/api/v3/data?contexts=system.cpu",
    "/api/v3/data?contexts=cgroup.cpu",
    "/api/v3/data?contexts=systemd.service_unit_state",
    "Core control plane",
    "Containers by memory",
    "Active alerts",
):
    if marker not in script:
        raise SystemExit(f"built dashboard JavaScript is missing: {marker}")
if ".summary-grid" not in stylesheet or "@media(max-width:720px)" not in stylesheet:
    raise SystemExit("built dashboard is missing desktop or phone layout rules")
native_script_text = (web_root / native_script).read_text(encoding="utf-8")
for marker in (
    '#main > [data-testid="collapsible"]',
    '[data-testid="sidebar-tabs"]',
    '[data-testid="sidebarHeader-icon"]',
    "requestAnimationFrame",
    "MutationObserver",
    "kittyNetdataMobileShim",
):
    if marker not in native_script_text:
        raise SystemExit(f"built native Netdata mobile JavaScript is missing: {marker}")
native_stylesheet_text = (web_root / native_stylesheet).read_text(encoding="utf-8")
for marker in (
    "@media(max-width:700px)",
    "[data-testid=dashboard-list]",
    "[data-menuid]",
    "scroll-snap-type:x mandatory",
    "[data-testid=chart][data-chartid]",
):
    if marker not in native_stylesheet_text:
        raise SystemExit(f"built native Netdata mobile stylesheet is missing: {marker}")
for path in web_root.iterdir():
    if path.suffix == ".map":
        raise SystemExit(f"dashboard must not ship source maps: {path}")
combined = index + script + stylesheet
for forbidden in ("192.0.2.1",):
    if forbidden in combined:
        raise SystemExit(f"built dashboard contains a forbidden host/runtime reference: {forbidden}")
if re.search(r'(?:src|href)=["\']https?://', index, re.IGNORECASE):
    raise SystemExit("built dashboard depends on an external runtime asset")
PY
then
  echo "FAIL: server-owned example.invalid dashboard bundle is invalid" >&2
  exit 1
fi

for thinkpad_fan_file in \
  "${THINKPAD_FAN_DEFAULT_PATH}" \
  "${THINKPAD_FAN_MODPROBE_PATH}" \
  "${THINKPAD_FAN_SERVICE_PATH}" \
  "${THINKPAD_FAN_SCRIPT_PATH}"; do
  if [[ ! -f "${thinkpad_fan_file}" ]]; then
    echo "FAIL: missing example.invalid ThinkPad fan control file at ${thinkpad_fan_file}" >&2
    exit 1
  fi
done

if ! grep -F "options thinkpad_acpi fan_control=1" "${THINKPAD_FAN_MODPROBE_PATH}" >/dev/null; then
  echo "FAIL: example.invalid ThinkPad fan modprobe config must enable manual fan control" >&2
  exit 1
fi

# DNS controlplane retired 2026-06-21 — confirm no DNS service or admin surface remains.
if grep -F "dns_controlplane" "${COMPOSE_PATH}" >/dev/null; then
  echo "FAIL: dns_controlplane is retired; compose.yml must not include it" >&2
  exit 1
fi
if grep -F "arbuzas-dns-admin" "${SCRIPT_PATH}" >/dev/null; then
  echo "FAIL: arbuzas-dns-admin nginx site is retired; deploy.sh must not reference it" >&2
  exit 1
fi
if grep -F "DNS_ADMIN_NGINX" "${SCRIPT_PATH}" >/dev/null; then
  echo "FAIL: DNS_ADMIN_NGINX_* constants are retired; deploy.sh must not define them" >&2
  exit 1
fi

help_output="$(${SCRIPT_PATH} --help)"
if ! grep -F -- "--validation-profile fast|standard|full" <<< "${help_output}" >/dev/null; then
  echo "FAIL: deploy help does not document validation profiles" >&2
  exit 1
fi

assert_cli_rejected() {
  local expected_message="$1"
  shift
  local output=""
  local status=0

  set +e
  output="$(${SCRIPT_PATH} "$@" 2>&1)"
  status=$?
  set -e
  if [[ "${status}" -ne 2 ]]; then
    echo "FAIL: expected CLI rejection status 2 for: $*" >&2
    exit 1
  fi
  if ! grep -F -- "${expected_message}" <<< "${output}" >/dev/null; then
    echo "FAIL: CLI rejection did not explain '$expected_message' for: $*" >&2
    exit 1
  fi
}

assert_cli_rejected "Unknown validation profile: invalid" deploy --services ticket_remote --validation-profile invalid
assert_cli_rejected "Validation profile fast requires --services" deploy --validation-profile fast
assert_cli_rejected "--validation-profile is only supported for deploy, validate, and rollback" cleanup-docker --validation-profile standard
assert_cli_rejected "--apply is only supported for cleanup-docker" memory-report --apply
assert_cli_rejected "Unknown service: phone_broker" validate --services phone_broker
ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT=443 \
  assert_cli_rejected "ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT is fixed at 24680" validate --services qbittorrent
ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT=443 \
  assert_cli_rejected "ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT is fixed at 29096" validate --services jellyfin

if ! bash -s -- "${SCRIPT_PATH}" "${REPO_ROOT}/tools/example.invalid/rust/target/release/arbuzas-deployment-validate" <<'BASH_AUTOMATIC_GC_BEHAVIOR'
set -euo pipefail

script_path="$1"
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$2"
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$2"
tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/arbuzas-automatic-gc-test.XXXXXX")"
root_calls="${tmp_dir}/root-calls"
gc_calls="${tmp_dir}/gc-calls"
log_file="${tmp_dir}/messages"
trap 'rm -rf "${tmp_dir}"' EXIT

automatic_gc_function="$(awk '
  $0 == "automatic_docker_gc_classify() {" { copying = 1 }
  $0 == "upload_remote_file() {" { exit }
  copying { print }
' "${script_path}")"
if [[ -z "${automatic_gc_function}" ]]; then
  echo "FAIL: could not load automatic Docker cleanup function" >&2
  exit 1
fi
eval "${automatic_gc_function}"

ARBUZAS_HOST="automatic-gc-test-host"
DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS=86400
DOCKER_GC_AUTOMATIC_STAMP_FILE="/etc/example.invalid/docker-gc/last-automatic-success"
DOCKER_GC_REMOTE_STATE_DIR="/etc/example.invalid/docker-gc"

log() {
  printf '%s\n' "$*" >> "${log_file}"
}

remote_root_command() {
  local remote_script="$1"
  if [[ "${remote_script}" == *" automatic-gc-due "* ]]; then
    printf 'cooldown\n' >> "${root_calls}"
    if [[ "${GC_TEST_EXECUTE_COOLDOWN:-0}" == "1" ]]; then
      GC_TEST_NOW="${GC_TEST_NOW}" bash -c '
        date() { printf "%s\n" "${GC_TEST_NOW}"; }
        eval "$1"
      ' automatic-gc-boundary "${remote_script}"
      return $?
    fi
    if [[ "${GC_TEST_COOLDOWN_EXIT}" != "0" ]]; then
      return "${GC_TEST_COOLDOWN_EXIT}"
    fi
    printf '%s\n' "${GC_TEST_COOLDOWN_STATUS}"
    return 0
  fi
  if [[ "${remote_script}" == *"install -o root -g root -m 0600"* ]]; then
    printf 'marker\n' >> "${root_calls}"
    return "${GC_TEST_MARKER_EXIT}"
  fi
  echo "FAIL: unexpected root command in automatic cleanup probe" >&2
  return 99
}

remote_run_docker_gc() {
  printf '%s\n' "$1" >> "${gc_calls}"
  return "${GC_TEST_CLEANUP_EXIT}"
}

reset_case() {
  GC_TEST_COOLDOWN_STATUS="$1"
  GC_TEST_COOLDOWN_EXIT="$2"
  GC_TEST_CLEANUP_EXIT="$3"
  GC_TEST_MARKER_EXIT="$4"
  GC_TEST_EXECUTE_COOLDOWN=0
  GC_TEST_NOW=0
  : > "${root_calls}"
  : > "${gc_calls}"
  : > "${log_file}"
}

assert_contents() {
  local path="$1"
  local expected="$2"
  local actual
  actual="$(cat "${path}")"
  if [[ "${actual}" != "${expected}" ]]; then
    printf 'FAIL: unexpected automatic cleanup calls in %s\n' "${path}" >&2
    printf 'expected:\n%s\nactual:\n%s\n' "${expected}" "${actual}" >&2
    sed -n '1,20p' "${path}" >&2
    exit 1
  fi
}

assert_contains() {
  local path="$1"
  local wanted="$2"
  if ! grep -F -- "${wanted}" "${path}" >/dev/null; then
    printf 'FAIL: expected %s to contain: %s\n' "${path}" "${wanted}" >&2
    sed -n '1,20p' "${path}" >&2
    exit 1
  fi
}

# Due cleanup applies once and records its cooldown only after success.
reset_case due 0 0 0
run_automatic_remote_docker_gc
assert_contents "${root_calls}" $'cooldown\nmarker'
assert_contents "${gc_calls}" apply

# A recent success skips both cleanup and marker replacement.
reset_case recent 0 0 0
run_automatic_remote_docker_gc
assert_contents "${root_calls}" cooldown
assert_contents "${gc_calls}" ''
assert_contains "${log_file}" "already succeeded within 24 hours"

# Cleanup failure remains fail-open and must not advance the cooldown marker.
reset_case due 0 7 0
run_automatic_remote_docker_gc
assert_contents "${root_calls}" cooldown
assert_contents "${gc_calls}" apply
assert_contains "${log_file}" "cleanup failed"
assert_contains "${log_file}" "release remains successful"

# Marker failure is also fail-open, but only after successful cleanup.
reset_case due 0 0 9
run_automatic_remote_docker_gc
assert_contents "${root_calls}" $'cooldown\nmarker'
assert_contents "${gc_calls}" apply
assert_contains "${log_file}" "cooldown marker could not be written"

# Exercise the actual timestamp comparison at and immediately below 24 hours,
# plus malformed timestamp recovery, instead of only stubbing due/recent.
DOCKER_GC_AUTOMATIC_STAMP_FILE="${tmp_dir}/last-automatic-success"
DOCKER_GC_REMOTE_STATE_DIR="${tmp_dir}"
reset_case due 0 0 0
GC_TEST_EXECUTE_COOLDOWN=1
GC_TEST_NOW=200000
printf '%s\n' 113600 > "${DOCKER_GC_AUTOMATIC_STAMP_FILE}"
run_automatic_remote_docker_gc
assert_contents "${root_calls}" $'cooldown\nmarker'
assert_contents "${gc_calls}" apply

reset_case recent 0 0 0
GC_TEST_EXECUTE_COOLDOWN=1
GC_TEST_NOW=200000
printf '%s\n' 113601 > "${DOCKER_GC_AUTOMATIC_STAMP_FILE}"
run_automatic_remote_docker_gc
assert_contents "${root_calls}" cooldown
assert_contents "${gc_calls}" ''

reset_case due 0 0 0
GC_TEST_EXECUTE_COOLDOWN=1
GC_TEST_NOW=200000
printf '%s\n' not-a-timestamp > "${DOCKER_GC_AUTOMATIC_STAMP_FILE}"
run_automatic_remote_docker_gc
assert_contents "${root_calls}" $'cooldown\nmarker'
assert_contents "${gc_calls}" apply
BASH_AUTOMATIC_GC_BEHAVIOR
then
  echo "FAIL: automatic Docker cleanup cooldown behavior is broken" >&2
  exit 1
fi

python3 -B "${REPO_ROOT}/tools/example.invalid/rust/tests/public_bundle_cleanup_e2e.py" \
  "${REPO_ROOT}/tools/example.invalid/rust/target/release/arbuzas-deployment-validate" \
  --locked --deploy "${SCRIPT_PATH}"
python3 -B "${REPO_ROOT}/tools/example.invalid/rust/tests/deployment_pure_policy_e2e.py" \
  "${REPO_ROOT}/tools/example.invalid/rust/target/release/arbuzas-deployment-validate"

if ! python3 - "${SCRIPT_PATH}" "${COMPOSE_PATH}" "${ARBUZAS_EXAMPLE_ENV_PATH}" <<'PY'
import sys
from pathlib import Path

script_path, compose_path, example_env_path = map(Path, sys.argv[1:])
script = script_path.read_text(encoding="utf-8")
compose = compose_path.read_text(encoding="utf-8")
example_env = example_env_path.read_text(encoding="utf-8")

required_snippets = [
    "cleanup-docker    Preview the bounded Docker image, release, and build-cache cleanup policy; use --apply to delete",
    "memory-report     Report corrected host memory pressure and provider-like cached-inclusive memory from /proc/meminfo",
    "install-memory-report   Install the corrected host memory report service and timer on the live host",
    "validate-memory-report  Validate the corrected host memory report service, timer, and latest snapshot",
    "install-netdata   Install Netdata plus hardware monitoring packages on the live host and publish it privately over Tailscale",
    "validate-netdata  Validate the live Netdata host install, private Tailscale access, and expected host charts",
    "install-thinkpad-fan   Install the example.invalid ThinkPad fan controller on the live host",
    "validate-thinkpad-fan  Validate the live ThinkPad fan controller and current control mode",
    "mirror-pull       Pull deployment variables and secrets from the host into the local plaintext mirror",
    "mirror-audit      Compare the local host mirror with the host and report drift before deploy",
    "mirror-push       Push local host mirror changes to the host when the host has not drifted",
    "deploy-config     Push local mirror changes and restart/reload only affected services; no build or release upload",
    "--release-id is not supported for cleanup-docker",
    "--release-id is not supported for memory-report",
    "--release-id is not supported for install-memory-report",
    "--release-id is not supported for validate-memory-report",
    "--release-id is not supported for install-netdata",
    "--release-id is not supported for validate-netdata",
    "--release-id is not supported for install-thinkpad-fan",
    "--release-id is not supported for validate-thinkpad-fan",
    "--services NAME[,NAME...]",
    "--validation-profile fast|standard|full",
    "--validation-profile|--validation-level",
    'VALIDATION_PROFILE="${ARBUZAS_VALIDATION_PROFILE:-full}"',
    "Unknown validation profile: ${VALIDATION_PROFILE}; expected fast, standard, or full",
    "Validation profile ${VALIDATION_PROFILE} requires --services",
    "--services is only supported for deploy, validate, and rollback",
    "--services requires at least one service name",
    "remote_run_docker_gc()",
    "run_local_release_cleanup()",
    "remote_run_memory_report()",
    "configure_remote_journald_limit()",
    "resolve_local_docker_gc_source()",
    "run_automatic_remote_docker_gc()",
    "compose_target_service_args_without_tunnels()",
    "compose_target_tunnel_service_args()",
    "compose_all_service_args()",
    "compose_all_tunnel_service_args()",
    "compose_build_service_args()",
    "compose_pull_service_args()",
    "prepare_remote_release_image_aliases()",
    "validate_and_prepare_remote_release_compose()",
    "build_remote_release_images()",
    "activate_remote_release_services()",
    "render_remote_cloudflared_configs()",
    "cleanup_remote_public_bundle_versions()",
    "bundle-cleanup${bundle_targets}",
    "train '/srv/example.invalid/train-bot/data/public-bundles'",
    "satiksme '/srv/example.invalid/satiksme-bot/data/public-bundles'",
    "run_timed_phase()",
    "Phase timing: phase=${phase_name}",
    "prepare_local_fast_release_overlay()",
    "copy_fast_release_overlay_to_remote()",
    '${FAST_RELEASE_OVERLAY_PATHS[@]+"${FAST_RELEASE_OVERLAY_PATHS[@]}"}',
    "trap - RETURN",
    "validate_remote_selected_smoke_health()",
    "run_post_deploy_maintenance()",
    'LOCAL_RELEASE_GC_SCRIPT="${SCRIPT_DIR}/local_release_gc.sh"',
    'ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS="${ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS:-72}"',
    'ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY="${ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY:-10}"',
    'ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN="${ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN:-false}"',
    '--releases-root "${LOCAL_RELEASES_ROOT}"',
    '--protect-release-id "${protect_release_id}"',
    'Remote cleanup deferred by fast profile; local expired release cleanup still completed',
    'Remote cleanup skipped after rollback; local expired release cleanup still completed',
    'run_post_deploy_maintenance "${requested_release_id}"',
    "compute_release_source_sha256()",
    "validate_remote_release_identity()",
    "ARBUZAS_RELEASE_SOURCE_COMMIT",
    "ARBUZAS_RELEASE_SOURCE_DIRTY",
    "ARBUZAS_RELEASE_SOURCE_SHA256",
    "stage_netdata_config_to_remote()",
    "install_remote_netdata()",
    "validate_remote_netdata()",
    "stage_memory_report_config_to_remote()",
    "install_remote_memory_report()",
    "validate_remote_memory_report()",
    "stage_thinkpad_fan_config_to_remote()",
    "install_remote_thinkpad_fan()",
    "validate_remote_thinkpad_fan()",
    '--exclude="${path}/.env"',
    '--exclude="${path}/.env.*"',
    '--exclude="${path}/.DS_Store"',
    '--exclude="${path}/state"',
    '--exclude="${path}/*.env"',
    '--exclude="${path}/*.secret"',
    '--exclude="${path}/*.db"',
    '--exclude="${path}/*.db.lock"',
    '--exclude="${path}/*.instance.lock"',
    '--exclude="${path}/data/*.db"',
    '--exclude="${path}/data/*.db.lock"',
    '--exclude="${path}/data/catalog"',
    '--exclude="${path}/data/public-bundles"',
    '--exclude="${path}/data/schedules/*.json"',
    '--exclude="${path}/spacetimedb/dist"',
    '--exclude="${path}/web-client/src/generated"',
    'copy_tree_into_release "tools/example.invalid"',
    'tools/example.invalid test_arbuzas_deploy_contract.sh test_ticket_phone_bridge_hardening.sh',
    'MEMORY_REPORT_CONFIG_ROOT="${REPO_ROOT}/infra/example.invalid/memory-report"',
    'MEMORY_REPORT_REMOTE_SERVICE_FILE="/etc/systemd/system/arbuzas-memory-report.service"',
    'MEMORY_REPORT_REMOTE_TIMER_FILE="/etc/systemd/system/arbuzas-memory-report.timer"',
    'MEMORY_REPORT_REMOTE_DEFAULT_FILE="/etc/default/arbuzas-memory-report"',
    'MEMORY_REPORT_REMOTE_SCRIPT_FILE="/usr/local/libexec/arbuzas-memory-report"',
    'MEMORY_REPORT_REMOTE_JSON_FILE="${MEMORY_REPORT_REMOTE_OUTPUT_DIR}/latest.json"',
    'MEMORY_REPORT_REMOTE_TEXT_FILE="${MEMORY_REPORT_REMOTE_OUTPUT_DIR}/latest.txt"',
    'MEMORY_REPORT_REMOTE_PROM_FILE="${MEMORY_REPORT_REMOTE_OUTPUT_DIR}/latest.prom"',
    "COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata -C \"${MEMORY_REPORT_CONFIG_ROOT}\" -cf - . | base64 | tr -d '\\n'",
    "printf '%s' '${memory_report_tree_base64}' | base64 -d | tar -xf - -C '${remote_tmp_dir}'",
    "systemctl enable arbuzas-memory-report.timer >/dev/null",
    "systemctl restart arbuzas-memory-report.timer",
    "systemctl start arbuzas-memory-report.service",
    "Validate: corrected memory report publishes real pressure and cache separately",
    "arbuzas_memory_real_pressure_percent",
    'gc_source="$(resolve_local_docker_gc_source)"',
    'DOCKER_GC_RELEASE_KEEP_PER_FAMILY="${DOCKER_GC_RELEASE_KEEP_PER_FAMILY:-10}"',
    'DOCKER_GC_BUILD_CACHE_UNTIL="${DOCKER_GC_BUILD_CACHE_UNTIL:-168h}"',
    'DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS="${DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS:-86400}"',
    "DOCKER_GC_RELEASE_KEEP_PER_FAMILY must be a non-negative integer",
    'ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE="${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE:-100M}"',
    "--release-keep-per-family '${DOCKER_GC_RELEASE_KEEP_PER_FAMILY}'",
    "SystemMaxUse=${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}",
    "RuntimeMaxUse=${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}",
    "journalctl --vacuum-size='${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}'",
    "missing Docker GC Rust source locally and in the selected release bundle",
    'DOCKER_GC_SOURCE="${SCRIPT_DIR}/rust"',
    r'sudo -n \"\${gc_dir}/native/arbuzas-docker-gc\"',
    "--out '${remote_release_dir}/generated/cloudflared/train-bot.yml'",
    "--out '${remote_release_dir}/generated/cloudflared/satiksme-bot.yml'",
    "--out '${remote_release_dir}/generated/cloudflared/ticket-remote.yml'",
    '"${SCRIPT_DIR}/rust/target/release/arbuzas-deployment-validate" service-plan',
    "local ticket_required_services=(ticket_phone_bridge ticket_remote_spacetime_sidecar ticket_remote ticket_remote_tunnel)",
    "ticket-remote Spacetime sidecar health",
    "ticket_remote_spacetime_sidecar",
    "ticket-phone-bridge local health",
    "ticket-remote direct bridge health",
    "/usr/local/bin/ticket-phone-bridge-health",
    "VALIDATE_TICKET_PHONE_BRIDGE",
    "validate_remote_ticket_phone_bridge_workload_health",
    "TICKET_REMOTE_PHONE_BASE_URL",
    "http://ticket_phone_bridge:9388",
    "ticket-remote stale viewer code absent",
    "ARBUZAS_TICKET_REMOTE_AUTH_MODE=${ARBUZAS_TICKET_REMOTE_AUTH_MODE:-spacetime}",
    "ARBUZAS_TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN=${ARBUZAS_TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN:-}",
    "ARBUZAS_TICKET_REMOTE_CF_ACCESS_AUDIENCE=${ARBUZAS_TICKET_REMOTE_CF_ACCESS_AUDIENCE:-}",
    "TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID",
    "TICKET_REMOTE_SESSION_SIGNING_KEY",
    "ticket-remote runtime OIDC issuer",
    "TICKET_REMOTE_SPACETIME_OIDC_ISSUER",
    "https://${ARBUZAS_TRAIN_BOT_HOSTNAME}/oidc",
    "jwks.json",
    "/api/v1/livez",
    "claim-dialog|confirmClaim",
    "ticket_remote_spacetime_token|ticket_remote_pkce",
    "options.tap.x",
    "control_code_button",
    "quick_claim_tap",
    "runControlMutation",
    "claimControl()",
    "releaseControl(",
    "revokeControl(",
    "inputQueueLimit = 30",
    "inputDrainDelayMs = 35",
    "for retired_route in request close; do",
    "/api/v1/control-code/",
    'test \\"\\${status}\\" = 410',
    "control_code_request",
    "generate_control_code",
    "requestControlCode",
    "navigator.wakeLock.request",
    "requestFullscreen",
    "toolbarCollapseAnchorPx",
    "--ticket-viewport-height",
    "mozBrightness|AmbientLightSensor",
    "gesturechange",
    "dblclick",
    "touch-action: pan-y",
    "ticket-remote active configured backend",
    "validate_remote_selected_workload_health",
    "validate_remote_current_release_link",
    "mark_remote_validation_failed()",
    "return_remote_validation_status()",
    "validate_remote_satiksme_dependency_dns",
    "getent hosts saraksti.rigassatiksme.lv",
    "Validation failed: satiksme dependency DNS",
    "validate_remote_train_public_hardening",
    "validate_remote_train_anonymous_data_denial",
    "validate_remote_satiksme_public_hardening",
    "validate_remote_public_tls_dns_hardening",
    "train public web hardening",
    "train anonymous direct data access is denied",
    "satiksme public web hardening",
    "public TLS and DNS hardening",
    "TLS 1.0 unexpectedly accepted",
    "TLS 1.1 unexpectedly accepted",
    "dig +short CAA kontrole.info",
    "run_ssh() {",
    "run_scp() {",
    "is_valid_ipv6()",
    "NETDATA_REMOTE_CONFIG_DIR=\"/etc/netdata\"",
    "NETDATA_REMOTE_DOCKER_CONFIG_FILE=\"${NETDATA_REMOTE_CONFIG_DIR}/go.d/docker.conf\"",
    "NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE=\"${NETDATA_REMOTE_CONFIG_DIR}/go.d/sd/docker.conf\"",
    "NETDATA_REMOTE_SYSTEMD_CONFIG_FILE=\"${NETDATA_REMOTE_CONFIG_DIR}/go.d/systemdunits.conf\"",
    "NETDATA_DASHBOARD_WEB_ROOT=\"${NETDATA_CONFIG_ROOT}/web/example.invalid\"",
    "NETDATA_NATIVE_DASHBOARD_ROOT=\"${NETDATA_CONFIG_ROOT}/native-dashboard\"",
    "NETDATA_REMOTE_DASHBOARD_DIR=\"${NETDATA_REMOTE_WEB_ROOT}/example.invalid\"",
    "NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER=\"/usr/local/libexec/arbuzas-netdata-native-dashboard.py\"",
    "NETDATA_REMOTE_NATIVE_DASHBOARD_SERVICE=\"/etc/systemd/system/arbuzas-netdata-native-dashboard.service\"",
    "NETDATA_REMOTE_NATIVE_DASHBOARD_DROPIN=\"/etc/systemd/system/netdata.service.d/20-arbuzas-native-dashboard.conf\"",
    "prepare_remote_netdata_rollback()",
    "restore_remote_netdata_rollback()",
    "cleanup_remote_netdata_rollback()",
    "netdata-config.tar",
    "dashboard-present",
    "dashboard.tar",
    "native-dashboard-entrypoints.tar",
    "netdata-dashboard-package-version",
    "tailscale-serve.json",
    "netdata.conf go.d web/example.invalid native-dashboard",
    'local_tarball="$(mktemp "${TMPDIR:-/tmp}/arbuzas-netdata.XXXXXX.tar")"',
    'upload_remote_file "${local_tarball}" "${remote_tarball}"',
    "tar -C '${remote_tmp_dir}' -xf '${remote_tarball}'",
    r'tar --no-same-owner -C "\${dashboard_next}" -xf -',
    "install -o root -g netdata -m 0644",
    "install -o root -g root -m 0755",
    "'${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' apply",
    "systemctl daemon-reload",
    r'mv "\${dashboard_next}" ' + "'${NETDATA_REMOTE_DASHBOARD_DIR}'",
    'remote_tarball="/tmp/arbuzas-${ARBUZAS_RELEASE_ID}.$$.tar"',
    'local_tarball="$(mktemp "${TMPDIR:-/tmp}/arbuzas-${ARBUZAS_RELEASE_ID}.XXXXXX.tar")"',
    'log "Packing release bundle ${ARBUZAS_RELEASE_ID}"',
    'log "Uploading release bundle to ${ARBUZAS_HOST}:${remote_tarball}"',
    'upload_remote_file "${local_tarball}" "${remote_tarball}"',
    "grep -F 'disabled: yes' '${NETDATA_REMOTE_DOCKER_CONFIG_FILE}' >/dev/null",
    "grep -F 'disabled: yes' '${NETDATA_REMOTE_DOCKER_SD_CONFIG_FILE}' >/dev/null",
    "grep -F 'name: kitty-gration-core' '${NETDATA_REMOTE_SYSTEMD_CONFIG_FILE}' >/dev/null",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-api",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-native",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-dashboard",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-charts",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' memory-report",
    "--format '{{.Names}}' | sort | tr",
    "unexpected_netdata_listeners",
    "collector=docker|/images/json|/containers/json",
    "Tailscale Serve port ${ARBUZAS_NETDATA_PORT} is already configured for another target",
    "tailscale serve --bg --yes --https ${ARBUZAS_NETDATA_PORT} http://127.0.0.1:${ARBUZAS_NETDATA_PORT}",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route-post",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route-state",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route-previous",
    "curl -fsS 'http://127.0.0.1:${ARBUZAS_NETDATA_PORT}/api/v1/info'",
    "curl -fsS \"https://${tailnet_dns_name}:${ARBUZAS_NETDATA_PORT}/api/v1/info\"",
    "Native Netdata dashboard did not serve its responsive viewport over Tailscale HTTPS",
    "the native Netdata dashboard is responsive and package-update resilient",
    "dpkg --verify netdata-dashboard",
    "https://${tailnet_dns_name}:${ARBUZAS_NETDATA_PORT}/example.invalid/",
    "the shared example.invalid dashboard is installed and served",
    "rm -f /var/lib/netdata/cloud.d/claim.conf '${NETDATA_REMOTE_CONFIG_DIR}/claim.conf'",
    "[[ ! -f /var/lib/netdata/cloud.d/claim.conf ]]",
    "[[ ! -f '${NETDATA_REMOTE_CONFIG_DIR}/claim.conf' ]]",
    "[[ -f '${NETDATA_REMOTE_CONFIG_DIR}/.opt-out-from-anonymous-statistics' ]]",
    'THINKPAD_FAN_CONFIG_ROOT="${REPO_ROOT}/infra/example.invalid/thinkpad-fan"',
    "COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata -C \"${THINKPAD_FAN_CONFIG_ROOT}\" -cf - . | base64 | tr -d '\\n'",
    "printf '%s' '${thinkpad_fan_tree_base64}' | base64 -d | tar -xf - -C '${remote_tmp_dir}'",
    "chmod 0755 '${THINKPAD_FAN_REMOTE_SCRIPT_FILE}'",
    "modprobe thinkpad_acpi fan_control=1",
    "systemctl enable arbuzas-thinkpad-fan.service >/dev/null",
    "systemctl restart arbuzas-thinkpad-fan.service",
    "grep -Fx 'options thinkpad_acpi fan_control=1' '${THINKPAD_FAN_REMOTE_MODPROBE_FILE}' >/dev/null",
]

for snippet in required_snippets:
    if snippet not in script:
        raise SystemExit(f"missing required deploy contract snippet: {snippet}")

for retired_snippet in [
    "require_cmd nc",
    "ticket_android_" + "sim",
    "android-" + "sim",
    "Android " + "sim" + "ulator",
    "android_" + "sim",
    "/srv/example.invalid/android-" + "sim",
    "ticket-android-" + "sim",
    "emu" + "lator",
    "sim" + "ulator",
    "av" + "d",
    "qe" + "mu",
    # DNS controlplane retired 2026-06-21
    "dns_controlplane",
    "arbuzas-dns",
    "compact-dns-db",
    "repair-dns-admin",
    "DNS_ADMIN_NGINX",
    "ARBUZAS_DNS_HTTPS_PORT",
    "ARBUZAS_DNS_DOT_PORT",
    "ARBUZAS_DNS_CONTROLPLANE_PORT",
    "ARBUZAS_DNS_ADMIN_LAN_IP",
    "ARBUZAS_DNS_HOSTNAME",
    "publish_remote_dns_admin_tailscale",
    "render_dns_admin_nginx_config",
    "validate_public_dns_access",
    "validate_private_dns_admin_access",
    "validate_remote_dns_querylog_flow",
    "validate_remote_dns_native_api_probe",
    "validate_remote_dns_workload_health",
    "compact_remote_dns_db",
    "requires_dns_release_prepare",
    "dns_validation_requested",
    "require_dns_private_admin_env",
    "resolve_remote_tailscale_dns_name",
    "ensure_remote_dns_host_preflight",
    "repair_remote_dns_admin",
    "collect_remote_dns_host_diagnostics",
    "probe_doh_endpoint",
    "probe_dot_endpoint",
    "probe_public_https_status",
    "ddns-last-ipv4",
    # Ticket phone broker retired 2026-07-10; recover via archive/README.md.
    "phone_" + "broker",
    "phone-" + "broker",
    "PHONE_" + "BROKER",
    "ARBUZAS_PHONE_" + "BROKER_PORT",
    "TICKET_REMOTE_PHONE_" + "BROKER_URL",
    # Portainer is retired; only explicit absence and old-release rollback guards remain.
    "repair-" + "portainer",
    "run_" + "portainer_db_tool",
    "repair_remote_" + "portainer",
    "download_remote_" + "portainer_db",
    "backup_remote_" + "portainer_data",
    "install_remote_" + "portainer_db",
    "PORTAINER_DB_" + "TOOL_DIR",
    "ARBUZAS_PORTAINER_" + "IMAGE",
]:
    if retired_snippet in script:
        raise SystemExit(f"retired deploy contract snippet still present: {retired_snippet}")

def block_between(start: str, end: str) -> str:
    start_index = script.index(start)
    end_index = script.index(end, start_index)
    return script[start_index:end_index]


deploy_block = block_between('  deploy)\n', '  validate)\n')
deployment_timing_block = block_between(
    '# Deployment timing is sent to the canonical private operational log',
    'require_cmd() {\n',
)
release_source_policy_block = block_between('enforce_release_source_policy() {\n', 'compute_release_source_sha256() {\n')
validate_block = block_between('  validate)\n', '  rollback)\n')
rollback_block = block_between('  rollback)\n', '  cleanup-docker)\n')
cleanup_block = block_between('  cleanup-docker)\n', '  memory-report)\n')
memory_report_block = block_between('  memory-report)\n    if [[ -n "${requested_release_id}" ]]; then\n', '  install-memory-report)\n')
install_memory_report_block = block_between('  install-memory-report)\n    if [[ -n "${requested_release_id}" ]]; then\n', '  validate-memory-report)\n')
validate_memory_report_block = block_between('  validate-memory-report)\n    if [[ -n "${requested_release_id}" ]]; then\n', '  install-netdata)\n')
install_block = block_between('  install-netdata)\n', '  validate-netdata)\n')
validate_netdata_block = block_between('  validate-netdata)\n', '  install-thinkpad-fan)\n')
install_netdata_function = block_between('install_remote_netdata() {\n', 'stage_memory_report_config_to_remote() {\n')
validate_netdata_function = block_between('validate_remote_netdata() {\n', 'validate_remote_memory_report() {\n')
install_thinkpad_fan_block = block_between('  install-thinkpad-fan)\n', '  validate-thinkpad-fan)\n')
validate_thinkpad_fan_block = block_between('  validate-thinkpad-fan)\n', 'esac\n')
render_cloudflared_block = block_between('render_remote_cloudflared_configs() {\n', 'resolve_remote_current_release_id() {\n')
target_non_dns_block = block_between('compose_target_service_args_without_tunnels() {\n', 'compose_target_tunnel_service_args() {\n')
all_non_dns_block = block_between('compose_all_service_args() {\n', 'compose_all_tunnel_service_args() {\n')
pull_service_args_block = block_between('compose_pull_service_args() {\n', 'targeted_service_selected() {\n')
rollback_function_block = block_between('rollback_remote_release() {\n', 'run_host_mirror() {\n')
ticket_validation_block = block_between(
    'validate_remote_ticket_remote_workload_health() {\n',
    'validate_remote_selected_smoke_health() {\n',
)
deploy_config_function_block = block_between('deploy_config_from_mirror() {\n', 'while (( $# > 0 )); do\n')
if "--remove-orphans" in deploy_config_function_block:
    raise SystemExit("targeted config rollout must not reconcile or remove unrelated services")
validate_probe_block = block_between('validate_remote_probe() {\n', 'validate_remote_host_probe() {\n')
validate_host_probe_block = block_between('validate_remote_host_probe() {\n', 'validate_remote_root_probe() {\n')
validate_root_probe_block = block_between('validate_remote_root_probe() {\n', 'wait_until_local_ok() {\n')
validate_release_block = block_between('validate_remote_release() {\n', 'validate_deployed_release() {\n')
fast_smoke_block = block_between('validate_remote_selected_smoke_health() {\n', 'validate_remote_workload_health() {\n')
prepare_release_compose_block = block_between(
    'validate_and_prepare_remote_release_compose() {\n',
    'build_remote_release_images() {\n',
)
build_release_block = block_between('build_remote_release_images() {\n', 'activate_remote_release_services() {\n')
activate_release_block = block_between('activate_remote_release_services() {\n', 'cleanup_remote_public_bundle_versions() {\n')
no_swap_stabilizer_block = block_between(
    'stabilize_remote_declared_docker_no_swap_limits() {\n',
    'restart_existing_qbittorrent_slice() {\n',
)
restart_qbittorrent_block = block_between(
    'restart_existing_qbittorrent_slice() {\n',
    'prepare_remote_qbittorrent_runtime() {\n',
)
targeted_compose_block = activate_release_block.split(
    'if (( TARGETED_MODE == 1 )); then\n    remote_root_shell "', 1
)[1].split('    return\n', 1)[0]
if "--remove-orphans" in targeted_compose_block:
    raise SystemExit("targeted Compose rollout must not reconcile or remove unrelated services")
deploy_validation_block = block_between('validate_deployed_release() {\n', 'run_post_deploy_maintenance() {\n')
post_deploy_maintenance_block = block_between('run_post_deploy_maintenance() {\n', 'rollback_remote_release() {\n')
service_resolution_block = block_between('resolve_requested_services() {\n', 'populate_current_diagnostic_services() {\n')
prepare_ticket_permissions_block = block_between('prepare_remote_ticket_runtime_permissions() {\n', 'prepare_remote_host_layout() {\n')
prepare_host_block = block_between('prepare_remote_host_layout() {\n', 'copy_release_to_remote() {\n')
remote_compose_shell_block = block_between('remote_compose_shell() {\n', 'resolve_local_docker_gc_source() {\n')
release_identity_block = block_between('validate_remote_release_identity() {\n', 'validate_remote_satiksme_workload_health() {\n')
private_configuration_block = block_between(
    'validate_remote_private_configuration_permissions() {\n',
    'validate_remote_retired_portainer_absence() {\n',
)
release_metadata_block = block_between('prepare_local_release_metadata() {\n', 'prepare_local_release_bundle() {\n')
copy_release_block = block_between('copy_release_to_remote() {\n', 'copy_fast_release_overlay_to_remote() {\n')
release_env_hardening_block = block_between('harden_remote_release_env_permissions() {\n', 'copy_release_to_remote() {\n')
upload_remote_file_block = block_between('upload_remote_file() {\n', 'usage() {\n')
resolve_current_release_block = block_between('resolve_remote_current_release_id() {\n', 'prepare_remote_release_image_aliases() {\n')
all_services_block = block_between('ALL_SERVICES=(\n', ')\n\nlog() {\n')
usage_block = block_between('usage() {\n', 'array_contains() {\n')
native_service_plan_source = (Path(sys.argv[1]).parent / 'rust/src/deployment_service_plan.rs').read_text(encoding='utf-8')
diagnostic_services_block = block_between('populate_current_diagnostic_services() {\n', 'compose_target_service_args() {\n')
target_service_args_block = block_between('compose_target_service_args() {\n', 'compose_target_service_args_without_tunnels() {\n')
all_tunnel_service_args_block = block_between('compose_all_tunnel_service_args() {\n', 'targeted_service_selected() {\n')

# Complete Train tunnel pairing is proved by the primary frozen/native fixture.
fast_overlay_block = block_between('prepare_local_fast_release_overlay() {\n', 'append_csv_unique() {\n')
fast_copy_block = block_between('copy_fast_release_overlay_to_remote() {\n', 'fast_profile_requires_cloudflared_render() {\n')
retired_portainer_validation_block = block_between('validate_remote_retired_portainer_absence() {\n', 'validate_remote_retired_chatgpt_absence() {\n')
retired_chatgpt_validation_block = block_between('validate_remote_retired_chatgpt_absence() {\n', 'validate_remote_retired_subscription_absence() {\n')
retired_subscription_validation_block = block_between('validate_remote_retired_subscription_absence() {\n', 'validate_remote_release() {\n')
host_baseline_block = block_between('validate_remote_host_baseline() {\n', 'validate_remote_retired_portainer_absence() {\n')
qbittorrent_rollback_block = block_between('rollback_release_before_qbittorrent() {\n', 'validate_release_before_qbittorrent_recovery() {\n')
qbittorrent_recovery_validation_block = block_between('validate_release_before_qbittorrent_recovery() {\n', 'previous_release_has_jellyfin() {\n')
jellyfin_publish_block = block_between('publish_remote_jellyfin_tailscale() {\n', 'previous_release_has_qbittorrent() {\n')
jellyfin_route_removal_block = block_between('remove_remote_jellyfin_tailscale_route() {\n', 'rollback_release_before_jellyfin() {\n')
jellyfin_rollback_block = block_between('rollback_release_before_jellyfin() {\n', 'validate_release_before_jellyfin_recovery() {\n')
jellyfin_recovery_validation_block = block_between('validate_release_before_jellyfin_recovery() {\n', 'copy_release_to_remote() {\n')
qbittorrent_publish_block = block_between('publish_remote_qbittorrent_tailscale() {\n', 'publish_remote_jellyfin_tailscale() {\n')
qbittorrent_health_block = block_between('validate_remote_qbittorrent_workload_health() {\n', 'validate_remote_jellyfin_workload_health() {\n')
jellyfin_health_block = block_between('validate_remote_jellyfin_workload_health() {\n', 'validate_remote_ticket_remote_workload_health() {\n')

for boundary_name, boundary_block in (
    ("Compose validation helper", remote_compose_shell_block),
    ("new-release Compose preflight", prepare_release_compose_block),
    ("new-release image build", build_release_block),
    ("release activation", activate_release_block),
    ("qBittorrent old-release rollback", qbittorrent_rollback_block),
    ("Jellyfin old-release rollback", jellyfin_rollback_block),
    ("generic rollback", rollback_function_block),
    ("config-only rollout", deploy_config_function_block),
):
    if 'remote_root_shell "' not in boundary_block:
        raise SystemExit(
            f"{boundary_name} must use the root boundary so Compose can read root-only service env files"
        )
for recovery_name, recovery_validation_block in (
    ("qBittorrent", qbittorrent_recovery_validation_block),
    ("Jellyfin", jellyfin_recovery_validation_block),
):
    if "validate_remote_root_probe" not in recovery_validation_block:
        raise SystemExit(
            f"{recovery_name} recovery validation must use the root boundary for Compose project parsing"
        )
if 'ticket_declared_services="$(remote_root_shell "' not in ticket_validation_block:
    raise SystemExit("Ticket Compose discovery cannot read root-only service env files")

for no_swap_snippet in (
    "remote_root_command",
    "docker ps -q --no-trunc",
    "^[0-9a-f]{64}$",
    "{{.HostConfig.Memory}} {{.HostConfig.MemorySwap}}",
    "docker update",
    "systemctl is-active --quiet",
    "systemctl set-property --runtime",
    "MemorySwapMax=0",
    "--property=MemorySwapMax --value",
    "--property=ControlGroup --value",
    r"/sys/fs/cgroup\${control_group}/memory.swap.max",
):
    if no_swap_snippet not in no_swap_stabilizer_block:
        raise SystemExit(f"remote no-swap stabilization is missing: {no_swap_snippet}")
if no_swap_stabilizer_block.index("docker update") > no_swap_stabilizer_block.index(
    "systemctl set-property --runtime"
):
    raise SystemExit("remote systemd no-swap persistence runs before Docker records the limit")
if no_swap_stabilizer_block.index("systemctl set-property --runtime") > no_swap_stabilizer_block.index(
    "--property=MemorySwapMax --value"
):
    raise SystemExit("remote no-swap stabilization verifies systemd before setting its property")

for lifecycle_name, lifecycle_block, required_calls in (
    ("qBittorrent restart recovery", restart_qbittorrent_block, 1),
    ("qBittorrent old-release rollback", qbittorrent_rollback_block, 1),
    ("Jellyfin old-release rollback", jellyfin_rollback_block, 1),
    ("generic rollback", rollback_function_block, 1),
    ("config-only rollout", deploy_config_function_block, 1),
):
    actual_calls = lifecycle_block.count("stabilize_remote_declared_docker_no_swap_limits")
    if actual_calls < required_calls:
        raise SystemExit(
            f"{lifecycle_name} does not stabilize recreated Docker no-swap scopes: "
            f"expected at least {required_calls}, found {actual_calls}"
        )

if "portainer" in compose.lower():
    raise SystemExit("active Compose configuration still contains Portainer")
if "portainer" in example_env.lower():
    raise SystemExit("active example deployment environment still contains Portainer")
if "chatgpt" in compose.lower():
    raise SystemExit("active Compose configuration still contains retired ChatGPT services")
if "chatgpt" in example_env.lower():
    raise SystemExit("active example deployment environment still contains retired ChatGPT settings")
if "subscription_bot" in compose.lower() or "subscription_tunnel" in compose.lower():
    raise SystemExit("active Compose configuration still contains retired Subscription services")
if "arbuzas_subscription" in example_env.lower():
    raise SystemExit("active example deployment environment still contains retired Subscription settings")
if "find '${remote_tmp_dir}/workloads/chatgpt-broker' -depth -delete" not in fast_copy_block:
    raise SystemExit("fast overlays can retain the retired ChatGPT source from their seed release")
if "find '${remote_tmp_dir}/workloads/subscription-bot' -depth -delete" not in fast_copy_block:
    raise SystemExit("fast overlays can retain the retired Subscription source from their seed release")
for retired_seed_path in (
    "'${remote_tmp_dir}/infra/example.invalid/docker/images/subscription-bot.Dockerfile'",
    "'${remote_tmp_dir}/docs/runbooks/MODULE_SUBSCRIPTION_BOT.md'",
    "'${remote_tmp_dir}/generated/cloudflared/subscription-bot.yml'",
):
    if retired_seed_path not in fast_copy_block:
        raise SystemExit(f"fast overlays can retain a retired Subscription path: {retired_seed_path}")
for runtime_identity_snippet in (
    'runtime_ids="$(remote_inline_shell',
    'runtime_uid runtime_gid <<< "${runtime_ids}"',
    'ARBUZAS_QBITTORRENT_PUID="${runtime_uid}"',
    'ARBUZAS_QBITTORRENT_PGID="${runtime_gid}"',
    'ARBUZAS_JELLYFIN_PUID="${runtime_uid}"',
    'ARBUZAS_JELLYFIN_PGID="${runtime_gid}"',
):
    if runtime_identity_snippet not in release_metadata_block:
        raise SystemExit(f"release metadata does not resolve runtime identity: {runtime_identity_snippet}")
if release_metadata_block.index('ARBUZAS_JELLYFIN_PGID="${runtime_gid}"') > release_metadata_block.index('cat >'):
    raise SystemExit("release writes release.env before resolving runtime identity")
for list_name, active_service_block in (
    ("ALL_SERVICES", all_services_block),
    ("usage service list", usage_block),
    ("native service selection", native_service_plan_source),
    ("requested service resolution", service_resolution_block),
    ("diagnostic service selection", diagnostic_services_block),
    ("target service args", target_service_args_block),
    ("all service args", all_non_dns_block),
    ("all tunnel service args", all_tunnel_service_args_block),
    ("fast overlay service cases", fast_overlay_block),
):
    if "portainer" in active_service_block.lower():
        raise SystemExit(f"active {list_name} still contains Portainer")
    if "subscription_bot" in active_service_block.lower() or "subscription_tunnel" in active_service_block.lower():
        raise SystemExit(f"active {list_name} still contains retired Subscription services")

if 'validate_remote_retired_portainer_absence "${remote_release_dir}"' not in host_baseline_block:
    raise SystemExit("full host validation no longer enforces retired Portainer absence")
if 'validate_remote_retired_chatgpt_absence "${remote_release_dir}"' not in host_baseline_block:
    raise SystemExit("full host validation no longer enforces retired ChatGPT absence")
if 'validate_remote_retired_subscription_absence "${remote_release_dir}"' not in host_baseline_block:
    raise SystemExit("full host validation no longer enforces retired Subscription absence")
for retirement_snippet in (
    "retired Portainer container and port stay absent",
    "label=com.docker.compose.service=portainer",
    "ss -ltnH 'sport = :9443'",
):
    if retirement_snippet not in retired_portainer_validation_block:
        raise SystemExit(f"retired Portainer absence validation is missing: {retirement_snippet}")

for retirement_snippet in (
    "retired ChatGPT containers and broker port stay absent",
    r"label=com.docker.compose.service=\${service_name}",
    "chatgpt_broker chatgpt_bot",
    "ss -ltnH 'sport = :9348'",
):
    if retirement_snippet not in retired_chatgpt_validation_block:
        raise SystemExit(f"retired ChatGPT absence validation is missing: {retirement_snippet}")

for retirement_snippet in (
    "retired Subscription containers, configuration, listener, and public app stay absent",
    "subscription_bot subscription_tunnel",
    "label=com.docker.compose.service=\\${service_name}",
    "'/etc/example.invalid/env/subscription-bot.env'",
    "'/srv/example.invalid/subscription-bot'",
    "ss -ltnH 'sport = :9320'",
    "example.invalid",
):
    if retirement_snippet not in retired_subscription_validation_block:
        raise SystemExit(f"retired Subscription absence validation is missing: {retirement_snippet}")

for rollback_name, old_release_rollback_block in (
    ("qBittorrent", qbittorrent_rollback_block),
    ("Jellyfin", jellyfin_rollback_block),
):
    for rollback_guard in (
        "for retired_service in portainer chatgpt_broker chatgpt_bot subscription_bot subscription_tunnel",
        r'retired_service_args+=(--scale \"\${retired_service}=0\")',
        r'up -d --remove-orphans \"\${retired_service_args[@]}\"',
    ):
        if rollback_guard not in old_release_rollback_block:
            raise SystemExit(f"{rollback_name} old-release rollback is missing retired Portainer guard: {rollback_guard}")

for recovery_name, recovery_validation_block in (
    ("qBittorrent", qbittorrent_recovery_validation_block),
    ("Jellyfin", jellyfin_recovery_validation_block),
):
    for recovery_guard in (
        "grep -Ev '^(portainer|chatgpt_broker|chatgpt_bot|subscription_bot|subscription_tunnel)$'",
        "label=com.docker.compose.service=portainer",
        "label=com.docker.compose.service=chatgpt_broker",
        "label=com.docker.compose.service=chatgpt_bot",
        "label=com.docker.compose.service=subscription_bot",
        "label=com.docker.compose.service=subscription_tunnel",
        r'test -z \"\$(docker ps -aq',
    ):
        if recovery_guard not in recovery_validation_block:
            raise SystemExit(f"{recovery_name} old-release validation is missing retired Portainer guard: {recovery_guard}")

for generic_rollback_guard in (
    "for retired_service in portainer chatgpt_broker chatgpt_bot subscription_bot subscription_tunnel",
    r"label=com.docker.compose.service=\${retired_service}",
    r'config --services | grep -Fxq \"\${retired_service}\"',
    r'rm -s -f \"\${retired_service}\"',
    r"docker rm -f \${retired_container_ids}",
):
    if generic_rollback_guard not in rollback_function_block:
        raise SystemExit(f"generic old-release rollback is missing retired service cleanup: {generic_rollback_guard}")

for media_name, media_block in (
    ("qBittorrent publish", qbittorrent_publish_block),
    ("qBittorrent rollback", qbittorrent_rollback_block),
    ("qBittorrent recovery", qbittorrent_recovery_validation_block),
    ("Jellyfin publish", jellyfin_publish_block),
    ("Jellyfin route removal", jellyfin_route_removal_block),
    ("Jellyfin rollback", jellyfin_rollback_block),
    ("Jellyfin recovery", jellyfin_recovery_validation_block),
    ("qBittorrent health", qbittorrent_health_block),
    ("Jellyfin health", jellyfin_health_block),
):
    if "9443" in media_block:
        raise SystemExit(f"{media_name} still probes retired Portainer port 9443")
for guard_name, guard_block in (
    ("qBittorrent publish", qbittorrent_publish_block),
    ("qBittorrent rollback", qbittorrent_rollback_block),
    ("qBittorrent recovery", qbittorrent_recovery_validation_block),
    ("qBittorrent health", qbittorrent_health_block),
    ("Jellyfin health", jellyfin_health_block),
):
    if ":10000" not in guard_block:
        raise SystemExit(f"{guard_name} no longer preserves the existing Tailscale :10000 guard")

for timed_phase in (
    "mirror_push",
    "prepare_ticket_permissions",
    "package_release",
    "upload_release",
    "render_tunnels",
    "prepare_compose",
    "build_images",
    "preflight_private_configuration",
    "activate_services",
    "stabilize_limits",
    "validate_release",
    "post_deploy_maintenance",
):
    if f"run_timed_phase {timed_phase}" not in deploy_block:
        raise SystemExit(f"deploy block does not time the {timed_phase} phase")
if not (
    deploy_block.index("run_timed_phase prepare_compose validate_and_prepare_remote_release_compose")
    < deploy_block.index("run_timed_phase build_images build_remote_release_images")
    < deploy_block.index("run_timed_phase preflight_private_configuration")
    < deploy_block.index("run_timed_phase activate_services activate_remote_release_services")
    < deploy_block.index("run_timed_phase stabilize_limits")
):
    raise SystemExit(
        "deploy must prepare Compose, build, and preflight before activation, then stabilize separately"
    )
for compose_preparation_snippet in (
    r'\"\${compose_args[@]}\" config >/dev/null',
    r'docker image inspect \"\${image_ref}\"',
    r'\"\${compose_args[@]}\" pull \"\${service_name}\"',
):
    if compose_preparation_snippet not in prepare_release_compose_block:
        raise SystemExit(
            f"new-release Compose preparation is missing: {compose_preparation_snippet}"
        )
if "ln -sfn" in prepare_release_compose_block:
    raise SystemExit("Compose validation/pull may not change the active release link")
# External pull selection is compared against the frozen owner by the CLI fixture.
for external_image_mapping in (
    "jellyfin=jellyfin/jellyfin:12.1@sha256:78d3ea1207d1322471fcac39a614f004f2ccf7e878f95ab2977d752f07e4dd7e",
    "meshcentral=${ARBUZAS_MESHCENTRAL_IMAGE}",
    "train_tunnel=${ARBUZAS_CLOUDFLARED_IMAGE}",
    "satiksme_tunnel=${ARBUZAS_CLOUDFLARED_IMAGE}",
    "ticket_remote_tunnel=${ARBUZAS_TICKET_CLOUDFLARED_IMAGE}",
):
    if external_image_mapping not in prepare_release_compose_block:
        raise SystemExit(
            f"external service image mapping is missing: {external_image_mapping}"
        )
# Buildable-service exclusion from pulls is proved by the same actual fixture.
if "ln -sfn" in build_release_block:
    raise SystemExit("image build may not change the active release link")
if "--build" in activate_release_block:
    raise SystemExit("service recreation must use the preceding explicit image build")
if "--pull never" not in activate_release_block:
    raise SystemExit("service recreation may still pull an image after the active link changes")
if 'previous_release_id="$(run_timed_phase resolve_current_release' in deploy_block:
    raise SystemExit("current-release timing still runs in a child shell and loses its phase record")
if 'run_timed_phase resolve_current_release resolve_remote_current_release_id previous_release_id || true' not in deploy_block:
    raise SystemExit("deploy does not preserve the current-release phase record in the parent shell")
for resolver_snippet in (
    'local output_variable="${1:-}"',
    'printf -v "${output_variable}"',
):
    if resolver_snippet not in resolve_current_release_block:
        raise SystemExit(f"current-release resolver is missing parent-shell output handling: {resolver_snippet}")

for timing_snippet in (
    'deployment_timing_prepare_clock()',
    'value="$("${DEPLOYMENT_TIMING_REPORTER}" clock-millis 2>/dev/null || true)"',
    'DEPLOYMENT_TIMING_CLOCK_ORIGIN_SECONDS="${SECONDS}"',
    'DEPLOYMENT_TIMING_CLOCK_ORIGIN_MILLIS="${value}"',
    '130|143)',
    'status="cancelled"',
    'deploy|validate|rollback|deploy-config)',
    'DEPLOYMENT_TIMING_RELEASE_ID="current"',
    'duration_millis=${phase_duration_millis} total_millis=${phase_total_duration_millis}',
):
    if timing_snippet not in deployment_timing_block:
        raise SystemExit(f"deployment timing contract is missing: {timing_snippet}")
for stale_timing_snippet in (
    'RUN_STARTED_SECONDS',
    '(SECONDS - phase_started_seconds) * 1000',
):
    if stale_timing_snippet in script:
        raise SystemExit(f"deployment timing still uses whole-second accounting: {stale_timing_snippet}")
if "DEPLOYMENT_TIMING_CLOCK_PYTHON_BIN" in deployment_timing_block or "EPOCHREALTIME" in deployment_timing_block:
    raise SystemExit("deployment clock still launches Python or uses an adjustable wall clock")
if "cargo " in deployment_timing_block:
    raise SystemExit("deployment phase measurements invoke Cargo directly")
if 'deployment_timing_prepare_clock\n  RUN_STARTED_MILLIS=' not in deployment_timing_block:
    raise SystemExit("deployment timing does not select its clock before starting the run")


for local_permission_snippet in (
    'umask 077',
    'chmod 0600 "${ARBUZAS_RELEASE_DIR}/release.env"',
):
    if local_permission_snippet not in release_metadata_block:
        raise SystemExit(f"local release.env permission hardening is missing: {local_permission_snippet}")
for remote_permission_snippet in (
    'remote_owner=\\"\\$(id -u):\\$(id -g)\\"',
    "-mindepth 2 -maxdepth 2 -type f -name release.env",
    '-exec chown \\"\\${remote_owner}\\" {} +',
    "-exec chmod 0600 {} +",
):
    if remote_permission_snippet not in release_env_hardening_block:
        raise SystemExit(f"existing remote release.env permission hardening is missing: {remote_permission_snippet}")
for upload_name, upload_block in (
    ("full", copy_release_block),
    ("fast", fast_copy_block),
):
    for upload_permission_snippet in (
        'sudo -n chown \\"\\$(id -u):\\$(id -g)\\" \'${remote_tmp_dir}/release.env\'',
        "sudo -n chmod 0600 '${remote_tmp_dir}/release.env'",
    ):
        if upload_permission_snippet not in upload_block:
            raise SystemExit(
                f"{upload_name} release upload does not give the deploy account private "
                f"release.env access before activation: {upload_permission_snippet}"
            )
if "harden_remote_release_env_permissions || return $?" not in deploy_config_function_block:
    raise SystemExit("config-only deploy does not secure existing remote release.env files")
if "run_timed_phase harden_release_env_permissions harden_remote_release_env_permissions" not in rollback_block:
    raise SystemExit("rollback does not secure existing remote release.env files")
if 'enforce_release_source_policy' not in deploy_block:
    raise SystemExit("deploy does not enforce clean source for production profiles")
for policy_snippet in (
    'source_dirty="$(compute_release_source_dirty)"',
    '"${DEPLOYMENT_VALIDATE_LOCAL_TOOL}" release-source-admission "${VALIDATION_PROFILE}" "${source_dirty}"',
    'ARBUZAS_ALLOW_DIRTY_FAST_RELEASE',
    '|| return $?',
):
    if policy_snippet not in release_source_policy_block:
        raise SystemExit(f"release source policy is missing: {policy_snippet}")
if 'run_timed_phase validate_release validate_deployed_release' not in deploy_block:
    raise SystemExit("deploy does not validate the deployed release through the profile-aware path")
if 'log "Deploy: targeted services $(csv_join_services "${REQUESTED_SERVICES[@]}") profile=${VALIDATION_PROFILE}"' not in deploy_block:
    raise SystemExit("deploy block does not announce targeted service deployments")

if 'log "Validate: targeted services $(csv_join_services "${REQUESTED_SERVICES[@]}") profile=${VALIDATION_PROFILE}"' not in validate_block:
    raise SystemExit("validate block does not announce targeted service validation")
if 'run_timed_phase validate_release validate_remote_release' not in validate_block:
    raise SystemExit("validate action does not emit phase timing")

if "if [[ \"${VALIDATION_PROFILE}\" == \"fast\" ]]; then" not in validate_release_block:
    raise SystemExit("fast profile is not routed to selected-service smoke validation")
if "validate_remote_selected_smoke_health \"${remote_release_dir}\" 0" not in validate_release_block:
    raise SystemExit("fast validation does not use selected-service smoke readiness")
if "if [[ \"${VALIDATION_PROFILE}\" == \"full\" ]]; then" not in validate_release_block:
    raise SystemExit("full profile no longer guards strict host validation")
if "validate_remote_host_baseline \"${remote_release_dir}\"" not in validate_release_block:
    raise SystemExit("full profile no longer validates the host retirement and swarm baseline")
if "validate_remote_selected_workload_health \"${remote_release_dir}\"" not in validate_release_block:
    raise SystemExit("standard profile no longer retains targeted workload readiness")

for smoke_snippet in (
    "ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS must be a positive integer",
    'validate_remote_probe "${remote_release_dir}" "batched selected-service smoke readiness"',
    "deadline=\\$((SECONDS + ${ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS}))",
    "compose ps --services --status running",
    "selected services did not pass batched smoke readiness before timeout",
    "start_ticket_smoke_probe()",
    "collect_ticket_smoke_probe_status()",
    "setsid timeout --kill-after=1s 2s bash -c",
    "trap 'cleanup_ticket_smoke_probes; exit 130' INT",
    "trap 'cleanup_ticket_smoke_probes; exit 143' TERM",
    "trap cleanup_ticket_smoke_probes EXIT",
    "Ticket smoke probe failed: %s",
    "curl -fsS http://127.0.0.1:${ARBUZAS_TICKET_REMOTE_PORT}/api/v1/livez",
    "curl -fsS http://127.0.0.1:9352/healthz",
    "https://${ARBUZAS_TICKET_REMOTE_HOSTNAME}/api/v1/health",
    r'-w \"%{http_code}\"',
    r'case \"\${public_code}\" in 200|302)',
    r'[[ \"\${public_code}\" == 401 ]]',
):
    if smoke_snippet not in fast_smoke_block:
        raise SystemExit(f"fast smoke validation is missing: {smoke_snippet}")

ticket_probe_starts = fast_smoke_block.count("start_ticket_smoke_probe '")
if ticket_probe_starts != 7:
    raise SystemExit(f"Ticket Remote fast smoke must start seven independent probes, found {ticket_probe_starts}")
if "-w '%{http_code}'" in fast_smoke_block:
    raise SystemExit("Ticket Remote public probes contain shell-breaking nested single quotes")
running_gate_index = fast_smoke_block.index("compose ps --services --status running")
first_ticket_probe_index = fast_smoke_block.index("start_ticket_smoke_probe 'ticket phone bridge local health'")
collect_ticket_probe_index = fast_smoke_block.index("collect_ticket_smoke_probe_status || return 1")
if first_ticket_probe_index <= running_gate_index:
    raise SystemExit("Ticket Remote probes must start after the running-service gate")
if collect_ticket_probe_index <= fast_smoke_block.rindex("start_ticket_smoke_probe '"):
    raise SystemExit("Ticket Remote fast smoke must collect every concurrent probe before returning")
if "ticket_smoke_probe_pids=()" not in fast_smoke_block or "kill -TERM -- \\\"-\\${probe_pid}\\\"" not in fast_smoke_block:
    raise SystemExit("Ticket Remote fast smoke does not clean up probe process groups")

if "if [[ \"${VALIDATION_PROFILE}\" == \"fast\" ]]; then" not in deploy_validation_block:
    raise SystemExit("fast deployment does not require the current release link during smoke validation")
if 'validate_remote_selected_smoke_health "${remote_release_dir}" 1' not in deploy_validation_block:
    raise SystemExit("fast deployment smoke validation does not require the new current release")
if 'if [[ "${action}" == "rollback" ]]; then' not in post_deploy_maintenance_block:
    raise SystemExit("rollback no longer skips automatic remote cleanup")
if 'if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then' not in post_deploy_maintenance_block:
    raise SystemExit("fast profile no longer defers automatic remote cleanup")
if "cleanup_remote_public_bundle_versions" not in post_deploy_maintenance_block or "run_automatic_remote_docker_gc" not in post_deploy_maintenance_block:
    raise SystemExit("full profile no longer preserves post-deploy cleanup")

# Fast Ticket restart scope is proved by all three profiles in the CLI fixture.

if "mark_remote_validation_failed" not in validate_probe_block:
    raise SystemExit("remote compose validation failures must be recorded explicitly")
if "mark_remote_validation_failed" not in validate_host_probe_block:
    raise SystemExit("remote host validation failures must be recorded explicitly")
if "mark_remote_validation_failed" not in validate_root_probe_block or "remote_root_shell" not in validate_root_probe_block:
    raise SystemExit("root-only host validation failures must be recorded explicitly")
if "local REMOTE_VALIDATION_FAILED=0" not in validate_release_block:
    raise SystemExit("validate_remote_release must reset the explicit failure flag")
if validate_release_block.count("return_remote_validation_status") < 2:
    raise SystemExit("validate_remote_release must return the explicit failure flag in both full and targeted modes")

# Actual generated activation comparisons prove tunnel/non-tunnel separation.

if "targeted_service_selected" in render_cloudflared_block:
    raise SystemExit("cloudflared configs must be rendered for every release, not only selected tunnels")
for cloudflared_config in (
    "train-bot.yml",
    "satiksme-bot.yml",
    "ticket-remote.yml",
):
    if render_cloudflared_block.count(cloudflared_config) != 1:
        raise SystemExit(f"cloudflared config should be rendered exactly once: {cloudflared_config}")

if 'run_timed_phase rollback_release rollback_remote_release' not in rollback_block:
    raise SystemExit("rollback action does not emit phase timing")
if 'if [[ "${VALIDATION_PROFILE}" == "fast" ]]; then' not in rollback_block:
    raise SystemExit("rollback does not preserve the fast selected-service smoke path")
if 'run_timed_phase validate_rollback validate_remote_selected_smoke_health' not in rollback_block:
    raise SystemExit("fast rollback does not use selected-service smoke readiness")
if 'run_timed_phase validate_rollback_link validate_remote_current_release_link' not in rollback_block:
    raise SystemExit("standard and full rollback do not verify the current release link")
if 'run_timed_phase validate_rollback_services validate_remote_release' not in rollback_block:
    raise SystemExit("standard and full rollback do not retain workload validation")
if 'run_timed_phase post_rollback_maintenance run_post_deploy_maintenance' not in rollback_block:
    raise SystemExit("rollback does not route maintenance through the validation profile")
for rollback_snippet in (
    'rollback_service_args="$(compose_target_service_args_without_tunnels)"',
    'rollback_tunnel_service_args="$(compose_target_tunnel_service_args)"',
    'target_compose_args=(docker compose --project-name example.invalid',
    r'declared_services=\$("\${target_compose_args[@]}" config --services)',
    'absent_rollback_services=()',
    'ticket_hdr_transformer) absent_rollback_services+=',
    'rollback release is missing required selected service:',
    'up -d --build --force-recreate --no-deps',
    'up -d --force-recreate --no-deps',
    "--filter 'label=com.docker.compose.project=example.invalid'",
    'label=com.docker.compose.service=',
    'up -d --remove-orphans',
):
    if rollback_snippet not in rollback_function_block:
        raise SystemExit(f"rollback function does not preserve targeted deploy scope: {rollback_snippet}")
if not (
    rollback_function_block.index(r'declared_services=\$("\${target_compose_args[@]}" config --services)')
    < rollback_function_block.index("sudo -n ln -sfn '${remote_release_dir}' '${REMOTE_CURRENT_LINK}'")
    < rollback_function_block.index('up -d --build --force-recreate --no-deps')
    < rollback_function_block.index('for absent_service in')
):
    raise SystemExit("rollback must validate the target Compose before switching, then recreate before removing a forward-added service")
targeted_rollback_block = rollback_function_block.split("if [[ '${TARGETED_MODE}' == '1' ]]; then", 1)[1].split("    else\n", 1)[0]
if '--remove-orphans' in targeted_rollback_block:
    raise SystemExit("targeted rollback must not reconcile unrelated Compose services")
for retirement_snippet in (
    'retire_ticket_hdr=1',
    "--filter 'label=com.docker.compose.service=ticket_hdr_transformer'",
    'xargs -r docker rm -f',
    'docker network inspect arbuzas_ticket_hdr',
    "--filter 'label=com.docker.compose.network=ticket_hdr'",
    "--format '{{len .Containers}}'",
    'grep -Fxq 0',
    'docker network rm arbuzas_ticket_hdr',
):
    if retirement_snippet not in activate_release_block:
        raise SystemExit(f"targeted Ticket activation does not safely retire server HDR: {retirement_snippet}")
for retirement_snippet in (
    "config --services | grep -Fxq ticket_hdr_transformer",
    "docker network inspect arbuzas_ticket_hdr",
    "--filter 'label=com.docker.compose.network=ticket_hdr'",
    "--format '{{len .Containers}}'",
    'grep -Fxq 0',
    "docker network rm arbuzas_ticket_hdr",
):
    if activate_release_block.count(retirement_snippet) < 2:
        raise SystemExit(f"full activation does not safely retire the obsolete Ticket HDR network: {retirement_snippet}")
for rollback_hdr_snippet in (
    "*' ticket_remote '*)",
    'grep -Fxq ticket_hdr_transformer',
    'rollback_services+=(ticket_hdr_transformer)',
):
    if rollback_hdr_snippet not in rollback_function_block:
        raise SystemExit(f"targeted Ticket rollback does not restore old server HDR dependency: {rollback_hdr_snippet}")
for compatibility_snippet in (
    'local ticket_hdr_declared=0',
    "local ticket_declared_services=''",
    'if ! ticket_declared_services="$(remote_root_shell',
    'Validation failed: Ticket Compose service discovery',
    'printf \'%s\\n\' "${ticket_declared_services}" | grep -Fxq ticket_hdr_transformer',
    'if (( ticket_hdr_declared == 1 )); then',
    'retired Ticket HDR transformer is absent',
    "--filter 'label=com.docker.compose.service=ticket_hdr_transformer'",
):
    if compatibility_snippet not in ticket_validation_block:
        raise SystemExit(f"standard Ticket rollback validation is not transformer-version aware: {compatibility_snippet}")
for compatibility_snippet in (
    'compose config --services',
    '== ticket_hdr_transformer',
    "grep -Fxq ticket_hdr_transformer",
    "--filter 'label=com.docker.compose.service=ticket_hdr_transformer'",
):
    if compatibility_snippet not in fast_smoke_block:
        raise SystemExit(f"fast Ticket rollback validation is not transformer-version aware: {compatibility_snippet}")

if "remote_run_docker_gc" not in cleanup_block:
    raise SystemExit("cleanup-docker action does not invoke remote_run_docker_gc")
if "CLEANUP_DOCKER_APPLY" not in cleanup_block or "remote_run_docker_gc preview" not in cleanup_block or "remote_run_docker_gc apply" not in cleanup_block:
    raise SystemExit("cleanup-docker no longer defaults to preview with explicit apply")
if "remote_run_host_cache_cleanup" in script or "/proc/sys/vm/drop_caches" in script or "apt-get clean" in script:
    raise SystemExit("broad host-cache cleanup returned to the bounded cleanup path")

automatic_cleanup_block = block_between('run_automatic_remote_docker_gc() {\n', 'upload_remote_file() {\n')
for automatic_snippet in (
    "DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS",
    "cooldown_status",
    "remote_run_docker_gc apply",
    "last-automatic-success",
):
    if automatic_snippet not in automatic_cleanup_block and automatic_snippet not in script:
        raise SystemExit(f"automatic cleanup cooldown/apply contract is missing: {automatic_snippet}")

journald_limit_block = block_between('configure_remote_journald_limit() {\n', 'stage_netdata_config_to_remote() {\n')
for journald_snippet in (
    "SystemMaxUse=${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}",
    "RuntimeMaxUse=${ARBUZAS_HOST_CLEANUP_JOURNAL_MAX_SIZE}",
    "cmp -s",
    "systemctl restart systemd-journald.service",
    "journalctl --vacuum-size=",
):
    if journald_snippet not in journald_limit_block:
        raise SystemExit(f"persistent bounded journald policy is missing: {journald_snippet}")

for ownership_snippet in (
    "install -d -o 1001 -g 1001 -m 0750 '/srv/example.invalid/ticket-remote/state'",
    "'/etc/example.invalid/env/ticket-remote.env'",
    "'/etc/example.invalid/secrets/ticket-remote/spacetime-jwt-private-key.pem'",
    "'/etc/example.invalid/secrets/ticket-remote/sidecar-write-token.secret'",
    "'1001:1001'",
    "chmod 0600",
):
    if ownership_snippet not in prepare_ticket_permissions_block:
        raise SystemExit(f"Ticket Remote non-root host preparation is missing: {ownership_snippet}")
for bridge_ownership_snippet in (
    "'/etc/example.invalid/secrets/android-adb/adbkey'",
    "'/etc/example.invalid/secrets/android-adb/adbkey.pub'",
    "'/etc/example.invalid/secrets/android-adb/adb_known_hosts.pb'",
    "'1002:1002'",
):
    if bridge_ownership_snippet not in prepare_ticket_permissions_block:
        raise SystemExit(f"Ticket phone bridge non-root host preparation is missing: {bridge_ownership_snippet}")
for tunnel_ownership_snippet in (
    "'/etc/example.invalid/cloudflared/ticket-remote.json'",
    "'${ARBUZAS_TICKET_TUNNEL_UID}:${ARBUZAS_TICKET_TUNNEL_GID}'",
):
    if tunnel_ownership_snippet not in prepare_ticket_permissions_block:
        raise SystemExit(f"Ticket tunnel non-root credential preparation is missing: {tunnel_ownership_snippet}")
for private_configuration_snippet in (
    "secure_private_file()",
    "'/etc/example.invalid/env/train-bot.env'",
    "'/etc/example.invalid/env/satiksme-bot.env'",
    "'/etc/example.invalid/secrets/satiksme-chat-analyzer/telegram-api-id.secret'",
    "'/srv/example.invalid/satiksme-bot/state/chat-analyzer.session'",
    "'/srv/example.invalid/satiksme-chat-analyzer/state/chat-analyzer.session'",
    "--selected-services",
    "-name '*.bak*'",
    "-delete",
):
    if private_configuration_snippet not in prepare_ticket_permissions_block:
        raise SystemExit(
            f"private deployment permission/history preparation is missing: {private_configuration_snippet}"
        )
for selection_snippet in (
    'if (( TARGETED_MODE == 0 || VALIDATE_TRAIN == 1 )); then',
    'if (( TARGETED_MODE == 0 || VALIDATE_SATIKSME == 1 )); then',
    'if (( ${train_selected} == 1 )); then',
    'if (( ${satiksme_selected} == 1 )); then',
    'train_bot|train_tunnel)',
    'satiksme_bot|satiksme_analyzer|satiksme_tunnel)',
):
    if selection_snippet not in prepare_ticket_permissions_block:
        raise SystemExit(f"scoped Train/Satiksme permission selection is missing: {selection_snippet}")
train_permission_scope = prepare_ticket_permissions_block.split(
    'if (( ${train_selected} == 1 )); then', 1
)[1].split('if (( ${satiksme_selected} == 1 )); then', 1)[0]
satiksme_permission_scope = prepare_ticket_permissions_block.split(
    'if (( ${satiksme_selected} == 1 )); then', 1
)[1].split("install -d -o 1001 -g 1001 -m 0750 '/srv/example.invalid/ticket-remote/state'", 1)[0]
if "/srv/example.invalid/train-bot/" not in train_permission_scope or "/srv/example.invalid/satiksme-bot/" in train_permission_scope:
    raise SystemExit("Train permission gate owns unrelated Satiksme state")
for required in (
    "/srv/example.invalid/satiksme-bot/",
    "/srv/example.invalid/satiksme-chat-analyzer/",
    "old_analyzer_session=",
    "mv -f",
):
    if required not in satiksme_permission_scope:
        raise SystemExit(f"Satiksme permission gate omits its restricted boundary: {required}")
if "/srv/example.invalid/train-bot/" in satiksme_permission_scope:
    raise SystemExit("Satiksme permission gate owns unrelated Train state")

for selection_snippet in (
    'if (( TARGETED_MODE == 0 || VALIDATE_TRAIN == 1 )); then',
    'if (( TARGETED_MODE == 0 || VALIDATE_SATIKSME == 1 )); then',
    'if (( ${train_selected} == 1 )); then',
    'if (( ${satiksme_selected} == 1 )); then',
):
    if selection_snippet not in prepare_host_block:
        raise SystemExit(f"scoped Train/Satiksme host layout selection is missing: {selection_snippet}")
train_layout_scope = prepare_host_block.split('if (( ${train_selected} == 1 )); then', 1)[1].split(
    'if (( ${satiksme_selected} == 1 )); then', 1
)[0]
satiksme_layout_scope = prepare_host_block.split('if (( ${satiksme_selected} == 1 )); then', 1)[1].split(
    "mkdir -p \\", 1
)[0]
if "/srv/example.invalid/train-bot/" not in train_layout_scope or "/srv/example.invalid/satiksme-bot/" in train_layout_scope:
    raise SystemExit("Train host layout gate creates unrelated Satiksme state")
if "/srv/example.invalid/satiksme-bot/" not in satiksme_layout_scope or "/srv/example.invalid/train-bot/" in satiksme_layout_scope:
    raise SystemExit("Satiksme host layout gate creates unrelated Train state")
if "validate_remote_private_configuration_permissions" not in host_baseline_block:
    raise SystemExit("full host validation omits private configuration permissions")
for permission_validation_snippet in (
    "private deployment configuration permissions",
    "stat -c '%u:%g:%a'",
    "Satiksme analyzer credentials remain inline",
    "retired Satiksme analyzer model-key setting remains in the host env",
    "restricted Satiksme analyzer credential is empty",
    "restricted Satiksme analyzer session is empty",
    "SATIKSME_CHAT_ANALYZER_ENABLED must remain false in the public container",
    "Satiksme analyzer session remains exposed inside public application state",
    "Satiksme analyzer private root has unsafe ownership or mode",
    "Satiksme analyzer state directory has unsafe ownership or mode",
    "unmanaged host environment history remains",
):
    if permission_validation_snippet not in private_configuration_block:
        raise SystemExit(
            f"private deployment permission validation is missing: {permission_validation_snippet}"
        )
if "^SATIKSME_CHAT_ANALYZER_ENABLED=false$" not in private_configuration_block:
    raise SystemExit("private validation does not fail closed with the public analyzer disabled")
for analyzer_session_path in (
    "'/srv/example.invalid/satiksme-bot/state/chat-analyzer.session'",
    "'/srv/example.invalid/satiksme-chat-analyzer/state/chat-analyzer.session'",
):
    if analyzer_session_path not in private_configuration_block:
        raise SystemExit(f"private validation omits analyzer session boundary: {analyzer_session_path}")
if "model-api-key.secret" in private_configuration_block:
    raise SystemExit("private validation still requires the redundant model-key secret")
if "^SATIKSME_CHAT_ANALYZER_MODEL_API_KEY(_FILE)?=" not in private_configuration_block:
    raise SystemExit("private validation still accepts the retired model-key settings")
if "validate_remote_root_probe" not in private_configuration_block:
    raise SystemExit("private configuration is no longer checked through the root-only probe")
if 'validate_remote_private_configuration_permissions "${remote_release_dir}" satiksme' not in script:
    raise SystemExit("Satiksme preflight is not limited to Satiksme private configuration")
if "if [[ '${scope}' == 'all' ]]; then" not in private_configuration_block:
    raise SystemExit("full private validation no longer includes the other service-owned files")
for upload_security_snippet in (
    "umask 077",
    "mktemp -d",
    "chmod 0700",
    "chmod 0600",
    "refusing unsafe remote upload target",
    "upload-finalize STAGING_DIR SOURCE DESTINATION LENGTH SHA256",
    'upload-receipt "${local_path}"',
    "${finalizer_q} upload-finalize",
    "trap cleanup_upload EXIT",
):
    if upload_security_snippet not in upload_remote_file_block:
        raise SystemExit(f"remote release upload hardening is missing: {upload_security_snippet}")
if '.uploading.$$' in upload_remote_file_block:
    raise SystemExit("remote release upload still uses a predictable process-id staging path")
if upload_remote_file_block.index("upload-finalize STAGING_DIR SOURCE DESTINATION LENGTH SHA256") > upload_remote_file_block.index("mkdir -p"):
    raise SystemExit("upload helper ABI must be checked before remote filesystem effects")
if upload_remote_file_block.index('upload-receipt "${local_path}"') > upload_remote_file_block.index("run_ssh"):
    raise SystemExit("complete source receipt must be calculated before SSH upload")
if "python3" in upload_remote_file_block:
    raise SystemExit("upload finalization still has a Python fallback")
if '"${native_stage_root}/native/arbuzas-deployment-validate"' not in script.split('stage_netdata_config_to_remote() {', 1)[1].split('prepare_remote_netdata_rollback() {', 1)[0]:
    raise SystemExit("standalone Netdata upload does not use its already-staged native helper")
import subprocess
repo = script_path.parents[2]
subprocess.run([sys.executable, "-B", str(repo / "tools/example.invalid/rust/tests/deployment_upload_e2e.py"),
                str(repo / "tools/example.invalid/rust/target/release/arbuzas-deployment-validate"),
                "--deploy", str(script_path)], check=True)
if "full validation refuses a dirty or unknown release snapshot" not in release_identity_block:
    raise SystemExit("full release identity validation still accepts dirty provenance")
for retry_contract_snippet in (
    'wait_until_ok_for()',
    'wait_until_ok_for 90 \\"\\$@\\"',
):
    if retry_contract_snippet not in remote_compose_shell_block:
        raise SystemExit(f"bounded Compose validation retry helper is missing: {retry_contract_snippet}")
for spacetime_retry_snippet in (
    "wait_until_ok_for 240 '${PUBLIC_VALIDATE_REMOTE_TOOL}' anonymous train",
    "wait_until_ok_for 240 '${PUBLIC_VALIDATE_REMOTE_TOOL}' anonymous satiksme",
):
    if spacetime_retry_snippet not in script:
        raise SystemExit(f"Spacetime validation retry window is missing: {spacetime_retry_snippet}")
if 'remote_root_command "' not in prepare_host_block:
    raise SystemExit("host layout preparation is not root-safe for clean non-root sudo hosts")
if "prepare_remote_ticket_runtime_permissions" not in prepare_host_block:
    raise SystemExit("full host preparation does not retain Ticket Remote runtime permissions")
if "run_timed_phase prepare_ticket_permissions prepare_remote_ticket_runtime_permissions" not in deploy_block:
    raise SystemExit("deploy does not prepare Ticket Remote permissions after mirror sync")
if "prepare_remote_ticket_runtime_permissions" not in deploy_config_function_block:
    raise SystemExit("deploy-config does not restore non-root Ticket and ADB secret ownership after mirror sync")
if not (
    deploy_config_function_block.index('run_host_mirror_push "${changed_paths_file}"')
    < deploy_config_function_block.index('host_mirror_affected_services "${changed_paths_file}"')
    < deploy_config_function_block.index('prepare_remote_ticket_runtime_permissions --selected-services "${compose_services[@]}"')
):
    raise SystemExit("deploy-config must resolve affected services before scoped secret ownership preparation")
for deploy_config_preflight_snippet in (
    'if [[ "${service_name}" == "satiksme_bot" ]]',
    'if (( satiksme_changed == 1 )) && ! preflight_remote_satiksme_private_configuration "${REMOTE_CURRENT_LINK}"; then',
):
    if deploy_config_preflight_snippet not in deploy_config_function_block:
        raise SystemExit(
            f"deploy-config Satiksme preflight is missing: {deploy_config_preflight_snippet}"
        )
if not (
    deploy_config_function_block.index('host_mirror_affected_services "${changed_paths_file}"')
    < deploy_config_function_block.index(
        'preflight_remote_satiksme_private_configuration "${REMOTE_CURRENT_LINK}"'
    )
    < deploy_config_function_block.index("docker compose --project-name example.invalid")
):
    raise SystemExit(
        "deploy-config must resolve affected services and preflight Satiksme before recreation"
    )

if "remote_run_memory_report" not in memory_report_block:
    raise SystemExit("memory-report action does not invoke remote_run_memory_report")
for forbidden in ("prepare_local_release_bundle", "copy_release_to_remote", "remote_compose_up", "run_automatic_remote_docker_gc", "remote_run_docker_gc", "remote_run_host_cache_cleanup", "validate_remote_release"):
    if forbidden in memory_report_block:
        raise SystemExit(f"memory-report block should stay read-only and isolated from deploy/cleanup flow: {forbidden}")

if "stage_memory_report_config_to_remote" not in install_memory_report_block or "install_remote_memory_report" not in install_memory_report_block or "validate_remote_memory_report" not in install_memory_report_block:
    raise SystemExit("install-memory-report block does not stage config, install the service, and validate it")
for forbidden in ("prepare_local_release_bundle", "copy_release_to_remote", "remote_compose_up", "run_automatic_remote_docker_gc", "remote_run_docker_gc", "remote_run_host_cache_cleanup", "validate_remote_release"):
    if forbidden in install_memory_report_block:
        raise SystemExit(f"install-memory-report block should stay isolated from app deploy/cleanup flow: {forbidden}")

if "validate_remote_memory_report" not in validate_memory_report_block:
    raise SystemExit("validate-memory-report block does not invoke validate_remote_memory_report")
for forbidden in ("prepare_local_release_bundle", "copy_release_to_remote", "remote_compose_up", "run_automatic_remote_docker_gc", "remote_run_docker_gc", "remote_run_host_cache_cleanup", "validate_remote_release"):
    if forbidden in validate_memory_report_block:
        raise SystemExit(f"validate-memory-report block should stay isolated from app deploy/cleanup flow: {forbidden}")

for required in (
    "stage_netdata_config_to_remote",
    "prepare_remote_netdata_rollback",
    "install_remote_netdata",
    "validate_remote_netdata",
    "cleanup_remote_netdata_rollback",
    "set -E",
    "trap - ERR",
):
    if required not in install_block:
        raise SystemExit(f"install-netdata block is missing its transactional step: {required}")
if not (
    install_block.index("stage_netdata_config_to_remote")
    < install_block.index("prepare_remote_netdata_rollback")
    < install_block.index("install_remote_netdata")
    < install_block.index("validate_remote_netdata")
    < install_block.index("cleanup_remote_netdata_rollback")
):
    raise SystemExit("install-netdata must snapshot, install, validate, and then discard rollback state in order")
for required in (
    "Existing Netdata Agent detected; keeping its installed package version",
    "arbuzas-netdata-native-dashboard.service",
    "previous_active_assets",
    "previous_was_active=1",
    "-mmin -1500",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-dashboard",
):
    if required not in install_netdata_function and required not in validate_netdata_function:
        raise SystemExit(f"Netdata dashboard refresh safety is missing: {required}")
if not install_netdata_function.rstrip().endswith('" 1\n}'):
    raise SystemExit("mutating Netdata install must use a single remote attempt")
if not (
    install_netdata_function.index("kickstart.sh")
    < install_netdata_function.index("dashboard_next=")
    < install_netdata_function.index(r'mv "\${dashboard_next}" ' + "'${NETDATA_REMOTE_DASHBOARD_DIR}'")
    < install_netdata_function.index("'${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' apply")
    < install_netdata_function.index("systemctl restart netdata")
):
    raise SystemExit("an initial Netdata install must finish before adapting and atomically serving its dashboards")
for required in (
    "dashboard-present",
    "dashboard.tar",
    "rm -rf '${NETDATA_REMOTE_DASHBOARD_DIR}'",
    "tar -C '${NETDATA_REMOTE_WEB_ROOT}' -xpf '${remote_backup_root}/dashboard.tar'",
    "native-dashboard-entrypoints.tar",
    "netdata-dashboard-package-version",
    "'${NETDATA_REMOTE_NATIVE_DASHBOARD_PATCHER}' remove",
    "native-dashboard-patcher-present",
    "native-dashboard-service-present",
    "native-dashboard-dropin-present",
):
    if required not in script:
        raise SystemExit(f"Netdata dashboard rollback contract is missing: {required}")
for forbidden in ("prepare_local_release_bundle", "copy_release_to_remote", "remote_compose_up", "run_automatic_remote_docker_gc"):
    if forbidden in install_block:
        raise SystemExit(f"install-netdata block should stay isolated from the app deploy flow: {forbidden}")

if "validate_remote_netdata" not in validate_netdata_block:
    raise SystemExit("validate-netdata block does not invoke validate_remote_netdata")
for forbidden in ("prepare_local_release_bundle", "copy_release_to_remote", "remote_compose_up", "run_automatic_remote_docker_gc"):
    if forbidden in validate_netdata_block:
        raise SystemExit(f"validate-netdata block should stay isolated from the app deploy flow: {forbidden}")

for required in (
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-api",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-native",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-dashboard",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-charts",
    "'${DEPLOYMENT_VALIDATE_REMOTE_TOOL}' netdata-route -",
    "--format '{{.Names}}' | sort | tr",
    "unexpected_netdata_listeners",
    "the native Netdata dashboard is responsive and package-update resilient",
    "dpkg --verify netdata-dashboard",
    "width=device-width",
):
    if required not in validate_netdata_function:
        raise SystemExit(f"Netdata validation is missing current-host coverage: {required}")
for stale in ("'fan': has", "'temperature': has", "thinkpad' in descriptor"):
    if stale in validate_netdata_function:
        raise SystemExit(f"Netdata validation still requires inapplicable ThinkPad hardware: {stale}")
if "result.get('AllowFunnel', {}).pop(port, None)" in script:
    raise SystemExit("Netdata route comparison must not hide Tailscale Funnel changes")

if "stage_thinkpad_fan_config_to_remote" not in install_thinkpad_fan_block or "install_remote_thinkpad_fan" not in install_thinkpad_fan_block or "validate_remote_thinkpad_fan" not in install_thinkpad_fan_block:
    raise SystemExit("install-thinkpad-fan block does not stage config, install the controller, and validate it")
for forbidden in ("prepare_local_release_bundle", "copy_release_to_remote", "remote_compose_up", "run_automatic_remote_docker_gc"):
    if forbidden in install_thinkpad_fan_block:
        raise SystemExit(f"install-thinkpad-fan block should stay isolated from the app deploy flow: {forbidden}")

if "validate_remote_thinkpad_fan" not in validate_thinkpad_fan_block:
    raise SystemExit("validate-thinkpad-fan block does not invoke validate_remote_thinkpad_fan")
for forbidden in ("prepare_local_release_bundle", "copy_release_to_remote", "remote_compose_up", "run_automatic_remote_docker_gc"):
    if forbidden in validate_thinkpad_fan_block:
        raise SystemExit(f"validate-thinkpad-fan block should stay isolated from the app deploy flow: {forbidden}")

PY
then
  echo "FAIL: example.invalid deploy script no longer matches the example.invalid maintenance contract" >&2
  exit 1
fi

# A Tiny-only rollout has no main Compose targets. Exercise the actual snapshot
# caller with Bash nounset; it must return before any compiler/host operation.
python3 - "${SCRIPT_PATH}" <<'PY'
import pathlib, subprocess, sys
source = pathlib.Path(sys.argv[1]).read_text()
start = source.index('prepare_remote_release_rollback() {')
end = source.index('\nvalidate_and_prepare_remote_release_compose() {', start)
script = '''set -euo pipefail
previous_release_id=retained TARGETED_MODE=1
COMPOSE_TARGET_SERVICES=()
targeted_service_selected() { return 1; }
require_cmd() { echo 'unexpected compiler/host effect' >&2; return 90; }
''' + source[start:end] + '\nprepare_remote_release_rollback\n'
subprocess.run(['/bin/bash', '-c', script], check=True)
# Bash 3 must emit the literal remote build helper without interpreting its
# heredoc locally. No SSH, build, cache or publication occurs in this check.
start = source.index('prepare_remote_tiny_vless_native_at_source() {')
end = source.index('\nrun_remote_tiny_vless_manager_at_source() {', start)
script = '''set -euo pipefail
shell_quote() { printf '%q' "$1"; }
remote_shell() { printf '%s' "$1"; }
''' + source[start:end] + '\nprepare_remote_tiny_vless_native_at_source /owned/source\n'
result = subprocess.run(['/bin/bash', '-c', script], check=True, capture_output=True, text=True)
assert 'mode=0755' in result.stdout and 'mode=0644' in result.stdout
assert 'cargo build --locked --release' in result.stdout and result.stderr == ''
PY

echo "PASS: example.invalid deploy script exposes and wires the example.invalid maintenance contract"
