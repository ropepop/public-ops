#!/usr/bin/env bash
set -euo pipefail

PIXEL_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_ROOT="${PIXEL_ROOT}/android"
WORKSPACE_ROOT="${PIXEL_ROOT}"
# shellcheck source=../../../tools/transport.sh
source "${WORKSPACE_ROOT}/tools/transport.sh"

usage() {
  cat <<'USAGE'
Usage: runtime_asset_freshness.sh [options]

Options:
  --device SERIAL      adb serial (optional if only one device connected)
  --transport MODE     transport to use (adb|ssh|auto)
  --ssh-host IP        Tailscale or SSH host/IP
  --ssh-port PORT      SSH port (default: 2222)
  --scope NAME         asset scope to verify (dns|remote|rooted|ssh|vpn|ticket_screen|train_bot|satiksme_bot|site_notifier|subscription_bot|readiness)
  --apk PATH           read the active asset allowlist from this APK instead of the checkout
  --print-specs        print the local/remote asset mapping for the scope and exit
  --timings-file FILE  append JSONL phase timings to FILE
  -h, --help           show help
USAGE
}

ADB_SERIAL=""
SCOPE="readiness"
PRINT_SPECS=0
SELECTED_APK=""
SELECTED_SPEC_FILE=""
SELECTED_EXTRACT_DIR=""
DEFAULT_SPEC_FILE=""
TIMINGS_FILE="${PIXEL_PHASE_TIMINGS_FILE:-}"
TIMING_TOTAL_START_MS=""
TIMING_PHASE_START_MS=""

timing_now_ms() {
  python3 -c 'import time; print(time.monotonic_ns() // 1_000_000)'
}

timing_start() {
  [[ -n "${TIMINGS_FILE}" ]] || return 0
  mkdir -p "$(dirname "${TIMINGS_FILE}")"
  TIMING_TOTAL_START_MS="$(timing_now_ms)"
  TIMING_PHASE_START_MS="${TIMING_TOTAL_START_MS}"
}

timing_mark() {
  local phase="$1"
  local now_ms=""
  [[ -n "${TIMINGS_FILE}" ]] || return 0
  now_ms="$(timing_now_ms)"
  printf '{"script":"runtime_asset_freshness","phase":"%s","durationMs":%d}\n' \
    "${phase}" "$((now_ms - TIMING_PHASE_START_MS))" >> "${TIMINGS_FILE}"
  TIMING_PHASE_START_MS="${now_ms}"
}

timing_finish() {
  local now_ms=""
  [[ -n "${TIMINGS_FILE}" ]] || return 0
  now_ms="$(timing_now_ms)"
  printf '{"script":"runtime_asset_freshness","phase":"total","durationMs":%d}\n' \
    "$((now_ms - TIMING_TOTAL_START_MS))" >> "${TIMINGS_FILE}"
}

while (( $# > 0 )); do
  if pixel_transport_parse_arg "$1" "${2:-}"; then
    shift "${PIXEL_TRANSPORT_PARSE_CONSUMED}"
    continue
  fi

  case "$1" in
    --scope)
      shift
      SCOPE="${1:-}"
      ;;
    --print-specs)
      PRINT_SPECS=1
      ;;
    --apk)
      shift
      SELECTED_APK="${1:-}"
      ;;
    --timings-file)
      shift
      TIMINGS_FILE="${1:-}"
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

case "${SCOPE}" in
  dns|remote|rooted|ssh|vpn|ticket_screen|train_bot|satiksme_bot|site_notifier|subscription_bot|readiness) ;;
  *)
    echo "Unsupported --scope: ${SCOPE}" >&2
    exit 2
    ;;
esac

append_template_group_specs() {
  local local_root="$1"
  local remote_root="$2"
  local label_prefix="$3"
  local local_path rel

  [[ -d "${local_root}" ]] || return 0

  local listing_file="" find_status=0
  listing_file="$(mktemp)" || return $?
  find "${local_root}" -type f \
    ! -path '*/__pycache__/*' \
    ! -name '*.pyc' \
    ! -name '.DS_Store' \
    | sort > "${listing_file}" || find_status=$?
  if (( find_status != 0 )); then
    rm -f "${listing_file}"
    return "${find_status}"
  fi
  while IFS= read -r local_path; do
    [[ -n "${local_path}" ]] || continue
    rel="${local_path#${local_root}/}"
    printf '%s|%s|%s\n' "${label_prefix}:${rel}" "${local_path}" "${remote_root}/${rel}"
  done < "${listing_file}"
  rm -f "${listing_file}"
}

append_entrypoint_specs() {
  local name
  for name in "$@"; do
    printf 'entrypoint:%s|%s|%s\n' \
      "${name}" \
      "${APP_ROOT}/app/src/main/assets/runtime/entrypoints/${name}" \
      "/data/local/pixel-stack/bin/${name}"
  done
}

