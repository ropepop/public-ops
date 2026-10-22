#!/usr/bin/env python3
"""Real phase callers must retain the first failure and parent-shell state."""
from pathlib import Path
import os
import re
import shlex
import shutil
import subprocess
import tempfile
import tarfile
import time

ROOT = Path(__file__).resolve().parents[2]
SOURCE = (ROOT / "tools/example.invalid/deploy.sh").read_text()


def function(name):
    match = re.search(r"^" + re.escape(name) + r"\(\) \{\n.*?^\}", SOURCE, re.M | re.S)
    assert match, name
    return match.group() + "\n"


def run(names, body, directory):
    script = "set -euo pipefail\n" + function("run_timed_phase")
    script += """
VALIDATION_PROFILE=fast DEPLOYMENT_TIMING_ACTIVE=0
log() { :; }
deployment_timing_now_millis() { printf 0; }
deployment_timing_elapsed_millis() { printf 0; }
deployment_timing_total_millis() { printf 0; }
"""
    script += "".join(function(name) for name in names) + body
    with tempfile.TemporaryDirectory(prefix="phase-", dir=directory) as scratch:
        return subprocess.run(["bash", "-c", script], cwd=directory, env=dict(os.environ, TMPDIR=scratch), capture_output=True, text=True, timeout=20)


failures = []
def check(condition, message):
    if not condition:
        failures.append(message)


