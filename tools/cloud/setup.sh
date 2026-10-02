#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
# Provision system tools in provider setup; never install/change the Mac or access production here.
for tool in python3 git gh bash make node npm cargo rustc; do
  command -v "$tool" >/dev/null || { echo "Missing prerequisite: $tool; see docs/runbooks/CLOUD_DEVELOPMENT.md" >&2; exit 1; }
done
if [[ -d workloads/ticket-remote ]]; then
  command -v go >/dev/null || { echo 'Missing Go prerequisite' >&2; exit 1; }
  command -v spacetime >/dev/null || [[ -x "$HOME/.local/bin/spacetime" ]] || { echo 'Missing Spacetime CLI prerequisite' >&2; exit 1; }
else
  command -v java >/dev/null || { echo 'Missing Java 17 prerequisite' >&2; exit 1; }
  : "${ANDROID_SDK_ROOT:=${ANDROID_HOME:-$HOME/Library/Android/sdk}}"
  [[ -d "$ANDROID_SDK_ROOT/platforms/android-35" ]] || { echo 'Missing Android SDK 35; set ANDROID_SDK_ROOT' >&2; exit 1; }
  [[ -n "${ANDROID_NDK_HOME:-}" && -d "$ANDROID_NDK_HOME" ]] || { echo 'Set ANDROID_NDK_HOME to the installed, verified NDK' >&2; exit 1; }
fi
# Only tracked active manifests; excludes outputs, mirrors and historical archives.
git ls-files -z '**/package-lock.json' | while IFS= read -r -d '' manifest; do
  case "$manifest" in archive/*|output/*) continue ;; esac
  (cd "$(dirname "$manifest")" && npm ci --ignore-scripts --no-audit --no-fund)
done
git ls-files -z '**/Cargo.lock' | while IFS= read -r -d '' lock; do
  case "$lock" in archive/*|output/*) continue ;; esac
  manifest="$(dirname "$lock")/Cargo.toml"
  [[ ! -f "$manifest" ]] || cargo fetch --locked --manifest-path "$manifest"
done
echo 'Dependency preparation complete. No credentials, hosts or devices configured.'
