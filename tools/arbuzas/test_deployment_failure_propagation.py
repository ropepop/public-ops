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
    root = Path(raw).resolve()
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
configure_remote_host_cache_limits() { printf 'journal\n' >> "$EFFECTS"; }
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

    # Private certificate rollback copies are needed until the complete deploy
    # passes validation and commits its external component.
    for fault in ("none", "validation", "commit"):
        effects = root / "mesh-cleanup-effects"
        effects.write_text("")
        setup = preparation_stubs + f"FAULT={fault}\nEFFECTS={shlex.quote(str(effects))}\n" + """
ARBUZAS_RELEASE_ID=fixture LOCAL_RELEASES_ROOT="$PWD" requested_release_id=''
TARGETED_MODE=1 VALIDATE_SATIKSME=0 DEPLOY_ROLLBACK_DIR=''
REQUESTED_SERVICES=(meshcentral)
prepare_remote_ticket_runtime_permissions() { :; }
targeted_service_selected() { return 1; }
tiny_vless_deployment_selected() { return 1; }
activate_remote_release_services() { :; }
stabilize_remote_declared_docker_no_swap_limits() { :; }
deploy_remote_tiny_vless() { :; }
bootstrap_remote_jellyfin() { :; }
publish_remote_qbittorrent_tailscale() { :; }
publish_remote_jellyfin_tailscale() { :; }
validate_deployed_release() { printf 'validate\n' >> "$EFFECTS"; [[ "$FAULT" != validation ]]; }
commit_remote_tiny_vless() { printf 'commit\n' >> "$EFFECTS"; [[ "$FAULT" != commit ]]; }
cleanup_remote_meshcentral_certificate_rollback() { printf 'cleanup\n' >> "$EFFECTS"; }
run_post_deploy_maintenance() { printf 'maintenance\n' >> "$EFFECTS"; }
"""
        result = run([], setup + deploy_body, root)
        expected = "validate\n" + ("" if fault == "validation" else "commit\n")
        if fault == "none": expected += "cleanup\nmaintenance\n"
        check((result.returncode == 0) == (fault == "none") and effects.read_text() == expected,
              f"MeshCentral {fault} cleanup ran before successful validation/commit or was omitted: {effects.read_text()!r} {result.stderr}")

if failures:
    raise SystemExit("\n".join(failures))
print("PASS: permission failure stops activation and failed deployments retain certificate rollback files")
