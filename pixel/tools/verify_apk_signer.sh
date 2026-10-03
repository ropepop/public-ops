#!/usr/bin/env bash
set -euo pipefail

APK="${1:?APK path is required}"
SDK_ROOT="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-${HOME}/Library/Android/sdk}}"
APKSIGNER="${PIXEL_APKSIGNER:-${SDK_ROOT}/build-tools/34.0.0/apksigner}"
EXPECTED="a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9"
[[ -x "${APKSIGNER}" ]] || { echo 'Pinned Android apksigner is unavailable' >&2; exit 2; }
certificate="$("${APKSIGNER}" verify --print-certs "${APK}")"
fingerprints="$(printf '%s\n' "${certificate}" | sed -n 's/^Signer #[0-9][0-9]* certificate SHA-256 digest: //p')"
[[ "${fingerprints}" == "${EXPECTED}" ]] || {
  echo 'APK signing certificate does not match the existing Pixel release' >&2
  exit 1
}
echo 'APK signing certificate matches the existing Pixel release'
