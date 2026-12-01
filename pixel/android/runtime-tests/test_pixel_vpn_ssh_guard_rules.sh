#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
VPN_LAUNCH_TEMPLATE="${REPO_ROOT}/android/app/src/main/assets/runtime/templates/vpn/pixel-vpn-launch.sh"

for rule in \
  'apply_ssh_guard_chain iptables PIXEL_SSH_GUARD' \
  'apply_ssh_guard_chain ip6tables PIXEL_SSH_GUARD6' \
  '"${ipt}" -A "${chain}" -i "${VPN_INTERFACE_NAME}" -p tcp --dport "${SSH_PORT}" -j ACCEPT' \
  '"${ipt}" -A "${chain}" -p tcp --dport "${SSH_PORT}" -j DROP'; do
  rg -Fq -- "$rule" "$VPN_LAUNCH_TEMPLATE" || { echo "Missing VPN SSH rule: $rule" >&2; exit 1; }
done
if rg -q '(service|persist)\.adb\.tcp\.port' "$VPN_LAUNCH_TEMPLATE"; then
  echo "Legacy fixed ADB port found" >&2
  exit 1
fi
echo "PASS: VPN-only SSH guards and fixed-port ADB exclusion"
