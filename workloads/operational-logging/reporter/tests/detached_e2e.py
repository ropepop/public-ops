#!/usr/bin/env python3
"""The native detached worker survives caller exit and owns bounded retries."""
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

PACKAGE = Path(__file__).resolve().parents[1]
COMPLETE = ["run-complete", "--run-id", "detached-fixture", "--source", "ops",
    "--action", "deploy", "--status", "ok", "--total-duration-ms", "12",
    "--phase-bundle", "phase=ok=10=12"]
FAKE = '''#!/usr/bin/env python3
import json,os,sys,time
from pathlib import Path
root=Path(os.environ['DETACHED_FIXTURE_ROOT'])
with (root/'calls').open('a') as out: out.write(json.dumps(sys.argv[1:])+'\\n')
count=len((root/'calls').read_text().splitlines())
(root/'worker').write_text(str(os.getppid()))
time.sleep(.25)
mode=os.environ['DETACHED_FIXTURE_MODE']
if mode=='lost_ack':
    if count==1:
        (root/'effect').write_text(json.dumps(sys.argv[1:]));sys.exit(7)
    assert (root/'effect').read_text()==json.dumps(sys.argv[1:])
if mode=='fail' and count<3: sys.exit(7)
(root/'done').write_text('done')
if mode=='fail': sys.exit(7)
'''


def wait(predicate):
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(.01)
    raise AssertionError("owned worker deadline")


def running(pid):
    if sys.platform.startswith("linux"):
        try:
            return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
        except FileNotFoundError:
            return False
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


def main():
    native = Path(sys.argv[1]) if len(sys.argv) > 1 else PACKAGE / "target/release/operational-deployment-report"
    scenarios = []
    with tempfile.TemporaryDirectory(prefix="operational-detached-") as temporary:
        for mode in ("ok", "lost_ack", "fail"):
            root = Path(temporary) / mode
            root.mkdir()
            fake = root / "spacetime"
            fake.write_text(FAKE)
            fake.chmod(0o755)
            environment = {**os.environ, "OPERATIONAL_LOGGING_SPACETIME_BIN": str(fake),
                "OPERATIONAL_LOGGING_RETRY_ATTEMPTS": "3", "OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS": "0",
                "DETACHED_FIXTURE_ROOT": str(root), "DETACHED_FIXTURE_MODE": mode,
                "CALLER_READY": str(root / "caller-ready")}
            # This real caller is interrupted after native handoff, while its
            # independently grouped worker is still making the first CLI call.
            # The signal victim must not inherit a nohup runner's ignored SIGHUP.
            caller = subprocess.Popen(["bash", "-c", '"$@"; printf ready > "$CALLER_READY"; sleep 30',
                "owned-caller", str(native), "detach-report", *COMPLETE], env=environment,
                stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                preexec_fn=lambda: signal.signal(signal.SIGHUP, signal.SIG_DFL),
                start_new_session=True)
            worker = None
            try:
                start = time.monotonic()
                wait(lambda: (root / "caller-ready").exists() and (root / "worker").exists())
                handoff_seconds = time.monotonic() - start
                worker = int((root / "worker").read_text())
                assert os.getsid(worker) == worker and worker != caller.pid
                assert handoff_seconds < .5
                os.killpg(caller.pid, signal.SIGHUP)
                caller.communicate(timeout=2)
                assert caller.returncode in (-signal.SIGHUP, 128 + signal.SIGHUP)
                wait((root / "done").exists)
                calls = [json.loads(row) for row in (root / "calls").read_text().splitlines()]
                assert len(calls) == {"ok": 1, "lost_ack": 2, "fail": 3}[mode]
                assert all(call == calls[0] for call in calls)
                if mode == "lost_ack":
                    assert json.loads((root / "effect").read_text()) == calls[0]
                wait(lambda: not running(worker))
                scenarios.append({"mode": mode, "calls": len(calls), "handoffMs": round(handoff_seconds * 1000, 3)})
            finally:
                if caller.poll() is None:
                    os.killpg(caller.pid, signal.SIGTERM)
                    caller.communicate(timeout=2)
                if worker and running(worker):
                    try:
                        os.killpg(worker, signal.SIGTERM)
                    except ProcessLookupError:
                        pass
    for arguments in ([], ["clock-millis"], ["arbitrary-executable"]):
        result = subprocess.run([str(native), "detach-report", *arguments], capture_output=True)
        assert result.returncode == 2 and not result.stdout
    print(json.dumps({"detachedScenarios": scenarios, "callerSignal": "actual SIGHUP", "invalidCommands": 3}))
    print("PASS: one worker owns unchanged-ID retries; no phone or network contacted")


if __name__ == "__main__":
    main()
