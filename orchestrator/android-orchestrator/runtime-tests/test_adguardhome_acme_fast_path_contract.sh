#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ACME_SCRIPT="${REPO_ROOT}/android-orchestrator/app/src/main/assets/runtime/templates/rooted/adguardhome-remote-acme.sh"

bash -n "${ACME_SCRIPT}"
python3 - "${ACME_SCRIPT}" <<'PY'
from pathlib import Path
import sys

source = Path(sys.argv[1]).read_text(encoding="utf-8")
fast_path = source.index('if [[ -r "$(cert_fullchain_live)" && -r "$(cert_privkey_live)" ]]')
certbot_check = source.index('command -v certbot', fast_path)
credential_write = source.index('write_cloudflare_plugin_credentials || return 1', certbot_check)
if not fast_path < certbot_check < credential_write:
    raise SystemExit("valid certificate fast path must precede certbot and Cloudflare credential work")
PY

echo "PASS: valid ACME certificates bypass renewal dependencies and credential writes"