with tempfile.TemporaryDirectory(prefix="deployment-failure-") as raw:
    root = Path(raw).resolve()
    (root / "source").mkdir()
    (root / "release").mkdir()
    common = f"REPO_ROOT={shlex.quote(str(root / 'source'))}\nARBUZAS_RELEASE_DIR={shlex.quote(str(root / 'release'))}\n"
    # Synthetic archive cases have no component; its admission/retention owner
    # is exercised with executable payloads in deployment_artifacts_e2e.py.
    common += "clone_retained_component_artifacts() { :; }\n"
    deploy_body = SOURCE.split('\n  deploy)\n', 1)[1].split('\n    ;;\n', 1)[0]
    preparation_stubs = "".join(name + "() { :; }\n" for name in (
        "require_cmd", "enforce_release_source_policy", "require_tiny_vless_deployed_origin", "resolve_remote_current_release_id",
        "prepare_remote_release_rollback", "csv_join_services", "prepare_deploy_release_payload",
        "prepare_local_release_artifacts", "run_host_mirror_push", "install_remote_config_tools",
        "copy_deploy_release_payload", "install_remote_meshcentral_certificate_runtime",
        "adopt_remote_tiny_vless", "render_deploy_cloudflared_configs", "prepare_remote_jellyfin_runtime",
        "validate_and_prepare_remote_release_compose", "prepare_remote_release_image_aliases",
        "load_remote_component_artifacts", "load_remote_release_images", "prepare_remote_qbittorrent_runtime"))
    for profile in ("standard", "full", "fast"):
        for fault in ("none", "permissions"):
            effects = root / "permission-effects"
            effects.write_text("")
            setup = preparation_stubs + f"VALIDATION_PROFILE={profile} FAULT={fault}\nEFFECTS={shlex.quote(str(effects))}\n" + """
ARBUZAS_RELEASE_ID=fixture LOCAL_RELEASES_ROOT="$PWD" ARBUZAS_HOST=fixture
TARGETED_MODE=1 VALIDATE_TRAIN=0 VALIDATE_SATIKSME=1 DEPLOY_ROLLBACK_DIR=''
DOCKER_GC_REMOTE_STATE_FILE=/synthetic/state.json
REQUESTED_SERVICES=(satiksme_bot)
tiny_vless_deployment_selected() { return 1; }
targeted_service_selected() { [[ "$1" == satiksme_bot ]]; }
remote_root_command() { printf 'layout\n' >> "$EFFECTS"; }
configure_remote_journald_limit() { printf 'journal\n' >> "$EFFECTS"; }
prepare_remote_ticket_runtime_permissions() {
  printf 'permissions\n' >> "$EFFECTS"
  [[ "$FAULT" != permissions ]]
}
preflight_remote_satiksme_private_configuration() { printf 'private\n' >> "$EFFECTS"; }
activate_remote_release_services() { printf 'activate\n' >> "$EFFECTS"; exit 0; }
"""
            result = run(["prepare_remote_host_layout"], setup + deploy_body, root)
            expected = ("layout\njournal\n" if profile != "fast" else "") + "permissions\n"
            if fault == "none": expected += "private\nactivate\n"
            check((result.returncode == 0) == (fault == "none") and effects.read_text() == expected,
                  f"{profile} {fault} changed permission ownership or reached a private/activation effect: {effects.read_text()!r} {result.stderr}")

    # The actual deploy branch must reject an unpatched, unselected VPN before
    # snapshotting or reaching any mutation. Explicit repair remains available.
    tiny_bin = root/'tiny-bin'; tiny_bin.mkdir()
    docker = tiny_bin/'docker'
    docker.write_text('#!/bin/sh\nprintf "%s\\n" "$TINY_REFERENCE"\n'); docker.chmod(0o755)
    retained = root/'retained-releases/retained'; retained.mkdir(parents=True)
    patched = 'example.invalid/tiny-vless-3.8.5-go1.27.3-xray26.10.21:retained'
    for selection, reference, allowed in [('full', 'vendor:legacy', False), ('full', patched, True),
            ('full', patched.replace(':retained', ':../escape'), False), ('repair', 'vendor:legacy', True), ('other', 'vendor:legacy', True)]:
        effects = root/'tiny-origin-effects'; effects.write_text('')
        setup = preparation_stubs + ''.join(function(name) for name in ('tiny_vless_deployment_selected', 'tiny_vless_deployed_release', 'require_tiny_vless_deployed_origin'))
        setup += f"PATH={shlex.quote(str(tiny_bin))}:\"$PATH\"\nexport TINY_REFERENCE={shlex.quote(reference)}\nREMOTE_RELEASES_ROOT={shlex.quote(str(retained.parent))}\nEFFECTS={shlex.quote(str(effects))}\n"
        setup += f"TARGETED_MODE={0 if selection == 'full' else 1} VALIDATE_TINY_VLESS={0 if selection == 'other' else 1}\n"
        setup += "REQUESTED_SERVICES=(" + ('tiny_vless' if selection == 'repair' else 'train_bot') + ")\n"
        setup += "ARBUZAS_RELEASE_ID=fixture LOCAL_RELEASES_ROOT=fixture requested_release_id=''\nremote_root_shell() { bash -euo pipefail -c \"$1\"; }\nprepare_remote_release_rollback() { printf snapshot >> \"$EFFECTS\"; exit 0; }\n"
        result = run([], setup+deploy_body, root)
        check((result.returncode == 0) == allowed and effects.read_text() == ('snapshot' if allowed else ''), f'tiny origin preflight {selection} {reference} reached effects: {effects.read_text()!r} {result.stderr}')
        if selection == 'full' and reference == 'vendor:legacy': check('--services tiny_vless' in result.stderr, 'legacy VPN denial lacks explicit repair command')
    # Unrelated releases validate the exact retained owner, not the new tag.
    setup += function('validate_remote_tiny_vless_workload_health')
    setup += "TARGETED_MODE=0 VALIDATE_TINY_VLESS=1\nexport TINY_REFERENCE="+shlex.quote(patched)+"\nrun_remote_tiny_vless_manager_at_source() { printf '%s' \"$2\"; }\nmark_remote_validation_failed() { exit 91; }\nvalidate_remote_tiny_vless_workload_health /new-release full\n"
    result = run([], setup, root)
    check(result.returncode == 0 and result.stdout == str(retained/'infra/example.invalid/tiny-vless'), 'unselected VPN health lost its retained release owner')

    # Explicit retained rollback must admit its files/images before either
    # qBittorrent member is stopped for preference reconciliation.
    rollback_body = SOURCE.split('\n  rollback)\n', 1)[1].split('\n    ;;\n', 1)[0]
    rollback_bin = root / 'rollback-bin'; rollback_bin.mkdir()
    docker = rollback_bin / 'docker'
    docker.write_text('''#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
if args[:2] == ['image', 'inspect']: raise SystemExit(74 if os.environ['ROLLBACK_FAULT'] == 'missing-image' else 0)
if args[0] == 'compose':
    if os.environ['ROLLBACK_FAULT'] == 'missing-release': raise SystemExit(75)
    model = {'services': {'qbittorrent': {'image': 'example.invalid/qbittorrent:retained'}, 'qbittorrent_housekeeper': {'image': 'example.invalid/qbittorrent-housekeeper:retained'}}}
    if os.environ['ROLLBACK_FAULT'] == 'wrong-runtime': model['services']['qbittorrent']['image'] = 'upstream:latest'
    print(json.dumps(model)); raise SystemExit(0)
raise SystemExit(90)
'''); docker.chmod(0o755)
    for fault in ('none', 'missing-release', 'missing-image', 'wrong-runtime'):
        effects = root / 'rollback-effects'; effects.write_text('')
        setup = f'PATH={shlex.quote(str(rollback_bin))}:"$PATH"\nexport ROLLBACK_FAULT={shlex.quote(fault)}\n' + f"""
DEPLOYMENT_VALIDATE_REMOTE_TOOL={shlex.quote(str(ROOT / 'tools/example.invalid/go/bin/arbuzas-deployment-validate-native'))}
REMOTE_RELEASES_ROOT={shlex.quote(str(root / 'retained-releases'))}
requested_release_id=retained
EFFECTS={shlex.quote(str(effects))}
harden_remote_release_env_permissions() {{ :; }}
qbittorrent_deployment_selected() {{ return 0; }}
previous_release_has_qbittorrent() {{ return 0; }}
jellyfin_deployment_selected() {{ return 1; }}
remote_root_shell() {{ bash -euo pipefail -c "$1"; }}
prepare_remote_qbittorrent_runtime() {{ printf 'stop\\n' >> "$EFFECTS"; return 73; }}
"""
        result = run(['shell_quote', 'compose_image_admission_script'], setup + rollback_body, root)
        check(result.returncode != 0, f'explicit rollback {fault} unexpectedly completed')
        check(effects.read_text() == ('stop\n' if fault == 'none' else ''),
              f'explicit rollback stopped qBittorrent before {fault} target admission: {result.stderr}')
    result = run(["archive_tar", "copy_tree_into_release", "array_contains", "append_unique", "copy_tree_into_fast_release_overlay"], common + """
FAST_RELEASE_OVERLAY_PATHS=()
status=0
run_timed_phase package_release copy_tree_into_fast_release_overlay workloads/missing || status=$?
printf 'status=%s paths=%s\n' "$status" "${#FAST_RELEASE_OVERLAY_PATHS[@]}"
""", root)
    check(result.returncode == 0 and re.search(r"status=[1-9][0-9]* paths=0", result.stdout), "failed real tar copy was accepted or added to the fast overlay")

    result = run(["archive_tar", "copy_tree_into_release"], common + """
mkdir -p source/workloads/fixture
printf expected > source/workloads/fixture/payload
ARBUZAS_RELEASE_DIR="$PWD/missing-directory"
status=0
run_timed_phase package_release copy_tree_into_release workloads/fixture || status=$?
printf 'status=%s\n' "$status"
""", root)
    check(not (root / "workloads/fixture/payload").exists(), "failed destination cd extracted into the caller's directory")
    check(re.search(r"status=[1-9][0-9]*", result.stdout), "failed destination cd was accepted")

    metadata_defaults = "".join(f": ${{{name}:=fixture}}\n" for name in sorted(set(re.findall(r"\$\{(ARBUZAS_[A-Z_]+)", function("prepare_local_release_metadata")))))
    result = run(["prepare_local_release_metadata"], common + metadata_defaults + """
ARBUZAS_USER=fixture ARBUZAS_HOST=fixture
remote_inline_shell() { printf '1001:1001\n'; }
copy_tree_into_release() { return 71; }
compute_release_source_commit() { printf 'unexpected-commit\n'; }
compute_release_source_dirty() { printf clean; }
compute_release_source_sha256() { printf '%064d' 0; }
validate_release_identity_values() { :; }
status=0
run_timed_phase package_release prepare_local_release_metadata || status=$?
printf 'status=%s\n' "$status"
""", root)
    check(result.returncode == 0 and "status=71" in result.stdout, "metadata creation continued after failed tools copy")
    check(not (root / "release/release.env").exists(), "failed metadata preparation wrote release.env")

    mirror = root / "mirror/etc/example.invalid/current"
    mirror.mkdir(parents=True)
    snapshot = mirror / "release.env"
    inherited = "synthetic-existing-service-token"
    forbidden_effect = root / "must-not-source-dotenv"
    baseline = f"ARBUZAS_RELEASE_ID=active-release\nARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN={inherited}\nUNRELATED=$(touch {shlex.quote(str(forbidden_effect))})\n"
    metadata_setup = common + metadata_defaults + f"HOST_MIRROR_ROOT={shlex.quote(str(root / 'mirror'))}\nHOST_MIRROR_SCRIPT={shlex.quote(str(ROOT / 'tools/example.invalid/host-mirror.sh'))}\nHOST_MIRROR_PROFILE=example.invalid\n" + """
previous_release_id=active-release
remote_inline_shell() { printf '1001:1001\n'; }
copy_tree_into_release() { :; }
compute_release_source_commit() { printf 'metadata-test-commit'; }
compute_release_source_dirty() { printf clean; }
compute_release_source_sha256() { printf '%064d' 0; }
validate_release_identity_values() { :; }
"""
    for binding, contents, expected, succeeds, fault in [
        (None, baseline, inherited, True, None),
        ("", baseline, inherited, True, None),
        (None, baseline.replace(inherited, ""), "", True, None),
        ("synthetic-explicit-token", None, "synthetic-explicit-token", True, None),
        (None, None, None, False, None),
        (None, baseline.replace("active-release", "stale-release"), None, False, None),
        (None, baseline + f"ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN={inherited}\n", None, False, None),
        (None, baseline + "ARBUZAS_RELEASE_ID=active-release\n", None, False, None),
        (None, baseline, inherited, True, "public-mode"),
        (None, baseline, None, False, "symlink"),
        (None, baseline, None, False, "fifo"),
    ]:
        snapshot.unlink(missing_ok=True)
        if contents is not None:
            snapshot.write_text(contents)
            snapshot.chmod(0o644 if fault == "public-mode" else 0o600)
            if fault == "symlink":
                linked = root / "linked-snapshot"
                snapshot.rename(linked)
                snapshot.symlink_to(linked)
            elif fault == "fifo":
                snapshot.unlink()
                os.mkfifo(snapshot, 0o600)
        target = root / "release/release.env"
        target.write_text("prior-metadata-must-survive\n")
        binding_setup = "unset ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN\n" if binding is None else f"ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN={shlex.quote(binding)}\n"
        result = run(["prepare_local_release_metadata"], metadata_setup + binding_setup + """
status=0
run_timed_phase package_release prepare_local_release_metadata || status=$?
printf 'status=%s\n' "$status"
""", root)
        if succeeds:
            check(result.returncode == 0 and "status=0" in result.stdout, "valid service-token metadata preparation failed")
            lines = target.read_text().splitlines()
            check([line for line in lines if line.startswith("ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN=")] == [f"ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN={expected}"], "metadata lost the inherited token or explicit nonempty precedence")
            check(target.stat().st_mode & 0o777 == 0o600, "preserved service-token metadata was not private")
            if fault == "public-mode":
                check(snapshot.stat().st_mode & 0o777 == 0o600, "fresh-checkout service-token snapshot was not repaired")
        else:
            check(result.returncode == 0 and re.search(r"status=[1-9][0-9]*", result.stdout), "unsafe service-token snapshot was accepted")
            check(target.read_text() == "prior-metadata-must-survive\n", "unsafe snapshot overwrote prior metadata")
        check(inherited not in result.stdout + result.stderr and "synthetic-explicit-token" not in result.stdout + result.stderr, "service token leaked into metadata diagnostics")
        check(not forbidden_effect.exists(), "metadata executed an unrelated dotenv entry")

    result = run(["prepare_local_release_metadata"], metadata_setup + """
ARBUZAS_MESHCENTRAL_IMAGE=''
ARBUZAS_RELEASE_ID=explicit-release-id
ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN=synthetic-explicit-token
prepare_local_release_metadata
""", root)
    check(result.returncode == 0 and 'ARBUZAS_MESHCENTRAL_IMAGE=example.invalid/meshcentral-1.3.0-node24.22.1:explicit-release-id' in target.read_text(),
          'MeshCentral default did not follow the effective requested release ID')
    for image, allowed in [('example.invalid/meshcentral-1.3.0-node24.22.1:explicit-release-id', True), ('vendor:old', False)]:
        effects = root/'mesh-preactivation-effects'; effects.write_text('')
        body = f"ARBUZAS_RELEASE_ID=explicit-release-id ARBUZAS_MESHCENTRAL_IMAGE={shlex.quote(image)} TARGETED_MODE=1 REMOTE_RELEASES_ROOT=fixture\nEFFECTS={shlex.quote(str(effects))}\n"
        body += "targeted_service_selected() { [[ $1 == meshcentral ]]; }\ncompose_pull_service_args() { :; }\nshell_quote() { printf '%q' \"$1\"; }\nremote_root_shell() { printf compose >> \"$EFFECTS\"; }\n"
        body += "".join(f"{name}=fixture\n" for name in ['ARBUZAS_CLOUDFLARED_IMAGE', 'ARBUZAS_TICKET_CLOUDFLARED_IMAGE'])
        result = run(['validate_and_prepare_remote_release_compose'], body + 'validate_and_prepare_remote_release_compose\n', root)
        check((result.returncode == 0) == allowed and bool(effects.read_text()) == allowed,
              'MeshCentral selected old override reached preparation or valid release image was denied')

    for owner in ["prepare_local_release_bundle", "prepare_local_fast_release_overlay"]:
        result = run([owner], common + """
ARBUZAS_RELEASE_ID=fixture VALIDATE_TINY_VLESS=0
COMPOSE_TARGET_SERVICES=(ticket_remote)
copy_tree_into_release() { printf 'copy-failed\n'; return 74; }
copy_tree_into_fast_release_overlay() { copy_tree_into_release; }
prepare_local_release_metadata() { printf 'unexpected-metadata\n'; }
append_unique() { :; }
status=0
""" + f"run_timed_phase package_release {owner} || status=$?\n" + "printf 'status=%s\n' \"$status\"\n", root)
        check(result.returncode == 0 and "status=74" in result.stdout and result.stdout.count("copy-failed") == 1 and "unexpected-metadata" not in result.stdout, f"{owner} continued after a failed source copy")

    result = run(["compute_release_source_dirty"], """
REPO_ROOT=fixture
git() { [[ "$*" != *' status '* ]] || return 75; }
status=0
run_timed_phase source compute_release_source_dirty || status=$?
printf 'status=%s\n' "$status"
""", root)
    check(result.returncode == 0 and "status=75" in result.stdout and "clean" not in result.stdout, "failed Git inspection became clean source")

    (root / "release/release.env").write_text("synthetic metadata\n")
    (root / "release/infra/example.invalid/docker").mkdir(parents=True)
    (root / "release/infra/example.invalid/docker/compose.yml").write_text("services: {}\n")
    for service in ("train-bot", "satiksme-bot", "ticket-remote"):
        asset = root / f"release/workloads/{service}/internal/web/static/app.js"
        asset.parent.mkdir(parents=True)
        asset.write_text("synthetic asset\n")
    current = root / "fault-current"
    current.symlink_to(root / "release", target_is_directory=True)
    for owner in ["copy_release_to_remote", "copy_fast_release_overlay_to_remote"]:
        for fault in ["compression", "upload", "extract", "measurement"]:
            effects = root / "effects"
            effects.write_text("")
            result = run(["shell_quote", "archive_tar", "pack_runtime_release", "clone_reused_tiny_release_artifacts", owner], common + f"export EFFECTS={shlex.quote(str(effects))}\n" + f"export FAULT={fault}\n" + """
ARBUZAS_RELEASE_ID=fixture ARBUZAS_HOST=fixture VALIDATE_TINY_VLESS=0
REMOTE_RELEASES_ROOT="$PWD/fault-releases" REMOTE_CURRENT_LINK="$PWD/fault-current"
ARCHIVE="$PWD/fault-upload.tar.gz"
FAST_RELEASE_OVERLAY_PATHS=(release.env)
gzip() { [[ "$FAULT" != compression ]] || return 78; command gzip "$@"; }
python3() { [[ "$FAULT" != measurement ]] || { echo 'synthetic metadata failure' >&2; return 79; }; command python3 "$@"; }
harden_remote_release_env_permissions() { :; }
upload_remote_file() { printf 'upload\n' >> "$EFFECTS"; [[ "$FAULT" != upload ]] || return 72; UPLOADED_PATH="$2"; cp "$1" "$ARCHIVE"; }
sudo() { [[ "$1" == -n ]]; shift; "$@"; }
tar() {
  if [[ "$1" == --no-same-owner ]]; then
    printf 'extract\n' >> "$EFFECTS"
    [[ "$FAULT" != extract ]] || return 73
  fi
  command tar "$@"
}
mv() { printf 'publish\n' >> "$EFFECTS"; command mv "$@"; }
export -f sudo tar mv
remote_shell() { local script="${1//$UPLOADED_PATH/$ARCHIVE}"; bash -euo pipefail -c "$script"; }
status=0
""" + f"run_timed_phase upload_release {owner} || status=$?\n" + "printf 'status=%s\n' \"$status\"\n", root)
            expected = {"compression": "78", "upload": "72", "extract": "73", "measurement": "0"}[fault]
            check(result.returncode == 0 and f"status={expected}" in result.stdout, f"{owner} lost {fault} failure: {result.stdout} {result.stderr}")
            expected_effects = {"compression": "", "upload": "upload\n", "extract": "upload\nextract\n",
                               "measurement": "upload\nextract\npublish\n"}
            check(effects.read_text() == expected_effects[fault], f"{owner} ran an effect after {fault} failure")
            if fault in ("compression", "measurement"):
                check('Release archive bytes:' not in result.stdout and 'synthetic metadata failure' not in result.stderr,
                      f"{owner} reported incomplete archive bytes or exposed a metadata-only error")

    # Both image and file-package producers stop before Docker on compiler failure.
    qbit_images = root / 'qbit-build/infra/example.invalid/docker/images'
    qbit_images.mkdir(parents=True)
    for name in ('qbittorrent.Dockerfile', 'qbittorrent-entrypoint.sh', 'qbittorrent-memory-health.sh'):
        shutil.copyfile(ROOT / 'infra/example.invalid/docker/images' / name, qbit_images / name)
    shutil.copytree(ROOT / 'infra/example.invalid/docker/images/vuetorrent-2.34.1-overlay', qbit_images / 'vuetorrent-2.34.1-overlay')
    for service, program in (("qbittorrent", "arbuzas-qbittorrent-runtime"),
                             ("ticket_phone_bridge", "arbuzas-ticket-phone-bridge")):
        effects = root / (service + "-image-effects")
        effects.write_text("")
        body = common + f"COMPOSE_BUILD_SERVICES=({service})\nEFFECTS={shlex.quote(str(effects))}\n"
        if service == 'qbittorrent': body += f'ARBUZAS_RELEASE_DIR={shlex.quote(str(root / "qbit-build"))}\n'
        body += """
prepare_component_artifact_reuse() { :; }
release_image_references() { printf 'example.invalid/fixture:source\n'; }
release_image_recipe() { printf 'example.invalid/fixture fixture.Dockerfile .\n'; }
check_local_build() { :; }
build_local_native_tools() { printf '%s\n' "${@: -1}" >> "$EFFECTS"; return 71; }
local_docker() { printf 'unexpected Docker\n' >> "$EFFECTS"; return 73; }
status=0
"""
        owner = 'build_local_component_artifacts' if service == 'qbittorrent' else 'build_local_release_images'
        body += f'run_timed_phase build_images {owner} || status=$?\nprintf "status=%s\\n" "$status"\n'
        result = run(["archive_tar", "array_contains", owner], body, root)
        check(result.returncode == 0 and "status=71" in result.stdout,
              f"{service} image producer lost native compiler failure: {result.stdout} {result.stderr}")
        check(effects.read_text() == program + "\n", f"{service} image producer ran Docker after failed native compilation")

    (root / "release/workloads/qbittorrent-housekeeper").mkdir(parents=True)
    for fault, expected in (("go", "74"), ("export", "73")):
        effects = root / "component-effects"
        effects.write_text("")
        result = run(["array_contains", "build_local_component_artifacts"], common + f"FAULT={fault}\nEFFECTS={shlex.quote(str(effects))}\n" + """
COMPOSE_BUILD_SERVICES=(qbittorrent_housekeeper)
prepare_component_artifact_reuse() { printf -v "${2}_BASE" '%s' ''; }
export GOFLAGS=-overlay=/outside/overlay.json GOWORK=/outside/go.work GOAMD64=v3
check_local_build() { :; }
require_cmd() { :; }
go() {
  [[ "$GOENV" == off && "$GOFLAGS" == '' && "$GOWORK" == off && "$GOTOOLCHAIN" == go1.26.10 && "$CGO_ENABLED" == 0 && "$GOOS" == linux && "$GOARCH" == amd64 && "$GOAMD64" == v1 ]] || return 75
  [[ " $* " == *' -buildvcs=false '* ]] || return 75
  printf 'compile\n' >> "$EFFECTS"
  [[ "$FAULT" != go ]] || return 74
  while [[ "$1" != -o ]]; do shift; done
  printf 'candidate bytes\n' > "$2"
}
local_docker() { printf 'export\n' >> "$EFFECTS"; return 73; }
status=0
run_timed_phase build_images build_local_component_artifacts || status=$?
printf 'status=%s\n' "$status"
""", root)
        check(result.returncode == 0 and f"status={expected}" in result.stdout,
              f"component producer lost {fault} failure: {result.stdout} {result.stderr}")
        check(effects.read_text() == ("compile\n" if fault == "go" else "compile\nexport\n"),
              f"component producer continued after {fault} failure")

    for fault in ("local", "staged"):
        effects = root / "validator-build-effects"
        effects.write_text("")
        body = f"SCRIPT_DIR={shlex.quote(str(ROOT / 'tools/example.invalid'))}\nFAULT={fault}\nEFFECTS={shlex.quote(str(effects))}\n"
        body += """
require_cmd() { :; }
make() {
  printf '%s\n' "${@: -1}" >> "$EFFECTS"
  [[ "$FAULT" != local && "${@: -1}" == build-validator ]] || return 74
}
local_docker() { printf 'docker\n' >> "$EFFECTS"; return 75; }
status=0
"""
        body += f'run_timed_phase build_native build_local_native_tools {shlex.quote(str(ROOT / "tools/example.invalid/go"))} {shlex.quote(str(root / "validator-native"))} arbuzas-deployment-validate || status=$?\n'
        body += 'printf "status=%s\n" "$status"\n'
        result = run(["build_deployment_validator", "build_local_native_tools", "config_tools_prepare_source"], body, root)
        check(result.returncode == 0 and "status=74" in result.stdout,
              f"validator producer lost {fault} Go compiler failure: {result.stdout} {result.stderr}")
        check(effects.read_text().splitlines() == (["build-validator"] if fault == "local" else ["build-validator", "build-validator-linux"]),
              f"validator producer continued after {fault} compiler failure or invoked Docker for its Go-only build")

    # Empty GOFLAGS alone falls back to persisted config; use the actual compiler.
    memory_source = root / "memory-source"
    for name in ("go.mod", "go.sum", "Makefile", "cmd/arbuzas-memory-report/main.go"):
        target = memory_source / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / "tools/example.invalid/go" / name, target)
    shutil.copytree(ROOT / "tools/example.invalid/go/cmd", memory_source / "cmd", dirs_exist_ok=True)
    shutil.copytree(ROOT / "tools/example.invalid/go/internal", memory_source / "internal")
    housekeeper = root / "release/workloads/qbittorrent-housekeeper"
    for source in (ROOT / "workloads/qbittorrent-housekeeper").glob("*.go"):
        shutil.copyfile(source, housekeeper / source.name)
    for name in ("go.mod", "Makefile"):
        shutil.copyfile(ROOT / "workloads/qbittorrent-housekeeper" / name, housekeeper / name)
    persisted = root / "synthetic-goenv"
    persisted.write_text(f"GOFLAGS=-overlay={root / 'missing-overlay.json'}\nGOOS=windows\nGOARCH=arm64\n")
    persisted.chmod(0o600)
    env = dict(os.environ, GOENV=str(persisted), GOFLAGS="", GOOS="", GOARCH="", GOWORK="off",
               GOTOOLCHAIN="go1.26.10", CGO_ENABLED="0", GOAMD64="v3")
    cpu_override = root / "unbounded-cpu-target"
    override_env = dict(env, GOENV="off", GOOS="linux", GOARCH="amd64", GOAMD64="v3")
    override = subprocess.run(["go", "build", "-o", str(cpu_override), "./cmd/arbuzas-memory-report"],
                              cwd=memory_source, env=override_env, capture_output=True, text=True, timeout=20)
    override_info = subprocess.run(["go", "version", "-m", str(cpu_override)], capture_output=True, text=True, timeout=10)
    check(override.returncode == 0 and "GOAMD64=v3" in override_info.stdout,
          "ambient CPU target negative control did not reach the real compiler")
    before = subprocess.run(["go", "build", "-o", str(root / "pre-fix"), "./cmd/arbuzas-memory-report"],
                            cwd=memory_source, env=env, capture_output=True, text=True, timeout=20)
    check(before.returncode != 0 and "missing-overlay.json" in before.stderr,
          "persisted GOFLAGS negative control did not reach the real compiler")
    bindings = f"export GOENV={shlex.quote(str(persisted))} GOFLAGS='' GOOS='' GOARCH='' GOAMD64=v3\n"
    bindings += "require_cmd() { command -v \"$1\" >/dev/null; }\n"
    body = bindings
    body += f"MEMORY_REPORT_SOURCE={shlex.quote(str(memory_source))}\n"
    body += f"build_memory_report {shlex.quote(str(root / 'memory-native'))}\n"
    body += f"build_memory_report {shlex.quote(str(root / 'memory-linux'))} linux amd64\n"
    result = run(["build_memory_report"], body, root)
    check(result.returncode == 0, f"memory producer inherited persisted Go config: {result.stderr}")
    for source, targets in ((memory_source, ["build", "build-linux"]), (housekeeper, ["build", "linux"])):
        made = subprocess.run(["make", *targets], cwd=source, env=env, capture_output=True, text=True, timeout=20)
        check(made.returncode == 0, f"{source.name} Makefile inherited persisted Go config: {made.stderr}")
    if result.returncode == 0:
        check((root / "memory-native").read_bytes() == (memory_source / "bin/arbuzas-memory-report-native").read_bytes()
              and (root / "memory-linux").read_bytes() == (memory_source / "bin/arbuzas-memory-report").read_bytes(),
              "memory producer differs from the pinned Make artifacts")
        help_result = subprocess.run([root / "memory-native", "--help"], capture_output=True, timeout=10)
        check(help_result.returncode == 0 and b"--meminfo PATH" in help_result.stdout, "memory native producer cross-targeted")
    for artifact in (root / "memory-linux", memory_source / "bin/arbuzas-deployment-validate", housekeeper / "qbittorrent-housekeeper-linux"):
        if not artifact.is_file():
            # Housekeeper's canonical Linux target is owned by its Makefile.
            artifact = housekeeper / "bin/qbittorrent-housekeeper"
        info = subprocess.run(["go", "version", "-m", str(artifact)], capture_output=True, text=True, timeout=10)
        check(info.returncode == 0 and "GOAMD64=v1" in info.stdout,
              f"Linux artifact inherited ambient GOAMD64=v3: {artifact.name}")
    # Make's ambient control files/options must not replace immutable build inputs.
    flags = bindings + f"export MAKEFLAGS=-e MAKEFILES={shlex.quote(str(root / 'missing-makefile'))} GNUMAKEFLAGS=-e MFLAGS=-e\n"
    flags += f"SCRIPT_DIR={shlex.quote(str(ROOT / 'tools/example.invalid'))}\n"
    flags += 'build_deployment_validator\n'
    result = run(["build_deployment_validator"], flags, root)
    check(result.returncode == 0, f"validator producer inherited ambient Make/Go control inputs: {result.stderr}")
    # Exercise the complete real Go-only producer from its admitted immutable source.
    eight = ["arbuzas-qbittorrent-config", "arbuzas-cloudflared-config", "arbuzas-release-env",
             "arbuzas-tailscale-route", "arbuzas-jellyfin-bootstrap", "arbuzas-qbittorrent-storage",
             "arbuzas-deployment-validate", "arbuzas-public-validate"]
    destination = root / "eight-native"
    body = flags.removesuffix('build_deployment_validator\n')
    body += f"DEPLOYMENT_VALIDATE_LOCAL_TOOL={shlex.quote(str(ROOT / 'tools/example.invalid/go/bin/arbuzas-deployment-validate-native'))}\n"
    body += "umask 077\n"
    body += "local_docker() { echo 'Go-only producer invoked Docker' >&2; return 75; }\n"
    body += 'build_local_native_tools ' + shlex.quote(str(ROOT / 'tools/example.invalid/go')) + ' ' + shlex.quote(str(destination)) + ' ' + ' '.join(eight) + '\n'
    started = time.perf_counter()
    result = run(["build_deployment_validator", "build_local_native_tools", "config_tools_prepare_source"], body, root)
    elapsed = time.perf_counter() - started
    check(result.returncode == 0, f"complete native-eight Go producer failed: {result.stderr}")
    if result.returncode == 0:
        for program in eight:
            actual = destination / program
            check(actual.stat().st_mode & 0o7777 == 0o755,
                  f"native producer executable mode differs under private umask: {program}")
            check(actual.read_bytes() == (ROOT / 'tools/example.invalid/go/bin' / program).read_bytes(),
                  f"immutable native-eight producer differs from canonical Linux output: {program}")
        print(f"Native-eight Go-only generation: {elapsed:.6f}s; actual staged compiler and ELF admission; current warm cache.")
    component = root / "release/generated/artifacts/qbittorrent_housekeeper/qbittorrent-housekeeper"
    component.unlink()
    result = run(["array_contains", "build_local_component_artifacts"], common + bindings + """
COMPOSE_BUILD_SERVICES=(qbittorrent_housekeeper)
prepare_component_artifact_reuse() { printf -v "${2}_BASE" '%s' ''; }
check_local_build() { :; }
local_docker() { return 73; }
status=0
build_local_component_artifacts || status=$?
printf 'status=%s\n' "$status"
""", root)
    check(result.returncode == 0 and "status=73" in result.stdout,
          f"Housekeeper producer failed before its isolated runtime export: {result.stderr}")
    check(component.is_file() and component.read_bytes() == (housekeeper / "bin/qbittorrent-housekeeper").read_bytes(),
          "Housekeeper producer differs from its pinned Linux Make artifact")

    native_inputs = root / "native-inputs"
    native_inputs.mkdir()
    tiny_payloads = {name: f"retained {name}\n".encode() for name in (
        "tiny-vless-manager", "tiny-vless-host-policy", "tiny-vless-source.sha256", "tiny-vless-binaries.sha256")}
    for name, payload in tiny_payloads.items():
        (native_inputs / name).write_bytes(payload)
    tiny_source = root / "release/tools/example.invalid/go/cmd/tiny-vless-manager"
    tiny_source.mkdir(parents=True)
    (tiny_source / "main.go").write_text("staged Tiny Go source\n")
    preparation = common + f"NATIVE_INPUTS={shlex.quote(str(native_inputs))}\n" + """
VALIDATE_TINY_VLESS=0
FAST_RELEASE_OVERLAY_PATHS=()
targeted_service_selected() { [[ "$1" == meshcentral && "$MESH_SELECTED" == 1 ]]; }
build_local_release_images() { :; }
build_local_component_artifacts() { :; }
build_deployment_validator() { printf 'host-validator\n'; }
build_local_native_tools() {
  local source="$1" destination="$2" program; shift 2
  mkdir -p "$destination"
  for program in "$@"; do
    if [[ -f "$NATIVE_INPUTS/$program" ]]; then cp "$NATIVE_INPUTS/$program" "$destination/$program"
    else printf 'prior operator\n' > "$destination/$program"; fi
  done
  if [[ " $* " == *' tiny-vless-manager '* ]]; then cp "$NATIVE_INPUTS/"*.sha256 "$destination/"; fi
}
"""
    seed = root / "release/generated/native"
    for profile, targeted, mesh, expected in (
        ("full", 0, 0, {"arbuzas-deployment-validate", "arbuzas-docker-gc", "arbuzas-meshcentral-renew-cert"}),
        ("fast", 1, 0, set()),
        ("fast", 1, 1, {"arbuzas-deployment-validate", "arbuzas-meshcentral-renew-cert"}),
        ("standard", 1, 0, {"arbuzas-deployment-validate", "arbuzas-docker-gc"}),
    ):
        shutil.rmtree(seed, ignore_errors=True)
        body = preparation + f"VALIDATION_PROFILE={profile} TARGETED_MODE={targeted} MESH_SELECTED={mesh}\n"
        result = run(["append_unique", "config_tools_names", "prepare_local_release_artifacts"],
                     body + "run_timed_phase build_images prepare_local_release_artifacts\n", root)
        check(result.returncode == 0, f"{profile} release artifact preparation failed: {result.stderr}")
        check(seed.is_dir() and {path.name for path in seed.iterdir()} == expected | set(tiny_payloads),
              f"{profile} advance preparation rebuilt deferred configuration tools or lost independent consumers")
        if profile == "fast" and not mesh:
            check("host-validator" in result.stdout, "fast preparation omitted its host artifact validator")
    for profile in ("standard", "fast"):
        body = preparation + f"VALIDATION_PROFILE={profile} TARGETED_MODE=1 MESH_SELECTED=0\n" + """
build_deployment_validator() { return 73; }
build_local_native_tools() { return 73; }
build_local_release_images() { printf 'later-build\n'; }
status=0
run_timed_phase build_images prepare_local_release_artifacts || status=$?
printf 'status=%s\n' "$status"
"""
        result = run(["config_tools_names", "prepare_local_release_artifacts"], body, root)
        check(result.returncode == 0 and "status=73" in result.stdout and "later-build" not in result.stdout,
              f"{profile} native preparation failure continued to later artifacts: {result.stderr}")
    tiny_ready = all((seed / name).is_file() for name in tiny_payloads)
    check(tiny_ready, "bundled Tiny source lost its required artifacts when VPN validation was unselected")
    if tiny_ready:
        retained = {
            "release.env": b"synthetic seed metadata\n",
            "infra/example.invalid/docker/compose.yml": b"services: {}\n",
            "infra/example.invalid/qbittorrent/install-storage.sh": b"runtime storage owner\n",
            "infra/example.invalid/meshcentral/arbuzas-meshcentral-cert-renew.timer": b"runtime timer\n",
            "infra/example.invalid/tiny-vless/rust/Cargo.lock": b"source-bound Tiny lock\n",
            "infra/example.invalid/tiny-vless/rust/src/main.rs": b"source-bound Tiny code\n",
            "generated/cloudflared/train-bot.yml": b"runtime tunnel config\n",
            "generated/artifacts/images.tar.gz": b"completed image\n",
            "generated/artifacts/images.receipt": b"image identity receipt\n",
            "generated/artifacts/images.upload-receipt": b"image byte receipt\n",
            "generated/artifacts/source-inspect.json": b"image platform receipt\n",
            "tools/example.invalid/migrate_satiksme_analyzer_secrets.py": b"runtime migration owner\n",
            "workloads/train-bot/internal/web/static/app.css": b"served Train style\n",
            "workloads/train-bot/internal/web/static/external-feed.js": b"served Train external feed\n",
            "workloads/train-bot/internal/web/static/vendor/leaflet.js": b"served Train map library\n",
            "workloads/train-bot/internal/web/static/vendor/leaflet.css": b"served Train map style\n",
            "workloads/satiksme-bot/internal/web/static/app.css": b"served Satiksme style\n",
            "workloads/satiksme-bot/internal/web/static/leaflet/leaflet.js": b"served Satiksme map library\n",
            "workloads/satiksme-bot/internal/web/static/leaflet/leaflet.css": b"served Satiksme map style\n",
            **{f"workloads/{service}/internal/web/static/app.js": f"served {service}\n".encode()
               for service in ("train-bot", "satiksme-bot", "ticket-remote")},
        }
        omitted = {
            "tools/example.invalid/rust/src/main.rs": b"compiler source\n",
            "tools/example.invalid/rust/tests/example.py": b"developer test\n",
            "workloads/shared-go/example.go": b"shared compiler source\n",
            "workloads/shared-rust/example.rs": b"shared compiler source\n",
            "workloads/ticket-remote/cmd/ticket-remote/main.go": b"application compiler source\n",
            "workloads/ticket-remote/web-client/example.test.mjs": b"developer test\n",
            "workloads/ticket-remote/README.md": b"developer guide\n",
            "workloads/satiksme-bot/internal/web/static/live-client.js": b"embedded image asset\n",
            "workloads/train-bot/internal/web/static/maps.svg": b"embedded image artwork\n",
            "workloads/ticket-remote/internal/web/static/index.html": b"embedded image page\n",
        }
        for name, payload in {**retained, **omitted}.items():
            path = root / "release" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(payload)
        stale_asset = "workloads/train-bot/internal/web/static/live-client.js"
        for name in (stale_asset, "workloads/train-bot/internal/web/static/app.js", "workloads/satiksme-bot/internal/web/static/live-client.js"):
            path = root / "source" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"retired ignored build\n" if name == stale_asset else (retained | omitted)[name])
        result = run(["archive_tar", "copy_tree_into_release"], common + """
run_timed_phase package_release copy_tree_into_release workloads/train-bot
run_timed_phase package_release copy_tree_into_release workloads/satiksme-bot
""", root)
        check(result.returncode == 0 and not (root / "release" / stale_asset).exists(),
              "initial staging retained Train's retired ignored live asset")
        (root / "release/release.env").chmod(0o600)
        operator = "arbuzas-deployment-validate"
        local_operator_inode = (seed / operator).stat().st_ino
        releases = root / "remote-releases"
        transport = f"REMOTE_RELEASES_ROOT={shlex.quote(str(releases))}\nARCHIVE={shlex.quote(str(root / 'uploaded.tar.gz'))}\n" + """
ARBUZAS_HOST=fixture VALIDATE_TINY_VLESS=0
harden_remote_release_env_permissions() { :; }
upload_remote_file() { UPLOADED_PATH="$2"; cp "$1" "$ARCHIVE"; cp "$1" "$ARCHIVE.capture"; }
sudo() { [[ "$1" == -n ]]; shift; "$@"; }
export -f sudo
remote_shell() { local script="${1//$UPLOADED_PATH/$ARCHIVE}"; bash -euo pipefail -c "$script"; }
"""
        result = run(["shell_quote", "archive_tar", "pack_runtime_release", "clone_reused_tiny_release_artifacts", "copy_release_to_remote"],
                     common + transport + "ARBUZAS_RELEASE_ID=complete-fixture\nrun_timed_phase upload_release copy_release_to_remote\n", root)
        check(result.returncode == 0, f"standard runtime delivery failed: {result.stderr}")
        check(re.findall(r"^Release archive bytes: ([0-9]+)$", result.stdout, re.M) == [str((root / "uploaded.tar.gz.capture").stat().st_size)],
              "standard delivery did not report the completed archive's actual byte length")
        complete = releases / "complete-fixture"
        for name, payload in retained.items():
            check((complete / name).is_file() and (complete / name).read_bytes() == payload,
                  f"standard delivery lost runtime file: {name}")
        for name in omitted:
            check(not (complete / name).exists(), f"standard delivery included compiler/developer file: {name}")
            check((root / "release" / name).read_bytes() == omitted[name], f"packing changed local source: {name}")
        check(not (complete / stale_asset).exists(), "standard delivery retained Train's retired live asset")
        check(not list((complete / "generated/native").glob("arbuzas-*")), "standard delivery duplicated installed operator programs")
        check((seed / operator).read_bytes() == b"prior operator\n" and (seed / operator).stat().st_ino == local_operator_inode,
              "standard packing changed the local operator artifact")
        overlay = root / "overlay"
        overlay_native = overlay / "generated/native"
        overlay_native.mkdir(parents=True)
        (overlay / "release.env").write_text("synthetic overlay metadata\n")
        (overlay_native / operator).write_bytes(b"replacement operator\n")
        asset = "workloads/ticket-remote/internal/web/static/app.js"
        (overlay / asset).parent.mkdir(parents=True)
        (overlay / asset).write_bytes(b"replacement served asset\n")
        (overlay / "workloads/ticket-remote/cmd").mkdir()
        (overlay / "workloads/ticket-remote/cmd/main.go").write_bytes(b"local build input\n")
        prior_asset_inode = (complete / asset).stat().st_ino
        current = root / "current"
        current.symlink_to(complete, target_is_directory=True)
        result = run(["shell_quote", "archive_tar", "pack_runtime_release", "clone_reused_tiny_release_artifacts", "copy_fast_release_overlay_to_remote"],
                     f"ARBUZAS_RELEASE_DIR={shlex.quote(str(overlay))}\nREMOTE_CURRENT_LINK={shlex.quote(str(current))}\n" + transport + """
ARBUZAS_RELEASE_ID=retention-fixture
FAST_RELEASE_OVERLAY_PATHS=(release.env workloads/ticket-remote generated/native)
run_timed_phase upload_release copy_fast_release_overlay_to_remote
""", root)
        check(result.returncode == 0, f"fast artifact overlay failed: {result.stderr}")
        check(re.findall(r"^Release archive bytes: ([0-9]+)$", result.stdout, re.M) == [str((root / "uploaded.tar.gz.capture").stat().st_size)],
              "fast delivery did not report the completed archive's actual byte length")
        candidate = releases / "retention-fixture"
        for name, payload in tiny_payloads.items():
            check((candidate / "generated/native" / name).is_file() and (candidate / "generated/native" / name).read_bytes() == payload,
                  f"unselected Tiny artifact disappeared during fast overlay: {name}")
            check((complete / "generated/native" / name).read_bytes() == payload, f"fast overlay changed the prior Tiny artifact: {name}")
        check(not list((candidate / "generated/native").glob("arbuzas-*")), "fast delivery duplicated installed operator programs")
        check((candidate / asset).is_file() and (candidate / asset).read_bytes() == b"replacement served asset\n",
              "fast overlay did not publish the selected served asset")
        check((complete / asset).read_bytes() == retained[asset] and (complete / asset).stat().st_ino == prior_asset_inode,
              "fast overlay overwrote the retained asset through its hard link")
        for name, payload in retained.items():
            if name in (asset, "release.env"):
                continue
            check((candidate / name).is_file() and (candidate / name).read_bytes() == payload,
                  f"fast overlay lost retained runtime file: {name}")
        check(not (candidate / "workloads/ticket-remote/cmd").exists(), "fast delivery included compiler input")
        check(not (candidate / stale_asset).exists(), "fast delivery retained Train's retired live asset")
        check((overlay_native / operator).read_bytes() == b"replacement operator\n", "fast packing changed local operator output")

        # Exercise the one pre-pack decision through both real publication owners.
        # Only a complete byte/mode match may omit Tiny; clones preserve old inodes.
        native = ROOT / "tools/example.invalid/go/bin/arbuzas-deployment-validate-native"
        for name, payload in tiny_payloads.items():
            mode = 0o644 if name.endswith(".sha256") else 0o755
            for directory in (seed, complete / "generated/native", overlay_native):
                path = directory / name
                path.write_bytes(payload)
                path.chmod(mode)
        tiny_before = {name: (complete / "generated/native" / name).stat() for name in tiny_payloads}
        reuse_names = ["shell_quote", "archive_tar", "release_image_cache_script", "tiny_release_reuse_script",
                       "prepare_release_artifact_reuse", "clone_reused_tiny_release_artifacts", "pack_runtime_release",
                       "copy_release_to_remote", "copy_fast_release_overlay_to_remote", "copy_deploy_release_payload"]
        reuse_setup = transport + f"REMOTE_CURRENT_LINK={shlex.quote(str(current))}\nDEPLOYMENT_VALIDATE_LOCAL_TOOL={shlex.quote(str(native))}\nDEPLOYMENT_VALIDATE_REMOTE_TOOL={shlex.quote(str(native))}\n" + """
ARBUZAS_RELEASE_SOURCE_SHA256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
release_image_references() { :; }
remote_root_shell() { bash -euo pipefail -c "$1"; }
stat() {
  if [[ "$1" == -c && "$2" == %a ]]; then python3 -c 'import os,sys; print(format(os.stat(sys.argv[1]).st_mode & 0o7777, "o"))' "$3"
  else command stat "$@"; fi
}
export -f stat
"""
        for profile in ("standard", "fast"):
            local_release = root / "release" if profile == "standard" else overlay
            setup = reuse_setup + f"ARBUZAS_RELEASE_DIR={shlex.quote(str(local_release))}\nVALIDATION_PROFILE={profile}\nARBUZAS_RELEASE_ID=reuse-{profile}\n" + """
FAST_RELEASE_OVERLAY_PATHS=(release.env workloads/ticket-remote generated/native)
run_timed_phase upload_release copy_deploy_release_payload
"""
            result = run(reuse_names, setup, root)
            check(result.returncode == 0, f"{profile} exact Tiny reuse failed: {result.stderr}")
            if result.returncode != 0:
                raise SystemExit("\n".join(failures))
            with tarfile.open(root / "uploaded.tar.gz.capture") as archive:
                names = set(archive.getnames())
            check(not any("generated/native/" + name in names for name in tiny_payloads), f"{profile} retransferred proved Tiny bytes")
            reused = releases / f"reuse-{profile}"
            for name, payload in tiny_payloads.items():
                prior = complete / "generated/native" / name
                new = reused / "generated/native" / name
                check(new.is_file() and new.read_bytes() == payload and new.stat().st_ino == tiny_before[name].st_ino,
                      f"{profile} did not clone the exact retained Tiny inode: {name}")
                check((prior.stat().st_ino, prior.stat().st_uid, prior.stat().st_gid, prior.stat().st_mode, prior.read_bytes()) ==
                      (tiny_before[name].st_ino, tiny_before[name].st_uid, tiny_before[name].st_gid, tiny_before[name].st_mode, payload),
                      f"{profile} changed prior Tiny inode/owner/mode/content: {name}")
            late = setup.replace(f"ARBUZAS_RELEASE_ID=reuse-{profile}", f"ARBUZAS_RELEASE_ID=corrupt-{profile}")
            late = late.replace("run_timed_phase upload_release copy_deploy_release_payload", f"""
upload_remote_file() {{ UPLOADED_PATH="$2"; cp "$1" "$ARCHIVE"; printf changed > {shlex.quote(str(complete / 'generated/native/tiny-vless-source.sha256'))}; }}
status=0
run_timed_phase upload_release copy_deploy_release_payload || status=$?
printf 'status=%s\\n' "$status"
""")
            result = run(reuse_names, late, root)
            check(result.returncode == 0 and re.search(r"status=[1-9][0-9]*", result.stdout) and not (releases / f"corrupt-{profile}").exists(),
                  f"{profile} published after retained Tiny corruption: {result.stdout} {result.stderr}")
            (complete / "generated/native/tiny-vless-source.sha256").write_bytes(tiny_payloads["tiny-vless-source.sha256"])
        for fault in ("missing", "mode", "source", "symlink"):
            name = "tiny-vless-source.sha256" if fault == "source" else "tiny-vless-manager"
            target = (seed if fault == "source" else complete / "generated/native") / name
            saved = target.with_name(name + ".saved")
            if fault in ("missing", "symlink"):
                target.rename(saved)
                if fault == "symlink": target.symlink_to(saved)
            elif fault == "mode": target.chmod(0o700)
            else: target.write_bytes(b"different fresh source binding\n")
            result = run(reuse_names, reuse_setup + f"ARBUZAS_RELEASE_DIR={shlex.quote(str(root / 'release'))}\nARBUZAS_RELEASE_ID=miss-fixture\n" + """
prepare_release_artifact_reuse
[[ -z "$RELEASE_REUSE_TINY_BASE" ]]
pack_runtime_release "$ARCHIVE"
""", root)
            check(result.returncode == 0, f"Tiny {fault} did not use normal delivery: {result.stderr}")
            with tarfile.open(root / "uploaded.tar.gz") as archive:
                names = set(archive.getnames())
            check(all("generated/native/" + name in names for name in tiny_payloads), f"Tiny {fault} omitted part of the fresh group")
            if fault in ("missing", "symlink"):
                target.unlink(missing_ok=True); saved.rename(target)
            else:
                target.write_bytes(tiny_payloads[name]); target.chmod(0o644 if name.endswith(".sha256") else 0o755)

    validation_release = root / "validation-releases/fixture"
    validation_release.mkdir(parents=True)
    validation_link = root / "validation-current"
    for profile in ("standard", "full"):
        for deployed in (True, False):
            for fault in ("none", "wrong-link", "missing-link", "missing-env"):
                validation_link.unlink(missing_ok=True)
                if fault != "missing-link":
                    validation_link.symlink_to(validation_release if fault != "wrong-link" else root / "other-release")
                metadata = validation_release / "release.env"
                metadata.unlink(missing_ok=True)
                if fault != "missing-env": metadata.write_text("synthetic validation metadata\n")
                effects = root / "validation-effects"
                effects.write_text("")
                setup = f"REMOTE_RELEASES_ROOT={shlex.quote(str(validation_release.parent))}\nREMOTE_CURRENT_LINK={shlex.quote(str(validation_link))}\nEFFECTS={shlex.quote(str(effects))}\nVALIDATION_PROFILE={profile}\n" + """
ARBUZAS_RELEASE_ID=fixture TARGETED_MODE=1 VALIDATE_TUVUMA=0 VALIDATE_TINY_VLESS=0
populate_current_diagnostic_services() { :; }
remote_compose_shell() { bash -euo pipefail -c "$2"; }
collect_remote_validation_diagnostics() { :; }
validate_remote_selected_workload_health() { printf 'workload\n' >> "$EFFECTS"; }
validate_remote_host_baseline() { printf 'baseline\n' >> "$EFFECTS"; }
status=0
"""
                entry = "validate_deployed_release" if deployed else "validate_remote_release fixture"
                result = run(["resolve_remote_release_dir", "mark_remote_validation_failed", "return_remote_validation_status",
                              "validate_remote_probe", "validate_remote_release", "validate_deployed_release"],
                             setup + f"run_timed_phase validate_release {entry} || status=$?\nprintf 'status=%s\\n' \"$status\"\n", root)
                admitted = fault == "none" or not deployed and fault != "missing-env"
                check(result.returncode == 0 and f"status={int(not admitted)}" in result.stdout,
                      f"{profile} {'deployed' if deployed else 'manual'} validation lost {fault} admission")
                expected = "" if deployed and not admitted else "workload\n" + ("baseline\n" if profile == "full" else "")
                check(effects.read_text() == expected,
                      f"{profile} {'deployed' if deployed else 'manual'} validation changed workload ordering after {fault}")

    result = run(["copy_tree_into_fast_release_overlay", "array_contains", "append_unique"], """
FAST_RELEASE_OVERLAY_PATHS=()
copy_tree_into_release() { ARBUZAS_RELEASE_SOURCE_COMMIT=parent-visible; }
run_timed_phase package_release copy_tree_into_fast_release_overlay workloads/fixture
printf '%s %s\n' "$ARBUZAS_RELEASE_SOURCE_COMMIT" "${FAST_RELEASE_OVERLAY_PATHS[0]}"
""", root)
    check(result.returncode == 0 and "parent-visible workloads/fixture" in result.stdout, "successful phase lost parent-shell state")

    result = run(["deploy_config_from_mirror", "csv_join_services"], """
REMOTE_CURRENT_LINK=/synthetic/current
prepare_remote_tiny_vless_config_rollback() { :; }
cleanup_remote_tiny_vless_config_rollback() { :; }
harden_remote_release_env_permissions() { :; }
run_host_mirror_push() { printf 'etc/example.invalid/env/train-bot.env\n' > "$1"; }
host_mirror_affected_services() { printf 'train_bot\n'; }
prepare_remote_ticket_runtime_permissions() { :; }
remote_shell() { :; }
remote_root_shell() { :; }
stabilize_remote_declared_docker_no_swap_limits() { return 76; }
status=0
run_timed_phase deploy_config deploy_config_from_mirror || status=$?
printf 'status=%s\n' "$status"
""", root)
    check(result.returncode == 0 and re.search(r"status=[1-9][0-9]*", result.stdout), "config-only deployment hid failed limit stabilization")

if failures:
    raise SystemExit("\n".join(failures))
print("Deployment failures stop at their owning boundary; successful phase state stays in the parent shell.")
