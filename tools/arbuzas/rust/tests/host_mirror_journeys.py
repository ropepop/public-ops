#!/usr/bin/env python3
"""Actual Python/native CLI comparisons; all writes stay in disposable trees."""
import hashlib
import itertools
import json
import os
from pathlib import Path
import shutil
import signal
import stat
import subprocess
import tempfile
import time
import host_mirror_baseline

ROOT = Path(__file__).resolve().parents[4]
BASELINE, PYTHON = host_mirror_baseline.command()
NATIVE = [os.environ.get("MIRROR_NATIVE", str(ROOT / "tools/example.invalid/go/bin/arbuzas-host-mirror-native"))]
MANIFEST = ".host-mirror-manifest.json"
COUNT = 0


def write(root, path, content, mode=0o600):
    path = root / path
    if content is None:
        path.unlink(missing_ok=True)
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
        path.chmod(mode)


def tree(root):
    result = {}
    for path in sorted(root.rglob("*")):
        if path.is_file():
            data = path.read_bytes()
            if path.name == MANIFEST:
                try:
                    value = json.loads(data)
                except json.JSONDecodeError:
                    value = None
                if isinstance(value, dict):
                    value.pop("updatedEpochSeconds", None)
                    data = json.dumps(value, sort_keys=True).encode()
            result[str(path.relative_to(root))] = (hashlib.sha256(data).hexdigest(), stat.S_IMODE(path.stat().st_mode))
    return result


class Run:
    def __init__(self, root, command, profile):
        self.root, self.command, self.profile = root, command, profile
        self.remote, example.invalid = root / "remote", root / "mirror"
        self.remote.mkdir(parents=True)
        example.invalid.mkdir()
        self.history = []

    def call(self, verb, expected=None, extra=()):
        command = self.command + [verb, "--profile", self.profile, "--mirror-root", str(example.invalid), "--remote-root", str(self.remote), "--changed-paths-file", str(self.root / "changed")] + list(extra)
        result = subprocess.run(command, capture_output=True, text=True, timeout=10)
        # Disposable absolute paths differ, content and behavior must not.
        output = (result.returncode, result.stdout.replace(str(self.root), "TREE"), result.stderr.replace(str(self.root), "TREE"))
        if expected is not None:
            assert result.returncode == expected, (verb, output)
        self.history.append(output)
        return result.returncode

    def state(self):
        return self.history, tree(self.remote), tree(example.invalid), (self.root / "changed").read_text() if (self.root / "changed").exists() else None


def compare(label, profile, scenario):
    global COUNT
    with tempfile.TemporaryDirectory(prefix="mirror-parity-") as tmp:
        results = []
        for name, command in [("python", PYTHON), ("rust", NATIVE)]:
            run = Run(Path(tmp) / name, command, profile)
            scenario(run)
            results.append(run.state())
        assert results[0] == results[1], (label, results)
    COUNT += 1


def lifecycle(run):
    p = "etc/example.invalid/env/train-bot.env"
    write(run.remote, p, b"DISPOSABLE=old\n", 0o644)
    write(run.remote, "etc/example.invalid/current/release.env", b"release=old\n", 0o644)
    write(run.remote, "etc/example.invalid/secrets/meshcentral/webserver-cert-private.key", b"excluded")
    write(run.remote, "etc/example.invalid/env/train-bot.env.bak.1", b"history")
    run.call("pull", 0)
    run.call("audit", 0)  # Private modes hardened locally, baseline keeps real host modes.
    run.call("push", 0)
    run.call("audit", 0)
    write(example.invalid, p, b"DISPOSABLE=new\n")
    write(example.invalid, "etc/example.invalid/secrets/new.secret", b"new")
    run.call("push", 0)
    run.call("affected", 0)
    write(example.invalid, p, None)
    run.call("push", 0)
    run.call("audit", 0)
    # Rollback content through the same guarded owner, preserving manifest/host parity.
    write(example.invalid, p, b"DISPOSABLE=old\n")
    run.call("push", 0)
    run.call("pull", 0)


def conflict(run, local, remote, verb):
    p = "data/local/pixel-stack/conf/base.env"
    write(run.remote, p, b"base", 0o640)
    run.call("pull", 0)
    write(example.invalid, p, *local)
    write(run.remote, p, *remote)
    run.call(verb)


def exclusions(run):
    files = ["data/local/pixel-stack/conf/runtime/artifacts/frame.png", "data/local/pixel-stack/conf/runtime/components/ticket/artifacts/raw", "data/local/pixel-stack/conf/apps/ticket-screen-vivi-login.env", "data/local/pixel-stack/conf/apps/active.env", "data/local/pixel-stack/conf/runtime/components/ticket/state.env"]
    for p in files:
        write(run.remote, p, b"disposable", 0o640)
    run.call("pull", 0)
    run.call("audit", 0)
    run.call("push", 0)


