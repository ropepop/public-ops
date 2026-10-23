#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
SOURCE_SCRIPT="${REPO_ROOT}/tools/deploy_orchestrator_apk.sh"
SHELL_COMMANDS="${REPO_ROOT}/android/app/src/main/java/lv/jolkins/pixelorchestrator/app/OrchestratorShellCommand.kt"
ACTION_RECEIVER="${REPO_ROOT}/android/app/src/main/java/lv/jolkins/pixelorchestrator/app/OrchestratorActionReceiver.kt"
SUPERVISOR_SERVICE="${REPO_ROOT}/android/app/src/main/java/lv/jolkins/pixelorchestrator/app/SupervisorService.kt"
FACADE="${REPO_ROOT}/android/app/src/main/java/lv/jolkins/pixelorchestrator/app/OrchestratorFacade.kt"
STACK_PATHS="${REPO_ROOT}/android/runtime-core/src/main/kotlin/lv/jolkins/pixelorchestrator/coreconfig/StackPaths.kt"
MANIFEST="${REPO_ROOT}/android/app/src/main/AndroidManifest.xml"
TMP_ROOT="$(mktemp -d)"
trap 'rm -rf "${TMP_ROOT}"' EXIT
# Sourcing the transport creates these paths; keep them inside the owned root.
export PIXEL_TRANSPORT_FORWARD_DIR="${TMP_ROOT}/transport/forward" PIXEL_TRANSPORT_CONTROL_DIR="${TMP_ROOT}/transport/control" \
  PIXEL_SSH_KNOWN_HOSTS_FILE="${TMP_ROOT}/transport/known_hosts" PIXEL_SSH_IDENTITY_FILE="${TMP_ROOT}/transport/identity"

if ! rg -Fq 'const val EXTRA_ACTION = "orchestrator_action"' "${SHELL_COMMANDS}"; then
  echo "FAIL: OrchestratorShellCommand missing orchestrator_action extra" >&2
  exit 1
fi

if ! rg -Fq 'fun toSupervisorAction(action: String): String?' "${SHELL_COMMANDS}"; then
  echo "FAIL: OrchestratorShellCommand missing logical-to-service action mapping" >&2
  exit 1
fi

if ! rg -Fq 'command_accepted action=' "${ACTION_RECEIVER}"; then
  echo "FAIL: OrchestratorActionReceiver missing stable command acceptance log marker" >&2
  exit 1
fi

if ! rg -Fq 'SupervisorService.start(' "${ACTION_RECEIVER}"; then
  echo "FAIL: OrchestratorActionReceiver no longer dispatches through SupervisorService" >&2
  exit 1
fi

if ! rg -Fq 'android:name=".app.OrchestratorActionReceiver"' "${MANIFEST}"; then
  echo "FAIL: AndroidManifest missing OrchestratorActionReceiver registration" >&2
  exit 1
fi

if ! rg -Uq 'android:name="\.app\.OrchestratorActionReceiver"[\s\S]*android:exported="true"' "${MANIFEST}"; then
  echo "FAIL: AndroidManifest no longer exports OrchestratorActionReceiver" >&2
  exit 1
fi

if ! rg -Fq 'const val ACTION_EXPORT_BUNDLE = "lv.jolkins.pixelorchestrator.action.EXPORT_BUNDLE"' "${SUPERVISOR_SERVICE}"; then
  echo "FAIL: SupervisorService missing export bundle action support" >&2
  exit 1
fi

if ! rg -Fq 'command_action=$resultAction' "${SUPERVISOR_SERVICE}" ||
  ! rg -Fq 'run_id=$pixelRunId success=${result.success}' "${SUPERVISOR_SERVICE}"; then
  echo "FAIL: SupervisorService missing logical command action logging" >&2
  exit 1
fi

if ! rg -Fq 'facade.writeActionResult(pixelRunId, resultAction, component, result)' "${SUPERVISOR_SERVICE}"; then
  echo "FAIL: SupervisorService no longer persists action results using logical command names" >&2
  exit 1
fi

if ! rg -Fq 'const val ACTION_RESULTS = "$RUN/orchestrator-action-results"' "${STACK_PATHS}"; then
  echo "FAIL: StackPaths missing orchestrator action result directory" >&2
  exit 1
fi

if ! rg -Fq 'am start-foreground-service -n ${SUPERVISOR}' "${SOURCE_SCRIPT}"; then
  echo "FAIL: deploy_orchestrator_apk.sh no longer dispatches through SupervisorService" >&2
  exit 1
fi

if rg -Fq 'am start -n ${ACTIVITY}' "${SOURCE_SCRIPT}"; then
  echo "FAIL: deploy_orchestrator_apk.sh still dispatches via MainActivity" >&2
  exit 1
fi

if ! rg -Fq 'cmd deviceidle whitelist +${PKG}' "${SOURCE_SCRIPT}"; then
  echo "FAIL: deploy_orchestrator_apk.sh no longer repairs the battery whitelist with cmd deviceidle" >&2
  exit 1
fi

if rg -Fq 'dumpsys deviceidle whitelist +${PKG}' "${SOURCE_SCRIPT}"; then
  echo "FAIL: deploy_orchestrator_apk.sh still uses the ineffective dumpsys battery whitelist command" >&2
  exit 1
fi

if rg -Fq 'pixel_transport_remote_file_exists "${remote_path}"' "${SOURCE_SCRIPT}"; then
  echo "FAIL: action-result polling still performs a separate existence check before reading the artifact" >&2
  exit 1
fi

if ! rg -Fq 'poll_ms=200' "${SOURCE_SCRIPT}"; then
  echo "FAIL: fast action-result polling interval is missing" >&2
  exit 1
fi

if ! rg -Fq 'orchestrator_fast_ticket_redeploy true' "${SOURCE_SCRIPT}"; then
  echo "FAIL: fast ticket redeploy does not pass its scoped local-health flag" >&2
  exit 1
fi

if ! rg -Fq 'Fast Ticket redeploy: verifying the restarted local Ticket endpoint' "${SOURCE_SCRIPT}"; then
  echo "FAIL: fast ticket redeploy does not explain its local-only validation scope" >&2
  exit 1
fi

if ! rg -Fq 'PROFILE="fast"' "${SOURCE_SCRIPT}" ||
   ! rg -Fq 'PROFILE_EXPLICIT == 0' "${SOURCE_SCRIPT}"; then
  echo "FAIL: ticket_screen redeploy no longer defaults to the fast profile" >&2
  exit 1
fi

if ! rg -Fq 'wait_timeout_sec=40' "${SOURCE_SCRIPT}"; then
  echo "FAIL: fast ticket redeploy lacks a bounded action wait" >&2
  exit 1
fi

if ! rg -Fq 'FAST_TICKET_REDEPLOY_HEALTH_WAIT_MILLIS = 25_000L' "${FACADE}"; then
  echo "FAIL: fast ticket redeploy no longer has its 25-second local health bound" >&2
  exit 1
fi

if ! rg -Fq 'start_new_session=True' "${SOURCE_SCRIPT}" ||
   ! rg -Fq '"${DEPLOY_TIMING_REPORTER}" "${event}"' "${SOURCE_SCRIPT}"; then
  echo "FAIL: deployment timing reporter is no longer detached from the deploy path" >&2
  exit 1
fi

if ! rg -Fq -- '--wait >/dev/null' "${SOURCE_SCRIPT}"; then
  echo "FAIL: detached deployment timing worker no longer waits for its Spacetime write" >&2
  exit 1
fi

if ! rg -Fq 'DEPLOY_TIMING_PYTHON_BIN:-/usr/bin/python3' "${SOURCE_SCRIPT}"; then
  echo "FAIL: detached timing worker no longer uses the local Python process handoff" >&2
  exit 1
fi

if ! rg -Fq '../workloads/operational-logging/scripts/report-deployment.sh' "${SOURCE_SCRIPT}"; then
  echo "FAIL: deploy reporter no longer targets the canonical operational logging workload" >&2
  exit 1
fi

if ! rg -Fq 'time.monotonic_ns()' "${SOURCE_SCRIPT}" ||
   ! rg -Fq '130|143) status="cancelled"' "${SOURCE_SCRIPT}" ||
   ! rg -Fq "trap 'deployment_timing_on_signal INT' INT" "${SOURCE_SCRIPT}" ||
   ! rg -Fq "trap 'deployment_timing_on_signal TERM' TERM" "${SOURCE_SCRIPT}"; then
  echo "FAIL: Pixel deployment timing no longer uses a monotonic clock and explicit cancellation status" >&2
  exit 1
