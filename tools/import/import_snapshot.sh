#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

# Fixed map for deterministic imports; can be overridden via env for portability.
TRAIN_REPO="${TRAIN_REPO:-/home/example/Documents/telegram train app}"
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

echo "[import] syncing active external sources"
for src in "${TRAIN_REPO}" "${TASK_REPO}" "${PIHOLE_DIR}"; do
  if [[ ! -d "${src}" ]]; then
    echo "[import] missing source path: ${src}" >&2
    exit 1
  fi
done

# Workloads and automation.
echo "[import] syncing workloads and automation"
sync_dir "${TRAIN_REPO}" "${REPO_ROOT}/workloads/train-bot"
sync_dir "${TASK_REPO}" "${REPO_ROOT}/automation/task-executor"

# Secrets snapshot.
echo "[import] syncing pihole secrets"
sync_dir "${PIHOLE_DIR}" "${REPO_ROOT}/infra/pihole/secrets"

# Remove nested git leftovers only when explicitly requested.
if [[ "${ALLOW_NESTED_GIT_PRUNE}" == "1" ]]; then
  find "${REPO_ROOT}" -type d -name .git -not -path "${REPO_ROOT}/.git" -prune -exec rm -rf {} +
fi

echo "[import] complete"
