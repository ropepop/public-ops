#!/usr/bin/env bash
# Candidate for the release owner to run on Linux; never pulls/builds/removes images.
set -euo pipefail
binary="${1:?pass the already built host-native Docker GC executable}"
image="${2:?pass an existing external shell image, e.g. debian:13-slim}"
[[ "$(uname -s)" == Linux && -r /proc/self/mountinfo && -x "${binary}" ]]
[[ "${image}" != example.invalid/* ]]
docker image inspect "${image}" >/dev/null
[[ "$(docker image inspect --format '{{len .Config.Volumes}}' "${image}")" == 0 ]]
sudo -n true

test_root="$(mktemp -d /tmp/arbuzas-gc-bind-fixture.XXXXXX)"
run_id="gc-bind-$(date -u +%Y%m%dT%H%M%SZ)-$$"
container="${run_id}-old"
owner_label=id.lv.jolkins.gc-retained-fixture
images_before="$(docker image ls --all --no-trunc --format '{{.Repository}}|{{.Tag}}|{{.ID}}' | LC_ALL=C sort)"
containers_before="$(docker ps -a --no-trunc --format '{{.ID}}|{{.Image}}|{{.Names}}' | LC_ALL=C sort)"
cleanup() {
  local status="$?"
  local owned=""
  owned="$(docker inspect --format "{{index .Config.Labels \"${owner_label}\"}}" "${container}" 2>/dev/null || true)"
  if [[ "${owned}" == "${run_id}" ]]; then
    docker rm -f "${container}" >/dev/null || status=1
  fi
  rm -rf -- "${test_root}"
  return "${status}"
}
trap cleanup EXIT
mkdir "${test_root}/releases"
release_ids=()
for index in $(seq 0 13); do
  printf -v day '%02d' "$((index + 1))"
  release="202001${day}T000000Z-${run_id}"
  release_ids+=("${release}")
  mkdir -p "${test_root}/releases/${release}/generated"
  printf '%s\n' "${release}" > "${test_root}/releases/${release}/generated/marker"
  printf 'ARBUZAS_RELEASE_ID=%s\n' "${release}" > "${test_root}/releases/${release}/release.env"
  touch -d "@${index}" "${test_root}/releases/${release}"
done
old="${release_ids[0]}"
current="${release_ids[13]}"
ln -s "${test_root}/releases/${old}" "${test_root}/current"
docker run -d --pull=never --name "${container}" --label "${owner_label}=${run_id}" \
  --network none --read-only --cap-drop ALL --pids-limit 16 --memory 16m --user 0:0 \
  --mount "type=bind,src=${test_root}/current/generated/marker,dst=/fixture-marker,readonly" \
  --entrypoint /bin/sh "${image}" -c 'exec sleep 600' >/dev/null
[[ "$(docker inspect --format '{{.State.Running}}' "${container}")" == true ]]
[[ "$(docker inspect --format '{{(index .Mounts 0).Source}}' "${container}")" == "${test_root}/current/generated/marker" ]]
ln -sfn "${test_root}/releases/${current}" "${test_root}/current"
[[ "$(docker exec "${container}" cat /fixture-marker)" == "${old}" ]]
[[ "$(cat "${test_root}/current/generated/marker")" == "${current}" ]]
pid="$(docker inspect --format '{{.State.Pid}}' "${container}")"
[[ "${pid}" =~ ^[1-9][0-9]*$ ]]
[[ "$(sudo -n stat -Lc '%d:%i' "/proc/${pid}/root/fixture-marker")" == "$(stat -Lc '%d:%i' "${test_root}/releases/${old}/generated/marker")" ]]
printf '{"version":1,"images":{}}\n' > "${test_root}/state.json"
chmod 0640 "${test_root}/state.json"
metadata_before="$(stat -c '%a:%u:%g' "${test_root}/state.json")"
state_before="$(sha256sum "${test_root}/state.json")"
containers_during="$(docker ps -a --no-trunc --format '{{.ID}}|{{.Image}}|{{.Names}}' | LC_ALL=C sort)"
args=(--current-link "${test_root}/current" --releases-root "${test_root}/releases" \
  --state-file "${test_root}/state.json" --grace-seconds 604800 \
  --release-keep-per-family 10 --build-cache-until 876000h)
sudo -n "${binary}" "${args[@]}" --dry-run > "${test_root}/preview"
grep -Fq 'selected_image_count=0 ' "${test_root}/preview"
grep -Fq 'selected_release_count=3 ' "${test_root}/preview" || {
  cat "${test_root}/preview"
  printf 'FAIL: cleanup preview did not retain the mounted oldest bundle\n' >&2
  exit 1
}
[[ "$(sha256sum "${test_root}/state.json")" == "${state_before}" ]]
sudo -n "${binary}" "${args[@]}" > "${test_root}/applied"
grep -Fq 'selected_image_count=0 ' "${test_root}/applied"
grep -Fq 'deleted_images=0 ' "${test_root}/applied"
grep -Fq 'deleted_releases=3' "${test_root}/applied"
[[ -f "${test_root}/releases/${old}/generated/marker" && -f "${test_root}/releases/${current}/generated/marker" ]]
for index in 1 2 3; do [[ ! -e "${test_root}/releases/${release_ids[index]}" ]]; done
[[ "$(stat -c '%a:%u:%g' "${test_root}/state.json")" == "${metadata_before}" ]]
[[ "$(docker exec "${container}" cat /fixture-marker)" == "${old}" ]]
sudo -n "${binary}" "${args[@]}" > "${test_root}/retry"
grep -Fq 'selected_image_count=0 ' "${test_root}/retry"
grep -Fq 'deleted_images=0 ' "${test_root}/retry"
grep -Fq 'deleted_releases=0' "${test_root}/retry"
[[ "$(docker ps -a --no-trunc --format '{{.ID}}|{{.Image}}|{{.Names}}' | LC_ALL=C sort)" == "${containers_during}" ]]
[[ "$(docker image ls --all --no-trunc --format '{{.Repository}}|{{.Tag}}|{{.ID}}' | LC_ALL=C sort)" == "${images_before}" ]]
sha256sum "${binary}"
cat "${test_root}/preview" "${test_root}/applied" "${test_root}/retry"
cleanup
trap - EXIT
[[ ! -e "${test_root}" ]]
[[ "$(docker ps -a --no-trunc --format '{{.ID}}|{{.Image}}|{{.Names}}' | LC_ALL=C sort)" == "${containers_before}" ]]
[[ "$(docker image ls --all --no-trunc --format '{{.Repository}}|{{.Tag}}|{{.ID}}' | LC_ALL=C sort)" == "${images_before}" ]]
printf 'PASS: real retained bind survives advanced current and fourteen bundles; only three owned unused directories removed; no image deletion; complete inventories and cleanup verified\n'