append_native_runtime_spec() {
  printf 'pixel-runtime-cleanup|%s|%s\n' \
    "${APP_ROOT}/app/build/generated/pixelRuntimeCleanupAsset/pixel-runtime-cleanup" \
    "/data/local/pixel-stack/bin/pixel-runtime-cleanup"
}

emit_specs() {
  case "${SCOPE}" in
    dns|remote|rooted)
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/rooted" \
        "/data/local/pixel-stack/templates/rooted" \
        "rooted" || return $?
      append_entrypoint_specs "pixel-dns-start.sh" "pixel-dns-stop.sh"
      ;;
    ssh)
      append_native_runtime_spec
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/ssh" \
        "/data/local/pixel-stack/templates/ssh" \
        "ssh" || return $?
      append_entrypoint_specs "pixel-ssh-start.sh" "pixel-ssh-stop.sh" "pixel-management-health.sh"
      ;;
    vpn)
      append_native_runtime_spec
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/vpn" \
        "/data/local/pixel-stack/templates/vpn" \
        "vpn" || return $?
      append_entrypoint_specs "pixel-vpn-start.sh" "pixel-vpn-stop.sh" "pixel-vpn-health.sh" "pixel-management-health.sh"
      ;;
    ticket_screen)
      append_native_runtime_spec
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/ticket" \
        "/data/local/pixel-stack/templates/ticket" \
        "ticket" || return $?
      append_entrypoint_specs "pixel-ticket-start.sh" "pixel-ticket-stop.sh" "pixel-ticket-health.sh" "pixel-ticket-lifecycle-lock.sh"
      printf 'ticket-root-keyboard|%s|%s\n' \
        "${APP_ROOT}/app/build/generated/ticketRootKeyboardAssets/ticket-root-keyboard" \
        "/data/local/pixel-stack/bin/pixel-ticket-root-keyboard"
      ;;
    train_bot)
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/train" \
        "/data/local/pixel-stack/templates/train" \
        "train" || return $?
      append_entrypoint_specs "pixel-train-start.sh" "pixel-train-stop.sh"
      ;;
    satiksme_bot)
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/satiksme" \
        "/data/local/pixel-stack/templates/satiksme" \
        "satiksme" || return $?
      append_entrypoint_specs "pixel-satiksme-start.sh" "pixel-satiksme-stop.sh" "pixel-satiksme-health.sh"
      ;;
    site_notifier)
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/notifier" \
        "/data/local/pixel-stack/templates/notifier" \
        "notifier" || return $?
      append_entrypoint_specs "pixel-notifier-start.sh" "pixel-notifier-stop.sh"
      ;;
    subscription_bot)
      append_template_group_specs \
        "${APP_ROOT}/app/src/main/assets/runtime/templates/subscription" \
        "/data/local/pixel-stack/templates/subscription" \
        "subscription" || return $?
      append_entrypoint_specs "pixel-subscription-start.sh" "pixel-subscription-stop.sh" "pixel-subscription-health.sh"
      ;;
    readiness)
      SCOPE="ssh" emit_specs || return $?
      SCOPE="vpn" emit_specs || return $?
      SCOPE="ticket_screen" emit_specs || return $?
      append_entrypoint_specs "pixel-runtime-cleanup.sh"
      SCOPE="readiness"
      ;;
  esac
}

