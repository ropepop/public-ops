#!/usr/bin/env python3
from __future__ import annotations

import os
import select
import subprocess
import tempfile
import unittest
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parent
SCRIPT = REPO_ROOT / "tools" / "arbuzas" / "local_release_gc.sh"
NOW = 1_800_000_000.0


class LocalReleaseGCTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tempdir = tempfile.TemporaryDirectory()
        self.base = Path(self.tempdir.name)
        self.releases = self.base / "output" / "arbuzas" / "releases"
        self.releases.mkdir(parents=True)

    def tearDown(self) -> None:
        self.tempdir.cleanup()

    def make_release(self, name: str, age_hours: int, body: bytes = b"release") -> Path:
        release = self.releases / name
        release.mkdir()
        (release / "release.bin").write_bytes(body)
        mtime = NOW - age_hours * 60 * 60
        os.utime(release / "release.bin", (mtime, mtime))
        os.utime(release, (mtime, mtime))
        return release

    def run_gc(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                str(SCRIPT),
                "--releases-root",
                str(self.releases),
                "--now",
                str(NOW),
                *args,
            ],
            check=False,
            capture_output=True,
            text=True,
        )

    def test_dry_run_protects_release_and_never_leaves_managed_root(self) -> None:
        expired = self.make_release("20260101T000000Z", 100)
        recent = self.make_release("20260102T000000Z", 1)
        protected = self.make_release("20260103T000000Z", 100)
        unmanaged_file = self.releases / "keep-me.txt"
        unmanaged_file.write_text("not a release directory", encoding="utf-8")

        evidence = self.base / "ops" / "evidence" / "proof.txt"
        state = self.base / "state" / "runtime.json"
        secret = self.base / "secrets" / "token.secret"
        for marker in (evidence, state, secret):
            marker.parent.mkdir(parents=True, exist_ok=True)
            marker.write_text("keep", encoding="utf-8")

        outside = self.base / "outside-release"
        outside.mkdir()
        symlink = self.releases / "linked-release"
        symlink.symlink_to(outside, target_is_directory=True)

        result = self.run_gc(
            "--protect-release-id",
            protected.name,
            "--max-age-hours",
            "72",
            "--keep-per-family",
            "10",
            "--dry-run",
            "--verbose",
        )

        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"action=would-remove release={expired.name}", result.stdout)
        self.assertIn("selected=1", result.stdout)
        self.assertIn("removed=0", result.stdout)
        for path in (expired, recent, protected, unmanaged_file, evidence, state, secret, symlink, outside):
            self.assertTrue(path.exists(), path)

    def test_actual_cleanup_enforces_age_and_per_family_limit(self) -> None:
        timestamped = []
        for index in range(12):
            timestamped.append(self.make_release(f"20260101T{index:02d}0000Z", index + 1))
        protected = timestamped[-1]

        fresh_other_family = self.make_release("ticket-debug-20260102T000000Z", 2)
        expired_other_family = self.make_release("ticket-debug-20260101T000000Z", 100)
        expired_unstructured = self.make_release("manual-debug-bundle", 100)

        evidence = self.base / "ops" / "evidence" / "proof.txt"
        evidence.parent.mkdir(parents=True)
        evidence.write_text("keep", encoding="utf-8")

        result = self.run_gc(
            "--protect-release-id",
            protected.name,
            "--max-age-hours",
            "72",
            "--keep-per-family",
            "10",
            "--verbose",
        )

        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("selected=3", result.stdout)
        self.assertIn("removed=3", result.stdout)
        self.assertFalse(timestamped[-2].exists())
        self.assertTrue(protected.exists())
        for release in timestamped[:10]:
            self.assertTrue(release.exists(), release)
        self.assertTrue(fresh_other_family.exists())
        self.assertFalse(expired_other_family.exists())
        self.assertFalse(expired_unstructured.exists())
        self.assertTrue(evidence.exists())

    def test_symlink_release_root_is_refused(self) -> None:
        alias = self.base / "release-alias"
        alias.symlink_to(self.releases, target_is_directory=True)
        result = subprocess.run(
            [str(SCRIPT), "--releases-root", str(alias), "--dry-run"],
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("refusing non-directory or symlink release root", result.stderr)

    def test_cutoff_ties_family_names_and_link_bytes(self) -> None:
        boundary = self.make_release("manual-at-cutoff", 72)
        future = self.make_release("manual-in-future", -1)
        older = self.make_release("ticket-debug-20260101T1234", 72)
        newer = self.make_release("ticket-debug-2026-01-02", 72)
        outside = self.base / "outside"
        outside.mkdir()
        marker = outside / "keep"
        marker.write_bytes(b"keep")
        link = older / "outside-link"
        link.symlink_to(outside, target_is_directory=True)
        dangling = older / "dangling"
        dangling.symlink_to("missing")
        os.utime(older, (NOW - 72 * 3600, NOW - 72 * 3600))
        size = 7 + link.lstat().st_size + dangling.lstat().st_size

        result = self.run_gc("--keep-per-family=1", "--verbose")

        self.assertEqual(result.returncode, 0, result.stderr)
        # Equal mtimes use descending release names, including across date formats.
        self.assertFalse(newer.exists())
        self.assertTrue(older.exists())
        self.assertTrue(boundary.exists())
        self.assertTrue(future.exists())
        self.assertIn("reasons=over-family-limit", result.stdout)
        self.assertNotIn("reasons=expired", result.stdout)
        result = self.run_gc("--max-age-hours=71", "--verbose")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"age_hours=72 bytes={size} reasons=expired", result.stdout)
        self.assertEqual(marker.read_bytes(), b"keep")
        self.assertTrue(future.exists())

    def test_bad_options_cannot_delete_and_missing_root_is_noop(self) -> None:
        release = self.make_release("expired", 100)
        for arguments in (
            ("--protect-release-id", "../expired"),
            ("--protect-release-id", "expired/"),
            ("--max-age-hours", "-1"),
            ("--keep-per-family", "invalid"),
            ("--keep-per-family", "1__0"),
            ("--max-age-hours", "--dry-run"),
            ("--unknown-option",),
        ):
            with self.subTest(arguments=arguments):
                result = self.run_gc(*arguments)
                self.assertNotEqual(result.returncode, 0)
                self.assertTrue(release.exists())
        result = self.run_gc("--releases-root", str(self.base / "missing"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("scanned=0 protected=0 selected=0 selected_bytes=0 removed=0 reclaimed_bytes=0 result=missing-root", result.stdout)

    @unittest.skipIf(os.geteuid() == 0, "root can bypass the filesystem permission failure")
    def test_permission_failure_can_resume(self) -> None:
        release = self.make_release("expired", 100)
        release.chmod(0o500)
        try:
            result = self.run_gc("--verbose")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("failed to remove", result.stderr)
            self.assertEqual((release / "release.bin").read_bytes(), b"release")
        finally:
            release.chmod(0o700)
        result = self.run_gc()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(release.exists())
        self.assertIn("removed=1 reclaimed_bytes=7", result.stdout)

    def test_interrupted_cleanup_resumes_with_protected_release_intact(self) -> None:
        protected = self.make_release("protected", 100)
        for index in range(30):
            release = self.make_release(f"expired-{index:02d}", 100)
            for child in range(300):
                (release / str(child)).write_bytes(b"partial cleanup")
            os.utime(release, (NOW - 100 * 3600, NOW - 100 * 3600))
        arguments = [str(SCRIPT), "--releases-root", str(self.releases), "--now", str(NOW), "--protect-release-id", protected.name, "--keep-per-family", "0", "--verbose"]
        process = subprocess.Popen(arguments, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            output = b""
            # Two deletion announcements prove at least one release finished and
            # cleanup has entered the next release before it is interrupted.
            while output.count(b"action=remove") < 2:
                self.assertTrue(select.select([process.stdout], [], [], 30)[0], "cleanup did not start")
                chunk = os.read(process.stdout.fileno(), 4096)
                self.assertTrue(chunk, output)
                output += chunk
            process.terminate()
            process.communicate(timeout=10)
        finally:
            if process.poll() is None:
                process.kill()
                process.communicate()
        self.assertLess(len(list(self.releases.iterdir())), 31)
        self.assertGreater(len(list(self.releases.iterdir())), 1)
        # Keep=0 deliberately reselects partially removed directories even when
        # deleting children refreshed their mtime, as in the original policy.
        result = self.run_gc("--protect-release-id", protected.name, "--keep-per-family", "0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(list(self.releases.iterdir()), [protected])
        self.assertEqual((protected / "release.bin").read_bytes(), b"release")


if __name__ == "__main__":
    unittest.main()
