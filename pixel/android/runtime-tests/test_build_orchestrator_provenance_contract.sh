#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BUILD_SCRIPT="${REPO_ROOT}/tools/build_orchestrator_apk.sh"
ACTION_RESULT="${REPO_ROOT}/android/app/src/main/java/lv/jolkins/pixelorchestrator/app/OrchestratorActionResult.kt"
PROVENANCE_MODEL="${REPO_ROOT}/android/app/src/main/java/lv/jolkins/pixelorchestrator/app/OrchestratorReleaseProvenance.kt"

output="$(
  ORCHESTRATOR_RELEASE_ID="release-test-123" \
  ORCHESTRATOR_SOURCE_COMMIT="0123456789abcdef" \
  ORCHESTRATOR_SOURCE_DIRTY="false" \
  ORCHESTRATOR_BUILD_TIME="2026-07-10T10:00:00Z" \
    "${BUILD_SCRIPT}" --print-provenance
)"

for expected in \
  "ORCHESTRATOR_RELEASE_ID=release-test-123" \
  "ORCHESTRATOR_SOURCE_COMMIT=0123456789abcdef" \
  "ORCHESTRATOR_SOURCE_DIRTY=false" \
  "ORCHESTRATOR_BUILD_TIME=2026-07-10T10:00:00Z"
do
  if ! grep -Fxq "${expected}" <<<"${output}"; then
    echo "FAIL: missing provenance output: ${expected}" >&2
    exit 1
  fi
done

if ORCHESTRATOR_SOURCE_DIRTY="not-a-boolean" "${BUILD_SCRIPT}" --print-provenance >/dev/null 2>&1; then
  echo "FAIL: invalid dirty-state provenance was accepted" >&2
  exit 1
fi

if ! grep -Fq 'val releaseProvenance: OrchestratorReleaseProvenance' "${ACTION_RESULT}"; then
  echo "FAIL: action result does not carry release provenance" >&2
  exit 1
fi

for field in ORCHESTRATOR_RELEASE_ID ORCHESTRATOR_SOURCE_COMMIT ORCHESTRATOR_SOURCE_DIRTY ORCHESTRATOR_BUILD_TIME; do
  if ! grep -Fq "BuildConfig.${field}" "${PROVENANCE_MODEL}"; then
    echo "FAIL: release provenance model is missing ${field}" >&2
    exit 1
  fi
done

# Exercise the real build entrypoint with an unsigned local build. In macOS's
# Bash 3.2, expanding an empty array under nounset stops before Gradle runs.
fixture="$(mktemp -d "${TMPDIR:-/tmp}/pixel-build-wrapper.XXXXXX")"
trap 'rm -rf "$fixture"' EXIT
mkdir -p "$fixture/pixel/tools" "$fixture/pixel/android" "$fixture/tools/cloud" "$fixture/home"
cp "$BUILD_SCRIPT" "$fixture/pixel/tools/build_orchestrator_apk.sh"
cp "$REPO_ROOT/../tools/cloud/env.sh" "$fixture/tools/cloud/env.sh"
printf '\npixel_environment() { :; }\n' >> "$fixture/tools/cloud/env.sh"
cp "$REPO_ROOT/tools/verify_apk_signer.sh" "$fixture/pixel/tools/verify_apk_signer.sh"
cat > "$fixture/pixel/android/gradlew" <<'GRADLE'
#!/bin/sh
printf '%s\n' "$*" >> "$BUILD_ARGUMENTS_FILE"
if [ "${EXPECT_SIGNING:-0}" = 1 ]; then
  [ "${OPS_ANDROID_KEYSTORE_FILE:-}" -ef "$EXPECTED_KEYSTORE" ] &&
    [ "${OPS_ANDROID_KEYSTORE_PASSWORD:-}" = "$EXPECTED_PASSWORD" ] &&
    [ "${OPS_ANDROID_KEY_ALIAS:-}" = "$EXPECTED_ALIAS" ] &&
    [ "${OPS_ANDROID_KEY_PASSWORD:-}" = "$EXPECTED_KEY_PASSWORD" ] || {
      echo 'Approved signing inputs were not selected before Gradle' >&2; exit 1;
    }
  mkdir -p app/build/outputs/apk/debug
  printf 'disposable APK\n' > app/build/outputs/apk/debug/app-debug.apk
else
  [ -z "${OPS_ANDROID_KEYSTORE_FILE+x}${OPS_ANDROID_KEYSTORE_PASSWORD+x}${OPS_ANDROID_KEY_ALIAS+x}${OPS_ANDROID_KEY_PASSWORD+x}" ] || exit 1
fi
GRADLE
chmod +x "$fixture/pixel/android/gradlew"
export BUILD_ARGUMENTS_FILE="$fixture/arguments"
fixture_environment=(env)
for input in OPS_ANDROID_KEYSTORE_FILE OPS_ANDROID_KEYSTORE_PASSWORD OPS_ANDROID_KEY_ALIAS OPS_ANDROID_KEY_PASSWORD \
  OPS_ANDROID_KEYSTORE_PASSWORD_FILE OPS_ANDROID_KEY_ALIAS_FILE OPS_ANDROID_KEY_PASSWORD_FILE; do
  fixture_environment+=(-u "$input")
