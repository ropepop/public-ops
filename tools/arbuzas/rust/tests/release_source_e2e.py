"""Run the frozen hash and native process against real disposable release artifacts."""
import hashlib
import errno
import json
import os
from pathlib import Path
import re
import shlex
import signal
import socket
import stat
import statistics
import subprocess
import sys
import tempfile
import time

REPO = Path(__file__).resolve().parents[4]
NATIVE = Path(os.environ.get("RELEASE_SOURCE_NATIVE", REPO / "tools/example.invalid/go/bin/arbuzas-release-source-native"))
ORACLE = Path(__file__).with_name("release_source_oracle.py")
SCRIPT = (REPO / "tools/example.invalid/deploy.sh").read_text()
OLD = [sys.executable, str(ORACLE)]
NEW = [str(NATIVE)]
INPUTS = [str(REPO / "tools/example.invalid/go/bin/arbuzas-deployment-validate-native"),
          "artifact-component-inputs", "ticket_remote_spacetime_sidecar"]
checked = 0


def run(command, root, **kwargs):
    return subprocess.run(command + [str(root)], capture_output=True, timeout=90, **kwargs)


def snapshot(root):
    result = {}
    for parent, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            path = Path(parent) / name
            metadata = path.lstat()
            content = None
            if path.is_symlink():
                content = os.readlink(path)
            elif stat.S_ISREG(metadata.st_mode) and metadata.st_mode & 0o444:
                with path.open("rb") as handle:
                    content = hashlib.file_digest(handle, "sha256").hexdigest()
            result[str(path.relative_to(root))] = (
                metadata.st_mode, metadata.st_uid, metadata.st_gid,
                metadata.st_size, metadata.st_mtime_ns, content,
            )
    return result


def compare(root, *, fails=False, cwd=None):
    global checked
    observed = Path(cwd or ".") / root
    before = snapshot(observed) if observed.is_dir() else None
    old, new = (run(command, root, cwd=cwd) for command in (OLD, NEW))
    assert (old.returncode, old.stdout, bool(old.stderr)) == (
        new.returncode, new.stdout, bool(new.stderr)
    ), (root, old, new)
    assert bool(new.returncode) == fails, (root, new)
    if fails:
        assert not new.stdout
    else:
        assert re.fullmatch(rb"[0-9a-f]{64}\n", new.stdout), new
    if before is not None:
        assert snapshot(observed) == before, "hash process changed source bytes or metadata"
    checked += 1
    return new.stdout


def function(name):
    start = SCRIPT.index(name + "() {\n")
    end = re.search(r"\n[a-zA-Z_][a-zA-Z0-9_]*\(\) \{", SCRIPT[start + 1:])
    assert end
    return SCRIPT[start:start + 1 + end.start()]


FUNCTIONS = "\n".join(function(name) for name in (
    "archive_tar", "copy_tree_into_release", "array_contains",
    "append_unique", "validate_release_identity_values", "prepare_local_release_metadata",
    "prepare_local_release_bundle", "copy_tree_into_fast_release_overlay",
    "prepare_local_fast_release_overlay",
))
def stage(destination, native, services=None, metadata_only=False, source=REPO, caller_umask=None):
    # Only external identity/UID reads are replaced. Real copying, exclusions, hash
    # invocation and release.env writing execute unchanged; no env file is sourced.
    command = "set -eo pipefail\n" + FUNCTIONS + "\n"
    if caller_umask is not None:
        command += f"umask {caller_umask:03o}\n"
    command += "\ncompute_release_source_commit() { printf 'fixture-commit\\n'; }\n"
    command += "compute_release_source_dirty() { printf 'clean\\n'; }\n"
    command += f"remote_inline_shell() {{ printf '{os.getuid()}:{os.getgid()}\\n'; }}\n"
    command += "log() { :; }\nVALIDATE_TINY_VLESS=0\n"
    command += "compute_release_source_sha256() { " + shlex.join(NEW if native else OLD)
    command += ' "${ARBUZAS_RELEASE_DIR}"; }\n'
    if metadata_only:
        command += "prepare_local_release_metadata\n"
    elif services is None:
        command += "prepare_local_release_bundle\n"
    else:
        command += "COMPOSE_TARGET_SERVICES=(" + shlex.join(services) + ")\n"
        command += "prepare_local_fast_release_overlay\n"
    env = {key: os.environ[key] for key in ("PATH", "HOME", "TMPDIR", "LANG") if key in os.environ}
    env.update(REPO_ROOT=str(source), ARBUZAS_RELEASE_DIR=str(destination), ARBUZAS_RELEASE_ID="fixture",
               ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN="synthetic-release-source-token")
    return subprocess.run(["bash", "-c", command], env=env, capture_output=True, timeout=120)


