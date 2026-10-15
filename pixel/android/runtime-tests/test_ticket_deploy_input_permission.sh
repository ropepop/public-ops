#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SOURCE="${PIXEL_DEPLOY_SOURCE:-${ROOT}/tools/deploy_orchestrator_apk.sh}"
TEST_DIR="$(mktemp -d)"
trap 'rm -rf "${TEST_DIR}"' EXIT
sed -n '/^repair_phone_automation_permissions() {/,/^remote_sha256_file() {/p' "${SOURCE}" |
  sed '$d' > "${TEST_DIR}/functions.sh"
source "${TEST_DIR}/functions.sh"

PKG=lv.jolkins.pixelorchestrator
PROFILE=standard
DRY_RUN=0
APK_INSTALLED_THIS_RUN=1
COMPONENT=ticket_screen
ACTION=redeploy_component
accessibility_component="${PKG}/${PKG}.app.phoneautomation.PhoneAutomationAccessibilityService"
notification_component="${PKG}/${PKG}.app.phoneautomation.PhoneAutomationNotificationListenerService"
printf '%s\n' 'other.app/OtherService' > "${TEST_DIR}/services"
printf '%s\n' 'other.app/Listener' > "${TEST_DIR}/listeners"
printf '0\n' > "${TEST_DIR}/enabled"

pixel_transport_selected() { printf 'ssh\n'; }
pixel_transport_single_quote() { printf "'%s'" "$1"; }
sleep() { :; }
pixel_transport_root_shell() {
  printf '%s\n' "$1" >> "${TEST_DIR}/commands"
  case "$1" in
    'settings get secure enabled_accessibility_services; settings get secure accessibility_enabled; settings get secure enabled_notification_listeners')
      cat "${TEST_DIR}/services" "${TEST_DIR}/enabled" "${TEST_DIR}/listeners" ;;
    'settings get secure enabled_accessibility_services') cat "${TEST_DIR}/services" ;;
    'settings get secure enabled_notification_listeners') cat "${TEST_DIR}/listeners" ;;
    'settings get secure accessibility_enabled') cat "${TEST_DIR}/enabled" ;;
    'settings put secure enabled_accessibility_services '*)
      prior="$(cat "${TEST_DIR}/services")"
      printf '%s\n' "$1" | sed "s/^settings put secure enabled_accessibility_services '//;s/'$//" > "${TEST_DIR}/services"
      updated="$(cat "${TEST_DIR}/services")"
      if [[ ":${updated}:" != *":${accessibility_component}:"* ]]; then
        rm -f "${TEST_DIR}/bound"
      elif [[ ":${prior}:" != *":${accessibility_component}:"* && ! -e "${TEST_DIR}/never_bind" ]]; then
        touch "${TEST_DIR}/bound"
      fi ;;
    'settings put secure enabled_notification_listeners '*)
      printf '%s\n' "$1" | sed "s/^settings put secure enabled_notification_listeners '//;s/'$//" > "${TEST_DIR}/listeners" ;;
    'settings put secure accessibility_enabled 1') printf '1\n' > "${TEST_DIR}/enabled" ;;
    'cmd appops set '*) [[ ! -e "${TEST_DIR}/appops_fail" ]] ;;
    "dumpsys activity services ${accessibility_component}")
      if [[ -e "${TEST_DIR}/bound" ]]; then
        printf 'app=ProcessRecord{fixture}\nrequested=true received=true hasBound=true doRebind=false\n'
      else printf 'app=null\nrequested=true received=false hasBound=false\n'; fi ;;
    *) echo "Unexpected command: $1" >&2; return 1 ;;
  esac
}

should_repair_phone_automation_permissions
repair_phone_automation_permissions
[[ "$(cat "${TEST_DIR}/services")" == "other.app/OtherService:${accessibility_component}" ]]
[[ "$(cat "${TEST_DIR}/listeners")" == "other.app/Listener" ]]
phone_automation_permissions_ready
# A fresh APK can already have a live bound service. Allow restricted settings
# first, then retain that working grant without rewriting secure settings.
PROFILE=fast
APK_INSTALLED_THIS_RUN=1
should_repair_phone_automation_permissions
: > "${TEST_DIR}/commands"
repair_phone_automation_permissions
[[ "$(sed -n '1p' "${TEST_DIR}/commands")" == "cmd appops set ${PKG} ACCESS_RESTRICTED_SETTINGS allow" ]]
if grep -q '^settings put secure ' "${TEST_DIR}/commands"; then
  echo 'FAIL: ready fresh-APK input rewrote secure settings' >&2
  exit 1
fi
[[ "$(cat "${TEST_DIR}/listeners")" == "other.app/Listener" ]]

# A failed AppOps allowance must not take the already-ready shortcut.
touch "${TEST_DIR}/appops_fail"
: > "${TEST_DIR}/commands"
repair_phone_automation_permissions
grep -q '^settings put secure enabled_accessibility_services ' "${TEST_DIR}/commands"
rm "${TEST_DIR}/appops_fail"
PROFILE=fast
APK_INSTALLED_THIS_RUN=0
! should_repair_phone_automation_permissions
rm "${TEST_DIR}/bound"
should_repair_phone_automation_permissions

sed -n '/^if \[\[ "${ACTION}:${COMPONENT}" == "redeploy_component:ticket_screen"/,/^fi$/p' "${SOURCE}" > "${TEST_DIR}/gate.sh"
[[ -s "${TEST_DIR}/gate.sh" ]]
if (source "${TEST_DIR}/gate.sh") 2>/dev/null; then
  echo 'FAIL: Ticket deployment accepted an unbound input service' >&2
  exit 1
fi
touch "${TEST_DIR}/bound"
source "${TEST_DIR}/gate.sh"
ACTION=health
COMPONENT=''
PROFILE=standard
! should_repair_phone_automation_permissions

# The orchestrator-only ADB health path is also used after instrumentation.
# Android retains the permission after process death but does not rebind on a
# write of the same setting. It must not report readiness until a real rebind.
pixel_transport_selected() { printf 'adb\n'; }
if phone_automation_permissions_ready; then
  echo 'FAIL: ADB health accepted a missing notification grant' >&2
  exit 1
fi
repair_phone_automation_permissions
phone_automation_permissions_ready
[[ "$(cat "${TEST_DIR}/listeners")" == "other.app/Listener:${notification_component}" ]]
rm "${TEST_DIR}/bound"
! phone_automation_permissions_ready
if (source "${TEST_DIR}/gate.sh") 2>/dev/null; then
  echo 'FAIL: orchestrator health accepted an unbound input service' >&2
  exit 1
fi
repair_phone_automation_permissions
phone_automation_permissions_ready
[[ "$(cat "${TEST_DIR}/services")" == "other.app/OtherService:${accessibility_component}" ]]
[[ "$(cat "${TEST_DIR}/listeners")" == "other.app/Listener:${notification_component}" ]]
rm "${TEST_DIR}/bound"
touch "${TEST_DIR}/never_bind"
! repair_phone_automation_permissions
! phone_automation_permissions_ready
echo 'PASS: ready input avoids grant rewrites after AppOps allowance; Ticket and ADB permissions, rebind and failure gates remain enforced'
