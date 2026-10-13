#!/usr/bin/env python3
"""Real SSH transport, disposable network-isolated container root, synthetic data only.
Requires existing rust:1.94-bookworm on the explicitly selected test host.
The ssh adapter confines every tested remote command to this one owned container.
"""
import json
import os
from pathlib import Path
import shlex
import signal
import subprocess
import tempfile
import time
import uuid
import host_mirror_baseline

ROOT = Path(__file__).resolve().parents[4]
HOST = os.environ.get("MIRROR_TEST_HOST", "example.invalid")
CONTAINER = "host-mirror-e2e-" + uuid.uuid4().hex[:12]
SSH = ["/usr/bin/ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", HOST]
P = "etc/example.invalid/env/train-bot.env"
NATIVE = [os.environ.get("MIRROR_NATIVE", str(ROOT / "tools/example.invalid/go/bin/arbuzas-host-mirror-native"))]
BASELINE, LEGACY = host_mirror_baseline.command()


def remote(command, data=None, check=True):
    return subprocess.run(SSH + [command], input=data, capture_output=True, timeout=20, check=check)


def inside(script):
    return remote(shlex.join(["docker", "exec", CONTAINER, "sh", "-c", script])).stdout.decode()


def main():
    remote(shlex.join(["docker", "run", "-d", "--name", CONTAINER, "--network", "none", "--cpus", ".25", "--memory", "96m", "--memory-swap", "96m", "--entrypoint", "sleep", "rust:1.94-bookworm", "600"]))
    try:
        with tempfile.TemporaryDirectory(prefix="mirror-ssh-e2e-") as tmp:
            tmp = Path(tmp)
            adapter = tmp / "ssh"
            adapter.write_text('''#!/usr/bin/env python3
import os, shlex, subprocess, sys, time
command = sys.argv[-1]
assert "mirror-disposable" in sys.argv
assert sys.argv[sys.argv.index("-p") + 1] == "2222"
assert "StrictHostKeyChecking=yes" in sys.argv
assert "UserKnownHostsFile=" + os.environ["MIRROR_KNOWN_HOSTS"] in sys.argv
stage = "apply" if "if command -v sudo" in command else "upload" if "umask 077" in command else "other"
fault = os.environ.get("MIRROR_FAULT", "")
base = ["/usr/bin/ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", os.environ["MIRROR_TEST_HOST"]]
container = os.environ["MIRROR_CONTAINER"]
if fault == "upload" and stage == "upload":
    sys.stdin.buffer.read(100)
    sys.exit(19)
if fault == "partial" and stage == "apply":
    pre = "mkdir -p /etc/example.invalid/env/z-second.env"
    subprocess.run(base + [shlex.join(["docker", "exec", container, "sh", "-c", pre])], check=True, stdin=subprocess.DEVNULL)
result = subprocess.run(base + [shlex.join(["docker", "exec", "-i", container, "sh", "-c", command])])
if fault == "upload-timeout" and stage == "upload" and result.returncode == 0:
    try:
        subprocess.run(base + [shlex.join(["docker", "exec", container, "sleep", "2"])], timeout=.1, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        print("disposable SSH acknowledgement timed out", file=sys.stderr)
        sys.exit(255)
if fault == "interrupt-upload" and stage == "upload" and result.returncode == 0:
    open(os.environ["MIRROR_MARKER"], "w").write("uploaded")
    time.sleep(60)
if fault == "lost-ack" and stage == "apply" and result.returncode == 0:
    sys.exit(23)
sys.exit(result.returncode)
''')
            adapter.chmod(0o755)
            known_hosts = tmp / "known_hosts"
            known_hosts.write_text("disposable.invalid ssh-ed25519 test-only\n")
            extra = ["--ssh-port", "2222", "--ssh-known-hosts-file", str(known_hosts)]
            env = dict(os.environ, PATH=str(tmp) + ":" + os.environ["PATH"], MIRROR_TEST_HOST=HOST, MIRROR_CONTAINER=CONTAINER, MIRROR_KNOWN_HOSTS=str(known_hosts))
            results = []
            for name, executable in [("python", LEGACY), ("native", NATIVE)]:
                mirror = tmp / name
                mirror.mkdir()
                inside("rm -rf /etc/example.invalid; mkdir -p /etc/example.invalid/env /etc/example.invalid/secrets /etc/example.invalid/cloudflared /etc/example.invalid/current; printf 'DISPOSABLE=old\\n' > /etc/example.invalid/env/train-bot.env; chmod 600 /etc/example.invalid/env/train-bot.env; printf 'release=disposable\\n' > /etc/example.invalid/current/release.env; chmod 600 /etc/example.invalid/current/release.env")
                def call(verb, fault="", expect=0):
                    result = subprocess.run(executable + [verb, "--profile", "example.invalid", "--mirror-root", str(mirror), "--ssh-target", "mirror-disposable", "--changed-paths-file", str(mirror / "changed")] + extra, env=dict(env, MIRROR_FAULT=fault), capture_output=True, text=True, timeout=25)
                    assert result.returncode == expect if expect is not None else result.returncode != 0, (name, verb, fault, result.returncode, result.stderr)
                    return result
                call("pull")
                manifest = mirror / ".host-mirror-manifest.json"
                initial = manifest.read_bytes()
                (mirror / P).write_text("DISPOSABLE=new\n")
                call("push", "upload", None)
                assert manifest.read_bytes() == initial
                assert inside("cat /etc/example.invalid/env/train-bot.env") == "DISPOSABLE=old\n"
                call("push", "upload-timeout", None)
                assert manifest.read_bytes() == initial
                assert inside("cat /etc/example.invalid/env/train-bot.env") == "DISPOSABLE=old\n"
                call("push")
                call("audit")
                assert inside("stat -c %a /etc/example.invalid/env/train-bot.env").strip() == "600"
                if name == "native":
                    for sig in [signal.SIGINT, signal.SIGTERM, signal.SIGHUP]:
                        (mirror / P).write_text("DISPOSABLE=interrupted\n")
                        baseline = manifest.read_bytes()
                        marker = tmp / "interrupted"
                        marker.unlink(missing_ok=True)
                        process = subprocess.Popen(executable + ["push", "--profile", "example.invalid", "--mirror-root", str(mirror), "--ssh-target", "mirror-disposable"] + extra, env=dict(env, MIRROR_FAULT="interrupt-upload", MIRROR_MARKER=str(marker)), stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                        deadline = time.monotonic() + 10
                        while not marker.exists() and time.monotonic() < deadline:
                            time.sleep(.02)
                        assert marker.exists(), "upload did not reach its acknowledgement boundary"
                        process.send_signal(sig)
                        out, err = process.communicate(timeout=5)
                        assert process.returncode == 128 + sig, (process.returncode, out, err)
                        assert manifest.read_bytes() == baseline
                        assert inside("cat /etc/example.invalid/env/train-bot.env") == "DISPOSABLE=new\n"
                        assert not inside("find /tmp -maxdepth 1 -name 'host-mirror-push-*' -print").strip()
                        (mirror / P).write_text("DISPOSABLE=new\n")
                        call("audit")
                # Acknowledgement lost after actual application: do not send the change twice.
                (mirror / P).write_text("DISPOSABLE=ack-lost\n")
                baseline = manifest.read_bytes()
                call("push", "lost-ack", None)
                assert manifest.read_bytes() == baseline
                assert inside("cat /etc/example.invalid/env/train-bot.env") == "DISPOSABLE=ack-lost\n"
                call("audit")
                result = call("push")
                assert "no local changes" in result.stdout
                call("pull")
                # A real write failure after one changed file: preserve old baseline and block unsafe continuation.
                (mirror / P).write_text("DISPOSABLE=partial\n")
                second = mirror / "etc/example.invalid/env/z-second.env"
                second.write_text("second\n")
                baseline = manifest.read_bytes()
                res = call("push", "partial", None)
                assert manifest.read_bytes() == baseline
                assert inside("cat /etc/example.invalid/env/train-bot.env") == "DISPOSABLE=partial\n"
                inside("rmdir /etc/example.invalid/env/z-second.env")
                call("push")  # Converged first write is never repeated; missing second is still admitted.
                call("audit")
                second.unlink()
                (mirror / P).write_text("DISPOSABLE=old\n")
                call("push")
                call("audit")
                assert not inside("find /tmp -maxdepth 1 -name 'host-mirror-push-*' -print").strip()
                assert inside("test ! -e /etc/example.invalid/env/z-second.env && cat /etc/example.invalid/env/train-bot.env") == "DISPOSABLE=old\n"
                if name == "native":
                    baseline = manifest.read_bytes()
                    outside = tmp / "outside"
                    outside.write_text("must not be uploaded")
                    (mirror / P).unlink()
                    (mirror / P).symlink_to(outside)
                    rejected = call("push", expect=1)
                    assert "refusing symlink" in rejected.stderr
                    assert manifest.read_bytes() == baseline
                    assert inside("cat /etc/example.invalid/env/train-bot.env") == "DISPOSABLE=old\n"
                results.append(name)
            print("PASS real SSH + isolated container: " + ", ".join(results) + "; pull, upload failure, push, permissions, lost acknowledgement, partial write recovery, deletion, rollback, private staging cleanup; native SIGINT/SIGTERM/SIGHUP after upload reap transport, remove staging, retain baseline")
    finally:
        remote(shlex.join(["docker", "rm", "-f", CONTAINER]))
        assert remote(shlex.join(["docker", "inspect", CONTAINER]), check=False).returncode != 0
        print("PASS owned container and local fixture cleanup; no host configuration mounts or production writes")

if __name__ == "__main__":
    try:
        main()
    finally:
        BASELINE.cleanup()
