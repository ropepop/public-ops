#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
MIGRATE_SCRIPT="${REPO_ROOT}/android-orchestrator/app/src/main/assets/runtime/templates/rooted/adguardhome-migrate.py"
TMP_DIR="$(mktemp -d)"
SERVER_PID=""

cleanup() {
  if [[ -n "${SERVER_PID}" ]]; then
    kill "${SERVER_PID}" >/dev/null 2>&1 || true
    wait "${SERVER_PID}" >/dev/null 2>&1 || true
  fi
  rm -rf "${TMP_DIR}"
}
trap cleanup EXIT

cat > "${TMP_DIR}/server.py" <<'PY'
import json
import pathlib
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

port_file = pathlib.Path(sys.argv[1])
mutation_file = pathlib.Path(sys.argv[2])
mode = sys.argv[3]

class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        return

    def reply(self, status, payload):
        body = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == "/control/filtering/status":
            if mode == "unchanged":
                self.reply(200, {"filters": [{"url": "https://example.test/list.txt"}], "user_rules": ["||blocked.test^"]})
            else:
                self.reply(200, {"filters": [], "user_rules": []})
            return
        if self.path == "/control/dns_info":
            self.reply(200, {"upstream_dns": ["https://192.0.2.1/dns-query"] if mode == "unchanged" else []})
            return
        self.reply(404, {})

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        self.rfile.read(length)
        if self.path == "/control/login":
            self.reply(200, {})
            return
        mutation_file.parent.mkdir(parents=True, exist_ok=True)
        with mutation_file.open("a", encoding="utf-8") as handle:
            handle.write(self.path + "\n")
        if mode == "fail-adlist" and self.path == "/control/filtering/add_url":
            self.reply(500, {"error": "forced"})
            return
        self.reply(200, {})

server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
port_file.write_text(str(server.server_address[1]), encoding="utf-8")
server.serve_forever()
PY

start_server() {
  local mode="$1"
  rm -f "${TMP_DIR}/port" "${TMP_DIR}/mutations"
  python3 "${TMP_DIR}/server.py" "${TMP_DIR}/port" "${TMP_DIR}/mutations" "${mode}" &
  SERVER_PID="$!"
  for _ in $(seq 1 50); do
    [[ -s "${TMP_DIR}/port" ]] && return 0
    sleep 0.05
  done
  echo "FAIL: fake AdGuard server did not start" >&2
  exit 1
}

stop_server() {
  kill "${SERVER_PID}" >/dev/null 2>&1 || true
  wait "${SERVER_PID}" >/dev/null 2>&1 || true
  SERVER_PID=""
}

printf 'secret\n' > "${TMP_DIR}/password"
cat > "${TMP_DIR}/payload.json" <<'JSON'
{
  "adlists": ["https://example.test/list.txt"],
  "domain_rules": {"block_exact": ["blocked.test"]},
  "upstreams": ["https://192.0.2.1/dns-query"]
}
JSON

start_server unchanged
port="$(cat "${TMP_DIR}/port")"
python3 "${MIGRATE_SCRIPT}" \
  --base-url "http://127.0.0.1:${port}" \
  --username admin \
  --password-file "${TMP_DIR}/password" \
  --payload-file "${TMP_DIR}/payload.json" \
  --report-file "${TMP_DIR}/unchanged-report.json"
stop_server

[[ ! -s "${TMP_DIR}/mutations" ]] || {
  echo "FAIL: unchanged migration made mutating API calls" >&2
  cat "${TMP_DIR}/mutations" >&2
  exit 1
}
jq -e '.status == "ok" and .adlists.skipped == 1 and .rules.status == "unchanged" and .dns.status == "unchanged"' \
  "${TMP_DIR}/unchanged-report.json" >/dev/null

start_server fail-adlist
port="$(cat "${TMP_DIR}/port")"
if python3 "${MIGRATE_SCRIPT}" \
  --base-url "http://127.0.0.1:${port}" \
  --username admin \
  --password-file "${TMP_DIR}/password" \
  --payload-file "${TMP_DIR}/payload.json" \
  --report-file "${TMP_DIR}/failed-report.json"; then
  echo "FAIL: migration succeeded despite a failed adlist import" >&2
  exit 1
fi
stop_server
jq -e '.status == "failed" and .adlists.failed == 1' "${TMP_DIR}/failed-report.json" >/dev/null

echo "PASS: AdGuard migration skips unchanged state and reports partial failures"