def pull_only(run):
    p = "etc/example.invalid/current/release.env"
    write(run.remote, p, b"live", 0o644)
    run.call("pull", 0)
    write(example.invalid, p, b"edited")
    run.call("push", 3)
    run.call("pull", 1)


def absent_manifest(run):
    run.call("audit", 3)
    run.call("push", 3)
    p = "etc/example.invalid/env/train-bot.env"
    write(example.invalid, p, b"unowned")
    run.call("pull", 1)


def recovery_profile(run):
    for p in ["etc/example.invalid/env/train-bot.env", "etc/example.invalid/env/ticket-remote.env", "etc/example.invalid/env/satiksme-bot.env", "etc/example.invalid/secrets/ticket-remote/web-push.secret", "etc/example.invalid/secrets/ticket-remote/unknown.secret"]:
        write(run.remote, p, b"disposable")
    run.call("pull", 0)
    run.call("audit", 0)
    write(example.invalid, "etc/example.invalid/env/ticket-remote.env", b"updated")
    run.call("push", 0)
    run.call("affected", 0)


def all_affected(run):
    paths = ["env/" + s for s in ["tiny-vless.env", "train-bot.env", "satiksme-bot.env", "satiksme-chat-analyzer.env", "tuvuma.env", "ticket-remote.env", "meshcentral.env", "meshcentral-config.json"]] + ["secrets/" + s for s in ["tiny-vless/token", "ticket-remote/sidecar-write-token.secret", "ticket-remote/spacetime-jwt-private-key.pem", "ticket-remote/web-push.secret", "ticket-remote/other", "android-adb/adbkey", "satiksme-chat-analyzer/client", "satiksme-bot-spacetime.key", "satiksme-bot-web-session-secret", "satiksme-telegram-client.secret", "train-bot-token", "meshcentral/cert", "other"]] + ["cloudflared/" + s for s in ["train-bot.json", "satiksme-bot.json", "ticket-remote.json", "other.json"]]
    for p in paths:
        (run.root / "changed").write_text("etc/example.invalid/" + p + "\n")
        run.call("affected", 0)


def malformed(run, payload):
    write(example.invalid, "etc/example.invalid/env/train-bot.env", b"local")
    write(run.remote, "etc/example.invalid/env/train-bot.env", b"remote")
    write(example.invalid, MANIFEST, payload)
    before = tree(example.invalid), tree(run.remote)
    for verb in ["pull", "audit", "push"]:
        run.call(verb, 1)
        assert (tree(example.invalid), tree(run.remote)) == before
        # Python traceback vs native diagnostic is intentionally not an API;
        # both must fail before changing files or advancing the baseline.
        run.history[-1] = (1, "", "invalid manifest")


def analyzer_host_owned():
    # Real pre-policy manifests include these ignored credentials. A fresh
    # cloud checkout cannot interpret their absence as an intended deletion.
    prefix = "etc/example.invalid/secrets/satiksme-chat-analyzer/"
    credentials = {prefix + name: ("synthetic-host-" + name).encode() for name in [
        "telegram-api-id.secret", "telegram-api-hash.secret", "google-api-key.secret"]}
    managed = "etc/example.invalid/env/train-bot.env"
    neighbor = "etc/example.invalid/secrets/satiksme-chat-analyzer-neighbor/managed.secret"
    for existing_copy in [False, True]:
        with tempfile.TemporaryDirectory(prefix="mirror-analyzer-owner-") as tmp:
            run = Run(Path(tmp) / "native", PYTHON, "example.invalid")
            for path, content in credentials.items(): write(run.remote, path, content)
            for path in [managed, neighbor]: write(run.remote, path, b"managed-before\n")
            run.call("pull", 0)
            assert credentials.keys() <= json.loads((example.invalid / MANIFEST).read_text())["files"].keys()
            for path in credentials:
                write(example.invalid, path, b"preserved-private-local-copy\n" if existing_copy else None)
            before = tree(run.remote), tree(example.invalid)
            run.command = NATIVE
            run.call("audit", 0)
            clean = "mirror audit clean" in run.history[-1][1]
            run.call("push", 0)
            preserved = tree(run.remote) == before[0]
            assert clean and preserved, ("Host-owned analyzer boundary", {"audit_clean": clean, "remote_preserved": preserved})
            assert (run.root / "changed").read_text() == "" and tree(example.invalid) == before[1]
            for path in [managed, neighbor]: write(example.invalid, path, b"managed-after\n")
            run.call("push", 0)
            assert set((run.root / "changed").read_text().splitlines()) == {managed, neighbor}
            for path in [managed, neighbor]:
                assert (run.remote / path).read_bytes() == b"managed-after\n" and stat.S_IMODE((run.remote / path).stat().st_mode) == 0o600
            run.call("audit", 0)
            run.call("pull", 0)
            assert not credentials.keys() & json.loads((example.invalid / MANIFEST).read_text())["files"].keys()
            for path, content in credentials.items():
                assert (run.remote / path).read_bytes() == content and stat.S_IMODE((run.remote / path).stat().st_mode) == 0o600
                local = example.invalid / path
                assert local.read_bytes() == b"preserved-private-local-copy\n" and stat.S_IMODE(local.stat().st_mode) == 0o600 if existing_copy else not local.exists()
    print("PASS native analyzer ownership: old manifests, absent cloud copies/private local copies, exact-prefix exclusion, ordinary push/pull preservation")


