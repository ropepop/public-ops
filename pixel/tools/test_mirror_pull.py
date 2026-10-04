#!/usr/bin/env python3
"""Run the Pixel mirror CLI and native tar in disposable transport/filesystem fixtures."""
import json
import os
from pathlib import Path
import shutil
import signal
import stat
import subprocess
import tempfile
import time

SCRIPT = Path(__file__).with_name("redeploy.sh")
CONF = "data/local/pixel-stack/conf"
SECRET = b"DISPOSABLE_PRIVATE_MIRROR\x00\r\n" + bytes(range(256))
EXCLUDED = b"DISPOSABLE_DO_NOT_SNAPSHOT"

# Only the remote command boundary is substituted. The CLI, transport owner,
# shell, find, tar, extraction and shared host-mirror helper run normally.
REMOTE = r'''#!/usr/bin/env python3
import json, os, shlex, subprocess, sys
from pathlib import Path
root = Path(os.environ["MIRROR_FIXTURE"])
def record(value):
    with (root / "events").open("a") as out:
        out.write(json.dumps(value) + "\n")
name, args = Path(sys.argv[0]).name, sys.argv[1:]
if name == "adb":
    assert args[:2] == ["-s", "fixture"]
    if args[2:] == ["get-state"]:
        print("device")
        raise SystemExit(0)
    assert args[2:] == ["shell", "su -c '/system/bin/sh -s'"]
    script = sys.stdin.read()
else:
    command = shlex.split(args[-1])
    assert command[:2] == ["/system/bin/sh", "-c"]
    script = command[2]
record({"operation": "root_shell"})
script = script.replace("/data/local/", str(root / "remote/data/local") + "/")
script = script.replace("cd /\n", "cd " + shlex.quote(str(root / "remote")) + "\n")
try:
    result = subprocess.run(["sh", "-c", script])
except KeyboardInterrupt:
    raise SystemExit(130)
staging = list((root / "remote/data/local/tmp").rglob("*"))
record({"remote_archives": sum(p.is_file() and p.suffix == ".tar" for p in staging),
        "remote_readable": any(p.stat().st_mode & 0o077 for p in staging)})
raise SystemExit(result.returncode)
'''

TAR = r'''#!/usr/bin/env python3
import json, os, subprocess, sys, time
from pathlib import Path
root = Path(os.environ["MIRROR_FIXTURE"])
args = sys.argv[1:]
if "-cf" not in args:
    os.execv(os.environ["MIRROR_NATIVE_TAR"], ["tar", *args])
staging = list((root / "remote/data/local/tmp").rglob("*"))
local = list((root / "local-tmp").glob("pixel-host-mirror.*"))
event = {"operation": "tar", "local_private": len(local) == 1 and local[0].stat().st_mode & 0o777 == 0o600,
         "remote_private": all(p.stat().st_mode & 0o077 == 0 for p in staging)}
result = subprocess.run([os.environ["MIRROR_NATIVE_TAR"], *args], stdout=subprocess.PIPE)
event["excluded_archived"] = b"DISPOSABLE_DO_NOT_SNAPSHOT" in result.stdout
with (root / "events").open("a") as out:
    out.write(json.dumps(event) + "\n")
mode = os.environ["MIRROR_CASE"]
if mode in ("failed", "cancelled"):
    sys.stdout.buffer.write(result.stdout[:1024])
    sys.stdout.buffer.flush()
    if mode == "cancelled":
        time.sleep(30)
    raise SystemExit(31)
sys.stdout.buffer.write(result.stdout)
raise SystemExit(result.returncode)
'''


