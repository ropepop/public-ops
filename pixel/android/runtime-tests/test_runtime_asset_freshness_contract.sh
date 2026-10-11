#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
HELPER_SCRIPT="${REPO_ROOT}/tools/runtime_asset_freshness.sh"

if [[ ! -f "${HELPER_SCRIPT}" ]]; then
  echo "FAIL: missing runtime asset freshness helper ${HELPER_SCRIPT}" >&2
  exit 1
fi

if ! rg -Fq '[[ -d "${local_root}" ]] || return 0' "${HELPER_SCRIPT}"; then
  echo "FAIL: runtime freshness should quietly ignore retired template groups" >&2
  exit 1
fi

apk_root="$(mktemp -d "${TMPDIR:-/tmp}/pixel-selected-apk-fixture.XXXXXX")"
trap 'rm -rf "${apk_root}"' EXIT
# Sourcing the transport creates these paths; keep them inside the owned root.
export PIXEL_TRANSPORT_FORWARD_DIR="${apk_root}/transport/forward" PIXEL_TRANSPORT_CONTROL_DIR="${apk_root}/transport/control" \
  PIXEL_SSH_KNOWN_HOSTS_FILE="${apk_root}/transport/known_hosts" PIXEL_SSH_IDENTITY_FILE="${apk_root}/transport/identity"

specs="$("${HELPER_SCRIPT}" --scope readiness --print-specs)"

if [[ -z "${specs}" ]]; then
  echo "FAIL: runtime asset freshness helper returned no readiness specs" >&2
  exit 1
fi

if ! printf '%s\n' "${specs}" | rg -Fq '/data/local/pixel-stack/templates/ssh/pixel-ssh-service-loop.sh'; then
  echo "FAIL: readiness scope is missing SSH runtime asset checks" >&2
  exit 1
fi

if ! printf '%s\n' "${specs}" | rg -Fq '/data/local/pixel-stack/templates/vpn/pixel-vpn-service-loop.sh'; then
  echo "FAIL: readiness scope is missing VPN runtime asset checks" >&2
  exit 1
fi

if printf '%s\n' "${specs}" | rg -Fq 'ticket-web-tunnel-service-loop'; then
  echo "FAIL: retired Pixel-owned Ticket tunnel is still in runtime asset checks" >&2
  exit 1
fi

if ! printf '%s\n' "${specs}" | rg -Fq '/data/local/pixel-stack/bin/pixel-ticket-root-keyboard'; then
  echo "FAIL: readiness scope is missing the Ticket native root keyboard" >&2
  exit 1
fi

if ! printf '%s\n' "${specs}" | rg -Fq '/data/local/pixel-stack/bin/pixel-runtime-cleanup.sh'; then
  echo "FAIL: readiness scope is missing runtime cleanup" >&2
  exit 1
fi

ssh_specs="$("${HELPER_SCRIPT}" --scope ssh --print-specs)"
if ! printf '%s\n' "${ssh_specs}" | rg -Fq '/data/local/pixel-stack/templates/ssh/pixel-ssh-service-loop.sh'; then
  echo "FAIL: ssh scope is missing ssh template checks" >&2
  exit 1
fi
if ! printf '%s\n' "${ssh_specs}" | rg -Fq '/data/local/pixel-stack/bin/pixel-management-health.sh'; then
  echo "FAIL: ssh scope is missing management health entrypoint checks" >&2
  exit 1
fi
for scope in ssh vpn ticket_screen; do
  native_specs="$("${HELPER_SCRIPT}" --scope "${scope}" --print-specs)"
  if ! printf '%s\n' "${native_specs}" | rg -Fq '/data/local/pixel-stack/bin/pixel-runtime-cleanup'; then
    echo "FAIL: ${scope} is missing its packaged native entrypoint owner" >&2
    exit 1
  fi
done

ticket_specs="$("${HELPER_SCRIPT}" --scope ticket_screen --print-specs)"
if ! printf '%s\n' "${ticket_specs}" | rg -Fq '/data/local/pixel-stack/bin/pixel-ticket-root-keyboard'; then
  echo "FAIL: ticket_screen scope is missing the native root keyboard helper" >&2
  exit 1
fi
if ! printf '%s\n' "${ticket_specs}" | rg -Fq '/data/local/pixel-stack/bin/pixel-ticket-health.sh'; then
  echo "FAIL: ticket_screen scope is missing ticket health entrypoint checks" >&2
  exit 1
