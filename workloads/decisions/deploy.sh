#!/usr/bin/env bash
# Deploy Petty Court to example.invalid as Compose project "decisions".
set -euo pipefail
set +x

HOST="${HOST:-example-host}"
USER_NAME="${USER_NAME:-exampleowner}"
REMOTE_APP="/opt/decisions"
REMOTE_ETC="/etc/decisions"
TUNNEL_UUID="00000000-0000-4000-8000-000000000000"
HERE="$(cd "$(dirname "$0")" && pwd)"
APP_SRC="${HERE}/app"
KEY_SRC="${PETTY_COURT_KEY_FILE:-$HOME/.config/opencode/amd-radeon.key}"
CREDS_SRC="$HOME/.cloudflared/${TUNNEL_UUID}.json"
PUBLIC_URL="https://example.invalid"

die() { echo "ERROR: $*" >&2; exit 1; }

[[ -f "$APP_SRC/server.py" && -f "$APP_SRC/index.html" ]] || die "app source missing in $APP_SRC"
[[ -f "$KEY_SRC" ]] || die "API key not found at $KEY_SRC"
[[ -f "$CREDS_SRC" ]] || die "tunnel credentials not found at $CREDS_SRC"

echo "==> Preparing host directories"
ssh "$HOST" "sudo -n install -d -m 0755 '$REMOTE_APP' '$REMOTE_APP/app' && sudo -n install -d -m 0700 '$REMOTE_ETC'"

echo "==> Syncing app files"
tar -C "$APP_SRC" -czf - . | ssh "$HOST" "sudo -n tar -xzf - -C '$REMOTE_APP/app' && sudo -n chmod -R a+rX '$REMOTE_APP/app'"

echo "==> Installing API key (0600, root)"
cat "$KEY_SRC" | ssh "$HOST" "sudo -n install -m 0600 -o root -g root /dev/stdin '$REMOTE_ETC/api-key'"

echo "==> Installing tunnel credentials (0600, root)"
cat "$CREDS_SRC" | ssh "$HOST" "sudo -n install -m 0600 -o root -g root /dev/stdin '$REMOTE_ETC/${TUNNEL_UUID}.json'"

echo "==> Writing cloudflared ingress"
ssh "$HOST" "sudo -n tee '$REMOTE_ETC/cloudflared.yml' >/dev/null" <<EOF
tunnel: ${TUNNEL_UUID}
credentials-file: /etc/cloudflared/credentials.json
ingress:
  - hostname: example.invalid
    service: http://app:8000
  - service: http_status:404
EOF
ssh "$HOST" "sudo -n chmod 0600 '$REMOTE_ETC/cloudflared.yml'"

echo "==> Installing compose file"
cat "${HERE}/docker-compose.yml" | ssh "$HOST" "sudo -n tee '$REMOTE_APP/docker-compose.yml' >/dev/null && sudo -n chmod 0644 '$REMOTE_APP/docker-compose.yml'"

echo "==> Starting stack"
ssh "$HOST" "cd '$REMOTE_APP' && docker compose -p decisions up -d"

echo "==> Waiting for public health"
for i in $(seq 1 30); do
  body="$(curl -fsS --max-time 10 "$PUBLIC_URL/api/health" 2>/dev/null || true)"
  if [[ "$body" == *'"ok": true'* || "$body" == *'"ok":true'* ]]; then
    echo "health: $body"
    echo "OK $PUBLIC_URL"
    exit 0
  fi
  sleep 3
done

echo "Stack started but public health did not pass yet. Inspect:" >&2
echo "  ssh $HOST 'cd /opt/decisions && docker compose -p decisions ps; docker logs decisions-app-1 --tail 50; docker logs decisions-tunnel-1 --tail 50'" >&2
exit 1
