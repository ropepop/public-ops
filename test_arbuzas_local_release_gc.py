#!/usr/bin/env python3
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class LocalReleaseGCTest(unittest.TestCase):
    def test_retention_and_refused_symlink(self):
        script = Path(__file__).resolve().parent / 'tools/example.invalid/local_release_gc.sh'
        now = 1_800_000_000
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            releases = base / 'releases'
            releases.mkdir()
            for name, age in [('recent', 1), ('over-count', 2), ('expired', 100), ('rollback', 101)]:
                release = releases / name
                release.mkdir()
                (release / 'data').write_text(name)
                modified = now - age * 3600
                os.utime(release, (modified, modified))

            link = base / 'link'
            link.symlink_to(releases, target_is_directory=True)
            denied = subprocess.run([script, '--releases-root', link, '--dry-run'], capture_output=True, text=True)
            self.assertNotEqual(denied.returncode, 0)
            self.assertIn('symlink release root', denied.stderr)
            command = [script, '--releases-root', releases, '--now', str(now), '--max-age-hours', '72',
                       '--protect-release-id', 'rollback', '--keep-per-family']
            subprocess.run([*command, '10'], check=True, capture_output=True)
            self.assertEqual({path.name for path in releases.iterdir()}, {'recent', 'over-count', 'rollback'})
            subprocess.run([*command, '1'], check=True, capture_output=True)
            self.assertEqual({path.name for path in releases.iterdir()}, {'recent', 'rollback'})
            for name in ('recent', 'rollback'):
                self.assertEqual((releases / name / 'data').read_text(), name)


if __name__ == '__main__':
    unittest.main()
