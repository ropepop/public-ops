#!/usr/bin/env bash
set -euo pipefail

APK="${1:?APK path is required}"
SDK_ROOT="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-${HOME}/Library/Android/sdk}}"
APKSIGNER="${PIXEL_APKSIGNER:-${SDK_ROOT}/build-tools/34.0.0/apksigner}"
EXPECTED="0000000000000000000000000000000000000000000000000000000000000000"
[[ -x "${APKSIGNER}" ]] || { echo 'Pinned Android apksigner is unavailable' >&2; exit 2; }
certificate="$("${APKSIGNER}" verify --print-certs "${APK}")"
fingerprints="$(printf '%s\n' "${certificate}" | sed -n 's/^Signer #[0-9][0-9]* certificate SHA-256 digest: //p')"
[[ "${fingerprints}" == "${EXPECTED}" ]] || {
  echo 'APK signing certificate does not match the existing Pixel release' >&2
  exit 1
}
echo 'APK signing certificate matches the existing Pixel release'