fi

TEST_ROOT="${TMP_ROOT}/repo"
mkdir -p "${TEST_ROOT}/tools" \
  "${TEST_ROOT}/android/app/build/outputs/apk/debug" \
  "${TEST_ROOT}/release/artifacts" \
  "${TMP_ROOT}/tools" \
  "${TMP_ROOT}/bin"
cp "${SOURCE_SCRIPT}" "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh"
cp "${REPO_ROOT}/tools/verify_apk_signer.sh" "${TEST_ROOT}/tools/verify_apk_signer.sh"
cp "${REPO_ROOT}/tools/runtime_asset_freshness.sh" "${TEST_ROOT}/tools/runtime_asset_freshness.sh"
chmod +x "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" "${TEST_ROOT}/tools/runtime_asset_freshness.sh"
cp "${REPO_ROOT}/tools/transport.sh" "${TEST_ROOT}/tools/transport.sh"
touch "${TEST_ROOT}/android/app/build/outputs/apk/debug/app-debug.apk"
cat > "${TEST_ROOT}/tools/build_orchestrator_apk.sh" <<'EOF_BUILD'
#!/usr/bin/env bash
set -euo pipefail
printf 'build\n' >> "${FAKE_STATE_DIR:?}/commands"
EOF_BUILD
chmod +x "${TEST_ROOT}/tools/build_orchestrator_apk.sh"
cat > "${TMP_ROOT}/bin/apksigner" <<'EOF_SIGNER'
#!/usr/bin/env bash
set -euo pipefail
printf 'signer\n' >> "${FAKE_STATE_DIR:?}/commands"
if [[ "${FAKE_SIGNER_EXIT:-0}" != 0 ]]; then
  exit "${FAKE_SIGNER_EXIT}"
fi
printf 'Signer #1 certificate SHA-256 digest: a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9\n'
EOF_SIGNER
chmod +x "${TMP_ROOT}/bin/apksigner"
cat > "${TEST_ROOT}/release/release-manifest.json" <<'EOF_MANIFEST'
{"componentId":"ssh","releaseId":"ssh-fixture","artifacts":[{"id":"dropbear-bundle","fileName":"dropbear-bundle.tar","sha256":"1e6ed65d77d6364eeaed5a745ba5c4985ae2b700dd85d7cf7f027bdf294a33fc","url":"/data/local/pixel-stack/conf/runtime/artifacts/sha256/1e6ed65d77d6364eeaed5a745ba5c4985ae2b700dd85d7cf7f027bdf294a33fc"}]}
EOF_MANIFEST
printf 'bundle' > "${TEST_ROOT}/release/artifacts/dropbear-bundle.tar"

cat > "${TMP_ROOT}/bin/adb" <<'EOF_ADB'
#!/usr/bin/env bash
set -euo pipefail

state_dir="${FAKE_STATE_DIR:?}"
run_id="${FAKE_PIXEL_RUN_ID:?}"
result_path="/data/local/pixel-stack/run/orchestrator-action-results/${run_id}--redeploy_component--ssh.json"

if [[ "${1:-}" == "-s" ]]; then
  shift 2
fi

cmd="${1:-}"
shift || true

case "${cmd}" in
  get-state)
    printf 'hold=%s\n' "${FAKE_HOLD_CONNECT:-}" >> "${state_dir}/commands"
    if [[ "${FAKE_HOLD_CONNECT:-0}" == 1 && ! -f "${state_dir}/held" ]]; then
      printf '%s\n' "$$" > "${state_dir}/adb.pid"
      printf 'held\n' > "${state_dir}/held"
      sleep 30
    fi
    printf 'device\n'
    ;;
  install)
    printf 'install %s\n' "$*" >> "${state_dir}/commands"
    printf 'installed\n' > "${state_dir}/apk-installed"
    ;;
  push)
    ;;
  shell)
    shell_cmd="$*"
    if [[ "${shell_cmd}" == *"/system/bin/sh -s"* ]]; then
      shell_cmd="$(cat)"
    fi
    case "${shell_cmd}" in
      *'"cmd" "package" "art" "dump" "lv.jolkins.pixelorchestrator"'*)
        printf 'art-status\n' >> "${state_dir}/commands"
        if [[ "${FAKE_ART_DUMP_EXIT:-0}" != 0 ]]; then exit "${FAKE_ART_DUMP_EXIT}"; fi
        if [[ -n "${FAKE_ART_DUMP_OVERRIDE+x}" ]]; then
          printf '%s\n' "${FAKE_ART_DUMP_OVERRIDE}"
        else
          filter="${FAKE_COMPILATION_FILTER:-speed}"
          if [[ -f "${state_dir}/apk-installed" ]]; then filter="${FAKE_POST_COMPILATION_FILTER:-${filter}}"; fi
          printf '[lv.jolkins.pixelorchestrator]\n  path: /data/app/base.apk\n    arm64: [status=%s] [reason=install] [primary-abi]\n' "${filter}"
        fi
        ;;
      *'"dumpsys" "package" "lv.jolkins.pixelorchestrator"'*)
        printf 'package-flags\n' >> "${state_dir}/commands"
        printf '  Package [lv.jolkins.pixelorchestrator] (fixture):\n    flags=[ HAS_CODE %s ]\n' "${FAKE_PACKAGE_DEBUGGABLE:-}"
        ;;
      "id -u"|*"id -u"*)
        printf '0\n'
        ;;
      *"pm path lv.jolkins.pixelorchestrator"*)
        printf 'pm-path\n' >> "${state_dir}/commands"
        if [[ -f "${state_dir}/apk-installed" && -n "${FAKE_POST_PM_OUTPUT+x}" ]]; then
          printf '%s\n' "${FAKE_POST_PM_OUTPUT}"
        elif [[ -f "${state_dir}/apk-installed" && -z "${FAKE_PM_OUTPUT-package:/data/app/base.apk}" ]]; then
          printf 'package:/data/app/base.apk\n'
        else
          printf '%s\n' "${FAKE_PM_OUTPUT-package:/data/app/base.apk}"
        fi
        printf 'synthetic-private-pm-error\n' >&2
        if [[ -f "${state_dir}/apk-installed" && -n "${FAKE_POST_PM_EXIT:-}" ]]; then
          exit "${FAKE_POST_PM_EXIT}"
        fi
        exit "${FAKE_PM_EXIT:-0}"
        ;;
      *"cmd deviceidle whitelist"*)
        ;;
      *"settings get secure enabled_accessibility_services"*"settings get secure enabled_notification_listeners"*)
        printf '%s\n' 'lv.jolkins.pixelorchestrator/lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationAccessibilityService'
        printf '%s\n' '1'
        printf '%s\n' 'lv.jolkins.pixelorchestrator/lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationNotificationListenerService'
        ;;
      *"hash_one '/data/app/base.apk'"*)
        printf 'apk-hash\n' >> "${state_dir}/commands"
        if [[ -f "${state_dir}/apk-installed" && -n "${FAKE_POST_HASH_EXIT:-}" ]]; then
          exit "${FAKE_POST_HASH_EXIT}"
        fi
        if [[ "${FAKE_HASH_EXIT:-0}" != 0 ]]; then
          exit "${FAKE_HASH_EXIT}"
        fi
        if [[ -f "${state_dir}/apk-installed" && -n "${FAKE_POST_APK_HASH:-}" ]]; then
          printf '%s\n' "${FAKE_POST_APK_HASH}"
        else
          printf '%s\n' "${FAKE_APK_HASH-e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855}"
        fi
        ;;
      *"hash_one '"*"/data/local/pixel-stack/bin/"*|*"hash_one '"*"/data/local/pixel-stack/templates/"*)
        printf 'asset-hash\n' >> "${state_dir}/commands"
        if [[ -n "${FAKE_ASSET_HASH_EXIT:-}" ]]; then
          exit "${FAKE_ASSET_HASH_EXIT}"
        fi
        FAKE_SCRIPT="${shell_cmd}" python3 - "${FAKE_ASSET_HASH_FILE:?}" "${state_dir}" <<'PY'