done
fixture_environment+=(HOME="$fixture/home" ORCHESTRATOR_SOURCE_COMMIT=0123456789abcdef ORCHESTRATOR_SOURCE_DIRTY=false)
run_fixture_build() {
  local profile="$1"
  shift
  "${fixture_environment[@]}" "$@" /bin/bash "$fixture/pixel/tools/build_orchestrator_apk.sh" --profile "$profile"
}
for profile in fast standard full; do
  : > "$BUILD_ARGUMENTS_FILE"
  output="$(run_fixture_build "$profile")"
  case "$profile" in
    fast) expected='--no-daemon :app:assembleDebug' ;;
    standard) expected='--no-daemon :runtime-core:test :app:testDebugUnitTest :app:assembleDebug' ;;
    full) expected=$'--no-daemon test\n--no-daemon :app:assembleDebug' ;;
  esac
  [[ "$(cat "$BUILD_ARGUMENTS_FILE")" == "$expected" ]] || {
    echo "FAIL: $profile build did not execute its Gradle tasks" >&2; exit 1;
  }
  grep -q '^Total timing: build_orchestrator=' <<< "$output"
done

# Direct builds select only their approved repository signer inputs. The fake
# Gradle boundary checks their delivery; the real verifier still rejects another signer.
credentials="$fixture/tools/cloud/credentials"
mkdir -p "$credentials"
printf 'disposable keystore\n' > "$credentials/OPS_ANDROID_KEYSTORE"
printf 'disposable password\n' > "$credentials/OPS_ANDROID_KEYSTORE_PASSWORD"
printf 'disposable alias\n' > "$credentials/OPS_ANDROID_KEY_ALIAS"
printf 'disposable key password\n' > "$credentials/OPS_ANDROID_KEY_PASSWORD"
cat > "$fixture/apksigner" <<'SIGNER'
#!/bin/sh
[ "$1" = verify ] && [ "$2" = --print-certs ] && [ -s "$3" ] || exit 1
printf 'signer\n' >> "$BUILD_ARGUMENTS_FILE"
printf 'Signer #1 certificate SHA-256 digest: %s\n' "$FIXTURE_CERTIFICATE"
SIGNER
chmod +x "$fixture/apksigner"
signing_environment=(EXPECT_SIGNING=1 EXPECTED_KEYSTORE="$credentials/OPS_ANDROID_KEYSTORE"
  EXPECTED_PASSWORD='disposable password' EXPECTED_ALIAS='disposable alias' EXPECTED_KEY_PASSWORD='disposable key password'
  PIXEL_APKSIGNER="$fixture/apksigner" FIXTURE_CERTIFICATE=a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9)
: > "$BUILD_ARGUMENTS_FILE"
output="$(run_fixture_build standard "${signing_environment[@]}")"
[[ "$(cat "$BUILD_ARGUMENTS_FILE")" == $'--no-daemon :runtime-core:test :app:testDebugUnitTest :app:assembleDebug\nsigner' ]] || exit 1
grep -Fxq 'APK signing certificate matches the existing Pixel release' <<< "$output"

# Malformed signing inputs stop before Gradle, while provenance-only output
# returns without reading them.
: > "$credentials/OPS_ANDROID_KEYSTORE"
: > "$BUILD_ARGUMENTS_FILE"
"${fixture_environment[@]}" /bin/bash "$fixture/pixel/tools/build_orchestrator_apk.sh" --print-provenance > "$fixture/provenance.log"
[[ ! -s "$BUILD_ARGUMENTS_FILE" ]] && grep -Fxq 'ORCHESTRATOR_SOURCE_DIRTY=false' "$fixture/provenance.log" || exit 1
if run_fixture_build standard "${signing_environment[@]}" > "$fixture/rejected.log" 2>&1; then
  echo 'FAIL: empty signing input reached the build' >&2; exit 1
fi
[[ ! -s "$BUILD_ARGUMENTS_FILE" ]] || { echo 'FAIL: rejected signing input started Gradle' >&2; exit 1; }
printf 'disposable keystore\n' > "$credentials/OPS_ANDROID_KEYSTORE"
: > "$BUILD_ARGUMENTS_FILE"
if run_fixture_build standard "${signing_environment[@]}" FIXTURE_CERTIFICATE=another-signer > "$fixture/signer-rejected.log" 2>&1; then
  echo 'FAIL: another APK signer was accepted' >&2; exit 1
fi
[[ "$(cat "$BUILD_ARGUMENTS_FILE")" == $'--no-daemon :runtime-core:test :app:testDebugUnitTest :app:assembleDebug\nsigner' ]] || exit 1
grep -Fxq 'APK signing certificate does not match the existing Pixel release' "$fixture/signer-rejected.log"

echo "PASS: orchestrator provenance, build profiles and direct signer input boundary"
