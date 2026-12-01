#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPORTER="${OPERATIONAL_LOGGING_TEST_REPORTER:-${SCRIPT_DIR}/report-deployment.sh}"
tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/operational-log-report-test.XXXXXX")"
trap 'rm -rf "${tmp_dir}"' EXIT

capture="${tmp_dir}/capture"
fake_spacetime="${tmp_dir}/spacetime"
cat > "${fake_spacetime}" <<'SHELL'
#!/usr/bin/env bash
printf '%s\0' "$@" > "${OPERATIONAL_LOGGING_TEST_CAPTURE:?}"
SHELL
chmod 0755 "${fake_spacetime}"

assert_arg() {
  local wanted="$1"
  if ! tr '\0' '\n' < "${capture}" | grep -F -x -- "${wanted}" >/dev/null; then
    printf 'missing reporter argument: %s\n' "${wanted}" >&2
    exit 1
  fi
}

OPERATIONAL_LOGGING_TEST_CAPTURE="${capture}" \
  "${REPORTER}" run-start --wait --strict \
  --spacetime "${fake_spacetime}" \
  --spacetime-root "${tmp_dir}/spacetime-root" \
  --server "https://spacetime.test" \
  --database "operational-logging-test" \
  --run-id "ops-20260711T010203Z" --source ops --action deploy \
  --release-id "release-1" --profile fast --target example.invalid

for wanted in \
  --root-dir "${tmp_dir}/spacetime-root" call --no-config -y --server https://spacetime.test \
  operational-logging-test operationallog_append_deployment_run \
  '"ops-20260711T010203Z:run:started:0"' '"ops-20260711T010203Z"' \
  '"ops"' '"deploy"' '"started"' '"running"' '"release-1"' '"fast"' '"example.invalid"' 0; do
  assert_arg "${wanted}"
done