import os, pathlib, re, sys
script = os.environ["FAKE_SCRIPT"]
wanted = {}
for line in pathlib.Path(sys.argv[1]).read_text(encoding="utf-8").splitlines():
    if not line.strip():
        continue
    remote, digest = line.split("\t", 1)
    wanted[remote] = digest
commands = pathlib.Path(sys.argv[2], "commands").read_text(encoding="utf-8") if pathlib.Path(sys.argv[2], "commands").is_file() else ""
accepted = any(line == "repair-accepted" for line in commands.splitlines())
stay_stale = os.environ.get("FAKE_ASSET_STAY_STALE") == "1" or not accepted
for remote in re.findall(r"hash_one '([^']*)'", script):
    digest = wanted.get(remote, "UNKNOWN")
    if stay_stale and remote.endswith("pixel-ticket-root-keyboard"):
        digest = "0" * 64
    print(digest)
PY
        ;;
      *"test -s /data/local/pixel-stack/conf/runtime/components/ssh/release-manifest.json"*)
        ;;
      *"mkdir -p \"/data/local/pixel-stack/run/orchestrator-action-results\" && rm -f \"${result_path}\""*)
        rm -f "${state_dir}/action-result-consumed-${run_id}"
        ;;
      *"am force-stop "*|*"logcat -c"*)
        ;;
      *"am start-foreground-service -n "*)
        printf 'dispatch\n' >> "${state_dir}/commands"
        rm -f "${state_dir}/action-result-consumed-${run_id}"
        dispatch_output='Starting service: Intent { cmp=lv.jolkins.pixelorchestrator/.app.SupervisorService }'
        dispatch_output="${FAKE_DISPATCH_OUTPUT-${dispatch_output}}"
        printf '%s\n' "${dispatch_output}"
        dispatch_exit="${FAKE_DISPATCH_EXIT:-0}"
        if [[ "${dispatch_exit}" == 0 ]] && grep -Eq 'Starting service:|Foreground service' <<<"${dispatch_output}" && [[ "${shell_cmd}" == *"orchestrator_action redeploy_component"* && "${shell_cmd}" == *"orchestrator_component ssh"* ]]; then
          printf 'repair-accepted\n' >> "${state_dir}/commands"
        fi
        exit "${dispatch_exit}"
        ;;
      *"readlink /data/local/pixel-stack/apps/dropbear/current"*)
        printf '%s\n' "${FAKE_LIVE_RELEASE_PATH:-}"
        ;;
      *"ps -A | grep -Eq \"dropbear.current|dropbear-service-loop\""*)
        [[ "${FAKE_PROCESS_HEALTHY:-0}" == "1" ]]
        ;;
      *"hash_one '"*"/conf/runtime/artifacts/sha256/1e6ed65d77d6364eeaed5a745ba5c4985ae2b700dd85d7cf7f027bdf294a33fc"*)
        printf 'artifact-hash\n' >> "${state_dir}/commands"
        printf '%s\n' '1e6ed65d77d6364eeaed5a745ba5c4985ae2b700dd85d7cf7f027bdf294a33fc'
        ;;
      *"rm -f ${result_path}"*|*"rm -f \"${result_path}\""*|*"\"rm\" \"-f\" \"${result_path}\""*)
        touch "${state_dir}/action-result-consumed-${run_id}"
        ;;
      *"logcat -d -v time | grep -E 'OrchestratorActionReceiver|SupervisorService|OrchestratorMain' | tail -n 120"*)
        case "${FAKE_LOG_MODE:-current-marker}" in
          stale-success)
            printf '%s\n' "03-09 12:57:01.100 I/SupervisorService( 5326): command_action=redeploy_component component=ssh run_id=older-run success=true"
            ;;
          current-success)
            printf '%s\n' "03-09 12:58:52.867 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=${run_id}"
            printf '%s\n' "03-09 12:58:53.100 I/SupervisorService( 5326): command_action=redeploy_component component=ssh run_id=${run_id} success=true"
            ;;
          interleaved-success)
            printf '%s\n' "03-09 12:58:52.867 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=${run_id}"
            printf '%s\n' "03-09 12:58:53.000 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=other-run"
            printf '%s\n' "03-09 12:58:53.100 I/SupervisorService( 5326): command_action=redeploy_component component=ssh run_id=other-run success=true"
            ;;
          *)
            printf '%s\n' "03-09 12:58:52.867 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=${run_id}"
            ;;
        esac
        ;;
      *"logcat -d -v time | grep -E 'OrchestratorActionReceiver|SupervisorService' | tail -n 200"*)
        case "${FAKE_LOG_MODE:-current-marker}" in
          stale-success)
            printf '%s\n' "03-09 12:57:01.100 I/SupervisorService( 5326): command_action=redeploy_component component=ssh run_id=older-run success=true"
            ;;
          current-success)
            printf '%s\n' "03-09 12:58:52.867 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=${run_id}"
            printf '%s\n' "03-09 12:58:53.100 I/SupervisorService( 5326): command_action=redeploy_component component=ssh run_id=${run_id} success=true"
            ;;
          interleaved-success)
            printf '%s\n' "03-09 12:58:52.867 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=${run_id}"
            printf '%s\n' "03-09 12:58:53.000 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=other-run"
            printf '%s\n' "03-09 12:58:53.100 I/SupervisorService( 5326): command_action=redeploy_component component=ssh run_id=other-run success=true"
            ;;
          *)
            printf '%s\n' "03-09 12:58:52.867 I/OrchestratorActionReceiver( 5326): command_accepted action=redeploy_component component=ssh run_id=${run_id}"
            ;;
        esac
        ;;
      *)
        if [[ "${shell_cmd}" == *"/orchestrator-action-results/"* ]]; then
          if [[ "${shell_cmd}" == *"test -f "* ]]; then
            [[ "${FAKE_ACTION_RESULT_MODE:-}" == "success" ]]
          elif [[ "${shell_cmd}" == *"cat "* || "${shell_cmd}" == *'"cat"'* ]]; then
            if [[ "${FAKE_ACTION_RESULT_MODE:-}" == "success" && ! -e "${state_dir}/action-result-consumed-${run_id}" ]]; then
              printf '%s\n' '{"pixelRunId":"'"${run_id}"'","action":"redeploy_component","component":"ssh","success":true,"message":"artifact success"}'
            else
              exit 1
            fi
          fi
        fi
        ;;
    esac
    ;;
  *)
    echo "unsupported adb invocation: ${cmd} $*" >&2
    exit 1
    ;;
esac
EOF_ADB
chmod +x "${TMP_ROOT}/bin/adb"
ASSET_HASH_FILE="${TMP_ROOT}/checkout-asset-hashes.tsv"
: > "${ASSET_HASH_FILE}"
for asset_scope in ssh ticket_screen; do
  while IFS='|' read -r _label local_path remote_path; do
    [[ -n "${local_path}" && -n "${remote_path}" ]] || continue
    mkdir -p "$(dirname "${local_path}")"
    if [[ ! -f "${local_path}" ]]; then
      printf 'fixture-byte\n' > "${local_path}"
    fi
    printf '%s\t%s\n' "${remote_path}" "$(sha256sum "${local_path}" | awk '{print $1}')" >> "${ASSET_HASH_FILE}"
  done < <("${TEST_ROOT}/tools/runtime_asset_freshness.sh" --print-specs --scope "${asset_scope}")
done

TIMING_CAPTURE="${TMP_ROOT}/deployment-timing.log"
TIMING_REPORTER="${TMP_ROOT}/bin/fake-deploy-timing-reporter"
cat > "${TIMING_REPORTER}" <<'EOF_REPORTER'
#!/usr/bin/env bash
set -euo pipefail

sleep "${DEPLOY_TIMING_TEST_SLEEP:-0}"
printf '%s\n' "$*" >> "${DEPLOY_TIMING_CAPTURE:?}"
EOF_REPORTER
chmod +x "${TIMING_REPORTER}"

run_script() {
  PATH="${TMP_ROOT}/bin:${PATH}" \
  FAKE_STATE_DIR="${TMP_ROOT}/state" \
  FAKE_PIXEL_RUN_ID="${TEST_PIXEL_RUN_ID:-test-run-id}" \
  PIXEL_RUN_ID="${TEST_PIXEL_RUN_ID:-test-run-id}" \
  ORCHESTRATOR_ACTION_TIMEOUT_SEC=1 \
  DEPLOY_TIMING_REPORTER="${TIMING_REPORTER}" \
  DEPLOY_TIMING_CAPTURE="${TIMING_CAPTURE}" \
  DEPLOY_TIMING_TEST_SLEEP="${DEPLOY_TIMING_TEST_SLEEP:-0}" \
  PIXEL_APKSIGNER="${PIXEL_APKSIGNER:-${TMP_ROOT}/bin/apksigner}" \
  FAKE_ASSET_HASH_FILE="${FAKE_ASSET_HASH_FILE:-${ASSET_HASH_FILE}}" \
  "$@"
}