fi
if ! printf '%s\n' "${ticket_specs}" | rg -Fq '/data/local/pixel-stack/bin/pixel-ticket-lifecycle-lock.sh'; then
  echo "FAIL: ticket_screen scope is missing lifecycle lock helper checks" >&2
  exit 1
fi

if printf '%s\n' "${specs}" | rg -Fq '__pycache__'; then
  echo "FAIL: runtime asset freshness helper should ignore __pycache__ artifacts" >&2
  exit 1
fi

if printf '%s\n' "${specs}" | rg -Fq '.pyc'; then
  echo "FAIL: runtime asset freshness helper should ignore Python bytecode artifacts" >&2
  exit 1
fi

echo "PASS: runtime asset freshness helper covers active SSH, VPN, Ticket, and cleanup assets"

mkdir -p "${apk_root}/bin"
apk_path="${apk_root}/sample apk.apk"
hash_file="${apk_root}/hashes.tsv"
python3 - "${apk_path}" "${hash_file}" <<'PY'
import hashlib, pathlib, sys, zipfile
apk, hashes = sys.argv[1:]
required = [
    "assets/runtime/entrypoints/pixel-management-health.sh",
    "assets/runtime/entrypoints/pixel-runtime-cleanup.sh",
    "assets/runtime/entrypoints/pixel-ssh-start.sh",
    "assets/runtime/entrypoints/pixel-ssh-stop.sh",
    "assets/runtime/entrypoints/pixel-ticket-health.sh",
    "assets/runtime/entrypoints/pixel-ticket-lifecycle-lock.sh",
    "assets/runtime/entrypoints/pixel-ticket-start.sh",
    "assets/runtime/entrypoints/pixel-ticket-stop.sh",
    "assets/runtime/entrypoints/pixel-vpn-health.sh",
    "assets/runtime/entrypoints/pixel-vpn-start.sh",
    "assets/runtime/entrypoints/pixel-vpn-stop.sh",
    "assets/runtime/templates/ssh/pixel-ssh-launch.sh",
    "assets/runtime/templates/ssh/pixel-ssh-service-loop.sh",
    "assets/runtime/templates/vpn/pixel-vpn-launch.sh",
    "assets/runtime/templates/vpn/pixel-vpn-service-loop.sh",
    "assets/pixel-runtime-cleanup",
    "assets/ticket-root-keyboard",
    "assets/runtime/templates/ticket/pixel-ticket-launch.sh",
]
dest = {
    "assets/pixel-runtime-cleanup": "/data/local/pixel-stack/bin/pixel-runtime-cleanup",
    "assets/ticket-root-keyboard": "/data/local/pixel-stack/bin/pixel-ticket-root-keyboard",
}
rows = []
with zipfile.ZipFile(apk, "w") as archive:
    for index, member in enumerate(required):
        payload = f"owned-bytes-{index}\n".encode()
        archive.writestr(member, payload)
        remote = dest.get(member)
        if remote is None and member.startswith("assets/runtime/entrypoints/"):
            remote = "/data/local/pixel-stack/bin/" + member.rsplit("/", 1)[1]
        elif remote is None and "/templates/ssh/" in member:
            remote = "/data/local/pixel-stack/templates/ssh/" + member.rsplit("/", 1)[1]
        elif remote is None and "/templates/vpn/" in member:
            remote = "/data/local/pixel-stack/templates/vpn/" + member.rsplit("/", 1)[1]
        elif remote is None:
            remote = "/data/local/pixel-stack/templates/ticket/" + member.rsplit("/", 1)[1]
        rows.append(remote + "\t" + hashlib.sha256(payload).hexdigest())
pathlib.Path(hashes).write_text("\n".join(rows) + "\n", encoding="utf-8")
PY

apk_specs="$("${HELPER_SCRIPT}" --print-specs --apk "${apk_path}")"
for remote in \
  /data/local/pixel-stack/bin/pixel-ticket-start.sh \
  /data/local/pixel-stack/bin/pixel-runtime-cleanup \
  /data/local/pixel-stack/bin/pixel-ticket-root-keyboard \
  /data/local/pixel-stack/templates/ssh/pixel-ssh-service-loop.sh \
  /data/local/pixel-stack/templates/vpn/pixel-vpn-launch.sh \
  /data/local/pixel-stack/templates/ticket/pixel-ticket-launch.sh; do
  if ! printf '%s\n' "${apk_specs}" | rg -Fq "${remote}"; then
    echo "FAIL: selected APK specs missing ${remote}" >&2
    exit 1
  fi
