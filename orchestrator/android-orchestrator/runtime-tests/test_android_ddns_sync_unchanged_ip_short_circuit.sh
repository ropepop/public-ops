#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ANDROID_DDNS_SYNC="${REPO_ROOT}/android-orchestrator/app/src/main/assets/runtime/entrypoints/pixel-ddns-sync.sh"

tmpdir="$(mktemp -d)"
stack="${tmpdir}/pixel-stack"
fake_bin="${tmpdir}/bin"
curl_log="${tmpdir}/curl.log"

cleanup() { rm -rf "${tmpdir}"; }
trap cleanup EXIT

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

mkdir -p "${stack}/conf" "${stack}/run" "${stack}/logs" "${fake_bin}"
cat > "${fake_bin}/curl" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "${FAKE_CURL_LOG}"
printf '198.51.100.10\n'
EOF
chmod +x "${fake_bin}/curl"

write_sync_sentinel() {
  printf '123\n' > "${stack}/run/ddns-last-sync-epoch"
}

assert_check_only() {
  [[ "$(cat "${stack}/run/ddns-last-sync-epoch")" == "123" ]] || fail "$1 rewrote the provider-sync timestamp"
  [[ -s "${stack}/run/ddns-last-check-epoch" ]] || fail "$1 did not record a check timestamp"
}

run_sync() {
  FAKE_CURL_LOG="${curl_log}" PATH="${fake_bin}:$PATH" PIXEL_STACK_ROOT="${stack}" sh "${ANDROID_DDNS_SYNC}"
}

cat > "${stack}/conf/ddns.env" <<'EOF'
DDNS_ENABLED=0
EOF
write_sync_sentinel
rm -f "${stack}/run/ddns-last-check-epoch" "${curl_log}"
run_sync
assert_check_only "disabled DDNS"
[[ ! -e "${curl_log}" ]] || fail "disabled DDNS invoked curl"

cat > "${stack}/conf/ddns.env" <<'EOF'
DDNS_ENABLED=1
DDNS_UPDATE_IPV4=0
EOF
write_sync_sentinel
rm -f "${stack}/run/ddns-last-check-epoch" "${curl_log}"
run_sync
assert_check_only "disabled IPv4 updates"
[[ ! -e "${curl_log}" ]] || fail "disabled IPv4 updates invoked curl"

token_file="${tmpdir}/token"
printf 'token\n' > "${token_file}"
cat > "${stack}/conf/ddns.env" <<EOF
DDNS_ENABLED=1
DDNS_UPDATE_IPV4=1
DDNS_REQUIRE_STABLE_READS=1
DDNS_ZONE_NAME=example.test
DDNS_RECORD_NAME=home.example.test
DDNS_CF_API_TOKEN_FILE=${token_file}
PUBLIC_IP_DISCOVERY_V4_URLS=https://ip.example.test
EOF
printf '198.51.100.10\n' > "${stack}/run/ddns-last-ipv4"
printf 'home.example.test\n' > "${stack}/run/ddns-last-record-names"
write_sync_sentinel
rm -f "${stack}/run/ddns-last-check-epoch" "${curl_log}"
run_sync
assert_check_only "unchanged cached IPv4"
if rg -Fq 'api.cloudflare.com' "${curl_log}"; then
  fail "unchanged cached IPv4 invoked the provider"
fi

echo "PASS: DDNS check-only paths preserve the last provider-sync time and avoid provider calls"