wait_for_timing_line() {
  local expected="$1"
  local attempt=0
  while (( attempt < 120 )); do
    if [[ -f "${TIMING_CAPTURE}" ]] && rg -Fq -- "${expected}" "${TIMING_CAPTURE}"; then
      return 0
    fi
    sleep 0.05
    attempt=$((attempt + 1))
  done
  echo "FAIL: deployment timing reporter did not emit: ${expected}" >&2
  [[ -f "${TIMING_CAPTURE}" ]] && cat "${TIMING_CAPTURE}" >&2
  return 1
}

mkdir -p "${TMP_ROOT}/state"
for action in health health_component; do
  health_args=(--action "${action}")
  [[ "${action}" != health_component ]] || health_args+=(--component ticket_screen)
  for observation in transport-empty transport-path empty malformed; do
    pm_output='package:/data/app/base.apk'
    pm_exit=0
    expected_exit=1
    case "${observation}" in
      transport-empty) pm_output=''; pm_exit=255; expected_exit=255 ;;
      transport-path) pm_exit=17; expected_exit=17 ;;
      empty) pm_output='' ;;
      malformed) pm_output='synthetic-unexpected-package-observation' ;;
    esac
    : > "${TMP_ROOT}/state/commands"
    guard_log="${TMP_ROOT}/guard-${action}-${observation}.log"
    set +e
    FAKE_PM_OUTPUT="${pm_output}" FAKE_PM_EXIT="${pm_exit}" FAKE_DISPATCH_OUTPUT='' \
      run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
      --device fake-device --skip-build --profile fast "${health_args[@]}" >"${guard_log}" 2>&1
    guard_exit=$?
    set -e
    if (( guard_exit != expected_exit )) ||
      rg -q '^(signer$|install |dispatch$|art-status$|package-flags$)' "${TMP_ROOT}/state/commands" ||
      rg -Fq 'synthetic-private-pm-error' "${guard_log}"; then
      echo "FAIL: ${action} ${observation} lost package status or reached installation/dispatch" >&2
      exit 1
    fi
    [[ "$(rg -c '^pm-path$' "${TMP_ROOT}/state/commands")" == 1 ]]
  done

  : > "${TMP_ROOT}/state/commands"
  set +e
  FAKE_DISPATCH_OUTPUT='' run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
    --device fake-device --install-apk "${health_args[@]}" >"${TMP_ROOT}/explicit-${action}.log" 2>&1
  explicit_exit=$?
  set -e
  if (( explicit_exit != 2 )) || [[ -s "${TMP_ROOT}/state/commands" ]]; then
    echo "FAIL: ${action} explicit installation was not rejected before build/device access" >&2
    exit 1
  fi

  for artifact in different unverifiable; do
    : > "${TMP_ROOT}/state/commands"
    set +e
    FAKE_APK_HASH="$(if [[ "${artifact}" == different ]]; then printf '%064d' 0; else printf UNKNOWN; fi)" FAKE_DISPATCH_OUTPUT='' \
      run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
      --device fake-device --skip-build --profile fast "${health_args[@]}" >"${TMP_ROOT}/artifact-${action}-${artifact}.log" 2>&1
    artifact_exit=$?
    set -e
    if (( artifact_exit != 1 )) ||
      rg -q '^(signer$|install |apk-hash$|art-status$|package-flags$)' "${TMP_ROOT}/state/commands" ||
      [[ "$(rg -c '^dispatch$' "${TMP_ROOT}/state/commands")" != 1 ]]; then
      echo "FAIL: ${action} inspected/installed a differing or unverifiable APK instead of only dispatching health" >&2
      exit 1
    fi
  done

  : > "${TMP_ROOT}/state/commands"
  set +e
  FAKE_DISPATCH_OUTPUT='' run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
    --device fake-device --profile full "${health_args[@]}" >"${TMP_ROOT}/built-${action}.log" 2>&1
  built_exit=$?
  set -e
  build_count="$(rg -c '^build$' "${TMP_ROOT}/state/commands" || true)"
  if (( built_exit != 1 )) || [[ -n "${build_count}" ]] || \
    rg -q '^(signer$|install |apk-hash$|art-status$|package-flags$)' "${TMP_ROOT}/state/commands" || \
    [[ "$(rg -c '^dispatch$' "${TMP_ROOT}/state/commands")" != 1 ]]; then
    echo "FAIL: ${action} built, hashed, or installed instead of only dispatching health" >&2
    cat "${TMP_ROOT}/state/commands" >&2
    exit 1
  fi

  mv "${TEST_ROOT}/android/app/build/outputs/apk/debug/app-debug.apk" "${TMP_ROOT}/hidden-debug.apk"
  : > "${TMP_ROOT}/state/commands"
  set +e
  PIXEL_APKSIGNER="${TMP_ROOT}/missing-apksigner" FAKE_DISPATCH_OUTPUT='' \
    run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
    --device fake-device "${health_args[@]}" >"${TMP_ROOT}/health-no-apk-${action}.log" 2>&1
  health_no_apk_rc=$?
  set -e
  mv "${TMP_ROOT}/hidden-debug.apk" "${TEST_ROOT}/android/app/build/outputs/apk/debug/app-debug.apk"
  if [[ "${health_no_apk_rc}" == 0 ]] || rg -q '^(build$|signer$|install |apk-hash$|art-status$|package-flags$)' "${TMP_ROOT}/state/commands" || \
    [[ "$(rg -c '^dispatch$' "${TMP_ROOT}/state/commands")" != 1 ]]; then
    echo "FAIL: ${action} without a local APK built, hashed, or installed" >&2
    cat "${TMP_ROOT}/state/commands" >&2
    exit 1
  fi
done

for observation in present absent failed failed-path malformed; do
  pm_output='package:/data/app/base.apk'
  pm_exit=0
  expected_exit=1
  install_args=(--device fake-device --skip-build --profile fast --action redeploy_component --component ssh
    --component-release-dir "${TEST_ROOT}/release")
  case "${observation}" in
    absent) pm_output='' ;;
    failed) pm_output=''; pm_exit=255; expected_exit=255 ;;
    failed-path) pm_exit=17; expected_exit=17 ;;
    malformed) pm_output='synthetic-unexpected-package-observation' ;;
  esac
  [[ "${observation}" == absent ]] || install_args+=(--install-apk)
  : > "${TMP_ROOT}/state/commands"
  rm -f "${TMP_ROOT}/state/apk-installed"
  set +e
  FAKE_PM_OUTPUT="${pm_output}" FAKE_PM_EXIT="${pm_exit}" FAKE_DISPATCH_OUTPUT='' \
    run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
    "${install_args[@]}" >"${TMP_ROOT}/install-${observation}.log" 2>&1
  install_exit=$?
  set -e
  if (( install_exit != expected_exit )); then
    echo "FAIL: explicit install changed the package-query failure status (${observation})" >&2
    exit 1
  fi
  case "${observation}" in
    present)
      if rg -q '^install ' "${TMP_ROOT}/state/commands" || [[ "$(rg -c '^signer$' "${TMP_ROOT}/state/commands")" != 1 ]]; then
        echo "FAIL: matching installed bytes were reinstalled or lacked pinned signer proof" >&2
        cat "${TMP_ROOT}/state/commands" >&2
        exit 1
      fi
      if [[ "$(rg -c '^dispatch$' "${TMP_ROOT}/state/commands")" != 1 ]]; then
        echo "FAIL: matching installed bytes did not reach dispatch" >&2
        cat "${TMP_ROOT}/install-${observation}.log" >&2
        exit 1
      fi
      ;;
    absent)
      [[ "$(rg -c '^signer$' "${TMP_ROOT}/state/commands")" == 1 ]]
      [[ "$(rg -c '^install -r ' "${TMP_ROOT}/state/commands")" == 1 ]]
      [[ "$(rg -c '^dispatch$' "${TMP_ROOT}/state/commands")" == 1 ]]
      ;;
    *)
      if rg -q '^(signer|install |dispatch)' "${TMP_ROOT}/state/commands"; then
        echo "FAIL: explicit install acted on an unknown package observation (${observation})" >&2
        exit 1
      fi
      ;;
  esac
