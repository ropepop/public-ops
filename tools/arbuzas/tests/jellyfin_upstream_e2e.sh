#!/usr/bin/env bash
# Actual upstream API/storage proof. Requires root and the already-present image;
# never mounts live Jellyfin files or publishes the fixture to a host port.
set -euo pipefail
if [[ $# != 2 || $EUID != 0 ]]; then
  echo "usage (root): jellyfin_upstream_e2e.sh NATIVE_EXECUTABLE CANONICAL_DEPLOY_SOURCE" >&2
  exit 2
fi
native=$1
deploy=$2
bin_dir=$(dirname "$native")
image='jellyfin/jellyfin:12.1@sha256:78d3ea1207d1322471fcac39a614f004f2ccf7e878f95ab2977d752f07e4dd7e'
docker image inspect "$image" >/dev/null
# /tmp is a small host tmpfs; Jellyfin requires 2 GiB available for /config.
fixture=$(mktemp -d /var/tmp/jellyfin-upstream-e2e.XXXXXX)
name="jellyfin-go-proof-${fixture##*.}"
cleanup() {
  docker rm -f "$name" >/dev/null 2>&1 || true
  docker network rm "$name" >/dev/null 2>&1 || true
  rm -rf -- "$fixture"
}
trap cleanup EXIT
mkdir "$fixture/media" "$fixture/releases"
chown 1001:1001 "$fixture/media"
chmod 0755 "$fixture"
umask 077
# Load the actual canonical caller. Only SSH/UID discovery, mounted storage,
# and mirror synchronization are adapters; secret/env/runtime owners execute.
eval "$(awk '/^prepare_remote_jellyfin_runtime\(\) \{/ {copying=1} copying && /^[A-Za-z_][A-Za-z0-9_]*\(\) \{/ && !/^prepare_remote_jellyfin_runtime\(\) \{/ {exit} copying {print}' "$deploy")"
declare -F prepare_remote_jellyfin_runtime >/dev/null
ARBUZAS_RELEASE_ID=fixture; ARBUZAS_USER=owned; ARBUZAS_HOST=owned
REMOTE_RELEASES_ROOT="$fixture/releases"
JELLYFIN_REMOTE_ROOT="$fixture/runtime"
JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE="$fixture/secrets/password"
JELLYFIN_BOOTSTRAP_REMOTE_TOOL="$native"
DEPLOYMENT_VALIDATE_REMOTE_TOOL="${VALIDATOR_NATIVE:-$(cd "$(dirname "$deploy")" && pwd)/go/bin/arbuzas-deployment-validate}"
RELEASE_ENV_REMOTE_TOOL="$bin_dir/arbuzas-release-env"
log() { printf '%s\n' "$*" >&2; }
remote_inline_shell() { printf '1001:1001\n'; }
remote_shell() { bash -euo pipefail -c "$1"; }
remote_root_command() { remote_shell "$1"; }
run_host_mirror() { printf 'mirror %s\n' "$*" >> "$fixture/effects"; }
mkdir -p "$fixture/releases/fixture/infra/example.invalid/qbittorrent"
cat > "$fixture/releases/fixture/infra/example.invalid/qbittorrent/install-storage.sh" <<'ADAPTER'
#!/bin/sh
test "$*" = 'prepare-media --uid 1001 --gid 1001'
ADAPTER
printf 'KEEP=owned\nARBUZAS_JELLYFIN_PUID=9\n' > "$fixture/releases/fixture/release.env"
prepare_remote_jellyfin_runtime fixture 1
password="$JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE"
[[ $(stat -c '%u:%g:%a' "$password") == 0:0:600 ]]
[[ $(stat -c '%u:%g:%a' "$fixture/secrets") == 0:0:700 ]]
[[ $(cat "$fixture/effects") == 'mirror pull' ]]
password_sha=$(sha256sum "$password" | cut -d' ' -f1)
if "$native" create-password "$password" > /dev/null 2>&1; then
  echo 'Existing fixture password was unexpectedly replaced' >&2
  exit 1
fi
[[ $(sha256sum "$password" | cut -d' ' -f1) == "$password_sha" ]]
grep -Fx 'ARBUZAS_JELLYFIN_PUID=1001' "$fixture/releases/fixture/release.env" >/dev/null
grep -Fx 'ARBUZAS_JELLYFIN_PGID=1001' "$fixture/releases/fixture/release.env" >/dev/null
# One tiny owned video makes the media journey exercise real range delivery.
docker run --rm --pull never --network none --user 1001:1001 \
  --cpus 0.75 --memory 256m --memory-swap 256m --pids-limit 128 \
  --read-only --cap-drop ALL --security-opt no-new-privileges:true \
  -v "$fixture/media:/media" --entrypoint /usr/lib/jellyfin-ffmpeg/ffmpeg "$image" \
  -hide_banner -loglevel error -f lavfi -i color=c=black:s=64x64:r=5 \
  -t 1 -c:v libx264 -pix_fmt yuv420p /media/owned.mp4
docker network create --internal "$name" >/dev/null
docker run -d --name "$name" --pull never --network "$name" \
  --user 1001:1001 --cpus 0.75 --memory 512m --memory-swap 512m \
  --pids-limit 256 --read-only --cap-drop ALL --security-opt no-new-privileges:true \
  -e HOME=/tmp -e TMPDIR=/tmp -e DOTNET_BUNDLE_EXTRACT_BASE_DIR=/tmp -e TZ=Europe/Riga \
  -v "$fixture/runtime/config:/config" -v "$fixture/runtime/cache:/cache" \
  -v "$fixture/runtime/tmp:/tmp" -v "$fixture/runtime/transcodes:/transcodes" \
  -v "$fixture/media:/media:ro" "$image" >/dev/null
address=$(docker inspect --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$name")
url="http://$address:8096"
export NO_PROXY="$address" no_proxy="$address"
ready() {
  local deadline=$((SECONDS + 180))
  until curl --disable --noproxy "$address" -fsS --max-time 2 "$url/health" >/dev/null 2>&1 &&
    curl --disable --noproxy "$address" -fsS --max-time 2 "$url/System/Info/Public" 2>/dev/null |
      python3 -c 'import json,sys; assert json.load(sys.stdin).get("Version") == "12.1.0"' 2>/dev/null; do
    if [[ $(docker inspect --format '{{.State.Running}}' "$name") != true ]]; then
      echo 'Owned Jellyfin fixture exited before becoming healthy' >&2
      return 1
    fi
    if (( SECONDS >= deadline )); then
      echo 'Owned Jellyfin fixture did not become healthy' >&2
      return 1
    fi
    sleep 2
  done
}
invoke() { "$@" --url "$url" --admin-password-file "$password"; }
media_read() {
  python3 -B - "$url" <<'PY'
import json,sys,time,urllib.request
base=sys.argv[1]
authorization='MediaBrowser Client="Owned fixture", Device="Isolated fixture", DeviceId="synthetic-fixture", Version="1"'
def call(method,path,body=None,token=None):
 headers={'Authorization':authorization+(', Token="'+token+'"' if token else '')}
 if body is not None:headers['Content-Type']='application/json'
 request=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers=headers,method=method)
 with urllib.request.urlopen(request,timeout=30) as response:
  raw=response.read()
  return json.loads(raw) if raw else None
login=call('POST','/Users/AuthenticateByName',{'Username':'Media','Pw':''})
token,user=login['AccessToken'],login['User']
try:
 views=call('GET','/Users/'+user['Id']+'/Views',token=token)
 assert [v['Name'] for v in views['Items']]==['Torrent Library']
 deadline=time.monotonic()+90
 while True:
  items=call('GET','/Users/'+user['Id']+'/Items?Recursive=true&IsFolder=false&Fields=MediaSources,MediaStreams',token=token)
  videos=[i for i in items['Items'] if i.get('MediaType')=='Video']
  if videos:break
  assert time.monotonic()<deadline,'Owned video was not scanned'
  time.sleep(1)
 assert len(videos)==1
 req=urllib.request.Request(base+'/Videos/'+videos[0]['Id']+'/stream?static=true',headers={'Authorization':authorization+', Token="'+token+'"','Range':'bytes=0-255'})
 with urllib.request.urlopen(req,timeout=30) as response:
  assert response.status==206 and len(response.read())==256
 print(json.dumps({'ownedVideoCount':1,'passwordlessMediaLogin':True,'streamStatus':206,'streamBytes':256},sort_keys=True))
finally:call('POST','/Sessions/Logout',token=token)
PY
}
ready
invoke "$native" bootstrap
invoke "$native" check
invoke "$native" bootstrap
invoke "$native" check
prepare_remote_jellyfin_runtime fixture 1
[[ $(sha256sum "$password" | cut -d' ' -f1) == "$password_sha" ]]
[[ $(cat "$fixture/effects") == 'mirror pull' ]]
media_read
docker restart "$name" >/dev/null
ready
invoke "$native" check
invoke "$native" check
invoke "$native" bootstrap
invoke "$native" check
media_read
[[ $(sha256sum "$password" | cut -d' ' -f1) == "$password_sha" ]]
docker inspect --format 'Runtime limits: CPU={{.HostConfig.NanoCpus}} memory={{.HostConfig.Memory}}; restart count={{.RestartCount}}; OOM={{.State.OOMKilled}}' "$name"
docker stats --no-stream --format 'Observed fixture usage: {{.CPUPerc}} CPU, {{.MemUsage}} RAM' "$name"
echo 'PASS native first password creation, canonical prepare/env, real pinned Jellyfin bootstrap/login/media206, no-rotation retry, persistent restart and current-owner recovery; owned container/network/state removed on exit'
