#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
profile="${1:-jvm}"
case "$profile" in jvm|apk) ;; *) echo 'Usage: bash tools/cloud/setup.sh [jvm|apk]' >&2; exit 2 ;; esac
for tool in git python3 java cargo rustc; do
  command -v "$tool" >/dev/null || { echo "Missing prerequisite: $tool" >&2; exit 1; }
done
if [[ "$profile" == apk ]]; then
  command -v rustup >/dev/null || { echo "Missing prerequisite: rustup" >&2; exit 1; }
  : "${ANDROID_SDK_ROOT:=${ANDROID_HOME:-$HOME/Library/Android/sdk}}"
  [[ -d "$ANDROID_SDK_ROOT/platforms/android-35" ]] || { echo 'Set ANDROID_SDK_ROOT to SDK 35' >&2; exit 1; }
  [[ -n "${ANDROID_NDK_HOME:-}" && -d "$ANDROID_NDK_HOME" ]] || { echo 'Set ANDROID_NDK_HOME to the installed verified NDK' >&2; exit 1; }
  [[ "$(rustup target list --installed)" == *aarch64-linux-android* ]] || { echo 'Install the aarch64-linux-android Rust target in environment provisioning' >&2; exit 1; }
  cargo fetch --locked --manifest-path orchestrator/android-orchestrator/ticket-root-keyboard/Cargo.toml
fi
cargo fetch --locked --manifest-path orchestrator/android-orchestrator/pixel-health/Cargo.toml
(cd orchestrator/android-orchestrator && ./gradlew :core-config:testClasses :health:testClasses :root-exec:testClasses :runtime-installer:testClasses :supervisor:testClasses)
echo "Dependencies prepared for $profile. Build-only checks do not require sibling Ops; no mirror/device action performed."