def measurement(command, root):
    times = []
    for _ in range(6):
        start = time.perf_counter()
        result = run(command, root)
        times.append(time.perf_counter() - start)
        assert result.returncode == 0
    timer = ["/usr/bin/time", "-l" if sys.platform == "darwin" else "-v"]
    elapsed = dict(first_process_ms=round(times[0] * 1000, 3),
        warm_median_ms=round(statistics.median(times[1:]) * 1000, 3),
        warm_max_ms=round(max(times[1:]) * 1000, 3), warm_samples=5)
    try:
        result = run(timer + command, root)
    except FileNotFoundError:
        # A fresh wrapper has one child for CPU accounting. /proc resets VmHWM
        # at exec, avoiding the inherited Python-launcher RSS floor in rusage.
        collector = ('import json,os,re,resource,subprocess,sys,time\n'
                     'child=subprocess.Popen(sys.argv[1:],stdout=subprocess.PIPE,stderr=subprocess.PIPE)\n'
                     'peak=0\n'
                     'while child.poll() is None:\n'
                     ' try:\n'
                     '  if os.path.realpath(f"/proc/{child.pid}/exe")==os.path.realpath(sys.argv[1]):\n'
                     '   with open(f"/proc/{child.pid}/status") as status: match=re.search(r"^VmHWM:\\s*(\\d+) kB",status.read(),re.M)\n'
                     '   if match: peak=max(peak,int(match[1]))\n'
                     ' except OSError: pass\n'
                     ' time.sleep(.002)\n'
                     'stdout,stderr=child.communicate()\n'
                     'usage=resource.getrusage(resource.RUSAGE_CHILDREN)\n'
                     'sys.stdout.buffer.write(stdout)\n'
                     'sys.stderr.buffer.write(stderr)\n'
                     'assert peak>0,"owner RSS was not observed after exec"\n'
                     'print(json.dumps([usage.ru_utime,usage.ru_stime,peak]),file=sys.stderr)\n'
                     'sys.exit(child.returncode)\n')
        result = run([sys.executable, '-c', collector] + command, root)
        assert result.returncode == 0 and re.fullmatch(rb'[0-9a-f]{64}\n', result.stdout), result
        user, system, rss = json.loads(result.stderr)
        return elapsed | dict(resource_status="measured", resource_collector="kernel child CPU; proc VmHWM after exec, 2ms sampling",
            max_rss_bytes=rss * 1024,
            timed_user_seconds=user, timed_system_seconds=system)
    denied_clock = b"time: sysctl kern.clockrate: Operation not permitted"
    if sys.platform == "darwin" and result.returncode == 1 and denied_clock in result.stderr:
        return elapsed | dict(resource_status="unverified", resource_error=denied_clock.decode(),
            max_rss_bytes=None, timed_user_seconds=None, timed_system_seconds=None)
    assert result.returncode == 0, result
    expression = (rb"([0-9]+)\s+maximum resident set size" if sys.platform == "darwin"
                  else rb"Maximum resident set size \(kbytes\):\s*([0-9]+)")
    found = re.search(expression, result.stderr)
    assert found, result.stderr
    rss = int(found[1]) * (1 if sys.platform == "darwin" else 1024)
    if sys.platform == "darwin":
        cpu = re.search(rb"([0-9.]+)\s+user\s+([0-9.]+)\s+sys", result.stderr)
        assert cpu, result.stderr
        user, system = (float(value) for value in cpu.groups())
    else:
        user = float(re.search(rb"User time \(seconds\):\s*([0-9.]+)", result.stderr)[1])
        system = float(re.search(rb"System time \(seconds\):\s*([0-9.]+)", result.stderr)[1])
    return elapsed | dict(resource_status="measured", max_rss_bytes=rss,
        timed_user_seconds=user, timed_system_seconds=system)


