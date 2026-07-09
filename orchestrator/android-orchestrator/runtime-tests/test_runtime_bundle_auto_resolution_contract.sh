#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
PACKAGE_SCRIPT="${REPO_ROOT}/scripts/android/package_runtime_bundle.sh"
TMP_ROOT="$(mktemp -d)"
trap 'rm -rf "${TMP_ROOT}"' EXIT

if ! rg -Fq -- '--print-inputs' "${PACKAGE_SCRIPT}"; then
  echo "FAIL: package_runtime_bundle.sh missing --print-inputs mode" >&2
  exit 1
fi

for env_name in \
  PIXEL_RUNTIME_ROOTFS_TARBALL \
  PIXEL_RUNTIME_DROPBEAR_ARTIFACT_DIR \
  PIXEL_RUNTIME_TAILSCALE_BUNDLE; do
  if ! rg -Fq "${env_name}" "${PACKAGE_SCRIPT}"; then
    echo "FAIL: package_runtime_bundle.sh missing ${env_name} override" >&2
    exit 1
  fi
done

if rg -Fq 'runtime-local/*/artifacts/adguardhome-rootfs-arm64.tar' "${PACKAGE_SCRIPT}"; then
  echo "FAIL: package_runtime_bundle.sh still auto-discovers rootfs tarballs from runtime-local artifacts" >&2
  exit 1
fi

if ! rg -Fq 'dns-runtime-assets' "${PACKAGE_SCRIPT}"; then
  echo "FAIL: package_runtime_bundle.sh missing dns-runtime-assets bundle output" >&2
  exit 1
fi

for required in 'create_deterministic_tar' 'create_deterministic_tar "${dns_bundle_stage}" "${DNS_RUNTIME_ASSETS_OUT}"' 'create_deterministic_tar "${bundle_stage}" "${DROPBEAR_BUNDLE_OUT}"'; do
  if ! rg -Fq "${required}" "${PACKAGE_SCRIPT}"; then
    echo "FAIL: package_runtime_bundle.sh missing deterministic tar contract fragment ${required}" >&2
    exit 1
  fi
done

help_output="$(bash "${PACKAGE_SCRIPT}" --help)"
for required in '--rootfs-tarball' '--dropbear-artifact-dir' '--tailscale-bundle' '--platform-only' '--print-inputs'; do
  if ! grep -Fq -- "${required}" <<<"${help_output}"; then
    echo "FAIL: package_runtime_bundle.sh --help missing ${required}" >&2
    exit 1
  fi
done

rootfs_file="${TMP_ROOT}/adguardhome-rootfs-arm64.tar"
dropbear_dir="${TMP_ROOT}/dropbear"
tailscale_bundle="${TMP_ROOT}/tailscale-bundle.tar"
train_bundle="${TMP_ROOT}/train-bot-bundle.tar"
satiksme_bundle="${TMP_ROOT}/satiksme-bot-bundle.tar"
site_notifier_bundle="${TMP_ROOT}/site-notifier-bundle.tar"
subscription_bundle="${TMP_ROOT}/subscription-bot-bundle.tar"
printf 'rootfs' > "${rootfs_file}"
mkdir -p "${dropbear_dir}"
printf 'dropbear' > "${dropbear_dir}/dropbearmulti"
chmod +x "${dropbear_dir}/dropbearmulti"
printf 'tailscale' > "${tailscale_bundle}"
printf 'train' > "${train_bundle}"
printf 'satiksme' > "${satiksme_bundle}"
printf 'site' > "${site_notifier_bundle}"
printf 'subscription' > "${subscription_bundle}"

print_inputs_output="$(
  PIXEL_RUNTIME_ROOTFS_TARBALL="${rootfs_file}" \
  PIXEL_RUNTIME_DROPBEAR_ARTIFACT_DIR="${dropbear_dir}" \
  PIXEL_RUNTIME_TAILSCALE_BUNDLE="${tailscale_bundle}" \
  bash "${PACKAGE_SCRIPT}" --platform-only --print-inputs
)"

if ! grep -Fq "ROOTFS_TARBALL=${rootfs_file}" <<<"${print_inputs_output}"; then
  echo "FAIL: package_runtime_bundle.sh did not honor explicit rootfs input" >&2
  exit 1
fi