done
if [[ "$(printf '%s\n' "${apk_specs}" | wc -l | tr -d ' ')" != 18 ]]; then
  echo "FAIL: selected APK specs should list 17 required members plus the optional ticket template" >&2
  printf '%s\n' "${apk_specs}" >&2
  exit 1
fi

expect_apk_rejected() {
  local label="$1"
  shift
  local log="${apk_root}/${label}.log"
  local rc=0
  "${HELPER_SCRIPT}" --print-specs "$@" >"${log}" 2>&1 || rc=$?
  if (( rc == 0 )) || rg -q 'FRESH ' "${log}"; then
    echo "FAIL: ${label} produced a freshness success" >&2
    cat "${log}" >&2
    exit 1
  fi
}
expect_apk_rejected missing-apk --apk "${apk_root}/missing.apk"
ln -s "${apk_path}" "${apk_root}/link.apk"
expect_apk_rejected symlink-apk --apk "${apk_root}/link.apk"
python3 - "${apk_root}/missing-member.apk" "${apk_path}" <<'PY'
import sys, zipfile
src, dst = sys.argv[2], sys.argv[1]
with zipfile.ZipFile(src) as incoming, zipfile.ZipFile(dst, "w") as outgoing:
    for info in incoming.infolist():
        if info.filename == "assets/ticket-root-keyboard":
            continue
        outgoing.writestr(info, incoming.read(info))
PY
expect_apk_rejected missing-member --apk "${apk_root}/missing-member.apk"
python3 - "${apk_root}/duplicate.apk" "${apk_path}" <<'PY'
import sys, warnings, zipfile
src, dst = sys.argv[2], sys.argv[1]
warnings.filterwarnings("ignore", message="Duplicate name")
with zipfile.ZipFile(src) as incoming, zipfile.ZipFile(dst, "w") as outgoing:
    for info in incoming.infolist():
        outgoing.writestr(info, incoming.read(info))
    outgoing.writestr("assets/ticket-root-keyboard", b"second\n")
PY
expect_apk_rejected duplicate-member --apk "${apk_root}/duplicate.apk"
python3 - "${apk_root}/traversal.apk" "${apk_path}" <<'PY'
import sys, zipfile
src, dst = sys.argv[2], sys.argv[1]
with zipfile.ZipFile(src) as incoming, zipfile.ZipFile(dst, "w") as outgoing:
    for info in incoming.infolist():
        outgoing.writestr(info, incoming.read(info))
    outgoing.writestr("assets/runtime/templates/ticket/../escape.sh", b"nope\n")
PY
expect_apk_rejected traversal --apk "${apk_root}/traversal.apk"
printf 'not a zip\n' > "${apk_root}/malformed.apk"
expect_apk_rejected malformed --apk "${apk_root}/malformed.apk"

cat > "${apk_root}/bin/adb" <<'EOF_ADB'
#!/usr/bin/env bash
set -euo pipefail
if [[ "${1:-}" == "-s" ]]; then
  shift 2
fi
cmd="${1:-}"
shift || true
case "${cmd}" in
  get-state)
    printf 'device\n'
    ;;
  shell)
    script="$(cat)"
    if [[ "${script}" == "id -u" ]]; then
      printf '0\n'
      exit 0
    fi
    printf 'hash-call\n' >> "${FAKE_CALL_LOG:?}"
    if [[ "${FAKE_HASH_EXIT:-0}" != 0 ]]; then
      exit "${FAKE_HASH_EXIT}"
    fi
    FAKE_SCRIPT="${script}" python3 - "${FAKE_HASH_FILE:?}" "${FAKE_HASH_MODE:-match}" <<'PY'
import os, pathlib, sys
mode = sys.argv[2]
script = os.environ["FAKE_SCRIPT"]
for line in pathlib.Path(sys.argv[1]).read_text(encoding="utf-8").splitlines():
    remote, digest = line.split("\t")
    if "hash_one '" + remote + "'" not in script and 'hash_one "' + remote + '"' not in script:
        continue
    if mode == "wrong" and remote.endswith("pixel-ticket-root-keyboard"):
        digest = "0" * 64
    elif mode == "unknown" and remote.endswith("pixel-ticket-root-keyboard"):
        digest = "UNKNOWN"
    print(digest)
