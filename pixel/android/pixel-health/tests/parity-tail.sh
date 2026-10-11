#!/usr/bin/env bash
# Shared tail for the existing parity owners. Not a run-*.sh owner.
pixel_parity_finish() {
  local init="$1"
  shift
  if [[ "${PIXEL_PARITY_PREPARE_ONLY:-0}" == 1 ]]; then
    [[ -f "$init" && ! -L "$init" && -r "$init" ]] || return 1
    printf 'PIXEL_PARITY_INIT_SCRIPT=%s\n' "$(cd "$(dirname "$init")" && pwd)/$(basename "$init")"
    return 0
  fi
  ./gradlew "$@" --init-script "$init"
}
