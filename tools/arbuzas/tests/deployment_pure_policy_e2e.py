#!/usr/bin/env python3
"""Current deployment source-admission and cleanup caller contracts.

Only owned files/processes are used. SSH and the destructive GC operation are
explicit effect adapters; the generated remote scripts, Git reads, Bash, native
binary, stamp writes, signals and exits are real.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
import stat
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
DEPLOY = ROOT / "tools/example.invalid/deploy.sh"


def function(text, name):
    start = text.index(name + "() {")
    return text[start:text.index("\n}\n", start) + 3]


def quoted(value):
    return shlex.quote(str(value))


class Fixture:
    def __init__(self, root, bash, native, new):
        self.root, self.bash, self.native = root, bash, native
        self.new = new
        self.count = 0
        self.work = root / "work"
        self.work.mkdir()
        self.effects = root / "effects"
        self.repo = root / "repo"
        self.repo.mkdir()
        subprocess.run(["git", "init", "-q", str(self.repo)], check=True)
        (self.repo / "tools/example.invalid").mkdir(parents=True)
        tracked = self.repo / "tools/example.invalid/tracked"
        tracked.write_text("original\n")
        subprocess.run(["git", "-C", str(self.repo), "add", "."], check=True)
        subprocess.run(["git", "-C", str(self.repo), "-c", "user.name=fixture", "-c", "user.email=fixture@invalid", "commit", "--no-gpg-sign", "-qm", "owned fixture"], check=True)
        self.unknown = root / "unknown"
        self.unknown.mkdir()

    def script(self, body, settings, source=False):
        declarations = "\n".join(f"{key}={quoted(value)}" for key, value in settings.items())
        return "set -euo pipefail\n" + body + "\n" + declarations + f'''
export FIXTURE_EFFECTS={quoted(self.effects)} FIXTURE_NOW FIXTURE_BLOCK FIXTURE_BASH FIXTURE_STAMP
DEPLOYMENT_VALIDATE_LOCAL_TOOL={quoted(self.native)}
DEPLOYMENT_VALIDATE_REMOTE_TOOL={quoted(self.native)}
date() {{
  if [[ "${{1:-}}" == "+%s" ]]; then
    printf 'clock\\n' >> "$FIXTURE_EFFECTS"
    if [[ "$FIXTURE_BLOCK" == "clock" ]]; then
      printf 'blocked\\n' >> "$FIXTURE_EFFECTS"
      sleep 30
    fi
    printf '%s\\n' "$FIXTURE_NOW"
  else
    printf '2026-09-30T12:00:00+0000\\n'
  fi
}}
install() {{
  if [[ "$FIXTURE_BLOCK" == "stamp" ]]; then
    printf 'blocked\\n' >> "$FIXTURE_EFFECTS"
    sleep 30
  fi
  if [[ "$FIXTURE_STAMP" == "failed" ]]; then
    command install -m 0600 "$7" "$8/missing-parent/last"
    return $?
  fi
  command install -m 0600 "$7" "$8"
}}
export -f date install
remote_root_command() {{
  local phase="cooldown"
  [[ "$1" != *stamp_tmp* ]] || phase="stamp"
  printf 'remote:%s:%s\\n' "$phase" "$2" >> "$FIXTURE_EFFECTS"
  if [[ "$phase" == "cooldown" && "$FIXTURE_REMOTE" == "failed" ]]; then return 17; fi
  if [[ "$phase" == "cooldown" && "$FIXTURE_REMOTE" == "invalid" ]]; then printf 'noise\\ninvalid\\r\\n'; return 0; fi
  if [[ "$phase" == "cooldown" && "$FIXTURE_REMOTE" == "empty" ]]; then return 0; fi
  if [[ "$phase" == "cooldown" && "$FIXTURE_REMOTE" == "noisy" ]]; then printf 'transport banner\\n'; fi
  printf '%s\\n' 'set -euo pipefail' "$1" | "$FIXTURE_BASH" -s
}}
remote_run_docker_gc() {{
  printf 'gc:%s\\n' "$1" >> "$FIXTURE_EFFECTS"
  if [[ "$FIXTURE_BLOCK" == "gc" ]]; then
    printf 'blocked\\n' >> "$FIXTURE_EFFECTS"
    sleep 30
  fi
  [[ "$FIXTURE_GC" == "ok" ]]
}}
trap 'deployment_timing_on_signal TERM' TERM
''' + ("enforce_release_source_policy\nprintf 'release-after-admission\\n' >> \"$FIXTURE_EFFECTS\"\n" if source else "run_automatic_remote_docker_gc\n")

    def reset(self, kind="file", content="0\n"):
        self.effects.write_text("")
        for path in self.work.iterdir():
            if path.is_dir() and not path.is_symlink():
                shutil.rmtree(path)
            else:
                path.unlink()
        stamp = self.work / "last"
        if kind == "file": stamp.write_bytes(content.encode())
        elif kind == "symlink":
            (self.work / "target").write_text(content)
            stamp.symlink_to("target")
        elif kind == "directory": stamp.mkdir()
        elif kind == "fifo": os.mkfifo(stamp)
        return stamp

    def settings(self, **changes):
        base = dict(FIXTURE_NOW="100", FIXTURE_BLOCK="", FIXTURE_BASH=self.bash,
                    FIXTURE_REMOTE="ok", FIXTURE_GC="ok", FIXTURE_STAMP="ok", ARBUZAS_HOST="fixture.invalid",
                    DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS="10",
                    DOCKER_GC_AUTOMATIC_STAMP_FILE=self.work / "last",
                    DOCKER_GC_REMOTE_STATE_DIR=self.work)
        base.update(changes)
        return base

    def snapshot(self):
        items = []
        for p in sorted(self.work.rglob("*")):
            relative = str(p.relative_to(self.work))
            if p.name.startswith(".automatic-success."):
                relative = str(p.relative_to(self.work).parent / ".automatic-success.OWNED")
            if p.is_symlink(): items.append((relative, "symlink", os.readlink(p)))
            elif p.is_file(): items.append((relative, "file", p.read_bytes().hex(), p.stat().st_mode & 0o777))
            elif p.is_dir(): items.append((relative, "directory"))
            else: items.append((relative, "fifo"))
        return items

    def run(self, body, settings, source=False):
        result = subprocess.run([self.bash, "-s"], input=self.script(body, settings, source), text=True, capture_output=True, timeout=8)
        # macOS install reports its independently generated temporary basename.
        stderr = re.sub(r"(/last/missing-parent/)INS@[A-Za-z0-9]+", r"\1INS@OWNED", result.stderr)
        return (result.returncode, result.stdout, stderr, self.effects.read_text(), self.snapshot())

    def case(self, label, expected="applied", kind="file", content="0\n", **changes):
        self.reset(kind, content)
        before = self.snapshot()
        result = self.run(self.new, self.settings(**changes))
        assert result[0] == 0 and result[1] == "", (label, result)
        effects = result[3]
        if expected == "applied":
            assert effects == "remote:cooldown:1\nclock\ngc:apply\nremote:stamp:1\nclock\n", (label, result)
            stamp = self.work / "last"
            if kind == "directory":
                assert stamp.is_dir() and len(list(stamp.iterdir())) == 1, (label, result)
                stamp = next(stamp.iterdir())
            if kind == "fifo" and os.uname().sysname == "Darwin":
                # BSD install preserves a pre-existing FIFO; never read it here.
                assert stat.S_ISFIFO(stamp.lstat().st_mode), (label, result)
            else:
                assert stamp.read_text() == changes.get("FIXTURE_NOW", "100") + "\n", (label, result)
                assert stamp.stat().st_mode & 0o777 == 0o600 and not stamp.is_symlink()
            assert [row for row in self.snapshot() if not row[0].startswith('last')] == [row for row in before if not row[0].startswith('last')]
        else:
            assert self.snapshot() == before, (label, "failed/skipped cleanup changed state", result)
            assert "gc:apply\n" in effects if expected in ("gc-failed", "stamp-failed") else "gc:apply\n" not in effects
            assert ("remote:stamp:1\n" in effects) == (expected == "stamp-failed"), (label, result)
            if expected == "invalid-interval": assert effects == "" and "invalid automatic cleanup interval" in result[2]
            if expected == "invalid-arithmetic": assert "invalid automatic cleanup arithmetic" in result[2]
            if expected == "gc-failed": assert "cleanup failed" in result[2]
            if expected == "stamp-failed": assert "cooldown marker could not be written" in result[2]
        assert not list(self.work.glob(".automatic-success.*")), (label, "temporary marker survived")
        self.count += 1

    def sources(self):
        tracked = self.repo / "tools/example.invalid/tracked"
        for kind in ["clean", "dirty", "untracked", "ignored", "unknown"]:
            tracked.write_text("changed\n" if kind == "dirty" else "original\n")
            extra = self.repo / ("tools/example.invalid/extra" if kind == "untracked" else "outside-release")
            extra.write_text("owned fixture\n")
            for profile in ["fast", "standard", "full", "", "unknown"]:
                for allow in ["0", "1", "true", "01", "", " 1"]:
                    settings = self.settings(REPO_ROOT=self.unknown if kind == "unknown" else self.repo,
                                             VALIDATION_PROFILE=profile, ARBUZAS_ALLOW_DIRTY_FAST_RELEASE=allow)
                    self.reset()
                    before = self.snapshot()
                    new = self.run(self.new, settings, True)
                    allowed = kind in ("clean", "ignored") or (profile == "fast" and allow == "1")
                    assert (new[0] == 0) == allowed, (kind, profile, allow, new)
                    assert new[3] == ("release-after-admission\n" if allowed else ""), (kind, profile, allow, new)
                    assert new[4] == before, (kind, profile, allow, new)
                    self.count += 1
            extra.unlink()

    def interruption(self, phase):
        receipts = []
        for body in [self.new]:
            self.reset("missing")
            process = subprocess.Popen([self.bash, "-s"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, start_new_session=True)
            process.stdin.write(self.script(body, self.settings(FIXTURE_BLOCK=phase)))
            process.stdin.close()
            deadline = time.monotonic() + 5
            while "blocked\n" not in self.effects.read_text():
                assert process.poll() is None and time.monotonic() < deadline, (phase, "did not reach blocked boundary")
                time.sleep(.01)
            os.killpg(process.pid, signal.SIGTERM)
            code = process.wait(timeout=4)
            stdout, stderr = process.stdout.read(), process.stderr.read()
            assert code == 143 and not (self.work / "last").exists(), (phase, code, stdout, stderr, self.snapshot())
            assert not list(self.work.glob(".automatic-success.*")), (phase, "temporary marker survived")
            # Prove no executable child remains in the command-owned group.
            processes = subprocess.check_output(["ps", "-axo", "pid,pgid,state"], text=True)
            surviving = [line for line in processes.splitlines()[1:]
                         if len(line.split()) == 3 and line.split()[1] == str(process.pid)
                         and not line.split()[2].startswith("Z")]
            assert not surviving, (phase, "live child after interruption", surviving)
            receipts.append((code, self.effects.read_text(), self.snapshot()))
            # A proved pre-publication interruption may retry through the same caller.
            retry = self.run(body, self.settings())
            assert retry[0] == 0 and (self.work / "last").read_text() == "100\n", (phase, retry)
        self.count += 1

    def gc(self):
        for kind in ["missing", "directory", "fifo", "symlink"]:
            self.case(kind, kind=kind)
        for content in ["0\n", "90\n", "95", "bad\n", "-1\n", "95\r\n", "010\n", "18446744073709551616\n"]:
            self.case(repr(content), content=content)
        for content in ["91\n", "100\n", "101\n", "95\n0\n"]:
            self.case(repr(content), expected="recent", content=content)
        self.case("whitespace octal stamp", content="  010\t\n")
        self.case("NUL stamp", content="9\x005\n", expected="applied" if os.uname().sysname == "Darwin" else "recent")
        for interval in ["0", "00", "010", "100", "18446744073709551616", "9223372036854775808"]:
            self.case(f"interval {interval!r}", DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS=interval)
        for interval in ["-1", "", "1_0", "ten", " 10"]:
            self.case(f"interval {interval!r}", expected="invalid-interval", DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS=interval)
        self.case("future clock", expected="recent", FIXTURE_NOW="-1")
        self.case("zero clock", expected="recent", FIXTURE_NOW="0")
        self.case("signed wrap", expected="recent", FIXTURE_NOW="9223372036854775808")
        self.case("unsigned wrap", expected="recent", FIXTURE_NOW="18446744073709551616")
        self.case("bad octal stamp", content="08\n", expected="invalid-arithmetic")
        self.case("trimmed bad octal stamp", content="  095\t\n", expected="invalid-arithmetic")
        self.case("bad octal interval", DOCKER_GC_AUTOMATIC_MIN_INTERVAL_SECONDS="09", expected="invalid-arithmetic")
        for status in ["failed", "invalid", "empty"]:
            self.case(f"remote {status}", FIXTURE_REMOTE=status, expected="remote-failed")
        self.case("remote noisy", FIXTURE_REMOTE="noisy")
        self.case("GC failure", FIXTURE_GC="failed", expected="gc-failed")
        self.case("stamp write failure", kind="missing", FIXTURE_STAMP="failed", expected="stamp-failed")
        for phase in ["clock", "gc", "stamp"]:
            self.interruption(phase)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("native", type=Path)
    parser.add_argument("--candidate-deploy", type=Path, default=DEPLOY)
    parser.add_argument("--bash", default="/bin/bash")
    args = parser.parse_args()
    source = args.candidate_deploy.read_text()
    names = ["log", "compute_release_source_dirty", "deployment_timing_on_signal", "enforce_release_source_policy", "automatic_docker_gc_classify", "run_automatic_remote_docker_gc"]
    new = "\n".join(function(source, name) for name in names)
    with tempfile.TemporaryDirectory(prefix="arbuzas-pure-policy-proof.") as temporary:
        proof = Fixture(Path(temporary), args.bash, args.native.resolve(), new)
        proof.sources()
        proof.gc()
        print(json.dumps(dict(result="PASS", contracts=proof.count,
                              native_sha256=hashlib.sha256(args.native.read_bytes()).hexdigest(),
                              bash=subprocess.check_output([args.bash, "--version"], text=True).splitlines()[0],
                              effects="owned Git/files/processes; SSH and destructive GC explicitly adapted")))


if __name__ == "__main__":
    main()
