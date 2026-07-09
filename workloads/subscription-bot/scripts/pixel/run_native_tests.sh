#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORKSPACE_ROOT="$(cd "${SCRIPT_DIR}/../../../.." && pwd)"
REPO_ROOT="${SUBSCRIPTION_BOT_SOURCE_ROOT:-${WORKSPACE_ROOT}/../ops/workloads/subscription-bot}"

cd "${REPO_ROOT}"
go test ./... -count=1