selected_apk_specs() {
  python3 - "$1" "${SELECTED_APK}" "$2" <<'PY'
import sys
import zipfile
from pathlib import Path

mode, apk_path, dest = sys.argv[1:]
required = [
    ("assets/runtime/entrypoints/pixel-management-health.sh", "/data/local/pixel-stack/bin/pixel-management-health.sh", "entrypoint:pixel-management-health.sh"),
    ("assets/runtime/entrypoints/pixel-runtime-cleanup.sh", "/data/local/pixel-stack/bin/pixel-runtime-cleanup.sh", "entrypoint:pixel-runtime-cleanup.sh"),
    ("assets/runtime/entrypoints/pixel-ssh-start.sh", "/data/local/pixel-stack/bin/pixel-ssh-start.sh", "entrypoint:pixel-ssh-start.sh"),
    ("assets/runtime/entrypoints/pixel-ssh-stop.sh", "/data/local/pixel-stack/bin/pixel-ssh-stop.sh", "entrypoint:pixel-ssh-stop.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-health.sh", "/data/local/pixel-stack/bin/pixel-ticket-health.sh", "entrypoint:pixel-ticket-health.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-lifecycle-lock.sh", "/data/local/pixel-stack/bin/pixel-ticket-lifecycle-lock.sh", "entrypoint:pixel-ticket-lifecycle-lock.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-start.sh", "/data/local/pixel-stack/bin/pixel-ticket-start.sh", "entrypoint:pixel-ticket-start.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-stop.sh", "/data/local/pixel-stack/bin/pixel-ticket-stop.sh", "entrypoint:pixel-ticket-stop.sh"),
    ("assets/runtime/entrypoints/pixel-vpn-health.sh", "/data/local/pixel-stack/bin/pixel-vpn-health.sh", "entrypoint:pixel-vpn-health.sh"),
    ("assets/runtime/entrypoints/pixel-vpn-start.sh", "/data/local/pixel-stack/bin/pixel-vpn-start.sh", "entrypoint:pixel-vpn-start.sh"),
    ("assets/runtime/entrypoints/pixel-vpn-stop.sh", "/data/local/pixel-stack/bin/pixel-vpn-stop.sh", "entrypoint:pixel-vpn-stop.sh"),
    ("assets/runtime/templates/ssh/pixel-ssh-launch.sh", "/data/local/pixel-stack/templates/ssh/pixel-ssh-launch.sh", "ssh:pixel-ssh-launch.sh"),
    ("assets/runtime/templates/ssh/pixel-ssh-service-loop.sh", "/data/local/pixel-stack/templates/ssh/pixel-ssh-service-loop.sh", "ssh:pixel-ssh-service-loop.sh"),
    ("assets/runtime/templates/vpn/pixel-vpn-launch.sh", "/data/local/pixel-stack/templates/vpn/pixel-vpn-launch.sh", "vpn:pixel-vpn-launch.sh"),
    ("assets/runtime/templates/vpn/pixel-vpn-service-loop.sh", "/data/local/pixel-stack/templates/vpn/pixel-vpn-service-loop.sh", "vpn:pixel-vpn-service-loop.sh"),
    ("assets/pixel-runtime-cleanup", "/data/local/pixel-stack/bin/pixel-runtime-cleanup", "pixel-runtime-cleanup"),
    ("assets/ticket-root-keyboard", "/data/local/pixel-stack/bin/pixel-ticket-root-keyboard", "ticket-root-keyboard"),
]
try:
    archive = zipfile.ZipFile(apk_path)
except zipfile.BadZipFile:
    raise SystemExit("Selected APK is not a readable zip")
names = archive.namelist()
for name in names:
    if name.startswith("/") or ".." in name.split("/"):
        raise SystemExit("Selected APK contains a traversal entry")
rows = []
for member, remote, label in required:
    if names.count(member) != 1:
        raise SystemExit("Selected APK is missing or duplicates " + member)
    rows.append((label, member, remote))
prefix = "assets/runtime/templates/ticket/"
for name in names:
    if not name.startswith(prefix) or name.endswith("/"):
        continue
    if names.count(name) != 1:
        raise SystemExit("Selected APK duplicates " + name)
    if any(char in name for char in ("|", "\r", "\n")):
        raise SystemExit("Selected APK member name is not serializable")
    rel = name[len(prefix):]
    rows.append(("ticket:" + rel, name, "/data/local/pixel-stack/templates/ticket/" + rel))
if not rows:
    raise SystemExit("Selected APK produced no runtime assets")
out = Path(dest) if mode == "extract" else None
for index, (label, member, remote) in enumerate(rows):
    payload = archive.read(member)
    local = member
    if out is not None:
        target = out / str(index)
        target.write_bytes(payload)
        target.chmod(0o600)
        local = str(target)
    print(f"{label}|{local}|{remote}")
PY
}

if [[ -n "${SELECTED_APK}" ]]; then
  if [[ -L "${SELECTED_APK}" || ! -f "${SELECTED_APK}" ]]; then
    echo "Selected APK must be a regular file: ${SELECTED_APK}" >&2
    exit 2
  fi
fi

if (( PRINT_SPECS == 1 )); then
  if [[ -n "${SELECTED_APK}" ]]; then
    selected_apk_specs print - || exit $?
    exit 0
  fi
  emit_specs || exit $?
  exit 0
fi

if [[ -n "${SELECTED_APK}" ]]; then
  trap 'rm -rf "${SELECTED_EXTRACT_DIR}"; rm -f "${SELECTED_SPEC_FILE}"' EXIT
  SELECTED_SPEC_FILE="$(mktemp)"
  SELECTED_EXTRACT_DIR="$(mktemp -d)"
  if ! selected_apk_specs extract "${SELECTED_EXTRACT_DIR}" > "${SELECTED_SPEC_FILE}"; then
    echo "Selected APK runtime assets are unusable" >&2
    exit 1
  fi
  if [[ ! -s "${SELECTED_SPEC_FILE}" ]]; then
    echo "Selected APK runtime assets are unusable" >&2
    exit 1
  fi
fi

timing_start
pixel_transport_require_device >/dev/null
pixel_transport_require_root
timing_mark "resolve_transport"

