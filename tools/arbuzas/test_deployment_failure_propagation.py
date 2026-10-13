#!/usr/bin/env python3
"""Real phase callers must retain the first failure and parent-shell state."""
from pathlib import Path
import os
import re
import shlex
import subprocess
import tempfile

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
    root = Path(raw)
    (root / "source").mkdir()
    (root / "release").mkdir()
    common = f"REPO_ROOT={shlex.quote(str(root / 'source'))}\nARBUZAS_RELEASE_DIR={shlex.quote(str(root / 'release'))}\n"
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

    for owner in ["copy_release_to_remote", "copy_fast_release_overlay_to_remote"]:
        for fault in ["upload", "extract"]:
            effects = root / "effects"
            effects.write_text("")
            result = run(["shell_quote", "pack_runtime_release", owner], common + f"EFFECTS={shlex.quote(str(effects))}\n" + f"FAULT={fault}\n" + """
ARBUZAS_RELEASE_ID=fixture ARBUZAS_HOST=fixture VALIDATE_TINY_VLESS=0
REMOTE_RELEASES_ROOT=/synthetic/releases REMOTE_CURRENT_LINK=/synthetic/current
FAST_RELEASE_OVERLAY_PATHS=(release.env)
archive_tar() { :; }
harden_remote_release_env_permissions() { :; }
upload_remote_file() { printf 'upload\n' >> "$EFFECTS"; [[ "$FAULT" != upload ]] || return 72; }
remote_shell() {
  if [[ "$1" == *'tar --no-same-owner'* ]]; then
    printf 'extract\n' >> "$EFFECTS"
    [[ "$FAULT" != extract ]] || return 73
  else
    printf 'publish\n' >> "$EFFECTS"
  fi
}
status=0
""" + f"run_timed_phase upload_release {owner} || status=$?\n" + "printf 'status=%s\n' \"$status\"\n", root)
            expected = "72" if fault == "upload" else "73"
            check(result.returncode == 0 and f"status={expected}" in result.stdout, f"{owner} lost {fault} failure: {result.stdout} {result.stderr}")
            check(effects.read_text() == ("upload\n" if fault == "upload" else "upload\nextract\n"), f"{owner} ran an effect after {fault} failure")

    native_inputs = root / "native-inputs"
    native_inputs.mkdir()
    tiny_payloads = {name: f"retained {name}\n".encode() for name in (
        "tiny-vless-manager", "tiny-vless-host-policy", "tiny-vless-source.sha256", "tiny-vless-binaries.sha256")}
    for name, payload in tiny_payloads.items():
        (native_inputs / name).write_bytes(payload)
    tiny_source = root / "release/infra/example.invalid/tiny-vless/rust"
    tiny_source.mkdir(parents=True)
    (tiny_source / "Cargo.toml").write_text("staged Tiny source\n")
    result = run(["config_tools_names", "prepare_local_release_artifacts"], common + f"NATIVE_INPUTS={shlex.quote(str(native_inputs))}\n" + """
VALIDATION_PROFILE=standard TARGETED_MODE=1 VALIDATE_TINY_VLESS=0
targeted_service_selected() { return 1; }
build_local_release_images() { :; }
build_local_native_tools() {
  local source="$1" destination="$2" program; shift 2
  mkdir -p "$destination"
  for program in "$@"; do
    if [[ -f "$NATIVE_INPUTS/$program" ]]; then cp "$NATIVE_INPUTS/$program" "$destination/$program"
    else printf 'prior operator\n' > "$destination/$program"; fi
  done
  if [[ "$source" == */tiny-vless/rust ]]; then cp "$NATIVE_INPUTS/"*.sha256 "$destination/"; fi
}
run_timed_phase build_images prepare_local_release_artifacts
""", root)
    check(result.returncode == 0, "release artifact preparation failed")
    seed = root / "release/generated/native"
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
            "workloads/satiksme-bot/internal/web/static/live-client.js": b"required live asset\n",
            **{f"workloads/{service}/internal/web/static/app.js": f"served {service}\n".encode()
               for service in ("train-bot", "satiksme-bot", "ticket-remote")},
        }
        omitted = {
            "tools/example.invalid/rust/src/main.rs": b"compiler source\n",
            "tools/example.invalid/rust/tests/example.py": b"developer test\n",
            "workloads/shared-go/example.go": b"shared compiler source\n",
            "workloads/shared-rust/example.rs": b"shared compiler source\n",
            "workloads/ticket-remote/rust/src/main.rs": b"application compiler source\n",
            "workloads/ticket-remote/web-client/example.test.mjs": b"developer test\n",
            "workloads/ticket-remote/README.md": b"developer guide\n",
        }
        for name, payload in {**retained, **omitted}.items():
            path = root / "release" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(payload)
        stale_asset = "workloads/train-bot/internal/web/static/live-client.js"
        for name in (stale_asset, "workloads/train-bot/internal/web/static/app.js", "workloads/satiksme-bot/internal/web/static/live-client.js"):
            path = root / "source" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"retired ignored build\n" if name == stale_asset else retained[name])
        result = run(["archive_tar", "copy_tree_into_release"], common + """
run_timed_phase package_release copy_tree_into_release workloads/train-bot
run_timed_phase package_release copy_tree_into_release workloads/satiksme-bot
""", root)
        check(result.returncode == 0 and not (root / "release" / stale_asset).exists(),
              "initial staging retained Train's retired ignored live asset")
        (root / "release/release.env").chmod(0o600)
        operator = "arbuzas-qbittorrent-config"
        local_operator_inode = (seed / operator).stat().st_ino
        releases = root / "remote-releases"
        transport = f"REMOTE_RELEASES_ROOT={shlex.quote(str(releases))}\nARCHIVE={shlex.quote(str(root / 'uploaded.tar.gz'))}\n" + """
ARBUZAS_HOST=fixture VALIDATE_TINY_VLESS=0
harden_remote_release_env_permissions() { :; }
upload_remote_file() { UPLOADED_PATH="$2"; cp "$1" "$ARCHIVE"; }
sudo() { [[ "$1" == -n ]]; shift; "$@"; }
export -f sudo
remote_shell() { local script="${1//$UPLOADED_PATH/$ARCHIVE}"; bash -euo pipefail -c "$script"; }
"""
        result = run(["shell_quote", "archive_tar", "pack_runtime_release", "copy_release_to_remote"],
                     common + transport + "ARBUZAS_RELEASE_ID=complete-fixture\nrun_timed_phase upload_release copy_release_to_remote\n", root)
        check(result.returncode == 0, f"standard runtime delivery failed: {result.stderr}")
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
        (overlay / "workloads/ticket-remote/rust").mkdir()
        (overlay / "workloads/ticket-remote/rust/Cargo.toml").write_bytes(b"local build input\n")
        prior_asset_inode = (complete / asset).stat().st_ino
        current = root / "current"
        current.symlink_to(complete, target_is_directory=True)
        result = run(["shell_quote", "archive_tar", "pack_runtime_release", "copy_fast_release_overlay_to_remote"],
                     f"ARBUZAS_RELEASE_DIR={shlex.quote(str(overlay))}\nREMOTE_CURRENT_LINK={shlex.quote(str(current))}\n" + transport + """
ARBUZAS_RELEASE_ID=retention-fixture
FAST_RELEASE_OVERLAY_PATHS=(release.env workloads/ticket-remote generated/native)
run_timed_phase upload_release copy_fast_release_overlay_to_remote
""", root)
        check(result.returncode == 0, f"fast artifact overlay failed: {result.stderr}")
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
        check(not (candidate / "workloads/ticket-remote/rust").exists(), "fast delivery included compiler input")
        check(not (candidate / stale_asset).exists(), "fast delivery retained Train's retired live asset")
        check((overlay_native / operator).read_bytes() == b"replacement operator\n", "fast packing changed local operator output")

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