with tempfile.TemporaryDirectory(prefix="release-source-e2e-", dir="/tmp") as directory:
    temp = Path(directory)
    root = temp / "edges"
    root.mkdir()
    empty = compare(root)
    assert empty == hashlib.sha256(b"arbuzas-release-source-v1\n").hexdigest().encode() + b"\n"
    compare(temp / "missing")
    regular_root = temp / "regular"
    regular_root.write_text("not a directory")
    assert compare(regular_root) == empty
    base = root / "workloads/ticket-remote"
    base.mkdir(parents=True)
    (base / "empty directory").mkdir()
    assert compare(root) == empty
    for name, content in (
        ("z", bytes(range(256))), ("a", b"same"), (".hidden", b""),
        ("ā😀", b"unicode"), ("white space\tline\nbreak", b"paths"),
    ):
        (base / name).write_bytes(content)
        compare(root)
    previous = compare(root)
    (base / "z").chmod(0o640)
    os.utime(base / "z", (1234567890, 1234567890))
    assert compare(root) == previous, "mode and mtime affected identity"
    (base / "a").rename(base / "renamed")
    renamed = compare(root)
    assert renamed != previous, "path rename did not affect identity"
    os.link(base / "renamed", base / "hardlink")
    assert compare(root) != renamed, "hardlink path omitted"
    outside = temp / "outside"
    outside.mkdir()
    (outside / "payload").write_bytes(b"external linked contents")
    (base / "file-link").symlink_to(outside / "payload")
    linked = compare(root)
    (base / "directory-link").symlink_to(outside, target_is_directory=True)
    (base / "dangling").symlink_to(outside / "absent")
    (base / "loop").symlink_to("loop")
    os.mkfifo(base / "fifo")
    with socket.socket(socket.AF_UNIX) as local_socket:
        try:
            local_socket.bind(str(base / "socket"))
        except PermissionError as error:
            socket_case = "unverified: AF_UNIX bind denied " + errno.errorcode.get(error.errno, str(error.errno))
        else:
            socket_case = "actual AF_UNIX socket matched"
        assert compare(root) == linked, "nonfiles or nested directory links included"
    (outside / "payload").write_bytes(b"updated link target")
    assert compare(root) != linked
    linked_root = root / "workloads/train-bot"
    linked_root.symlink_to(outside, target_is_directory=True)
    compare(root)
    # Undecodable filenames must fail, never silently normalize or omit a file.
    try:
        bad_path = os.fsencode(base) + b"/invalid-\xff"
        descriptor = os.open(bad_path, os.O_CREAT | os.O_WRONLY, 0o600)
    except OSError:
        invalid_name = "filesystem rejected invalid UTF-8"
    else:
        os.close(descriptor)
        compare(root, fails=True)
        os.unlink(bad_path)
        invalid_name = "failure matched"
    assert os.geteuid() != 0, "permission tests require a regular user"
    denied = base / "denied-file"
    denied.write_bytes(b"must not produce success")
    denied.chmod(0)
    try:
        compare(root, fails=True)
    finally:
        denied.chmod(0o600)
        denied.unlink()
    denied_dir = base / "denied-directory"
    denied_dir.mkdir()
    (denied_dir / "skipped").write_text("unscannable")
    before = compare(root)
    denied_dir.chmod(0)
    try:
        assert compare(root) != before, "unscannable directory was traversed"
    finally:
        denied_dir.chmod(0o700)
    # The hasher has no staging exclusions: arbitrary files in an included root
    # count, whereas other roots and later-generated metadata do not.
    prior = compare(root)
    (root / "release.env").write_text("sanitized fixture only")
    generated = root / "generated"
    generated.mkdir()
    (generated / "config.yml").write_text("generated")
    assert compare(root) == prior
    (base / ".env").write_text("synthetic, not an actual secret")
    assert compare(root) != prior
    compare("", cwd=root)
    compare(".", cwd=root)
    deep = temp / "deep"
    leaf = deep / "workloads/ticket-remote"
    for _ in range(160):
        leaf /= "d"
    leaf.mkdir(parents=True)
    (leaf / "file").write_bytes(b"deep source")
    compare(deep)
    for arguments in ([], [str(root), "extra"]):
        result = subprocess.run(NEW + arguments, capture_output=True)
        assert result.returncode == 2 and not result.stdout and result.stderr
    assert subprocess.run(NEW + ["--help"], capture_output=True).returncode == 0

    # Freeze the actual checkout through the real full-copy boundary once, so
    # unrelated concurrent source edits cannot change one side of a comparison.
    source = temp / "source"
    result = stage(source, False, caller_umask=0o022)
    assert result.returncode == 0, result.stderr
    shared = source / "workloads/shared-web"
    shared.mkdir(exist_ok=True)
    (shared / "transit.js").write_bytes(b"shared presentation fixture")
    # Synthetic excluded inputs verify that staging, rather than hashing, owns
    # exclusion. No mirror, credential file or inherited deployment env is read.
    excluded = (
        "workloads/ticket-remote/.env",
        "workloads/ticket-remote/state/synthetic.json",
        "workloads/ticket-remote/web-client/src/generated/synthetic.ts",
        "workloads/ticket-remote/spacetime-sidecar/dist/ticket-remote-spacetime-sidecar",
        "workloads/tuvuma/server/dist/tuvuma-server",
        "workloads/train-bot/data/schedules/synthetic.json",
        "tools/example.invalid/rust/target/synthetic",
        "tools/example.invalid/go/bin/arbuzas-memory-report",
        "tools/example.invalid/go/bin/arbuzas-memory-report-native",
        "tools/example.invalid/rust/tests/__pycache__/synthetic.pyc",
        "workloads/qbittorrent-housekeeper/tests/__pycache__/synthetic.pyc",
        "workloads/satiksme-bot/nested/node_modules/synthetic",
    )
    for name in excluded:
        path = source / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("synthetic excluded fixture")
    # Public source permissions must survive a private cloud caller's umask.
    public_modes = {"tools/example.invalid/deploy.sh": 0o755,
                    "workloads/ticket-remote/spacetime-sidecar/package.json": 0o644}
    assert {name: stat.S_IMODE((source / name).stat().st_mode) for name in public_modes} == public_modes
    expected_inputs = run(INPUTS, source)
    assert expected_inputs.returncode == 0, expected_inputs.stderr
    staging_permissions = []
    for caller_umask in (0o022, 0o077):
        destination = temp / f"permissions-{caller_umask:03o}"
        result = stage(destination, True, ["ticket_remote_spacetime_sidecar"],
                       source=source, caller_umask=caller_umask)
        assert result.returncode == 0, result.stderr
        inputs = run(INPUTS, destination)
        assert inputs.returncode == 0, inputs.stderr
        modes = {name: stat.S_IMODE((destination / name).stat().st_mode) for name in public_modes}
        staging_permissions.append(dict(umask=f"{caller_umask:03o}", public_modes=modes,
                                        inputs=inputs.stdout.decode().strip()))
        assert stat.S_IMODE(temp.stat().st_mode) == 0o700, "private temporary parent became public"
        assert stat.S_IMODE((destination / "release.env").stat().st_mode) == 0o600
        assert not any((destination / name).exists() for name in excluded)
    assert all(item["public_modes"] == public_modes and item["inputs"] == expected_inputs.stdout.decode().strip()
               for item in staging_permissions), staging_permissions
    journeys = []
    for name, services in (
        ("full", None), ("train", ["train_bot"]),
        ("satiksme", ["satiksme_bot", "satiksme_analyzer"]),
        ("ticket", ["ticket_remote", "ticket_remote_tunnel"]),
        ("qbit", ["qbittorrent", "qbittorrent_housekeeper"]),
        ("tunnel-only", ["train_tunnel"]),
    ):
        canonical, candidate = temp / (name + "-python"), temp / (name + "-native")
        for destination, native in ((canonical, False), (candidate, True)):
            result = stage(destination, native, services, source=source)
            assert result.returncode == 0, (name, result.stderr)
        # Copying is repeated, so only timestamps can differ. Every complete byte,
        # link, mode and ownership must match, including the metadata hash field.
        snapshots = [snapshot(path) for path in (canonical, candidate)]
        assert {key: value[:4] + value[5:] for key, value in snapshots[0].items()} == {
            key: value[:4] + value[5:] for key, value in snapshots[1].items()
        }, name
        digest = compare(candidate)
        assert b"ARBUZAS_RELEASE_SOURCE_SHA256=" + digest in (candidate / "release.env").read_bytes()
        shared_asset = candidate / "workloads/shared-web/transit.js"
        if name in ("full", "train", "satiksme"):
            assert shared_asset.read_bytes() == b"shared presentation fixture", name
            shared_asset.write_bytes(b"changed shared presentation fixture")
            assert compare(candidate) != digest, "shared presentation omitted from release identity"
            shared_asset.write_bytes(b"shared presentation fixture")
        else:
            assert not shared_asset.exists(), name
        assert not any("target" in Path(path).parts or "node_modules" in Path(path).parts for path in snapshots[1])
        surviving = [path for path in excluded if (candidate / path).exists()]
        assert not surviving, (name, surviving)
        archive, unpacked = temp / (name + ".tar"), temp / (name + "-unpacked")
        archive_flags = ["--no-xattrs"] + (["--no-mac-metadata"] if sys.platform == "darwin" else [])
        subprocess.run(["tar"] + archive_flags + ["-C", str(candidate), "-cf", str(archive), "."], check=True)
        unpacked.mkdir()
        subprocess.run(["tar", "-C", str(unpacked), "-xf", str(archive)], check=True)
        assert compare(unpacked) == digest, "packed artifact identity changed"
        journeys.append(dict(name=name, entries=len(snapshots[1]), digest=digest.decode().strip()))
    # Failed identity publication retains the previous complete metadata file.
    failures = []
    for native in (False, True):
        failed = temp / ("failed-native" if native else "failed-python")
        blocked = failed / "workloads/ticket-remote/unreadable"
        blocked.parent.mkdir(parents=True)
        blocked.write_bytes(b"cannot read")
        blocked.chmod(0)
        complete = b"PREVIOUS_COMPLETE=preserved\n"
        (failed / "release.env").write_bytes(complete)
        try:
            result = stage(failed, native, metadata_only=True, source=source)
            assert result.returncode != 0 and result.stderr
            assert (failed / "release.env").read_bytes() == complete
            failures.append("native" if native else "python")
        finally:
            blocked.chmod(0o600)
    # Kill a real read-only owner, then retry the same large immutable source.
    huge = temp / "huge"
    large = huge / "workloads/ticket-remote/large"
    large.parent.mkdir(parents=True)
    with large.open("wb") as handle:
        handle.truncate(512 * 1024 * 1024)
    process = subprocess.Popen(NEW + [str(huge)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    time.sleep(0.02)
    assert process.poll() is None, "large native hash completed before interruption"
    os.kill(process.pid, signal.SIGSTOP)
    os.kill(process.pid, signal.SIGTERM)
    os.kill(process.pid, signal.SIGCONT)
    stdout, _ = process.communicate(timeout=10)
    assert process.returncode == -signal.SIGTERM and not stdout
    assert list(large.parent.iterdir()) == [large] and large.stat().st_size == 512 * 1024 * 1024
    compare(huge)
    measured = {
        "full_staged_bundle": {"python": measurement(OLD, temp / "full-native"), "native": measurement(NEW, temp / "full-native")},
        "512_MiB_file": {"python": measurement(OLD, huge), "native": measurement(NEW, huge)},
    }
    print(json.dumps(dict(comparisons=checked, actual_local_journeys=journeys,
        staging_permissions=staging_permissions,
        metadata_failure_preserved=failures, interrupted_native_retry="passed",
        invalid_utf8=invalid_name, unix_socket=socket_case, measurements=measured), indent=2))
