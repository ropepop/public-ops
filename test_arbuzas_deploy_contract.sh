#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$root/tools/example.invalid/go/bin/arbuzas-deployment-validate-native"
if [[ ! -x "$DEPLOYMENT_VALIDATE_LOCAL_TOOL" ]]; then
  make --silent -C "$root/tools/example.invalid/go" build-validator
fi
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
git init --quiet "$fixture"
REPO_ROOT=$fixture
log() { :; }
sed -n '/^compute_release_source_dirty() {$/,/^}$/p; /^enforce_release_source_policy() {$/,/^}$/p' \
  "$root/tools/example.invalid/deploy.sh" > "$fixture/policy.sh"
source "$fixture/policy.sh"

VALIDATION_PROFILE=standard
ARBUZAS_ALLOW_DIRTY_FAST_RELEASE=0
[[ $(compute_release_source_dirty) == clean ]]
enforce_release_source_policy
mkdir -p "$fixture/tools/example.invalid"
printf "%s\n" changed > "$fixture/tools/example.invalid/input"
[[ $(compute_release_source_dirty) == dirty ]]
for VALIDATION_PROFILE in standard full fast; do
  if enforce_release_source_policy > "$fixture/output" 2>&1; then
    echo "Unexpected admission of dirty $VALIDATION_PROFILE release" >&2
    exit 1
  fi
done
ARBUZAS_ALLOW_DIRTY_FAST_RELEASE=1
enforce_release_source_policy
printf '%s\n' 'PASS: clean release admitted, dirty release blocked, explicit fast override accepted'