labels=()
local_paths=()
remote_paths=()
if [[ -n "${SELECTED_APK}" ]]; then
  while IFS='|' read -r label local_path remote_path; do
    [[ -n "${label}" ]] || continue
    labels+=("${label}")
    local_paths+=("${local_path}")
    remote_paths+=("${remote_path}")
  done < "${SELECTED_SPEC_FILE}"
else
  trap 'rm -f "${DEFAULT_SPEC_FILE}"' EXIT
  DEFAULT_SPEC_FILE="$(mktemp)"
  spec_status=0
  emit_specs > "${DEFAULT_SPEC_FILE}" || spec_status=$?
  if (( spec_status != 0 )); then
    echo "Runtime asset enumeration failed" >&2
    exit "${spec_status}"
  fi
  if [[ ! -s "${DEFAULT_SPEC_FILE}" ]]; then
    echo "Runtime asset enumeration produced no rows" >&2
    exit 1
  fi
  while IFS='|' read -r label local_path remote_path extra; do
    [[ -z "${label}" && -z "${local_path}" && -z "${remote_path}" && -z "${extra}" ]] && continue
    if [[ -n "${extra}" || -z "${label}" || -z "${local_path}" || -z "${remote_path}" ]]; then
      echo "Runtime asset enumeration produced an incomplete row" >&2
      exit 1
    fi
    labels+=("${label}")
    local_paths+=("${local_path}")
    remote_paths+=("${remote_path}")
  done < "${DEFAULT_SPEC_FILE}"
fi

checked="${#labels[@]}"
if (( checked == 0 )); then
  echo "Runtime asset enumeration produced no rows" >&2
  exit 1
fi
mismatches=0
local_hashes=()
remote_hashes=()
local_hash_file=""
remote_hash_file=""
trap 'rm -f "${local_hash_file}" "${remote_hash_file}"; [[ -z "${SELECTED_EXTRACT_DIR}" ]] || rm -rf "${SELECTED_EXTRACT_DIR}"; [[ -z "${SELECTED_SPEC_FILE}" ]] || rm -f "${SELECTED_SPEC_FILE}"; [[ -z "${DEFAULT_SPEC_FILE:-}" ]] || rm -f "${DEFAULT_SPEC_FILE}"' EXIT
local_hash_file="$(mktemp)" || exit $?
remote_hash_file="$(mktemp)" || exit $?

python3 - "${local_paths[@]}" > "${local_hash_file}" <<'PY'
import hashlib
import sys
from pathlib import Path

for raw_path in sys.argv[1:]:
    path = Path(raw_path)
    if not path.is_file():
        print("MISSING")
        continue
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    print(digest.hexdigest())
PY
while IFS= read -r local_hash; do
  local_hashes+=("${local_hash}")
done < "${local_hash_file}"
timing_mark "local_hashes"

if (( checked > 0 )); then
  hash_status=0
  pixel_transport_remote_sha256_files "${remote_paths[@]}" > "${remote_hash_file}" || hash_status=$?
  if (( hash_status != 0 )); then
    echo "Failed to read remote runtime asset hashes" >&2
    exit "${hash_status}"
  fi
fi
while IFS= read -r remote_hash; do
  remote_hashes+=("${remote_hash}")
done < "${remote_hash_file}"
timing_mark "remote_hashes"

if (( ${#local_hashes[@]} != checked || ${#remote_hashes[@]} != checked )); then
  echo "Runtime asset hash batch returned an incomplete result" >&2
  exit 1
fi

for ((index = 0; index < checked; index++)); do
  label="${labels[index]}"
  local_hash="${local_hashes[index]}"
  remote_hash="${remote_hashes[index]}"
  remote_path="${remote_paths[index]}"

  if [[ "${local_hash}" == "MISSING" ]]; then
    mismatches=$((mismatches + 1))
    printf 'MISMATCH %s local=missing remote=unknown path=%s\n' "${label}" "${remote_path}"
    continue
  fi

  if [[ -z "${remote_hash}" || "${remote_hash}" == "UNKNOWN" || "${remote_hash}" == "MISSING" || "${remote_hash}" != "${local_hash}" ]]; then
    mismatches=$((mismatches + 1))
    printf 'MISMATCH %s local=%s remote=%s path=%s\n' "${label}" "${local_hash}" "${remote_hash:-UNKNOWN}" "${remote_path}"
  fi
done
timing_mark "compare"

if (( mismatches > 0 )); then
  printf 'STALE scope=%s checked=%d mismatches=%d transport=%s\n' "${SCOPE}" "${checked}" "${mismatches}" "$(pixel_transport_selected)"
  timing_finish
  exit 3
fi

printf 'FRESH scope=%s checked=%d transport=%s\n' "${SCOPE}" "${checked}" "$(pixel_transport_selected)"
timing_finish
