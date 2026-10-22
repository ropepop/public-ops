#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PIXEL_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
PROJECT_ROOT="${SCRIPT_DIR}/go"
OUTPUT="${1:-${PIXEL_ROOT}/android/app/build/generated/ticketRootKeyboardAssets/ticket-root-keyboard}"
case "${OUTPUT}" in /*) ;; *) OUTPUT="${PWD}/${OUTPUT}" ;; esac

case "$(uname -s)" in
  Darwin|Linux) ;;
  *) echo "unsupported build host: $(uname -s)" >&2; exit 2 ;;
esac

command -v go >/dev/null 2>&1 || { echo "Go not found" >&2; exit 2; }
mkdir -p "$(dirname "${OUTPUT}")"
cd "${PROJECT_ROOT}"
GOENV=off GOFLAGS= GOWORK=off GOTOOLCHAIN=go1.26.10 GOMAXPROCS=2 \
  CGO_ENABLED=0 GOOS=android GOARCH=arm64 \
  go build -mod=readonly -p=1 -trimpath -buildvcs=false -buildmode=pie \
    -ldflags='-s -w' -o "${OUTPUT}" ./cmd/ticket-root-keyboard
chmod 0755 "${OUTPUT}"