def manifest_depth_limits():
    # Current serde owner permits127 open containers and rejects the128th.
    with tempfile.TemporaryDirectory(prefix="mirror-manifest-depth-") as tmp:
        for depth in [127, 128, 129]:
            run = Run(Path(tmp) / str(depth), NATIVE, "example.invalid")
            run.call("pull", 0)
            manifest = json.loads((example.invalid / MANIFEST).read_text())
            nested = 'ignored delimiters [{\\"}]'
            for _ in range(depth - 1):
                nested = [nested]
            manifest["unownedNested"] = nested
            payload = json.dumps(manifest).encode()
            for verb in ["audit", "push", "pull"]:
                write(example.invalid, MANIFEST, payload)
                before = tree(example.invalid), tree(run.remote)
                run.call(verb, 0 if depth == 127 else 1)
                if depth >= 128:
                    assert (tree(example.invalid), tree(run.remote)) == before
        run = Run(Path(tmp) / "number-overflow", NATIVE, "example.invalid")
        run.call("pull", 0)
        manifest = json.loads((example.invalid / MANIFEST).read_text())
        manifest["unownedNumber"] = "synthetic-number"
        payload = json.dumps(manifest).replace('"synthetic-number"', '1e999').encode()
        for verb in ["audit", "push", "pull"]:
            write(example.invalid, MANIFEST, payload)
            before = tree(example.invalid), tree(run.remote)
            run.call(verb, 1)
            assert (tree(example.invalid), tree(run.remote)) == before
    print("PASS manifest nesting127 admission,128/129 and nonfinite-number refusal preserve both trees")


