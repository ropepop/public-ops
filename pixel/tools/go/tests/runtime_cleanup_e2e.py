#!/usr/bin/env python3
"""Run the cleanup CLI against disposable databases, logs and release artifacts."""
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time



def write(path, content=b"synthetic cleanup fixture\n", age=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(content)
    if age is not None:
        os.utime(path, (age, age))


def invoke(executable, scenario, root):
    stack, db = root / "stack", root / "superuser/db"
    control, adapters = root / "control", root / "adapters"
    adapters.mkdir(); control.mkdir()
    for name in ["cache", "termux", "local-tmp"]:
        (root / name).mkdir()
    (stack / "logs").mkdir(parents=True)
    protected = root / "protected"
    protected.write_text("\n")
    flags = ["--protected-list", str(protected), "--stack-base", str(stack),
             "--orchestrator-cache", str(root / "cache"), "--termux-home", str(root / "termux"),
             "--local-tmp", str(root / "local-tmp"), "--superuser-log-db", str(db),
             "--superuser-package", "fixture.cleanup", "--superuser-log-max-bytes", "8",
             "--known-log-max-bytes", "8", "--stack-log-max-bytes", "16"]
    old_time = time.time() - 40 * 86400
    write(db, b"original database payload")
    write(Path(str(db) + "-wal"), b"original wal payload")
    write(Path(str(db) + "-shm"), b"original shm payload")
    write(control / "checks", b"0")
    recheck = control / "recheck.sh"
    root_mode = "false" if scenario == "root-before" else "true"
    recheck.write_text(f'''#!/bin/sh
n=$(cat '{control}/checks'); n=$((n + 1)); printf '%s' "$n" > '{control}/checks'
if [ "$n" -eq 2 ]; then
  {'exit 1' if scenario == 'root-after' else ':'}
  {'printf "%s" "$$" > ' + str(control / 'child-pid') + '; printf ready > ' + str(control / 'ready') + '; exec sleep 30' if scenario.startswith('signal-') or scenario == 'restart' else ':'}
fi
{root_mode}
''')
    flags += ["--root-recheck-command", f"sh '{recheck}'"]
    write(adapters / "am", f"#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{control}/effects'\n".encode())
    if scenario in {"move-failure", "rollback-failure"}:
        write(control / "moves", b"0")
        failing = '[ "$n" -eq 2 ]' if scenario == "move-failure" else '[ "$n" -eq 2 ] || [ "$n" -eq 3 ]'
        write(adapters / "mv", f'''#!/bin/sh
n=$(cat '{control}/moves'); n=$((n + 1)); printf '%s' "$n" > '{control}/moves'
if {failing}; then exit 1; fi
exec /bin/mv "$@"
'''.encode())
    if scenario == "delete-failure":
        write(adapters / "rm", b'#!/bin/sh\ncase "$*" in *pixel-cleanup-backup*) exit 1;; esac\nexec /bin/rm "$@"\n')
    for adapter in adapters.iterdir(): adapter.chmod(0o755)
    generated = root / "local-tmp/pixel-orchestrator-debug.apk"
    private = stack / "conf/runtime/artifacts/sha256/protected"
    unrelated = root / "local-tmp/unknown.bin"
    log = stack / "vpn/logs/tailscaled.log"
    if scenario == "scope":
        for path in (generated, private, unrelated, log):
            write(path, b"keep except explicitly owned outputs", old_time)
        protected_names = [os.fsencode(path) for path in (private, db, log)]
        if sys.platform.startswith("linux"):
            # Preserve the exact byte spelling even when two paths decode to the same replacement character.
            byte_file = root / "local-tmp" / os.fsdecode(b"pixel-orchestrator-\xff-debug.apk")
            other_file = root / "local-tmp" / os.fsdecode(b"pixel-orchestrator-\xfe-debug.apk")
            for path in (byte_file, other_file):
                write(path, b"byte filename", old_time)
            protected_names.append(os.fsencode(byte_file))
        protected.write_bytes(b"\n".join(protected_names) + b"\n")
    elif not scenario.startswith("dns-"):
        flags.append("--frequent")
    dns = None
    if scenario.startswith("dns-"):
        flags.append("--retired-dns")
        write(stack / "chroots/adguardhome/var/log/adguardhome/adguardhome.log", age=old_time)
        if scenario == "dns-active":
            dns = subprocess.Popen(["bash", "-c", "exec -a AdGuardHome sleep 30"], start_new_session=True)
            time.sleep(.1)
    before_db = [p.read_bytes() for p in [db, Path(str(db) + "-wal"), Path(str(db) + "-shm")] if p.exists()]
    env = dict(os.environ, PATH=str(adapters) + ":" + os.environ["PATH"])
    command = [str(executable)] + flags
    child = None
    try:
        child = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, start_new_session=True)
        if scenario.startswith("signal-") or scenario == "restart":
            deadline = time.monotonic() + 10
            while not (control / "ready").exists():
                assert child.poll() is None and time.monotonic() < deadline, "signal barrier was never reached"
                time.sleep(.01)
            sig = int(scenario.split("-")[1]) if scenario.startswith("signal-") else signal.SIGKILL
            os.killpg(child.pid, sig)
        stdout, stderr = child.communicate(timeout=20)
        if scenario == "restart":
            assert child.returncode == -signal.SIGKILL
            assert list(db.parent.glob("*.pixel-cleanup-backup*")), "kill barrier did not leave a pending rotation"
            child = subprocess.Popen(command + ["--superuser-log-max-bytes", "1048576"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, start_new_session=True)
            stdout, stderr = child.communicate(timeout=20)
    finally:
        if child is not None and child.poll() is None:
            os.killpg(child.pid, signal.SIGKILL); child.wait(timeout=3)
        if dns:
            os.killpg(dns.pid, signal.SIGTERM); dns.wait(timeout=3)
    assert not stderr.strip() or scenario.startswith("signal-"), stderr
    receipts = sorted(stdout.decode(errors="surrogateescape").replace(str(root), "$ROOT").splitlines())
    if scenario in {"root-before", "root-after", "move-failure", "restart"} or scenario.startswith("signal-"):
        assert [p.read_bytes() for p in [db, Path(str(db) + "-wal"), Path(str(db) + "-shm")]] == before_db
        assert not list(db.parent.glob("*.pixel-cleanup-backup*"))
    if (control / "child-pid").exists():
        pid = (control / "child-pid").read_text()
        status = subprocess.run(["ps", "-p", pid, "-o", "stat="], capture_output=True, text=True).stdout.strip()
        if status and not status.startswith("Z"):
            os.kill(int(pid), signal.SIGKILL)
            raise AssertionError(("orphaned root-recheck child", pid, status))
    effects = (control / "effects").read_text().splitlines() if (control / "effects").exists() else []
    assert child.returncode == (128+int(scenario.split('-')[1]) if scenario.startswith('signal-') else 0), (scenario, child.returncode)
    expected = {"success": "rotated_over_size_limit", "root-before": "root_recheck_failed_before_rotation",
                "root-after": "root_recheck_failed_rolled_back", "move-failure": "rotation_prepare_failed_rolled_back",
                "rollback-failure": "rotation_prepare_and_rollback_failed", "delete-failure": "backup_delete_failed",
                "restart": "recovered_interrupted_rotation", "scope": "protected"}
    if scenario in expected:
        assert any(row.endswith("\t" + expected[scenario]) and "\tsuperuser_log_db\t" in row for row in receipts), receipts
    shards = [Path(str(db) + suffix) for suffix in ("", "-wal", "-shm")]
    backups = [Path(str(db) + ".pixel-cleanup-backup" + suffix) for suffix in ("", "-wal", "-shm")]
    if scenario == "success":
        assert not any(path.exists() for path in shards + backups)
    if scenario=='rollback-failure':
        assert not db.exists() and backups[0].read_bytes()==before_db[0]
        assert [path.read_bytes() for path in shards[1:]]==before_db[1:]
        assert not any(path.exists() for path in backups[1:])
    if scenario=='delete-failure':
        assert [path.read_bytes() for path in backups]==before_db
        assert not any(path.exists() for path in shards)
    if scenario == "scope":
        assert not generated.exists()
        if sys.platform.startswith("linux"):
            assert byte_file.read_bytes() == b"byte filename" and not other_file.exists()
        assert all(path.read_bytes() == b"keep except explicitly owned outputs" for path in (private, unrelated, log))
        assert [path.read_bytes() for path in shards] == before_db and not effects
    if scenario.startswith("dns-"):
        log = stack / "chroots/adguardhome/var/log/adguardhome/adguardhome.log"
        assert log.exists() == (scenario == "dns-active")


def main():
    native = Path(sys.argv[1]).resolve()
    scenarios = ["success", "root-before", "root-after", "move-failure", "rollback-failure", "delete-failure",
                 "signal-15", "restart", "scope", "dns-idle", "dns-active"]
    requested = os.environ.get("CLEANUP_SCENARIO")
    if requested:
        if requested not in scenarios:
            raise SystemExit("Unknown cleanup fixture scenario: " + requested)
        scenarios = [requested]
    with tempfile.TemporaryDirectory(prefix="pixel-cleanup-contract-") as tmp:
        tmp=Path(tmp)
        for scenario in scenarios:
            root=tmp/scenario;root.mkdir()
            invoke(native,scenario,root)
            print("PASS:",scenario,flush=True)
    print(f"PASS: {len(scenarios)} current cleanup CLI/filesystem/process contracts; disposable state removed")


if __name__ == "__main__": main()