PY
    ;;
  *)
    echo "unsupported adb invocation: ${cmd}" >&2
    exit 1
    ;;
esac
EOF_ADB
chmod +x "${apk_root}/bin/adb"
fresh_log="${apk_root}/fresh.log"
if ! PATH="${apk_root}/bin:${PATH}" FAKE_HASH_FILE="${hash_file}" FAKE_CALL_LOG="${apk_root}/adb-calls.log" PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --apk "${apk_path}" --scope ticket_screen >"${fresh_log}" 2>&1; then
  echo "FAIL: matching selected APK bytes should be fresh" >&2
  cat "${fresh_log}" >&2
  exit 1
fi
if ! rg -q '^FRESH ' "${fresh_log}"; then
  echo "FAIL: matching selected APK bytes did not report FRESH" >&2
  cat "${fresh_log}" >&2
  exit 1
fi
stale_log="${apk_root}/stale.log"
stale_rc=0
PATH="${apk_root}/bin:${PATH}" FAKE_HASH_FILE="${hash_file}" FAKE_CALL_LOG="${apk_root}/adb-calls.log" FAKE_HASH_MODE=wrong PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --apk "${apk_path}" --scope ticket_screen >"${stale_log}" 2>&1 || stale_rc=$?
if [[ "${stale_rc}" != 3 ]] || rg -q '^FRESH ' "${stale_log}"; then
  echo "FAIL: differing selected APK bytes must be stale without claiming FRESH" >&2
  cat "${stale_log}" >&2
  exit 1
fi
unknown_log="${apk_root}/unknown.log"
unknown_rc=0
PATH="${apk_root}/bin:${PATH}" FAKE_HASH_FILE="${hash_file}" FAKE_CALL_LOG="${apk_root}/adb-calls.log" FAKE_HASH_MODE=unknown PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --apk "${apk_path}" --scope ticket_screen >"${unknown_log}" 2>&1 || unknown_rc=$?
if [[ "${unknown_rc}" == 0 ]] || rg -q '^FRESH ' "${unknown_log}"; then
  echo "FAIL: an unusable remote hash must not report FRESH" >&2
  cat "${unknown_log}" >&2
  exit 1
fi
rm -f "${apk_root}/adb-calls.log"
enum_log="${apk_root}/enum.log"
enum_rc=0
PATH="${apk_root}/bin:${PATH}" FAKE_HASH_FILE="${hash_file}" FAKE_CALL_LOG="${apk_root}/adb-calls.log" PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --apk "${apk_root}/malformed.apk" --scope ticket_screen >"${enum_log}" 2>&1 || enum_rc=$?
if [[ "${enum_rc}" == 0 ]] || rg -q '^FRESH ' "${enum_log}" || [[ -s "${apk_root}/adb-calls.log" ]]; then
  echo "FAIL: a malformed selected APK reached remote hashing or reported FRESH" >&2
  cat "${enum_log}" >&2
  exit 1
fi
hash_exit_log="${apk_root}/hash-exit.log"
hash_exit_rc=0
PATH="${apk_root}/bin:${PATH}" FAKE_HASH_FILE="${hash_file}" FAKE_CALL_LOG="${apk_root}/adb-calls.log" FAKE_HASH_EXIT=9 PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --apk "${apk_path}" --scope ticket_screen >"${hash_exit_log}" 2>&1 || hash_exit_rc=$?
if [[ "${hash_exit_rc}" != 9 ]] || rg -q '^FRESH ' "${hash_exit_log}"; then
  echo "FAIL: remote hash transport status was not preserved (status ${hash_exit_rc})" >&2
  cat "${hash_exit_log}" >&2
  exit 1
fi

cat > "${apk_root}/bin/find" <<'EOF_FIND'
#!/usr/bin/env bash
set -euo pipefail
if [[ "${FAKE_FIND_FAIL:-0}" != 0 ]]; then
  printf 'find-fail\n' >> "${FAKE_CALL_LOG:?}"
  exit "${FAKE_FIND_FAIL}"
