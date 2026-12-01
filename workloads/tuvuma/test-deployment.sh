#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
script="${root}/tools/example.invalid/deploy.sh"
bash -n "${script}"
# Protect the public deployment boundary: the CLI must stop before any SSH,
# build, mirror, or billing action when spending protection is unverified.
for cap in '' 10000 39999; do
  for action in deploy rollback; do
    if output="$(TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED="${cap}" bash "${script}" "${action}" --services tuvuma,tuvuma_tunnel --release-id tuvuma-contract-check --ssh-host must-not-connect.invalid 2>&1)"; then
      echo 'FAIL: Tuvuma deployment accepted an unverified account cap' >&2
      exit 1
    fi
    [[ "${output}" == *'Tuvuma deployment requires verified 40000-TeV account monthly spending protection.'* ]] || {
      printf 'FAIL: expected spending-protection rejection, got: %s\n' "${output}" >&2
      exit 1
    }
  done
done
echo 'PASS deployment and rollback reject unverified spending protection'
