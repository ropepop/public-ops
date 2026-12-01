#!/usr/bin/env bash
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
REPO_ROOT=$fixture
DEPLOYMENT_TIMING_REPORTER="$fixture/workloads/operational-logging/reporter/target/release/operational-deployment-report"
mkdir -p "$(dirname "$DEPLOYMENT_TIMING_REPORTER")"
cat > "$DEPLOYMENT_TIMING_REPORTER" <<'REPORTER'
#!/bin/sh
case "$1" in
  clock-millis) printf '%s\n' 1000 ;;
  detach-report) printf '%s\n' "$*" >> "$EVENTS"; exit 7 ;;
  *) exit 1 ;;
esac
REPORTER
chmod 700 "$DEPLOYMENT_TIMING_REPORTER"
awk '/^(deployment_timing_[a-z_]+|start_deployment_timing_reporting|run_timed_phase)\(\) \{/ { selected=1 }
     selected { print } /^\}$/ { selected=0 }' "$script_dir/deploy.sh" > "$fixture/hooks.sh"
source "$fixture/hooks.sh"
log() { :; }
export EVENTS="$fixture/events"

for code in 0 7 143; do
  : > "$EVENTS"
  status=0
  (
    action=rollback
    requested_release_id=fixture-release
    VALIDATION_PROFILE=fast
    ARBUZAS_HOST=fixture
    REQUESTED_SERVICES=(fixture-service)
    DEPLOYMENT_TIMING_CLOCK_BIN=''
    DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH="$fixture/owned"
    DEPLOYMENT_TIMING_ACTIVE=0
    DEPLOYMENT_TIMING_FINALIZED=0
    DEPLOYMENT_TIMING_PHASE_BUNDLE=-
    DEPLOY_ROLLBACK_DIR=''
    touch "$DEPLOYMENT_TIMING_EXIT_CLEANUP_PATH"
    start_deployment_timing_reporting
    phase_status=0
    run_timed_phase apply sh -c 'exit "$1"' fixture "$code" || phase_status=$?
    exit "$phase_status"
  ) || status=$?
  [[ $status == "$code" && ! -e "$fixture/owned" ]]
  [[ $(wc -l < "$EVENTS") -eq 2 ]]
  grep -Fq 'detach-report run-start' "$EVENTS"
  case "$code" in
    0) expected=ok ;;
    7) expected=failed ;;
    143) expected=cancelled ;;
  esac
  grep -F 'detach-report run-complete' "$EVENTS" | grep -Fq -- "--status $expected"
  grep -Fq -- '--release-id fixture-release --profile fast --target fixture:fixture-service' "$EVENTS"
done
printf '%s\n' 'PASS: completion reports preserve success, failure and cancellation when reporting fails'
