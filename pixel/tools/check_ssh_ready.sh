#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./transport.sh
source "${SCRIPT_DIR}/transport.sh"

PIXEL_TRANSPORT="ssh"
QUIET=0

usage() {
  cat <<'USAGE'
Usage: check_ssh_ready.sh [options]

Options:
  --ssh-host IP      Tailscale or SSH host/IP
  --ssh-port PORT    SSH port (default: 2222)
  --quiet            only use the exit code
  -h, --help         show help
USAGE
}

emit() {
  if (( QUIET == 0 )); then
    printf '%s\n' "$1"
  fi
}

ready="false"
remote_probe_output=""

while (( $# > 0 )); do
  if pixel_transport_parse_arg "$1" "${2:-}"; then
    shift "${PIXEL_TRANSPORT_PARSE_CONSUMED}"
    continue
  fi

  case "$1" in
    --quiet)
      QUIET=1
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

if remote_probe_output="$(pixel_transport_host_ssh_ready 2>/dev/null)"; then
  ready="true"
fi

emit "ssh_host_set=$([[ -n "${PIXEL_SSH_HOST:-}" ]] && printf true || printf false)"
emit "ssh_host=${PIXEL_SSH_HOST:-unset}"
emit "ssh_port=${PIXEL_SSH_PORT}"

if [[ -n "${remote_probe_output}" ]]; then
  while IFS= read -r line; do
    [[ -n "${line}" ]] || continue
    emit "${line}"
  done <<<"${remote_probe_output}"
else
  emit "remote_probe_ok=false"
fi

emit "ready=${ready}"

if [[ "${ready}" == "true" ]]; then
  exit 0
fi

exit 1
