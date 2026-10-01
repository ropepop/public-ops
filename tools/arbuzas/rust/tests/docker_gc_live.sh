#!/usr/bin/env bash
# Real Docker effects, bounded to images and release directories created here.
set -euo pipefail
binary="${1:?pass the built native Docker GC executable}"
test_root="$(mktemp -d /tmp/arbuzas-rust-gc-test.XXXXXX)"
run_id="rust-gc-$(date -u +%Y%m%dT%H%M%SZ)-$$"
container_name="${run_id}-stopped"
images=()
cleanup() {
  docker rm -f "${container_name}" >/dev/null 2>&1 || true
  for id in "${images[@]}"; do
    if [[ "$(docker image inspect --format '{{ index .Config.Labels "example.invalid.rust-gc-test" }}' "${id}" 2>/dev/null || true)" == "${run_id}" ]]; then
      docker image rm -f "${id}" >/dev/null
    fi
  done
  rm -rf "${test_root}"
}
trap cleanup EXIT
mkdir "${test_root}/releases" "${test_root}/content"
printf 'disposable Rust cleanup check\n' > "${test_root}/content/sentinel"
for role in current rollback candidate stopped fresh; do
  id="$(tar -C "${test_root}/content" -cf - . | docker import --change "LABEL example.invalid.rust-gc-test=${run_id}" --change "LABEL example.invalid.rust-gc-role=${role}" - "example.invalid/rust-gc-fixture:${run_id}-${role}")"
  images+=("${id}")
  printf '%s\n' "${id}" > "${test_root}/${role}.id"
done
docker create --name "${container_name}" "${images[3]}" /not-executed >/dev/null
for role in current rollback candidate; do
  mkdir "${test_root}/releases/${run_id}-${role}"
  printf 'disposable\n' > "${test_root}/releases/${run_id}-${role}/sentinel"
done
printf 'ARBUZAS_RELEASE_ID=%s-current\n' "${run_id}" > "${test_root}/releases/${run_id}-current/release.env"
ln -s "${test_root}/releases/${run_id}-current" "${test_root}/current"
python3 - "${test_root}" "${run_id}" <<'PY'
import json,os,sys,time
from pathlib import Path
root=Path(sys.argv[1]);run=sys.argv[2];now=int(time.time())
for role,age in [('current',100),('rollback',200),('candidate',300)]:
    os.utime(root/'releases'/f'{run}-{role}',(now-age,now-age))
state={}
for role in ['current','rollback','candidate','stopped']:
    state[(root/f'{role}.id').read_text().strip()]={'first_seen_unused_at':now-604801}
(root/'state.json').write_text(json.dumps({'version':1,'images':state})+'\n')
(root/'state.json').chmod(0o640)
PY
args=(--current-link "${test_root}/current" --releases-root "${test_root}/releases" --state-file "${test_root}/state.json" --grace-seconds 604800 --release-keep-per-family 0 --build-cache-until 876000h)
before_state="$(sha256sum "${test_root}/state.json")"
docker image ls -aq --no-trunc | sort -u > "${test_root}/images.before"
sudo -n "${binary}" "${args[@]}" --dry-run > "${test_root}/preview"
grep -Fq 'selected_image_count=1 ' "${test_root}/preview"
grep -Fxq "docker_gc: selected_images=${images[2]}" "${test_root}/preview"
grep -Fxq "docker_gc: selected_releases=${run_id}-candidate" "${test_root}/preview"
[[ "$(sha256sum "${test_root}/state.json")" == "${before_state}" ]]
printf 'Verified disposable targets: %s, %s\n' "${images[2]}" "${test_root}/releases/${run_id}-candidate"
sudo -n "${binary}" "${args[@]}" > "${test_root}/applied"
grep -Fq 'deleted_images=1 ' "${test_root}/applied"
grep -Fq 'deleted_releases=1' "${test_root}/applied"
docker image ls -aq --no-trunc | sort -u > "${test_root}/images.after"
[[ "$(comm -23 "${test_root}/images.before" "${test_root}/images.after")" == "${images[2]}" ]]
for index in 0 1 3 4; do docker image inspect "${images[index]}" >/dev/null; done
[[ -f "${test_root}/releases/${run_id}-current/sentinel" && -f "${test_root}/releases/${run_id}-rollback/sentinel" ]]
[[ ! -e "${test_root}/releases/${run_id}-candidate" ]]
[[ "$(stat -c '%a %u' "${test_root}/state.json")" == "640 $(id -u)" ]]
# Restart sees the completed deletion and may not repeat it or select newly seen images.
sudo -n "${binary}" "${args[@]}" > "${test_root}/restarted"
grep -Fq 'selected_image_count=0 ' "${test_root}/restarted"
grep -Fq 'deleted_releases=0' "${test_root}/restarted"
[[ "$(docker inspect --format '{{.State.Status}}' "${container_name}")" == created ]]
cat "${test_root}/preview" "${test_root}/applied" "${test_root}/restarted"
printf 'PASS: real image deletion, current/rollback/stopped protection, release deletion, preserved permissions and restart; only disposable targets removed\n'