done

for dispatch_case in '0 false' '17 false' '17 true'; do
  read -r command_exit acceptance_marker <<<"${dispatch_case}"
  dispatch_log="${TMP_ROOT}/dispatch-${command_exit}-${acceptance_marker}.log"
  dispatch_output=""
  if [[ "${acceptance_marker}" == true ]]; then
    dispatch_output='Starting service: owned acceptance witness'
  fi
  set +e
  FAKE_DISPATCH_OUTPUT="${dispatch_output}" FAKE_DISPATCH_EXIT="${command_exit}" \
    run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
    --device fake-device --skip-build --action health_component --component ticket_screen \
    >"${dispatch_log}" 2>&1
  dispatch_rc=$?
  set -e
  if (( dispatch_rc != 1 )) ||
    ! rg -Fq "command_exit=${command_exit} acceptance_marker=${acceptance_marker}" "${dispatch_log}" ||
    rg -Fq 'Triggered action:' "${dispatch_log}"; then
    echo "FAIL: dispatch rejection lost exit/acceptance facts or changed failure semantics (${dispatch_case})" >&2
    cat "${dispatch_log}" >&2
    exit 1
  fi
  diagnostic="$(sed -n '/^Failed to dispatch action /p' "${dispatch_log}")"
  if [[ "${diagnostic}" != "Failed to dispatch action health_component via lv.jolkins.pixelorchestrator/.app.SupervisorService command_exit=${command_exit} acceptance_marker=${acceptance_marker}" ]]; then
    echo 'FAIL: dispatch rejection emitted unexpected metadata' >&2
    exit 1
  fi
done

success_log="${TMP_ROOT}/success.log"
success_started_ms="$(python3 -c 'import time; print(time.monotonic_ns() // 1000000)')"
if ! DEPLOY_TIMING_TEST_SLEEP=0 TEST_PIXEL_RUN_ID=timing-baseline FAKE_ACTION_RESULT_MODE=success run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device \
  --skip-build \
  --profile fast \
  --action redeploy_component \
  --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${success_log}" 2>&1; then
  echo "FAIL: deploy_orchestrator_apk.sh should succeed when artifact result exists without service success logs" >&2
  cat "${success_log}" >&2
  exit 1
fi
success_finished_ms="$(python3 -c 'import time; print(time.monotonic_ns() // 1000000)')"
baseline_elapsed_ms=$((success_finished_ms - success_started_ms))

if ! rg -Fq 'Starting service:' "${success_log}"; then
  echo "FAIL: deploy_orchestrator_apk.sh no longer surfaces foreground service dispatch output" >&2
  exit 1
fi

if ! rg -Fq 'Action redeploy_component reported SUCCESS via artifact' "${success_log}"; then
  echo "FAIL: success path no longer prefers artifact-backed completion" >&2
  exit 1
fi

if ! rg -Fq 'Action result source: artifact' "${success_log}"; then
  echo "FAIL: success path no longer reports artifact result source" >&2
  exit 1
fi

if [[ ! -e "${TMP_ROOT}/state/action-result-consumed-timing-baseline" ]]; then
  echo "FAIL: host did not remove the consumed action-result artifact" >&2
  exit 1
fi

if ! rg -Fq 'Phase timing: action_wait=' "${success_log}"; then
  echo "FAIL: success path no longer reports action wait timing" >&2
  exit 1
fi

wait_for_timing_line 'run-start --run-id timing-baseline --source pixel --action redeploy_component --profile fast --target ssh --total-duration-ms 0'
wait_for_timing_line 'run-complete --run-id timing-baseline --source pixel --action redeploy_component --profile fast --target ssh --status ok'
while IFS= read -r phase_name; do
  [[ -z "${phase_name}" ]] && continue
  wait_for_timing_line "${phase_name}=ok="
done < <(sed -n 's/^Phase timing: \([^=]*\)=.*/\1/p' "${success_log}")

slow_timing_log="${TMP_ROOT}/slow-timing.log"
slow_started_ms="$(python3 -c 'import time; print(time.monotonic_ns() // 1000000)')"
if ! DEPLOY_TIMING_TEST_SLEEP=4 TEST_PIXEL_RUN_ID=timing-slow FAKE_ACTION_RESULT_MODE=success run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device \
  --skip-build \
  --profile fast \
  --action redeploy_component \
  --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${slow_timing_log}" 2>&1; then
  echo "FAIL: deployment should not depend on the detached timing reporter" >&2
  cat "${slow_timing_log}" >&2
  exit 1
fi
slow_finished_ms="$(python3 -c 'import time; print(time.monotonic_ns() // 1000000)')"
slow_elapsed_ms=$((slow_finished_ms - slow_started_ms))
if (( slow_elapsed_ms > baseline_elapsed_ms + 1500 )); then
  echo "FAIL: detached timing reporter delayed deploy by $((slow_elapsed_ms - baseline_elapsed_ms))ms" >&2
  exit 1
fi
wait_for_timing_line 'run-complete --run-id timing-slow --source pixel --action redeploy_component --profile fast --target ssh --status ok'

timeout_log="${TMP_ROOT}/timeout.log"
set +e
run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device \
  --skip-build \
  --action redeploy_component \
  --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${timeout_log}" 2>&1
timeout_rc=$?
set -e

if [[ "${timeout_rc}" == "0" ]]; then
  echo "FAIL: deploy_orchestrator_apk.sh succeeded despite missing artifact and no live release switch" >&2
  cat "${timeout_log}" >&2
  exit 1
fi

if ! rg -Fq "command_accepted action=redeploy_component component=ssh run_id=test-run-id" "${timeout_log}"; then
  echo "FAIL: timeout path no longer reports receiver command marker" >&2
  exit 1
fi

if ! rg -Fq 'Timed out waiting for action redeploy_component result after 1s' "${timeout_log}"; then
  echo "FAIL: timeout path no longer reports action wait timeout" >&2
  exit 1
fi

if ! rg -Fq 'Redeploy recovery summary:' "${timeout_log}"; then
  echo "FAIL: timeout path no longer emits recovery summary" >&2
  exit 1
fi

if ! rg -Fq 'resume_command=' "${timeout_log}"; then
  echo "FAIL: timeout recovery summary missing resume command" >&2
  exit 1
fi

wait_for_timing_line 'run-complete --run-id test-run-id --source pixel --action redeploy_component --profile standard --target ssh --status failed'
wait_for_timing_line 'action_wait=failed='

current_log_success="${TMP_ROOT}/current-log-success.log"
if ! FAKE_LOG_MODE=current-success TEST_PIXEL_RUN_ID=current-log-success-run run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device \
  --skip-build \
  --action redeploy_component \
  --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${current_log_success}" 2>&1; then
  echo "FAIL: current operation-scoped success log was not accepted" >&2
  cat "${current_log_success}" >&2
  exit 1
fi
if ! rg -Fq 'Action result source: log' "${current_log_success}"; then
  echo "FAIL: operation-scoped log fallback did not report its source" >&2
  cat "${current_log_success}" >&2
  exit 1
fi

interleaved_success_log="${TMP_ROOT}/interleaved-success.log"
set +e
FAKE_LOG_MODE=interleaved-success TEST_PIXEL_RUN_ID=interleaved-run run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device \
  --skip-build \
  --action redeploy_component \
  --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${interleaved_success_log}" 2>&1
interleaved_success_rc=$?
set -e
if [[ "${interleaved_success_rc}" == "0" ]]; then
  echo "FAIL: another operation's interleaved success log was accepted" >&2
  cat "${interleaved_success_log}" >&2
  exit 1
fi

stale_success_log="${TMP_ROOT}/stale-success.log"
set +e
FAKE_LOG_MODE=stale-success TEST_PIXEL_RUN_ID=stale-success-run run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device \
  --skip-build \
  --action redeploy_component \
  --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${stale_success_log}" 2>&1
stale_success_rc=$?
set -e

if [[ "${stale_success_rc}" == "0" ]]; then
  echo "FAIL: an unscoped stale success log was accepted as current action proof" >&2
  cat "${stale_success_log}" >&2
  exit 1