def run(transport, case):
    with tempfile.TemporaryDirectory(prefix="pixel-mirror-fixture-") as raw:
        root = Path(raw)
        for name in ("bin", "remote/data/local/tmp", "local-tmp", "mirror"):
            (root / name).mkdir(parents=True, mode=0o700)
        conf = root / "remote" / CONF
        if case != "missing":
            conf.mkdir(parents=True)
        if case not in ("empty", "missing"):
            for rel, content in (("apps/disposable.env", SECRET), ("runtime/artifacts/excluded", EXCLUDED),
                                 ("runtime/components/ticket_screen/artifacts/excluded", EXCLUDED),
                                 ("runtime/components/ticket_screen/keep", b"keep")):
                path = conf / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(content)
                path.chmod(0o600)
        # Collection must not touch unrelated temporary files or mirror state.
        sentinel = root / "remote/data/local/tmp/unrelated"
        sentinel.write_bytes(b"keep")
        sentinel.chmod(0o600)
        (root / "mirror/keep.txt").write_bytes(b"unchanged")
        (root / "events").write_text("")
        for name, source in (("ssh", REMOTE), ("adb", REMOTE), ("tar", TAR)):
            path = root / "bin" / name
            path.write_text(source)
            path.chmod(0o700)
        env = {key: value for key, value in os.environ.items() if not key.startswith(("PIXEL_", "ADB_"))}
        env.update(PATH=str(root / "bin") + os.pathsep + os.environ["PATH"], TMPDIR=str(root / "local-tmp"),
                   MIRROR_FIXTURE=str(root), MIRROR_NATIVE_TAR=shutil.which("tar"), MIRROR_CASE=case,
                   PIXEL_HOST_MIRROR_ROOT=str(root / "mirror"), PIXEL_SSH_IDENTITY_FILE=str(root / "absent-key"),
                   PIXEL_SSH_KNOWN_HOSTS_FILE=str(root / "known_hosts"),
                   PIXEL_TRANSPORT_FORWARD_DIR=str(root / "forward"), PIXEL_TRANSPORT_CONTROL_DIR=str(root / "control"))
        if case == "password":
            env["PIXEL_DEVICE_SSH_PASSWORD"] = "DISPOSABLE_MIRROR_PASSWORD"
            expect = root / "bin/expect"
            expect.write_text("#!/bin/sh\nexit 96\n")
            expect.chmod(0o700)
        command = ["bash", str(SCRIPT), "mirror-pull", "--transport", transport]
        command += ["--device", "fixture"] if transport == "adb" else ["--ssh-host", "fixture.invalid"]
        process = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
        try:
            if case == "cancelled":
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    if (root / "events").exists() and any(json.loads(row).get("operation") == "tar" for row in (root / "events").read_text().splitlines()):
                        break
                    assert process.poll() is None, "Cancelled transfer ended before observation"
                    time.sleep(0.02)
                else:
                    raise AssertionError("Cancelled transfer did not reach native tar")
                os.killpg(process.pid, signal.SIGTERM)
            stdout, stderr = process.communicate(timeout=40)
        finally:
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGKILL)
                process.communicate()
        events = [json.loads(row) for row in (root / "events").read_text().splitlines()]
        if case == "password":
            assert process.returncode != 0 and b"requires key-based SSH or ADB" in stderr, "Password collection did not fail closed"
            assert not events and not list((root / "local-tmp").iterdir()), "Password collection contacted the peer or staged data"
            assert b"DISPOSABLE_MIRROR_PASSWORD" not in stdout + stderr
            return
        assert not any(event.get("remote_archives", 0) for event in events), "Private snapshot was stored as a remote archive"
        assert not any(event.get("remote_readable", False) for event in events), "Remote staging was readable by other users"
        assert all(event["local_private"] and event["remote_private"] for event in events if event.get("operation") == "tar"), "Snapshot staging was not private"
        assert sum(event.get("operation") == "root_shell" for event in events) == 1, "Collection used additional remote commands"
        assert not any(event.get("excluded_archived", False) for event in events), "Excluded runtime artifacts entered the snapshot"
        assert SECRET[:25] not in stdout + stderr and EXCLUDED not in stdout + stderr, "Private file data leaked into command output"
        assert not list((root / "local-tmp").iterdir()), "Local transfer staging survived completion"
        assert list((root / "remote/data/local/tmp").iterdir()) == [sentinel], "Remote transfer staging survived completion"
        assert sentinel.read_bytes() == b"keep" and (root / "mirror/keep.txt").read_bytes() == b"unchanged", "Unrelated files changed"
        mirrored = root / "mirror" / CONF
        if case in ("failed", "cancelled"):
            assert process.returncode != 0 and not mirrored.exists(), "Incomplete transfer was admitted to the mirror"
        else:
            assert process.returncode == 0, "Mirror pull failed"
            if case == "success":
                assert (mirrored / "apps/disposable.env").read_bytes() == SECRET, "Transport changed binary archive content"
                assert stat.S_IMODE((mirrored / "apps/disposable.env").stat().st_mode) == 0o600, "Private input permissions changed"
                assert (mirrored / "runtime/components/ticket_screen/keep").read_bytes() == b"keep"
                assert not (mirrored / "runtime/artifacts").exists()
                assert not (mirrored / "runtime/components/ticket_screen/artifacts").exists()
            else:
                assert not mirrored.exists() or not any(mirrored.rglob("*")), "Empty configuration created mirror content"


for transport in ("ssh", "adb"):
    for case in ("success", "empty", "missing", "failed", "cancelled"):
        run(transport, case)
run("ssh", "password")
print("Pixel mirror collection: private streaming, native tar bytes, exclusions and failed/cancelled cleanup passed.")
