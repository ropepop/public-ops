#!/usr/bin/env python3
"""Exercise the mirror owner with disposable SSH and ADB transports."""
import os
from pathlib import Path
import stat
import subprocess
import tempfile

SCRIPT = Path(__file__).with_name("redeploy.sh")
CONF = "data/local/pixel-stack/conf"
CONTENT = b"fixture-config\x00\r\n" + bytes(range(256))
PEER = '''#!/usr/bin/env python3
import os, shlex, subprocess, sys
from pathlib import Path
root = Path(os.environ["FIXTURE_REMOTE"])
name, args = Path(sys.argv[0]).name, sys.argv[1:]
if name == "adb":
    assert args[:2] == ["-s", "fixture"]
    if args[2:] == ["get-state"]:
        print("device")
        raise SystemExit
    assert args[2:] == ["shell", "su -c '/system/bin/sh -s'"]
    script = sys.stdin.read()
else:
    shell, flag, script = shlex.split(args[-1])
    assert (shell, flag) == ("/system/bin/sh", "-c")
if os.environ["FIXTURE_RESULT"] == "partial":
    sys.stdout.buffer.write(b"incomplete archive")
    raise SystemExit(31)
script = script.replace("/data/local/", str(root / "data/local") + "/")
script = script.replace("cd /\\n", "cd " + shlex.quote(str(root)) + "\\n")
raise SystemExit(subprocess.run(["sh", "-c", script]).returncode)
'''


def main():
    for transport, target in (("adb", ["--device", "fixture"]), ("ssh", ["--ssh-host", "fixture.invalid"])):
        with tempfile.TemporaryDirectory(prefix="pixel-mirror-") as directory:
            root = Path(directory)
            remote = root / "remote"
            mirror = root / "mirror"
            tmp = root / "tmp"
            for d in (remote / "data/local/tmp", mirror, tmp):
                d.mkdir(parents=True, mode=0o700)
            peer = root / transport
            peer.write_text(PEER)
            peer.chmod(0o700)
            for path in ("apps/sample.env", "runtime/artifacts/excluded"):
                source = remote / CONF / path
                source.parent.mkdir(parents=True)
                source.write_bytes(CONTENT)
                source.chmod(0o600)
            env = {k: v for k, v in os.environ.items() if not k.startswith(("ADB_", "PIXEL_"))}
            env.update(PATH=str(root) + os.pathsep + env["PATH"], TMPDIR=str(tmp),
                       FIXTURE_REMOTE=str(remote), PIXEL_HOST_MIRROR_ROOT=str(mirror),
                       PIXEL_SSH_IDENTITY_FILE=str(root / "missing-key"),
                       PIXEL_SSH_KNOWN_HOSTS_FILE=str(root / "known_hosts"),
                       PIXEL_TRANSPORT_FORWARD_DIR=str(root / "forward"), PIXEL_TRANSPORT_CONTROL_DIR=str(root / "control"))
            for outcome in ("success", "partial"):
                if outcome == "partial":
                    (remote / CONF / "apps/sample.env").write_bytes(b"unreceived update")
                result = subprocess.run(["bash", SCRIPT, "mirror-pull", "--transport", transport, *target],
                                        env=env | {"FIXTURE_RESULT": outcome}, capture_output=True, timeout=20)
                assert (result.returncode == 0) == (outcome == "success"), (transport, outcome)
                kept = mirror / CONF / "apps/sample.env"
                assert kept.read_bytes() == CONTENT and stat.S_IMODE(kept.stat().st_mode) == 0o600
                assert b"fixture-config" not in result.stdout + result.stderr
                assert not (mirror / CONF / "runtime/artifacts").exists()
                assert not list(tmp.iterdir()) and not list((remote / "data/local/tmp").iterdir())
    print("PASS: SSH and ADB preserve a private mirror through a partial transfer")


if __name__ == "__main__":
    main()