fi
exec /usr/bin/find "$@"
EOF_FIND
cat > "${apk_root}/bin/mktemp" <<'EOF_MKTEMP'
#!/usr/bin/env bash
set -euo pipefail
count=0
if [[ -n "${FAKE_MKTEMP_COUNT:-}" && -f "${FAKE_MKTEMP_COUNT}" ]]; then
  count="$(cat "${FAKE_MKTEMP_COUNT}")"
fi
count=$((count + 1))
if [[ -n "${FAKE_MKTEMP_COUNT:-}" ]]; then
  printf '%s\n' "${count}" > "${FAKE_MKTEMP_COUNT}"
fi
if [[ -n "${FAKE_MKTEMP_FAIL_ON:-}" && "${count}" == "${FAKE_MKTEMP_FAIL_ON}" ]]; then
  printf 'mktemp-fail\n' >> "${FAKE_CALL_LOG:?}"
  exit 17
fi
path="$(/usr/bin/mktemp "$@")"
if [[ -n "${FAKE_MKTEMP_PATHS:-}" ]]; then
  printf '%s\n' "${path}" >> "${FAKE_MKTEMP_PATHS}"
fi
printf '%s\n' "${path}"
EOF_MKTEMP
chmod +x "${apk_root}/bin/find" "${apk_root}/bin/mktemp"
rm -f "${apk_root}/adb-calls.log"
producer_rc=0
PATH="${apk_root}/bin:${PATH}" FAKE_FIND_FAIL=19 FAKE_CALL_LOG="${apk_root}/adb-calls.log" PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --scope ssh >"${apk_root}/producer.log" 2>&1 || producer_rc=$?
if [[ "${producer_rc}" != 19 ]] || { [[ -f "${apk_root}/adb-calls.log" ]] && rg -q '^hash-call$' "${apk_root}/adb-calls.log"; }; then
  echo "FAIL: default enumeration did not preserve the find status or hashed remotely" >&2
  cat "${apk_root}/producer.log" >&2
  exit 1
fi
rm -f "${apk_root}/adb-calls.log" "${apk_root}/mktemp-count" "${apk_root}/mktemp-paths"
second_rc=0
PATH="${apk_root}/bin:${PATH}" FAKE_MKTEMP_FAIL_ON=3 FAKE_MKTEMP_COUNT="${apk_root}/mktemp-count" \
  FAKE_MKTEMP_PATHS="${apk_root}/mktemp-paths" FAKE_CALL_LOG="${apk_root}/adb-calls.log" PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --scope ticket_screen >"${apk_root}/second-mktemp.log" 2>&1 || second_rc=$?
if [[ "${second_rc}" != 17 ]] || { [[ -f "${apk_root}/adb-calls.log" ]] && rg -q '^hash-call$' "${apk_root}/adb-calls.log"; }; then
  echo "FAIL: the second hash allocation did not fail closed before remote hashing" >&2
  cat "${apk_root}/second-mktemp.log" >&2
  exit 1
fi
while IFS= read -r created; do
  if [[ -n "${created}" && -e "${created}" ]]; then
    echo "FAIL: failed allocation left ${created}" >&2
    exit 1
  fi
done < "${apk_root}/mktemp-paths"
bad_name="${REPO_ROOT}/android/app/src/main/assets/runtime/templates/ssh/bad|row"
trap 'rm -f "${bad_name}"; rm -rf "${apk_root}"' EXIT
printf 'bad\n' > "${bad_name}"
rm -f "${apk_root}/adb-calls.log"
row_rc=0
PATH="${apk_root}/bin:${PATH}" FAKE_CALL_LOG="${apk_root}/adb-calls.log" PIXEL_TRANSPORT=adb \
  "${HELPER_SCRIPT}" --device fake-device --scope ssh >"${apk_root}/bad-row.log" 2>&1 || row_rc=$?
rm -f "${bad_name}"
if [[ "${row_rc}" == 0 ]] || ! rg -q 'incomplete row' "${apk_root}/bad-row.log" || { [[ -f "${apk_root}/adb-calls.log" ]] && rg -q '^hash-call$' "${apk_root}/adb-calls.log"; }; then
  echo "FAIL: a malformed asset row reached remote hashing" >&2
  cat "${apk_root}/bad-row.log" >&2
  exit 1
fi

echo "PASS: selected APK freshness reads the fixed allowlist and fails closed"
