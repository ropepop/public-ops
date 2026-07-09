#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

# Fixed map for deterministic imports; can be overridden via env for portability.
ORCHESTRATOR_REPO_SOURCE="${ORCHESTRATOR_REPO_SOURCE:-/home/example/Documents/orchestrator-root}"
TRAIN_REPO="${TRAIN_REPO:-/home/example/Documents/telegram train app}"
NOTIFIER_REPO="${NOTIFIER_REPO:-/home/example/Documents/site-notifications}"
TASK_REPO="${TASK_REPO:-/home/example/Documents/task-executor}"
PIHOLE_DIR="${PIHOLE_DIR:-/home/example/Documents/pihole}"
ALLOW_NESTED_GIT_PRUNE="${ALLOW_NESTED_GIT_PRUNE:-0}"

EXCLUDES=(
  --exclude='.git/'
  --exclude='.DS_Store'
  --exclude='.gradle/'
  --exclude='.kotlin/'
  --exclude='build/'
  --exclude='__pycache__/'
  --exclude='*.pyc'
  --exclude='.pytest_cache/'
  --exclude='.browser-use/'
  --exclude='.playwright-cli/'
  --exclude='.venv/'
  --exclude='node_modules/'
  --exclude='*.log'
)

sync_dir() {
  local src="$1"
  local dst="$2"
  mkdir -p "${dst}"
  rsync -a --delete "${EXCLUDES[@]}" "${src}/" "${dst}/"
}

copy_file() {
  local src="$1"
  local dst="$2"
  mkdir -p "$(dirname "${dst}")"
  cp -f "${src}" "${dst}"
}

echo "[import] syncing orchestrator modules"
for src in "${ORCHESTRATOR_REPO_SOURCE}" "${TRAIN_REPO}" "${NOTIFIER_REPO}" "${TASK_REPO}" "${PIHOLE_DIR}"; do
  if [[ ! -d "${src}" ]]; then
    echo "[import] missing source path: ${src}" >&2
    exit 1
  fi
done

sync_dir "${ORCHESTRATOR_REPO_SOURCE}/android-orchestrator" "${REPO_ROOT}/orchestrator/android-orchestrator"
sync_dir "${ORCHESTRATOR_REPO_SOURCE}/scripts" "${REPO_ROOT}/orchestrator/scripts"
sync_dir "${ORCHESTRATOR_REPO_SOURCE}/templates" "${REPO_ROOT}/orchestrator/templates"
sync_dir "${ORCHESTRATOR_REPO_SOURCE}/docs/reference" "${REPO_ROOT}/docs/reference/orchestrator"

# Evidence and private snapshots are intentionally imported per requested policy.
echo "[import] syncing evidence"
sync_dir "${ORCHESTRATOR_REPO_SOURCE}/output" "${REPO_ROOT}/ops/evidence/orchestrator"

# Workloads and automation.
echo "[import] syncing workloads and automation"
sync_dir "${TRAIN_REPO}" "${REPO_ROOT}/workloads/train-bot"
sync_dir "${NOTIFIER_REPO}" "${REPO_ROOT}/workloads/site-notifications"
sync_dir "${TASK_REPO}" "${REPO_ROOT}/automation/task-executor"

# Secrets snapshot.
echo "[import] syncing pihole secrets"
sync_dir "${PIHOLE_DIR}" "${REPO_ROOT}/infra/pihole/secrets"

# Canonical runbook seed and special env evidence file.
copy_file "${ORCHESTRATOR_REPO_SOURCE}/README.md" "${REPO_ROOT}/docs/runbooks/ROOT_OPERATIONS.md"
copy_file "${ORCHESTRATOR_REPO_SOURCE}/.tmp/site-notifications.orchestrator.env" "${REPO_ROOT}/ops/evidence/orchestrator/site-notifications.orchestrator.env"

# Extra config snapshots for monorepo-level config folder.
copy_file "${ORCHESTRATOR_REPO_SOURCE}/templates/orchestrator/orchestrator-config-v1.example.json" "${REPO_ROOT}/orchestrator/configs/orchestrator-config-v1.example.json"
copy_file "${ORCHESTRATOR_REPO_SOURCE}/templates/orchestrator/orchestrator-config-v1.jolkins-production.json" "${REPO_ROOT}/orchestrator/configs/orchestrator-config-v1.production.json"

# Canonical runtime templates live under orchestrator/templates; sync mirrored Android assets.
"${REPO_ROOT}/tools/import/sync_runtime_templates.sh"

# Remove nested git leftovers only when explicitly requested.
if [[ "${ALLOW_NESTED_GIT_PRUNE}" == "1" ]]; then
  find "${REPO_ROOT}" -type d -name .git -not -path "${REPO_ROOT}/.git" -prune -exec rm -rf {} +
fi

# Keep app registry asset aligned when PyYAML is available.
if command -v python3 >/dev/null 2>&1 && python3 - <<'PY' >/dev/null 2>&1
import yaml
PY
then
  python3 "${REPO_ROOT}/tools/import/sync_component_registry.py" || true
fi

echo "[import] complete"
