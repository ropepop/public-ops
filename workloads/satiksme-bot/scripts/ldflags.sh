#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ $# -ge 3 && "$1" == --go && "$3" == build ]]; then
  compiler="$2"
  shift 3
  commit="${ARBUZAS_RELEASE_SOURCE_COMMIT:-}"
  dirty="${ARBUZAS_RELEASE_SOURCE_DIRTY:-}"
  if [[ -z "$commit" || -z "$dirty" ]]; then
    git_commit=nogit
    git_dirty=unknown
    if git -C "$ROOT_DIR" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
      git_commit="$(git -C "$ROOT_DIR" rev-parse --short=12 HEAD 2>/dev/null || printf 'nogit')"
      if git -C "$ROOT_DIR" diff --quiet --ignore-submodules HEAD --; then git_dirty=clean; else git_dirty=dirty; fi
    fi
    commit="${commit:-$git_commit}"
    dirty="${dirty:-$git_dirty}"
  fi
  case "$dirty" in clean|dirty|unknown) ;; false|0|no) dirty=clean ;; *) dirty=dirty ;; esac
  release="${ARBUZAS_RELEASE_ID:-unknown}"
  source="${ARBUZAS_RELEASE_SOURCE_SHA256:-unknown}"
  # Go linker arguments are public release facts, never runtime configuration.
  [[ "$commit" =~ ^[A-Za-z0-9._-]+$ && "$release" =~ ^[A-Za-z0-9._-]+$ && "$source" =~ ^[A-Za-z0-9._-]+$ ]] || { echo 'Invalid public build metadata' >&2; exit 2; }
  built="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  package=satiksmebot/internal/version
  flags="-s -w -X ${package}.Commit=${commit} -X ${package}.BuildTime=${built} -X ${package}.Dirty=${dirty} -X ${package}.ReleaseID=${release} -X ${package}.SourceSHA256=${source}"
  exec "$compiler" build -ldflags "$flags" "$@"
fi
mkdir -p "$ROOT_DIR/rust/target"
metadata="$(mktemp "$ROOT_DIR/rust/target/.metadata.XXXXXX")"
trap 'rm -f "$metadata"' EXIT
rustc "$ROOT_DIR/rust/build.rs" -o "$metadata"
exec "$metadata" --metadata-wrapper "$ROOT_DIR" "$0" "$@"
