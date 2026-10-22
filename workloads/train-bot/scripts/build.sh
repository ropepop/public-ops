#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mode="${1:-native}"
output="${2:-$ROOT/bin}"
[[ $# -eq 0 ]] || shift
[[ $# -eq 0 ]] || shift
programs=("$@")
[[ ${#programs[@]} -gt 0 ]] || programs=(train-bot train-scrape train-bundle)
case "$mode" in native|linux) ;; *) echo 'usage: build.sh native|linux OUTPUT_DIR [train-bot|train-scrape|train-bundle ...]' >&2; exit 2 ;; esac
for program in "${programs[@]}"; do
  case "$program" in train-bot|train-scrape|train-bundle) ;; *) echo 'Unsupported Train program' >&2; exit 2 ;; esac
done
mkdir -p "$output"
output="$(cd "$output" && pwd -P)"
stage="$(mktemp -d "${TMPDIR:-/tmp}/train-go-source.XXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
tar -C "${ROOT%/*}" --exclude='*/bin' --exclude='*/target' --exclude='*/node_modules' --exclude='*/.artifacts' --exclude='train-bot/internal/web/static/live-client.js' -cf - \
  train-bot/go.mod train-bot/go.sum train-bot/cmd train-bot/internal train-bot/scripts/ldflags.sh \
  shared-go shared-web/transit.js shared-web/transit.css | tar -C "$stage" -xf -
cp "$stage/shared-web/transit.js" "$stage/shared-web/transit.css" "$stage/train-bot/internal/web/static/"
export GOTOOLCHAIN=go1.26.10 GOENV=off CGO_ENABLED=0 GOFLAGS= GOWORK=off GOAMD64=v1 GOMAXPROCS=2
if [[ "$mode" == linux ]]; then export GOOS=linux GOARCH=amd64; else unset GOOS GOARCH; fi
for program in "${programs[@]}"; do
  package="./cmd/$program"
  [[ "$program" != train-bot ]] || package=./cmd/bot
  if [[ "$program" == train-bot ]]; then
    (cd "$stage/train-bot" && "$ROOT/scripts/ldflags.sh" --go go build -mod=readonly -p=1 -buildvcs=false -trimpath -o "$output/$program" "$package")
  else
    (cd "$stage/train-bot" && go build -mod=readonly -p=1 -buildvcs=false -trimpath -ldflags='-s -w' -o "$output/$program" "$package")
  fi
done