fi
if ! rg -Fq 'unscoped service logs were ignored' "${stale_success_log}"; then
  echo "FAIL: stale-log rejection was not explained" >&2
  cat "${stale_success_log}" >&2
  exit 1
fi

echo "PASS: deploy_orchestrator_apk.sh dispatches through the foreground service and prefers artifact-backed results"

selected_apk="${TMP_ROOT}/selected apk.apk"
selected_hashes="${TMP_ROOT}/selected-asset-hashes.tsv"
python3 - "${selected_apk}" "${selected_hashes}" <<'PY'
import hashlib, pathlib, sys, zipfile
apk, hashes = sys.argv[1:]
required = [
    ("assets/runtime/entrypoints/pixel-management-health.sh", "/data/local/pixel-stack/bin/pixel-management-health.sh"),
    ("assets/runtime/entrypoints/pixel-runtime-cleanup.sh", "/data/local/pixel-stack/bin/pixel-runtime-cleanup.sh"),
    ("assets/runtime/entrypoints/pixel-ssh-start.sh", "/data/local/pixel-stack/bin/pixel-ssh-start.sh"),
    ("assets/runtime/entrypoints/pixel-ssh-stop.sh", "/data/local/pixel-stack/bin/pixel-ssh-stop.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-health.sh", "/data/local/pixel-stack/bin/pixel-ticket-health.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-lifecycle-lock.sh", "/data/local/pixel-stack/bin/pixel-ticket-lifecycle-lock.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-start.sh", "/data/local/pixel-stack/bin/pixel-ticket-start.sh"),
    ("assets/runtime/entrypoints/pixel-ticket-stop.sh", "/data/local/pixel-stack/bin/pixel-ticket-stop.sh"),
    ("assets/runtime/entrypoints/pixel-vpn-health.sh", "/data/local/pixel-stack/bin/pixel-vpn-health.sh"),
    ("assets/runtime/entrypoints/pixel-vpn-start.sh", "/data/local/pixel-stack/bin/pixel-vpn-start.sh"),
    ("assets/runtime/entrypoints/pixel-vpn-stop.sh", "/data/local/pixel-stack/bin/pixel-vpn-stop.sh"),
    ("assets/runtime/templates/ssh/pixel-ssh-launch.sh", "/data/local/pixel-stack/templates/ssh/pixel-ssh-launch.sh"),
    ("assets/runtime/templates/ssh/pixel-ssh-service-loop.sh", "/data/local/pixel-stack/templates/ssh/pixel-ssh-service-loop.sh"),
    ("assets/runtime/templates/vpn/pixel-vpn-launch.sh", "/data/local/pixel-stack/templates/vpn/pixel-vpn-launch.sh"),
    ("assets/runtime/templates/vpn/pixel-vpn-service-loop.sh", "/data/local/pixel-stack/templates/vpn/pixel-vpn-service-loop.sh"),
    ("assets/pixel-runtime-cleanup", "/data/local/pixel-stack/bin/pixel-runtime-cleanup"),
    ("assets/ticket-root-keyboard", "/data/local/pixel-stack/bin/pixel-ticket-root-keyboard"),
]
rows = []
with zipfile.ZipFile(apk, "w") as archive:
    for index, (member, remote) in enumerate(required):
        payload = f"owned-bytes-{index}\n".encode()
        archive.writestr(member, payload)
        rows.append(remote + "\t" + hashlib.sha256(payload).hexdigest())
pathlib.Path(hashes).write_text("\n".join(rows) + "\n", encoding="utf-8")
PY
selected_hash="$(sha256sum "${selected_apk}" | awk '{print $1}')"
export FAKE_ASSET_HASH_FILE="${selected_hashes}"
empty_hash="e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"

reject_tmp="${TMP_ROOT}/reject-tmp"
mkdir -p "${reject_tmp}"
: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
TMPDIR="${reject_tmp}" run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --apk "${selected_apk}" --action health >"${TMP_ROOT}/selected-health.log" 2>&1
selected_health_rc=$?
set -e
if [[ "${selected_health_rc}" != 2 ]] || [[ -s "${TMP_ROOT}/state/commands" ]] || \
  find "${reject_tmp}" -maxdepth 1 -type d -name 'pixel-selected-apk.*' | grep -q .; then
  echo "FAIL: selected APK on health was not rejected before device access" >&2
  exit 1
fi
set +e
TMPDIR="${reject_tmp}" run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --dry-run --apk "${selected_apk}" --action cleanup >"${TMP_ROOT}/selected-dry-run.log" 2>&1
dry_rc=$?
set -e
if [[ "${dry_rc}" != 2 ]]; then
  echo "FAIL: selected APK on cleanup preview was not rejected" >&2
  exit 1
fi

for bad_apk in "${TMP_ROOT}/missing.apk" "${TMP_ROOT}/config.json" "${TMP_ROOT}/host-mirror/app.apk"; do
  mkdir -p "$(dirname "${bad_apk}")"
  if [[ "${bad_apk}" != "${TMP_ROOT}/missing.apk" ]]; then
    printf '{}\n' > "${bad_apk}"
  fi
  : > "${TMP_ROOT}/state/commands"
  set +e
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
    --device fake-device --apk "${bad_apk}" --skip-build --action redeploy_component --component ssh \
    --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/bad-apk.log" 2>&1
  bad_rc=$?
  set -e
  if [[ "${bad_rc}" != 2 ]] || [[ -s "${TMP_ROOT}/state/commands" ]]; then
    echo "FAIL: unusable APK ${bad_apk} was not rejected before device access" >&2
    cat "${TMP_ROOT}/bad-apk.log" >&2
    exit 1
  fi
done
ln -s "${selected_apk}" "${TMP_ROOT}/linked.apk"
: > "${TMP_ROOT}/state/commands"
set +e
run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --apk "${TMP_ROOT}/linked.apk" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/link-apk.log" 2>&1
link_rc=$?
set -e
if [[ "${link_rc}" != 2 ]] || [[ -s "${TMP_ROOT}/state/commands" ]]; then
  echo "FAIL: symlink APK was not rejected before device access" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
same_log="${TMP_ROOT}/selected-same.log"
same_tmp="$(mktemp -d "${TMP_ROOT}/same-tmp.XXXXXX")"
if ! TMPDIR="${same_tmp}" FAKE_APK_HASH="${selected_hash}" FAKE_ACTION_RESULT_MODE=success \
  FAKE_DISPATCH_OUTPUT='Starting service: owned acceptance witness' \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${same_log}" 2>&1; then
  echo "FAIL: matching selected APK should skip install and continue" >&2
  cat "${same_log}" >&2
  exit 1
fi
if [[ "$(rg -c '^signer$' "${TMP_ROOT}/state/commands")" != 1 ]] || rg -q '^install -r ' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: matching selected APK must be signer-checked once and not installed" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi
if find "${same_tmp}" -maxdepth 1 -type d -name 'pixel-selected-apk.*' | grep -q .; then
  echo "FAIL: successful selected APK run left its private snapshot" >&2
  exit 1
fi
: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
FAKE_APK_HASH="${selected_hash}" run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/selected-timeout.log" 2>&1
timeout_apk_rc=$?
set -e
if [[ "${timeout_apk_rc}" == 0 ]] || ! rg -Fq 'Redeploy recovery summary:' "${TMP_ROOT}/selected-timeout.log" || \
  ! rg -Fq "selectedhash=${selected_hash}" "${TMP_ROOT}/selected-timeout.log" || \
  ! rg -Fq -- "--transport auto --device fake-device --ssh-port 2222" "${TMP_ROOT}/selected-timeout.log" || \
  ! rg -Fq -- "--skip-build --profile fast --action redeploy_component --component ssh" "${TMP_ROOT}/selected-timeout.log" || \
  ! rg -Fq -- "--apk $(printf '%q' "${selected_apk}")" "${TMP_ROOT}/selected-timeout.log"; then
  echo "FAIL: timeout recovery lost the transport identity, original path, hash, or admitted action" >&2
  cat "${TMP_ROOT}/selected-timeout.log" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
diff_log="${TMP_ROOT}/selected-different.log"
if ! FAKE_APK_HASH="${empty_hash}" FAKE_POST_APK_HASH="${selected_hash}" FAKE_ACTION_RESULT_MODE=success \
  FAKE_DISPATCH_OUTPUT='Starting service: owned acceptance witness' \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${diff_log}" 2>&1; then
  echo "FAIL: a different installed APK should be replaced once" >&2
  cat "${diff_log}" >&2
  exit 1
