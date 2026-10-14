#!/usr/bin/env bash
set -euo pipefail
workload="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
make --no-print-directory -s -C "$workload" native-build
export TICKET_REPORT_PROGRAM="$0"
exec "$workload/bin/ticket-remote" activation-report "$@"
