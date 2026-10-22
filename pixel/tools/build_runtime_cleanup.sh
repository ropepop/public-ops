#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PIXEL_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
PROJECT_ROOT="${SCRIPT_DIR}/go"
OUTPUT="${1:-${PIXEL_ROOT}/android/app/build/generated/pixelRuntimeCleanupAsset/pixel-runtime-cleanup}"

command -v go >/dev/null 2>&1 || { echo "Go not found" >&2; exit 2; }
mkdir -p "$(dirname "${OUTPUT}")"
cd "${PROJECT_ROOT}"
GOENV=off GOWORK=off GOTOOLCHAIN=go1.26.10 CGO_ENABLED=0 GOOS=android GOARCH=arm64 \
  go build -mod=readonly -trimpath -buildvcs=false -buildmode=pie \
    -ldflags='-s -w' -o "${OUTPUT}" ./cmd/pixel-runtime-cleanup
chmod 0755 "${OUTPUT}"