fi
if [[ "$(rg -c '^install -r ' "${TMP_ROOT}/state/commands")" != 1 ]] || [[ "$(rg -c '^signer$' "${TMP_ROOT}/state/commands")" != 1 ]]; then
  echo "FAIL: selected APK replacement was not a single signed install" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi
if ! rg -Fq 'install -r --dexopt-compiler-filter speed ' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: replacement did not request native installation compilation" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
FAKE_PM_OUTPUT='' FAKE_POST_APK_HASH="${selected_hash}" FAKE_DISPATCH_OUTPUT='' \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/selected-absent.log" 2>&1
absent_rc=$?
set -e
if [[ "${absent_rc}" == 0 ]] || [[ "$(rg -c '^install -r ' "${TMP_ROOT}/state/commands")" != 1 ]]; then
  echo "FAIL: absent package should install the selected APK once and keep the original failure" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
FAKE_APK_HASH=UNKNOWN \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/selected-unknown.log" 2>&1
unknown_rc=$?
set -e
if [[ "${unknown_rc}" == 0 ]] || rg -q '^(signer$|install |dispatch$)' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: unknown installed hash continued into install or dispatch" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
FAKE_HASH_EXIT=9 \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/selected-hash-error.log" 2>&1
hash_error_rc=$?
set -e
if [[ "${hash_error_rc}" != 9 ]] || rg -q '^(signer$|install |dispatch$)' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: hash transport failure continued into install or dispatch (status ${hash_error_rc})" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
FAKE_PM_OUTPUT=$'package:/data/app/base.apk\npackage:/data/app/other.apk' \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/selected-multiple.log" 2>&1
multiple_rc=$?
set -e
if [[ "${multiple_rc}" == 0 ]] || rg -q '^(signer$|install |apk-hash$|dispatch$)' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: multiple package paths continued into hashing, install, or dispatch" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
FAKE_SIGNER_EXIT=4 FAKE_APK_HASH="${empty_hash}" \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/selected-signer.log" 2>&1
signer_rc=$?
set -e
if [[ "${signer_rc}" != 4 ]] || rg -q '^(install |dispatch$)' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: signer refusal did not keep its status or reached install" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi

: > "${TMP_ROOT}/state/commands"
rm -f "${TMP_ROOT}/state/apk-installed"
set +e
FAKE_APK_HASH="${empty_hash}" FAKE_POST_APK_HASH="${empty_hash}" \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/selected-mismatch.log" 2>&1
mismatch_rc=$?
set -e
if [[ "${mismatch_rc}" == 0 ]] || [[ "$(rg -c '^install -r ' "${TMP_ROOT}/state/commands")" != 1 ]] || \
  rg -q '^dispatch$' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: post-install mismatch installed again or dispatched" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi

for post_case in 'pm 17' 'hash 9'; do
  read -r post_kind post_status <<<"${post_case}"
  : > "${TMP_ROOT}/state/commands"
  rm -f "${TMP_ROOT}/state/apk-installed" "${TMP_ROOT}/state/asset-hash-count"
  post_tmp="$(mktemp -d "${TMP_ROOT}/post-status.XXXXXX")"
  post_pm_exit=""
  post_hash_exit=""
  if [[ "${post_kind}" == pm ]]; then
    post_pm_exit="${post_status}"
  else
    post_hash_exit="${post_status}"
  fi
  set +e
  TMPDIR="${post_tmp}" FAKE_PM_OUTPUT='' FAKE_POST_PM_EXIT="${post_pm_exit}" FAKE_POST_HASH_EXIT="${post_hash_exit}" \
    FAKE_DISPATCH_OUTPUT='' \
    run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
    --device fake-device --apk "${selected_apk}" --action redeploy_component --component ssh \
    --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/post-status-${post_kind}.log" 2>&1
  post_status_rc=$?
  set -e
  if [[ "${post_status_rc}" != "${post_status}" ]] || [[ "$(rg -c '^install -r ' "${TMP_ROOT}/state/commands")" != 1 ]] || \
    rg -q '^dispatch$' "${TMP_ROOT}/state/commands" || \
    find "${post_tmp}" -maxdepth 1 -type d -name 'pixel-selected-apk.*' | grep -q .; then
    echo "FAIL: post-install ${post_kind} observation did not keep status ${post_status} without dispatch" >&2
    cat "${TMP_ROOT}/post-status-${post_kind}.log" >&2
    cat "${TMP_ROOT}/state/commands" >&2
    exit 1
  fi
done
rm -f "${TMP_ROOT}/state/asset-hash-count" "${TMP_ROOT}/state/apk-installed"
: > "${TMP_ROOT}/state/commands"
if ! FAKE_APK_HASH="${selected_hash}" FAKE_ACTION_RESULT_MODE=success \
  FAKE_DISPATCH_OUTPUT='Starting service: owned acceptance witness' \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/repair.log" 2>&1; then
  echo "FAIL: matching signed bytes should allow one bounded asset repair" >&2
  cat "${TMP_ROOT}/repair.log" >&2
  exit 1
fi
if ! rg -Fq 'apk_refresh' "${TMP_ROOT}/repair.log" || \
  ! rg -Fq 'Runtime asset freshness after action: FRESH' "${TMP_ROOT}/repair.log" || \
  rg -q '^install -r ' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: bounded repair did not reuse the signed selected bytes and recheck fresh" >&2
  cat "${TMP_ROOT}/repair.log" >&2
  exit 1
fi
rm -f "${TMP_ROOT}/state/asset-hash-count" "${TMP_ROOT}/state/apk-installed"
: > "${TMP_ROOT}/state/commands"
set +e
FAKE_APK_HASH="${selected_hash}" FAKE_ASSET_STAY_STALE=1 FAKE_ACTION_RESULT_MODE=success \
  FAKE_DISPATCH_OUTPUT='Starting service: owned acceptance witness' \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action redeploy_component --component ssh \
  --component-release-dir "${TEST_ROOT}/release" >"${TMP_ROOT}/repair-stale.log" 2>&1
repair_stale_rc=$?
set -e
if [[ "${repair_stale_rc}" == 0 ]] || \
  [[ "$(rg -c '^dispatch$' "${TMP_ROOT}/state/commands")" != 1 ]] || \
  ! rg -qx 'repair-accepted' "${TMP_ROOT}/state/commands" || \
  ! rg -Fq 'Runtime asset freshness after action: STALE' "${TMP_ROOT}/repair-stale.log" || \
  rg -Fq 'Runtime asset freshness after action: FRESH' "${TMP_ROOT}/repair-stale.log"; then
  echo "FAIL: a stale post-repair observation was accepted as fresh" >&2
  cat "${TMP_ROOT}/repair-stale.log" >&2
  cat "${TMP_ROOT}/state/commands" >&2
  exit 1
fi
rm -f "${TMP_ROOT}/state/asset-hash-count" "${TMP_ROOT}/state/apk-installed"
: > "${TMP_ROOT}/state/commands"
set +e
FAKE_APK_HASH="${selected_hash}" FAKE_ASSET_HASH_EXIT=9 \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action start_component --component ssh \
  >"${TMP_ROOT}/helper-error.log" 2>&1
helper_error_rc=$?
set -e
if [[ "${helper_error_rc}" != 9 ]] || rg -q '^dispatch$' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: freshness helper failure was not preserved before dispatch" >&2
  cat "${TMP_ROOT}/helper-error.log" >&2
  exit 1
fi
rm -f "${TMP_ROOT}/state/asset-hash-count" "${TMP_ROOT}/state/apk-installed"
: > "${TMP_ROOT}/state/commands"
set +e
FAKE_APK_HASH="${selected_hash}" \
  run_script "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
  --device fake-device --profile fast --apk "${selected_apk}" --action start_component --component ssh \
  >"${TMP_ROOT}/lifecycle-stale.log" 2>&1
lifecycle_rc=$?
set -e
if [[ "${lifecycle_rc}" == 0 ]] || ! rg -Fq 'refusing to run lifecycle-only action' "${TMP_ROOT}/lifecycle-stale.log" || \
  rg -q '^dispatch$' "${TMP_ROOT}/state/commands"; then
  echo "FAIL: stale lifecycle action was not refused" >&2
  cat "${TMP_ROOT}/lifecycle-stale.log" >&2
  exit 1
