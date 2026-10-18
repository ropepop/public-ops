#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
script="${root}/tools/example.invalid/deploy.sh"
bash -n "${script}"

# Exercise the actual CLI used by deploy-config, including its service ordering
# filter. Token rotation must restart only its dedicated tunnel.
changed_paths="$(mktemp "${TMPDIR:-/tmp}/tuvuma-changed-paths.XXXXXX")"
trap 'rm -f "${changed_paths}"' EXIT
for input in env/tuvuma.env cloudflared/tuvuma.token; do
  expected=tuvuma
  [[ "${input}" != cloudflared/* ]] || expected=tuvuma_tunnel
  printf 'etc/example.invalid/%s\n' "${input}" > "${changed_paths}"
  affected="$("${root}/tools/example.invalid/host-mirror.sh" affected --profile example.invalid --changed-paths-file "${changed_paths}")"
  [[ "${affected}" == "${expected}" ]] || {
    printf 'FAIL: %s update must restart only %s; CLI selected: %s\n' "${input}" "${expected}" "${affected:-nothing}" >&2
    exit 1
  }
done
printf 'etc/example.invalid/cloudflared/unrelated/tuvuma.token\n' > "${changed_paths}"
affected="$("${root}/tools/example.invalid/host-mirror.sh" affected --profile example.invalid --changed-paths-file "${changed_paths}")"
[[ -z "${affected}" ]] || { echo 'FAIL: an unrelated token path selected the Dzimumakts tunnel' >&2; exit 1; }

# Execute the release owner's actual remote probe with disposable transport
# adapters: only the permanent origin may pass, without consulting tunnel logs.
eval "$(sed -n '/^validate_remote_tuvuma_workload_health() {$/,/^}$/p' "${script}")"
validate_remote_running_services() { :; }
validate_remote_probe() { bash -euo pipefail -c "$3"; }
compose() {
  case "$*" in
    'ps -q tuvuma') printf 'fixture-app\n' ;;
    'exec -T tuvuma sh -c '*) printf '%s' "${TUVUMA_TEST_ORIGIN}" ;;
    *) return 97 ;;
  esac
}
docker() {
  case "$3" in
    '{{json .HostConfig.PortBindings}}') printf '{}\n' ;;
    '{{if .State.Health}}{{.State.Health.Status}}{{else}}missing{{end}}') printf 'healthy\n' ;;
    *) return 98 ;;
  esac
}
curl() { printf '%s\n' "${!#}" > "${TUVUMA_TEST_REQUEST}"; }
export -f compose docker curl
TUVUMA_TEST_ORIGIN=https://dzimumakts.lv
TUVUMA_TEST_REQUEST="${changed_paths}"
export TUVUMA_TEST_ORIGIN TUVUMA_TEST_REQUEST
validate_remote_tuvuma_workload_health /fixture/release
[[ "$(cat "${changed_paths}")" == https://dzimumakts.lv/healthz ]] || { echo 'FAIL: deployment did not check the canonical HTTPS health endpoint' >&2; exit 1; }
for TUVUMA_TEST_ORIGIN in '' http://dzimumakts.lv https://dzimumakts.lv/ https://dzimumakts.lv.attacker.invalid https://old.trycloudflare.com; do
  : > "${changed_paths}"
  if validate_remote_tuvuma_workload_health /fixture/release >/dev/null 2>&1; then
    printf 'FAIL: deployment accepted a noncanonical public origin: %s\n' "${TUVUMA_TEST_ORIGIN:-unset}" >&2
    exit 1
  fi
  [[ ! -s "${changed_paths}" ]] || { echo 'FAIL: invalid origin reached the public health request' >&2; exit 1; }
done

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
printf 'PASS: Dzimumakts app and tunnel configuration have separate owners; deploy and rollback require verified account spending protection\n'
