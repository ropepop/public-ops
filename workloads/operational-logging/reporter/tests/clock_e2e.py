#!/usr/bin/env python3
"""Real monotonic reads, source-fresh startup, failure isolation and phase cost."""
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

PACKAGE = Path(__file__).resolve().parents[1]
REPO = PACKAGE.parents[2]


def function(source, name):
    start = source.index(name + "() {")
    end = source.index("\n}\n", start) + 3
    return source[start:end]


def main():
    candidate = Path(sys.argv[1]) if len(sys.argv) > 1 else REPO / "tools/example.invalid/deploy.sh"
    native = Path(sys.argv[2]) if len(sys.argv) > 2 else PACKAGE / "target/release/operational-deployment-report"
    source = candidate.read_text()
    for _ in range(40):
        before = time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1_000_000
        result = subprocess.run([str(native), "clock-millis"], capture_output=True, check=True)
        after = time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1_000_000
        assert result.stdout.strip().isdigit() and not result.stderr
        assert before <= int(result.stdout) <= after
    # Reading the clock never loads reporter settings or contacts the CLI.
    result = subprocess.run([str(native), "clock-millis"], capture_output=True, env={**os.environ,
        "OPERATIONAL_LOGGING_RETRY_ATTEMPTS": "invalid", "OPERATIONAL_LOGGING_SPACETIME_BIN": "/does/not/exist"})
    assert result.returncode == 0 and result.stdout.strip().isdigit() and not result.stderr
    for arguments in (["extra"], ["--help"], ["--strict"], [""]):
        result = subprocess.run([str(native), "clock-millis", *arguments], capture_output=True)
        assert result.returncode == 2 and not result.stdout
        assert result.stderr == b"operational deployment reporter: clock-millis accepts no arguments\n"

    clock_functions = "\n".join(function(source, name) for name in
        ("deployment_timing_prepare_clock", "deployment_timing_now_millis", "deployment_timing_elapsed_millis"))
    with tempfile.TemporaryDirectory(prefix="operational-clock-") as temporary:
        root = Path(temporary)
        package = root / "workloads/operational-logging/reporter"
        (package / "src").mkdir(parents=True)
        (package / "target/release").mkdir(parents=True)
        module = root / "tools/example.invalid/go"
        command = module / "cmd/operational-deployment-report"
        command.mkdir(parents=True)
        for relative in ("go.mod", "go.sum", "Makefile", "cmd/operational-deployment-report/main.go", "cmd/operational-deployment-report/usage.txt"):
            shutil.copy2(REPO / "tools/example.invalid/go" / relative, module / relative)
        scripts = package.parent / "scripts"
        scripts.mkdir()
        launcher = scripts / "report-deployment.sh"
        shutil.copy2(PACKAGE.parent / "scripts/report-deployment.sh", launcher)
        binary = package / "target/release/operational-deployment-report"
        initialize = f'DEPLOYMENT_TIMING_REPORTER={str(launcher)!r}\nREPO_ROOT={str(root)!r}\nDEPLOYMENT_TIMING_CLOCK_BIN=""\nDEPLOYMENT_TIMING_CLOCK_ORIGIN_MILLIS=0\nDEPLOYMENT_TIMING_CLOCK_ORIGIN_SECONDS=0\n'

        def run(body, environment=None):
            result = subprocess.run(["bash", "-euc", initialize + clock_functions + "\n" + body], capture_output=True, timeout=30, env={**os.environ, **(environment or {})})
            assert result.returncode == 0, result.stderr
            assert not result.stderr
            return result.stdout.decode().splitlines()

        # An empty target compiles once, even under a parent's directory notices.
        started = time.monotonic()
        rows = run('deployment_timing_prepare_clock; printf "%s\\n" "${DEPLOYMENT_TIMING_CLOCK_BIN}"; deployment_timing_now_millis', {"MAKEFLAGS": "w"})
        cold_build_millis = round((time.monotonic() - started) * 1000, 3)
        assert rows[0] == str(binary) and rows[1].isdigit()
        counted_bin = root / "counted-compiler"
        counted_bin.mkdir()
        counted_go = counted_bin / "go"
        counted_go.write_text('#!/bin/sh\nif [ "$1" = build ]; then printf "call\\n" >> "$CLOCK_BUILD_COUNTER"; fi\nexec "$CLOCK_REAL_GO" "$@"\n')
        counted_go.chmod(0o755)
        counter = root / "build-count"
        rows = run('deployment_timing_prepare_clock; for read in 1 2 3 4 5 6 7 8; do deployment_timing_now_millis; printf "\\n"; done',
                   {"PATH": str(counted_bin) + os.pathsep + os.environ["PATH"],
                    "CLOCK_BUILD_COUNTER": str(counter), "CLOCK_REAL_GO": shutil.which("go")})
        assert len(rows) == 8 and all(row.isdigit() for row in rows)
        assert counter.read_text().splitlines() == ["call"]
        # Compiler unavailability never changes the operation's success.
        fake_bin = root / "missing-compiler"
        fake_bin.mkdir()
        fake_go = fake_bin / "go"
        fake_go.write_text("#!/bin/sh\nexit 7\n")
        fake_go.chmod(0o755)
        started = time.monotonic()
        rows = run('deployment_timing_prepare_clock; printf "%s\\n" "${DEPLOYMENT_TIMING_CLOCK_BIN}"; deployment_timing_now_millis',
                   {"PATH": str(fake_bin) + os.pathsep + os.environ["PATH"]})
        assert rows[0] == "" and rows[1].isdigit() and time.monotonic() - started < .5
        # Source edits must be rebuilt before the native clock is selected.
        with (command / "main.go").open("a") as output:
            output.write("\n// owned source-freshness fixture\n")
        previous = binary.stat().st_mtime_ns
        rows = run('deployment_timing_prepare_clock; printf "%s\\n" "${DEPLOYMENT_TIMING_CLOCK_BIN}"')
        assert rows[0] == str(binary) and binary.stat().st_mtime_ns > previous
        # Removing this owned executable after admission keeps the same clock
        # origin; no wall-clock jump or fresh compiler can contaminate durations.
        rows = run('deployment_timing_prepare_clock; a="$(deployment_timing_now_millis)"; chmod 0644 "${DEPLOYMENT_TIMING_CLOCK_BIN}"; sleep 1.1; b="$(deployment_timing_now_millis)"; deployment_timing_elapsed_millis "$a" "$b"')
        assert 0 <= int(rows[0]) <= 2200
        binary.chmod(0o755)
        # Exercise the actual phase owner and preserve its real operation result.
        phases = "\n".join(function(source, name) for name in
            ("deployment_timing_total_millis", "run_timed_phase"))
        rows = run(phases + '\nVALIDATION_PROFILE=fixture; DEPLOYMENT_TIMING_ACTIVE=0; log(){ printf "%s\\n" "$*"; }; deployment_timing_prepare_clock; RUN_STARTED_MILLIS="$(deployment_timing_now_millis)"; run_timed_phase short sleep 0.08; if run_timed_phase failure sh -c "exit 7"; then exit 99; else printf "%s\\n" "$?"; fi')
        measured = re.search(r"duration_millis=([0-9]+) total_millis=([0-9]+)", rows[1])
        assert measured and 50 <= int(measured[1]) < 1000 and int(measured[2]) >= int(measured[1])
        assert "phase=failure status=failed" in rows[3] and rows[-1] == "7"


    print(json.dumps({"monotonicBrackets": 40, "invalidArguments": 4,
        "startupAndFailureJourneys": 5, "compilerCallsFor8Reads": 1, "operationFailureExit": 7, "coldEmptyTargetPreparationMs": cold_build_millis,
        "nativeSha256": hashlib.sha256(native.read_bytes()).hexdigest()}))
    print("PASS: actual clock and phase journeys; only owned temporary paths removed")


if __name__ == "__main__":
    main()