fi

hold_tmp="${TMP_ROOT}/hold-tmp"
mkdir -p "${hold_tmp}"
python3 - "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" "${TMP_ROOT}" "${hold_tmp}" "${selected_apk}" "${TIMING_REPORTER}" "${TIMING_CAPTURE}" <<'PY'
import os, signal, subprocess, sys, time
from pathlib import Path
script, root, hold, apk, reporter, capture = sys.argv[1:]
env = os.environ.copy()
env.update({
    "PATH": str(Path(root) / "bin") + os.pathsep + env.get("PATH", ""),
    "FAKE_STATE_DIR": str(Path(root) / "state"),
    "FAKE_PIXEL_RUN_ID": "test-run-id",
    "PIXEL_RUN_ID": "test-run-id",
    "ORCHESTRATOR_ACTION_TIMEOUT_SEC": "1",
    "DEPLOY_TIMING_REPORTER": reporter,
    "DEPLOY_TIMING_CAPTURE": capture,
    "PIXEL_APKSIGNER": str(Path(root) / "bin" / "apksigner"),
    "TMPDIR": hold,
    "FAKE_HOLD_CONNECT": "1",
    "ADB_BIN": str(Path(root) / "bin" / "adb"),
    "PIXEL_TRANSPORT": "adb",
    "FAKE_ASSET_HASH_FILE": os.environ.get("FAKE_ASSET_HASH_FILE", ""),
})
for key in ("PIXEL_TRANSPORT_RESOLVED", "PIXEL_TRANSPORT_DEVICE_READY"):
    env.pop(key, None)
release = str(Path(root) / "repo" / "release")

def reap(proc):
    if proc is None:
        return ""
    if proc.poll() is None:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    try:
        output, _ = proc.communicate(timeout=5)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        output, _ = proc.communicate(timeout=5)
    return output or ""

for sig, expected in ((signal.SIGINT, 130), (signal.SIGTERM, 143)):
    state = Path(root) / "state"
    (state / "commands").write_text("")
    for name in ("adb.pid", "apk-installed", "held"):
        (state / name).unlink(missing_ok=True)
    proc = None
    try:
        proc = subprocess.Popen(
            [script, "--device", "fake-device", "--apk", apk, "--action", "redeploy_component",
             "--component", "ssh", "--component-release-dir", release],
            env=env, start_new_session=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        deadline = time.monotonic() + 10
        ready = False
        while time.monotonic() < deadline:
            if (state / "adb.pid").is_file() and any(Path(hold).glob("pixel-selected-apk.*")):
                ready = True
                break
            if proc.poll() is not None:
                break
            time.sleep(0.05)
        if not ready:
            detail = (state / "commands").read_text() if (state / "commands").is_file() else ""
            raise SystemExit("direct signal fixture was not ready: " + detail)
        os.killpg(proc.pid, sig)
        try:
            proc.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            raise SystemExit("direct signal fixture did not exit")
        commands = (state / "commands").read_text() if (state / "commands").is_file() else ""
        if proc.returncode != expected or any(Path(hold).glob("pixel-selected-apk.*")) or "install " in commands or "dispatch" in commands:
            raise SystemExit(f"signal {sig} status {proc.returncode}: {commands}")
    finally:
        reap(proc)
PY

echo "PASS: selected APK install is observed once and cleaned up with the original status"

# A successful native install is not proof that ART produced usable compiled code.
for art_case in speed verify wrong-path wrong-abi wrong-package duplicate-abi unknown legacy-fast legacy-standard fast-nondebug repair repair-failed repair-current status-failed; do
  : > "${TMP_ROOT}/state/commands"
  rm -f "${TMP_ROOT}/state/apk-installed"
  filter=speed; post_filter=speed; debug_flag=''; art_dump_exit=0; profile=standard; expected_rc=0; expected_installs=0
  extra_args=(); extra_env=()
  case "${art_case}" in
    verify) filter=verify; post_filter=verify; expected_rc=1 ;;
    wrong-path) extra_env+=(FAKE_ART_DUMP_OVERRIDE=$'[lv.jolkins.pixelorchestrator]\n  path: /data/app/another.apk\n    arm64: [status=speed] [reason=install] [primary-abi]'); expected_rc=1 ;;
    wrong-abi) extra_env+=(FAKE_ART_DUMP_OVERRIDE=$'[lv.jolkins.pixelorchestrator]\n  path: /data/app/base.apk\n    arm: [status=speed] [reason=install] [primary-abi]'); expected_rc=1 ;;
    wrong-package) extra_env+=(FAKE_ART_DUMP_OVERRIDE=$'[another.package]\n  path: /data/app/base.apk\n    arm64: [status=speed] [reason=install] [primary-abi]'); expected_rc=1 ;;
    duplicate-abi) extra_env+=(FAKE_ART_DUMP_OVERRIDE=$'[lv.jolkins.pixelorchestrator]\n  path: /data/app/base.apk\n    arm64: [status=speed] [reason=install] [primary-abi]\n    arm64: [status=speed] [reason=install] [primary-abi]'); expected_rc=1 ;;
    unknown) filter=unknown; post_filter=unknown; expected_rc=1 ;;
    legacy-fast) filter=run-from-apk; post_filter=run-from-apk; debug_flag=DEBUGGABLE; profile=fast ;;
    legacy-standard) filter=run-from-apk; post_filter=run-from-apk; debug_flag=DEBUGGABLE; expected_rc=1 ;;
    fast-nondebug) filter=run-from-apk; post_filter=run-from-apk; profile=fast; expected_rc=1 ;;
    repair) filter=verify; extra_args+=(--install-apk); expected_installs=1 ;;
    repair-failed) filter=verify; post_filter=verify; extra_args+=(--install-apk); expected_installs=1; expected_rc=1 ;;
    repair-current) extra_args+=(--install-apk) ;;
    status-failed) art_dump_exit=9; expected_rc=1 ;;
  esac
  art_log="${TMP_ROOT}/art-${art_case}.log"
  set +e
  FAKE_COMPILATION_FILTER="${filter}" FAKE_POST_COMPILATION_FILTER="${post_filter}" \
    FAKE_PACKAGE_DEBUGGABLE="${debug_flag}" FAKE_ART_DUMP_EXIT="${art_dump_exit}" \
    FAKE_APK_HASH="${selected_hash}" FAKE_ACTION_RESULT_MODE=success \
    FAKE_DISPATCH_OUTPUT='Starting service: owned acceptance witness' \
    run_script env ${extra_env[@]+"${extra_env[@]}"} "${TEST_ROOT}/tools/deploy_orchestrator_apk.sh" \
      --device fake-device --skip-build --profile "${profile}" --apk "${selected_apk}" \
      --action redeploy_component --component ssh --component-release-dir "${TEST_ROOT}/release" \
      ${extra_args[@]+"${extra_args[@]}"} > "${art_log}" 2>&1
  art_rc=$?
  set -e
  if [[ "${art_rc}" != "${expected_rc}" ]]; then
    echo "FAIL: ART ${art_case}: expected ${expected_rc}, got ${art_rc}" >&2
    cat "${art_log}" >&2
    exit 1
  fi
  install_count="$(rg -c '^install ' "${TMP_ROOT}/state/commands" || true)"
  if [[ "${install_count:-0}" != "${expected_installs}" ]]; then
    echo "FAIL: ART ${art_case} did not use at most its one admitted install" >&2
    cat "${TMP_ROOT}/state/commands" >&2
    exit 1
  fi
  if [[ "${expected_rc}" != 0 ]]; then
    if rg -q '^dispatch$' "${TMP_ROOT}/state/commands"; then
      echo "FAIL: ART ${art_case} dispatched without effective compiled-code proof" >&2
      exit 1
    fi
  else
    python3 - "${TMP_ROOT}/state/commands" <<'PY_ART_ORDER'
import pathlib, sys
commands = pathlib.Path(sys.argv[1]).read_text().splitlines()
assert commands.count("dispatch") == 1
assert commands.index("art-status") < commands.index("dispatch")
PY_ART_ORDER
  fi
  if [[ "${art_case}" == legacy-fast ]] && ! rg -Fq 'UNOPTIMIZED_LEGACY' "${art_log}"; then
    echo "FAIL: legacy rollback claimed optimization" >&2
    exit 1
  fi
done
echo "PASS: installed primary ARM64 ART status gates dispatch and one native optimization repair"
