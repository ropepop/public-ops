#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ENTRY_DIR="${REPO_ROOT}/android-orchestrator/app/src/main/assets/runtime/entrypoints"

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

line_of() {
  rg -Fn -- "$1" "$2" | cut -d: -f1 | head -n1
}

assert_before() {
  local first="$1" second="$2" file="$3"
  local first_line second_line
  first_line="$(line_of "${first}" "${file}" || true)"
  second_line="$(line_of "${second}" "${file}" || true)"
  [[ -n "${first_line}" && -n "${second_line}" && "${first_line}" -lt "${second_line}" ]] || \
    fail "expected ${first} before ${second} in ${file}"
}

DNS_START="${ENTRY_DIR}/pixel-dns-start.sh"
DNS_STOP="${ENTRY_DIR}/pixel-dns-stop.sh"
DDNS_SYNC="${ENTRY_DIR}/pixel-ddns-sync.sh"
MANAGEMENT_HEALTH="${ENTRY_DIR}/pixel-management-health.sh"
TICKET_START="${ENTRY_DIR}/pixel-ticket-start.sh"
TICKET_STOP="${ENTRY_DIR}/pixel-ticket-stop.sh"

for file in "${DNS_START}" "${DNS_STOP}" "${DDNS_SYNC}" "${MANAGEMENT_HEALTH}" "${TICKET_START}" "${TICKET_STOP}"; do
  bash -n "${file}" || fail "shell syntax check failed for ${file}"
done

assert_before 'dns_runtime_ready && dns_runtime_inputs_current; then' 'mkdir -p "${BIN_DIR}"' "${DNS_START}"
assert_before 'dns_runtime_ready && dns_runtime_inputs_current; then' 'stage_template "adguardhome-start"' "${DNS_START}"
rg -Fq 'dns_runtime_inputs_current()' "${DNS_START}" || fail "DNS start lacks runtime input freshness checks"
rg -Fq 'dns_runtime_ready && dns_runtime_inputs_current' "${DNS_START}" || fail "DNS fast path can bypass changed runtime inputs"
rg -Fq 'if [ "${src_hash}" = "${dst_hash}" ]; then' "${DNS_START}" || fail "DNS staging does not skip unchanged files"
stage_line="$(line_of 'stage_template "adguardhome-start"' "${DNS_START}")"
cleanup_call_line="$(rg -n '^cleanup_legacy_pihole_runtime$' "${DNS_START}" | cut -d: -f1 | head -n1)"
[[ -n "${cleanup_call_line}" && "${stage_line}" -lt "${cleanup_call_line}" ]] || \
  fail "DNS template staging must happen before legacy cleanup"
rg -Fq -- '--deep|--full' "${DNS_START}" || fail "DNS start lacks explicit full path"
rg -Fq -- '--stage-only' "${DNS_START}" || fail "DNS start lacks disabled-component staging mode"
stage_only_line="$(rg -n '^if \[ "\$\{STAGE_ONLY\}" = "1" \]; then$' "${DNS_START}" | cut -d: -f1 | tail -n1)"
[[ -n "${stage_only_line}" && "${stage_only_line}" -lt "${cleanup_call_line}" ]] || \
  fail "DNS stage-only path must exit before legacy cleanup"
rg -Fq 'wait_for_dns_ready 75' "${DNS_START}" || fail "DNS start lacks readiness polling"
rg -Fq 'START_LOCK_OWNER_FILE=' "${DNS_START}" || fail "DNS start lacks lock ownership"
if rg -Fq 'rm -rf "${START_LOCK_DIR}"' "${DNS_START}"; then
  fail "DNS start recursively removes its contested start lock"
fi
rg -Fq 'if [ -z "$(live_runtime_pids)" ]; then' "${DNS_STOP}" || fail "DNS stop lacks a stopped-state fast path"
rg -Fq 'while [ "${attempt}" -lt 20 ]; do' "${DNS_STOP}" || fail "DNS stop lacks one shared bounded shutdown poll"
if rg -Fq 'sleep 1' "${DNS_STOP}"; then
  fail "DNS stop still waits one second per process"
fi

assert_before 'recent provider sync' 'CURL_SPEC="$(resolve_curl_spec' "${DDNS_SYNC}"
rg -Fq 'LAST_CHECK_EPOCH_FILE=' "${DDNS_SYNC}" || fail "DDNS lacks an honest check timestamp"
rg -Fq 'write_check_epoch' "${DDNS_SYNC}" || fail "DDNS lacks check timestamp writes"
rg -Fq 'DDNS_RECENT_CHECK_SECONDS' "${DDNS_SYNC}" || fail "DDNS lacks the recent-sync guard"
rg -Fq 'LOCK_OWNER_FILE=' "${DDNS_SYNC}" || fail "DDNS lacks stale-lock ownership"

assert_before 'public_ipv4_candidate="${ddns_published_ipv4}"' 'if [ "${DEEP_MODE}" = "1" ]; then' "${MANAGEMENT_HEALTH}"
rg -Fq 'management_health_mode' "${MANAGEMENT_HEALTH}" || fail "management health does not report local/deep mode"
rg -Fq -- '--deep|--full' "${MANAGEMENT_HEALTH}" || fail "management health lacks explicit deep mode"

if rg -Fq 'rm -rf "${LOCK_DIR}"' "${TICKET_START}" || rg -Fq 'rm -rf "${LOCK_DIR}"' "${TICKET_STOP}"; then
  fail "ticket lifecycle scripts recursively remove a contested lock"
fi
rg -Fq 'ticket_runtime_inputs_current()' "${TICKET_START}" || fail "Ticket start lacks runtime input freshness checks"
rg -Fq 'ticket_ready && ticket_runtime_inputs_current' "${TICKET_START}" || fail "Ticket fast path can bypass changed runtime inputs"
rg -Fq 'queue_ticket_pid_file' "${TICKET_STOP}" || fail "Ticket stop does not batch tunnel shutdown"
rg -Fq 'wait_for_ticket_pids_exit "${TICKET_TERM_PIDS}" 25' "${TICKET_STOP}" || fail "Ticket stop lacks one shared bounded tunnel poll"

echo "PASS: healthy-path checks precede mutation; deep paths, readiness polling, honest DDNS checks, and stale-safe locks are present"
