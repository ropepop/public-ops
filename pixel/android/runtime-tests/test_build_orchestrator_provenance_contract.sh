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
mkdir -p "$fixture/pixel/tools" "$fixture/pixel/android" "$fixture/tools/cloud"
cp "$BUILD_SCRIPT" "$fixture/pixel/tools/build_orchestrator_apk.sh"
printf 'pixel_environment() { :; }\n' > "$fixture/tools/cloud/env.sh"
cat > "$fixture/pixel/android/gradlew" <<'GRADLE'
#!/bin/sh
printf '%s\n' "$*" >> "$BUILD_ARGUMENTS_FILE"
GRADLE
chmod +x "$fixture/pixel/android/gradlew"
export BUILD_ARGUMENTS_FILE="$fixture/arguments"
for profile in fast standard full; do
  : > "$BUILD_ARGUMENTS_FILE"
  output="$(env -u OPS_ANDROID_KEYSTORE_FILE \
    ORCHESTRATOR_SOURCE_COMMIT=0123456789abcdef ORCHESTRATOR_SOURCE_DIRTY=false \
    /bin/bash "$fixture/pixel/tools/build_orchestrator_apk.sh" --profile "$profile")"
  case "$profile" in
    fast) expected='--no-daemon :app:assembleDebug' ;;
    standard) expected='--no-daemon test :app:assembleDebug' ;;
    full) expected=$'--no-daemon test\n--no-daemon :app:assembleDebug' ;;
  esac
  [[ "$(cat "$BUILD_ARGUMENTS_FILE")" == "$expected" ]] || {
    echo "FAIL: $profile build did not execute its Gradle tasks" >&2; exit 1;
  }
  grep -q '^Total timing: build_orchestrator=' <<< "$output"
done

echo "PASS: orchestrator provenance and unsigned Mac build profiles"
