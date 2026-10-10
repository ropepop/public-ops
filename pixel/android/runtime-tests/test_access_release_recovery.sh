#!/usr/bin/env bash
set -euo pipefail
android="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
python3 "$android/pixel-health/tests/access_release_e2e.py" "$android/pixel-health/target/release/pixel-runtime-cleanup"
python3 "$android/pixel-health/tests/access_stop_failure.py"
python3 "$android/pixel-health/tests/runtime_cleanup_preview.py" "$android/pixel-health/target/release/pixel-runtime-cleanup"