fast_selected_output="$(
  env -u PIXEL_RUNTIME_TRAIN_BOT_BUNDLE \
    -u PIXEL_RUNTIME_SATIKSME_BOT_BUNDLE \
    -u PIXEL_RUNTIME_SITE_NOTIFIER_BUNDLE \
    -u PIXEL_RUNTIME_SUBSCRIPTION_BOT_BUNDLE \
    PIXEL_RUNTIME_ROOTFS_TARBALL="${rootfs_file}" \
    PIXEL_RUNTIME_DROPBEAR_ARTIFACT_DIR="${dropbear_dir}" \
    PIXEL_RUNTIME_TAILSCALE_BUNDLE="${tailscale_bundle}" \
    bash "${PACKAGE_SCRIPT}" --train-bot-bundle "${train_bundle}" --print-inputs
)"

if ! grep -Fq "TRAIN_BOT_BUNDLE=${train_bundle}" <<<"${fast_selected_output}"; then
  echo "FAIL: fast packaging did not retain the explicitly selected workload" >&2
  exit 1
fi
for empty_input in SATIKSME_BOT_BUNDLE SITE_NOTIFIER_BUNDLE SUBSCRIPTION_BOT_BUNDLE; do
  if ! grep -Fxq "${empty_input}=" <<<"${fast_selected_output}"; then
    echo "FAIL: fast packaging should not resolve unselected ${empty_input}" >&2
    exit 1
  fi
done

fast_bundle_dir="${TMP_ROOT}/fast-bundle"
PIXEL_RUNTIME_ROOTFS_TARBALL="${rootfs_file}" \
  PIXEL_RUNTIME_DROPBEAR_ARTIFACT_DIR="${dropbear_dir}" \
  PIXEL_RUNTIME_TAILSCALE_BUNDLE="${tailscale_bundle}" \
  bash "${PACKAGE_SCRIPT}" \
    --train-bot-bundle "${train_bundle}" \
    --manifest-version fast-selected \
    --out-dir "${fast_bundle_dir}" >/dev/null

python3 - "${fast_bundle_dir}/runtime-manifest.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    artifacts = {artifact["id"] for artifact in json.load(handle)["artifacts"]}

expected = {
    "adguardhome-rootfs",
    "dns-runtime-assets",
    "dropbear-bundle",
    "tailscale-bundle",
    "train-bot-bundle",
}
if artifacts != expected:
    raise SystemExit(f"fast bundle selected unexpected artifacts: {sorted(artifacts)}")
PY

strict_selected_output="$(
  PIXEL_RUNTIME_ROOTFS_TARBALL="${rootfs_file}" \
  PIXEL_RUNTIME_DROPBEAR_ARTIFACT_DIR="${dropbear_dir}" \
  PIXEL_RUNTIME_TAILSCALE_BUNDLE="${tailscale_bundle}" \
  PIXEL_RUNTIME_TRAIN_BOT_BUNDLE="${train_bundle}" \
  PIXEL_RUNTIME_SATIKSME_BOT_BUNDLE="${satiksme_bundle}" \
  PIXEL_RUNTIME_SITE_NOTIFIER_BUNDLE="${site_notifier_bundle}" \
  PIXEL_RUNTIME_SUBSCRIPTION_BOT_BUNDLE="${subscription_bundle}" \
  bash "${PACKAGE_SCRIPT}" --full --print-inputs
)"
for expected in \
  "TRAIN_BOT_BUNDLE=${train_bundle}" \
  "SATIKSME_BOT_BUNDLE=${satiksme_bundle}" \
  "SITE_NOTIFIER_BUNDLE=${site_notifier_bundle}" \
  "SUBSCRIPTION_BOT_BUNDLE=${subscription_bundle}"; do
  if ! grep -Fqx "${expected}" <<<"${strict_selected_output}"; then
    echo "FAIL: strict packaging did not retain complete workload selection: ${expected}" >&2
    exit 1
  fi
done

missing_rootfs_log="${TMP_ROOT}/missing-rootfs.log"
set +e
bash "${PACKAGE_SCRIPT}" --platform-only --print-inputs >"${missing_rootfs_log}" 2>&1
missing_rootfs_rc=$?
set -e

if [[ "${missing_rootfs_rc}" == "0" ]]; then
  echo "FAIL: package_runtime_bundle.sh succeeded without an explicit rootfs tarball" >&2
  cat "${missing_rootfs_log}" >&2
  exit 1
fi

if ! grep -Fq 'Missing rootfs tarball' "${missing_rootfs_log}"; then
  echo "FAIL: package_runtime_bundle.sh missing explicit-rootfs failure message" >&2
  cat "${missing_rootfs_log}" >&2
  exit 1
fi

echo "PASS: runtime bundle packaging requires an explicit rootfs input and emits dns runtime assets"