def main():
    manifest_depth_limits()
    with tempfile.TemporaryDirectory(prefix="mirror-pull-failure-") as tmp:
        run = Run(Path(tmp), NATIVE, "example.invalid")
        write(run.remote, "etc/example.invalid/current/release.env", b"release=old\n")
        write(run.remote, "etc/example.invalid/env/train-bot.env", b"old\n")
        write(run.remote, "etc/example.invalid/secrets/token", b"private\n")
        run.call("pull", 0)
        private = example.invalid / "etc/example.invalid/secrets"
        if os.geteuid() != 0:
            private.chmod(0o500)
            before = tree(example.invalid)
            try:
                run.call("pull", 1)
                assert tree(example.invalid) == before, "Failed pull damaged the previously complete mirror"
            finally:
                private.chmod(0o700)
        else:
            print("SKIP permission-denial fixture as root; run under a regular user for this boundary")
        run.call("audit", 0)
        run.call("push", 0)
        assert (run.remote / "etc/example.invalid/secrets/token").read_bytes() == b"private\n"
    print("PASS failed local publication preserves complete mirror and safe next push")
    with tempfile.TemporaryDirectory(prefix="mirror-linked-parent-") as tmp:
        run = Run(Path(tmp), NATIVE, "example.invalid")
        outside = run.root / "outside"
        outside.mkdir()
        write(outside, "untouched", b"outside fixture\n", 0o644)
        linked = example.invalid / "etc/example.invalid/env"
        linked.parent.mkdir(parents=True)
        linked.symlink_to(outside, target_is_directory=True)
        run.call("pull", 1)
        assert linked.is_symlink()
        assert (outside / "untouched").read_bytes() == b"outside fixture\n"
        assert stat.S_IMODE((outside / "untouched").stat().st_mode) == 0o644
    print("PASS linked mirror parents are refused before touching their targets")
    with tempfile.TemporaryDirectory(prefix="mirror-atomic-pull-") as tmp:
        run = Run(Path(tmp), NATIVE, "example.invalid")
        write(run.remote, "etc/example.invalid/current/release.env", b"release=old\n")
        write(run.remote, "etc/example.invalid/env/train-bot.env", b"old\n")
        write(run.remote, "etc/example.invalid/secrets/token", b"private\n")
        run.call("pull", 0)
        retained = example.invalid / "unmanaged"
        retained.mkdir()
        for index in range(4000):
            (retained / str(index)).write_bytes(b"unmanaged local content\n")
        outside = run.root / "host-only"
        outside.mkdir()
        write(outside, "key", b"host-only fixture\n")
        excluded = example.invalid / "etc/example.invalid/secrets/satiksme-chat-analyzer"
        excluded.symlink_to(outside, target_is_directory=True)
        before = tree(example.invalid)
        write(run.remote, "etc/example.invalid/env/train-bot.env", b"new\n")

        process = subprocess.Popen(NATIVE + ["pull", "--profile", "example.invalid", "--mirror-root", str(example.invalid), "--remote-root", str(run.remote)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            deadline = time.monotonic() + 10
            while not list(run.root.glob(".host-mirror-pull.*")):
                assert process.poll() is None and time.monotonic() < deadline
                time.sleep(.001)
            (retained / "0").write_bytes(b"intervening local edit\n")
            out, err = process.communicate(timeout=15)
            assert process.returncode == 1 and b"local mirror changed during pull" in err, (process.returncode, out, err)
            assert (retained / "0").read_bytes() == b"intervening local edit\n"
            assert (example.invalid / "etc/example.invalid/env/train-bot.env").read_bytes() == b"old\n"
        finally:
            if process.poll() is None:
                process.kill()
                process.communicate(timeout=5)
        (retained / "0").write_bytes(b"unmanaged local content\n")

        def interrupted_pull(signum, published=False):
            previous_staging = set(run.root.glob(".host-mirror-pull.*"))
            process = subprocess.Popen(NATIVE + ["pull", "--profile", "example.invalid", "--mirror-root", str(example.invalid), "--remote-root", str(run.remote)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            deadline = time.monotonic() + 10
            try:
                while True:
                    ready = ((example.invalid / "etc/example.invalid/env/train-bot.env").read_bytes() == b"new\n" if published else bool(set(run.root.glob(".host-mirror-pull.*")) - previous_staging))
                    if ready:
                        break
                    assert process.poll() is None and time.monotonic() < deadline, "pull missed its publication boundary"
                    time.sleep(.001)
                process.send_signal(signum)
                out, err = process.communicate(timeout=10)
                expected = -signal.SIGKILL if signum == signal.SIGKILL else 128 + signum
                assert process.returncode == expected, (process.returncode, out, err)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.communicate(timeout=5)

        interrupted_pull(signal.SIGTERM)
        assert tree(example.invalid) == before, "TERM during staging changed the current snapshot"
        interrupted_pull(signal.SIGKILL)
        assert tree(example.invalid) == before, "hard kill during staging changed the current snapshot"
        for staged in run.root.glob(".host-mirror-pull.*"):
            assert stat.S_IMODE(staged.stat().st_mode) == 0o700
        run.call("push", 3)  # Only remote changes exist; the incomplete candidate is never pushable.
        interrupted_pull(signal.SIGKILL, published=True)
        assert (example.invalid / "etc/example.invalid/env/train-bot.env").read_bytes() == b"new\n"
        assert (example.invalid / "etc/example.invalid/secrets/token").read_bytes() == b"private\n"
        assert len(list((example.invalid / "unmanaged").iterdir())) == 4000
        assert excluded.is_symlink() and excluded.readlink() == outside
        assert (outside / "key").read_bytes() == b"host-only fixture\n"
        assert stat.S_IMODE((example.invalid / MANIFEST).stat().st_mode) == 0o600
        run.call("audit", 0)
        run.call("push", 0)
        run.call("pull", 0)
    print("PASS TERM and hard-kill boundaries publish complete snapshots and preserve excluded local content")
    analyzer_host_owned()
    compare("lifecycle", "example.invalid", lifecycle)
    compare("pull-only", "example.invalid", pull_only)
    compare("absent manifest", "example.invalid", absent_manifest)
    compare("exclusions", "pixel", exclusions)
    compare("recovery profile", "ticket-recovery", recovery_profile)
    compare("affected mapping", "example.invalid", all_affected)
    for payload in [b"{", b"[]", b"true", b"42", b'"wrong"', b'{"files":[1]}', b'{"files":true}']:
        compare("invalid manifest " + payload.decode(), "example.invalid", lambda r: malformed(r, payload))
    states = [(b"base", 0o640), (b"base", 0o600), (b"base", 0o644), (b"local", 0o640), (b"remote", 0o640), (b"local", 0o600), (None, 0o640)]
    for local, remote, verb in itertools.product(states, states, ["audit", "push", "pull"]):
        compare(f"{verb}/{local}/{remote}", "pixel", lambda r: conflict(r, local, remote, verb))
    print(f"PASS {COUNT} actual Python/native disposable CLI journeys; no production changes; cleanup verified by temporary-directory owners")

if __name__ == "__main__":
    try:
        main()
    finally:
        BASELINE.cleanup()
