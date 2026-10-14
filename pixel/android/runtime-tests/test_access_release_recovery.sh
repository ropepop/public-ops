#!/usr/bin/env bash
set -euo pipefail
android="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
python3 "$android/../tools/go/tests/access_release_e2e.py" "$android/../tools/go/bin/pixel-runtime-cleanup"
python3 "$android/pixel-health/tests/access_stop_failure.py"
python3 "$android/../tools/go/tests/runtime_cleanup_preview.py" "$android/../tools/go/bin/pixel-runtime-cleanup"
