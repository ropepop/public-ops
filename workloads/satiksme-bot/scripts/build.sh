#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mode="${1:-native}"
output="${2:-$ROOT/bin}"
[[ $# -eq 0 ]] || shift
[[ $# -eq 0 ]] || shift
programs=("$@")
[[ ${#programs[@]} -gt 0 ]] || programs=(satiksme-server satiksme-catalog satiksme-live satiksme-analyzer satiksme-mtproto satiksme-chat-analyzer-session)
case "$mode" in native|linux) ;; *) echo 'usage: build.sh native|linux OUTPUT_DIR [satiksme-server|satiksme-catalog|satiksme-live|satiksme-analyzer|satiksme-mtproto|satiksme-chat-analyzer-session ...]' >&2; exit 2 ;; esac
for program in "${programs[@]}"; do
  case "$program" in satiksme-server|satiksme-catalog|satiksme-live|satiksme-analyzer|satiksme-mtproto|satiksme-chat-analyzer-session) ;; *) echo 'Unsupported Satiksme program' >&2; exit 2 ;; esac
done
mkdir -p "$output"
output="$(cd "$output" && pwd -P)"
stage="$(mktemp -d "${TMPDIR:-/tmp}/satiksme-go-source.XXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
tar -C "${ROOT%/*}" --exclude='*/bin' --exclude='*/target' --exclude='*/node_modules' --exclude='*/.artifacts' -cf - \
  satiksme-bot/go.mod satiksme-bot/go.sum satiksme-bot/cmd satiksme-bot/internal satiksme-bot/scripts/ldflags.sh \
  shared-go shared-web/transit.js shared-web/transit.css | tar -C "$stage" -xf -
cp "$stage/shared-web/transit.js" "$stage/shared-web/transit.css" "$stage/satiksme-bot/internal/web/static/"
export GOTOOLCHAIN=go1.27.3 GOENV=off CGO_ENABLED=0 GOFLAGS= GOWORK=off GOAMD64=v1 GOMAXPROCS=2
if [[ "$mode" == linux ]]; then export GOOS=linux GOARCH=amd64; else unset GOOS GOARCH; fi
for program in "${programs[@]}"; do
  package="./cmd/$program"
  case "$program" in
    satiksme-mtproto) package=./cmd/mtproto-adapter ;;
    satiksme-chat-analyzer-session) package=./cmd/chat-analyzer-session ;;
  esac
  (cd "$stage/satiksme-bot" && "$ROOT/scripts/ldflags.sh" --go go build -mod=readonly -p=1 -buildvcs=false -trimpath -tags=timetzdata -o "$output/$program" "$package")
done
