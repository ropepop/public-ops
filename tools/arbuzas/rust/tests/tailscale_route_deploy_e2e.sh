#!/usr/bin/env bash
# Real deployment/rollback functions with helper-owned Tailscale transport.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
script="${1:-$repo/tools/arbuzas/deploy.sh}"
fixture="$(mktemp -d "${TMPDIR:-/tmp}/tailscale-deploy-e2e.XXXXXX")"
trap 'rm -rf -- "$fixture"' EXIT
export fixture
mkdir "$fixture/bin"
export PATH="$fixture/bin:$PATH"
cat > "$fixture/bin/tailscale" <<'PY'
#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
root=Path(os.environ['fixture']);path=root/'state.json';doc=json.loads(path.read_text())
if sys.argv[1:]==['serve','status','--json']:
    count=int((root/'count').read_text())+1;(root/'count').write_text(str(count))
    if count==int(os.environ.get('STATUS_CHANGE_AT','0')):
        doc['TCP']['10000']={'HTTPS':False}
        path.write_text(json.dumps(doc))
    print(json.dumps(doc));sys.exit(0)
port=next(arg.split('=',1)[1] for arg in sys.argv if arg.startswith('--https=')) if any(arg.startswith('--https=') for arg in sys.argv) else sys.argv[sys.argv.index('--https')+1]
key='route.fixture.ts.net:'+port
with (root/'mutations').open('a') as out:out.write(' '.join(sys.argv[1:])+'\n')
if sys.argv[-1]=='off':
    doc['TCP'].pop(port,None);doc['Web'].pop(key,None)
else:
    doc['TCP'][port]={'HTTPS':True};doc['Web'][key]={'Handlers':{'/':{'Proxy':sys.argv[-1]}}}
    if os.environ.get('SERVE_CHANGE_OTHER')=='1':doc['TCP']['10000']={'HTTPS':False}
path.write_text(json.dumps(doc))
sys.exit(1 if os.environ.get('FAIL_SERVE_RECEIPT')=='1' else 0)
PY
cat > "$fixture/bin/curl" <<'SH'
#!/usr/bin/env bash
case "${*: -1}" in
  */api/v2/app/version) printf v5.2.3 ;;
  */health) printf 'Healthy\n' ;;
  *) printf 200 ;;
esac
SH
chmod 755 "$fixture/bin/"*
load_function() {
  eval "$(awk -v start="$1() {" '
    $0==start { copying=1; print; next }
    copying && /^[a-zA-Z_][a-zA-Z0-9_]*\(\) \{/ { exit }
    copying { print }
  ' "$script")"
}
for name in publish_remote_qbittorrent_tailscale publish_remote_jellyfin_tailscale \
  rollback_release_before_qbittorrent remove_remote_jellyfin_tailscale_route; do
  load_function "$name"
done
TAILSCALE_ROUTE_REMOTE_TOOL="$repo/tools/arbuzas/rust/target/release/arbuzas-tailscale-route"
ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT=24680
ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME=route.fixture.ts.net
ARBUZAS_QBITTORRENT_WEBUI_PORT=8080
ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT=29096
ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME=route.fixture.ts.net
ARBUZAS_JELLYFIN_HOST_PORT=8096
REMOTE_RELEASES_ROOT="$fixture/releases" REMOTE_CURRENT_LINK="$fixture/current"
remote_inline_shell() { bash -euo pipefail -c "$1"; }
remote_root_command() { bash -euo pipefail -c "$1"; }
# This lane isolates route outcomes; it never claims Compose recovery proof.
remote_root_shell() { :; }
stabilize_remote_declared_docker_no_swap_limits() { :; }
qbittorrent_deployment_selected() { return 0; }
jellyfin_deployment_selected() { return 0; }
reset_state() {
  python3 - "$1" "$2" <<'PY'
import json,os,sys
from pathlib import Path
root=Path(os.environ['fixture']);mode,service=sys.argv[1:]
port,target=('24680','http://127.0.0.1:8080') if service=='qbittorrent' else ('29096','http://127.0.0.1:8096')
doc={'TCP':{'10000':{'HTTPS':True}},'Web':{'route.fixture.ts.net:10000':{'Handlers':{'/':{'Proxy':'http://127.0.0.1:10000'}}}},'AllowFunnel':{'route.fixture.ts.net:10000':False}}
if mode!='absent':
    doc['TCP'][port]={'HTTPS':True}
    doc['Web']['route.fixture.ts.net:'+port]={'Handlers':{'/':{'Proxy':target if mode=='exact' else 'http://foreign/'}}}
(root/'state.json').write_text(json.dumps(doc));(root/'original.json').write_text(json.dumps(doc));(root/'count').write_text('0');(root/'mutations').write_text('')
PY
  QBITTORRENT_SERVE_ADDED=0 JELLYFIN_SERVE_ADDED=0
  unset FAIL_SERVE_RECEIPT SERVE_CHANGE_OTHER STATUS_CHANGE_AT
}
verify_state() {
  "$TAILSCALE_ROUTE_REMOTE_TOOL" "$1" "$2" route.fixture.ts.net "$3" "$fixture/state.json"
}
for service in qbittorrent jellyfin; do
  port=24680 target=http://127.0.0.1:8080 owned=QBITTORRENT_SERVE_ADDED
  remove=rollback_release_before_qbittorrent
  [[ "$service" != jellyfin ]] || { port=29096; target=http://127.0.0.1:8096; owned=JELLYFIN_SERVE_ADDED; remove=remove_remote_jellyfin_tailscale_route; }
  remove_route() {
    if [[ "$service" == qbittorrent ]]; then "$remove" prior "$1"; else "$remove" "$1"; fi
  }
  reset_state absent "$service"
  "publish_remote_${service}_tailscale"
  [[ "${!owned}" == 1 ]]
  verify_state exact "$port" "$target"
  remove_route owned-only
  verify_state absent "$port" "$target"
  cmp "$fixture/original.json" "$fixture/state.json"
  reset_state exact "$service"
  "publish_remote_${service}_tailscale"
  [[ "${!owned}" == 0 ]]
  remove_route owned-only
  cmp "$fixture/original.json" "$fixture/state.json"
  remove_route force-managed
  verify_state absent "$port" "$target"
  reset_state conflict "$service"
  if "publish_remote_${service}_tailscale"; then exit 1; fi
  [[ ! -s "$fixture/mutations" ]]
  remove_route owned-only
  cmp "$fixture/original.json" "$fixture/state.json"
  if remove_route force-managed; then exit 1; fi
  [[ ! -s "$fixture/mutations" ]]
  reset_state absent "$service"
  export STATUS_CHANGE_AT=2
  if "publish_remote_${service}_tailscale"; then exit 1; fi
  [[ ! -s "$fixture/mutations" && "${!owned}" == 0 ]]
  reset_state absent "$service"
  export FAIL_SERVE_RECEIPT=1
  if "publish_remote_${service}_tailscale"; then exit 1; fi
  [[ "${!owned}" == 1 ]]
  verify_state exact "$port" "$target"
  unset FAIL_SERVE_RECEIPT
  remove_route owned-only
  verify_state absent "$port" "$target"
  reset_state absent "$service"
  export SERVE_CHANGE_OTHER=1
  if "publish_remote_${service}_tailscale"; then exit 1; fi
  [[ "${!owned}" == 1 ]]
done
printf 'PASS 12 scenarios / 24 real deployment/rollback function journeys: absent/exact/conflict, ownership, preflight race, lost receipt and post-check failure; disposable transport only\n'
