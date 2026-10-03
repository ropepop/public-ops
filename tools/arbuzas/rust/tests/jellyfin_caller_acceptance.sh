#!/usr/bin/env bash
# Serialized canonical caller check after its source checkpoint. No service
# recreation, release-pointer changes or secret/session export. Root operator
# authorization is required before running this real-host acceptance fixture.
set -euo pipefail
repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)
deploy_script=${1:-${repo_root}/tools/example.invalid/deploy.sh}
current_release=${2:?current accepted release ID is required}
previous_release=${3:?previous accepted release ID is required}
for release in "$current_release" "$previous_release"; do
  [[ $release =~ ^[A-Za-z0-9_.-]+$ && $release != . && $release != .. ]] || exit 2
done
eval "$(python3 - "$deploy_script" <<'PY'
from pathlib import Path
import sys
source=Path(sys.argv[1]).read_text()
start=source.index('bootstrap_remote_jellyfin() {')
end=source.index('\npublish_remote_qbittorrent_tailscale() {',start)
print(source[start:end])
PY
)"
jellyfin_deployment_selected() { return 0; }
remote_root_command() {
  ssh -o ConnectTimeout=10 example.invalid 'sudo -n timeout 240 bash -se' <<<"$1"
}
ARBUZAS_RELEASE_ID=$current_release
REMOTE_RELEASES_ROOT=/etc/example.invalid/releases
ARBUZAS_JELLYFIN_HOST_PORT=18096
JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE=/etc/example.invalid/secrets/jellyfin/admin-password.secret
JELLYFIN_BOOTSTRAP_REMOTE_TOOL=/usr/local/libexec/arbuzas-jellyfin-bootstrap
preservation() {
  ssh -o ConnectTimeout=10 example.invalid 'docker ps -q --no-trunc --filter label=com.docker.compose.project=example.invalid | sort; readlink -f /etc/example.invalid/current; tailscale serve status --json' | shasum -a 256
}
before=$(preservation)
bootstrap_remote_jellyfin "$current_release" 1
bootstrap_remote_jellyfin "$previous_release" 1
bootstrap_remote_jellyfin "$current_release" 1
[[ $(preservation) == "$before" ]] || { echo 'Peer container, current release pointer or Tailscale configuration changed' >&2; exit 1; }
echo 'PASS actual native bootstrap/check caller for current, rollback and restored release arguments; no service recreation or release-pointer mutation'
