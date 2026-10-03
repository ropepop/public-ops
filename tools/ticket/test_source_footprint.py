#!/usr/bin/env python3
"""Actual frozen/native CLI contract; every Git tree is owned and disposable."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CRATE = ROOT / 'tools/example.invalid/rust'
ORACLE_COMMIT = 'a6dbd7b34c4db0e48dd6dab88f8834398977f199'


class SourceFootprintTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.owned = tempfile.TemporaryDirectory(prefix='ticket-footprint-cli-')
        cls.base = Path(cls.owned.name)
        cls.oracle = cls.base / 'oracle/source_footprint.py'
        cls.oracle.parent.mkdir()
        cls.oracle.write_bytes(subprocess.check_output([
            'git', '-C', str(ROOT), 'show',
            f'{ORACLE_COMMIT}:tools/ticket/source_footprint.py',
        ]))
        cls.native = Path(os.environ.get('SOURCE_FOOTPRINT_NATIVE_BIN',
                                       CRATE / 'target/release/arbuzas-deployment-validate'))
        if 'SOURCE_FOOTPRINT_NATIVE_BIN' not in os.environ:
            subprocess.run(['cargo', 'build', '--quiet', '--locked', '--release',
                            '--manifest-path', str(CRATE / 'Cargo.toml'), '--target-dir',
                            str(CRATE / 'target'), '--bin', 'arbuzas-deployment-validate', '-j1'],
                           check=True)
        cls.env = {**os.environ, 'SOURCE_FOOTPRINT_SCRIPT_DIR': str(HERE)}
        cls.comparisons = 0
        cls.repos = {}
        cls.specs = {}
        for name in ('ops', 'pixel'):
            repo = cls.base / name
            repo.mkdir()
            subprocess.run(['git', '-C', str(repo), 'init', '-q'], check=True)
            subprocess.run(['git', '-C', str(repo), 'config', 'user.email', 'fixture@invalid'], check=True)
            subprocess.run(['git', '-C', str(repo), 'config', 'user.name', 'Owned Fixture'], check=True)
            contents = {'src/a.rs': b'a\r\nb\rc\n\n', 'src/empty.rs': b'',
                        'src/raw.rs': b'\x00\xff\x0b\x0c\x1c\n', 'src/protected.rs': b'protected\n',
                        'src/deleted.rs': b'deleted\n', 'src/TestTicket.kt': b'test\n',
                        'src/generated/index.rs': b'generated\n', 'docs/design.md': b'doc\n',
                        'src/skip.rs': b'excluded\n', 'src/specific.sh': b'first\n'}
            for path, content in contents.items():
                target = repo / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(content)
            (repo / '.gitignore').write_text('src/ignored.rs\n')
            (repo / 'src/link.rs').symlink_to('a.rs')
            subprocess.run(['git', '-C', str(repo), 'add', '.'], check=True)
            subprocess.run(['git', '-C', str(repo), 'commit', '-qm', 'frozen baseline'], check=True)
            commit = subprocess.check_output(['git', '-C', str(repo), 'rev-parse', 'HEAD'], text=True).strip()
            # Git stores a link's target bytes; the worktree owner follows the link.
            selected = ['src/a.rs', 'src/empty.rs', 'src/raw.rs', 'src/protected.rs',
                        'src/deleted.rs', 'src/specific.sh']
            blobs = [contents[path] for path in selected] + [b'a.rs']
            cls.specs[name] = {
                'baseline_commit': commit,
                'expected_baseline': {'files': len(blobs),
                                      'lines': sum(len(blob.splitlines()) for blob in blobs),
                                      'bytes': sum(len(blob) for blob in blobs)},
                'rules': [{'label': 'first', 'files': ['src/specific.sh']},
                          {'label': 'runtime', 'prefix': 'src/', 'extensions': ['.rs', '.sh']},
                          {'label': 'case-insensitive', 'name_contains': 'ticket', 'extensions': ['.kt']}],
                'exclude_files': ['src/skip.rs'], 'exclude_prefixes': ['src/generated/'],
                'exclude_suffixes': ['.test.rs'], 'exclude_path_parts': ['tests'],
                'protected_files': ['src/protected.rs'],
            }
            # The case-insensitive rule is live; exclude its representative test explicitly.
            cls.specs[name]['exclude_files'].append('src/TestTicket.kt')
            (repo / 'src/deleted.rs').unlink()
            (repo / 'src/untracked.rs').write_bytes(b'new\r\n')
            (repo / 'src/ignored.rs').write_bytes(b'ignored\n')
            (repo / 'src/jauns-ā.rs').write_bytes(b'unicode\n')
            (repo / 'src/MyTiCkEt.kt').write_bytes(b'case matching\n')
            (repo / 'src/has\rname.rs').write_bytes(b'carriage-return path\n')
            (repo / 'src/has\nname.rs').write_bytes(b'linefeed path\n')
            (repo / 'src/untracked.test.rs').write_bytes(b'test\n')
            (repo / 'src/tests').mkdir()
            (repo / 'src/tests/hidden.rs').write_bytes(b'test\n')
            (repo / 'src/dangling.rs').symlink_to('missing.rs')
            cls.repos[name] = repo
        total = sum(s['expected_baseline']['lines'] for s in cls.specs.values())
        cls.manifest = {'schema_version': 1, 'repositories': cls.specs,
                        'contract': {'baseline_lines': total,
                                     'maximum_lines': {'ops': 9999, 'pixel': 9999, 'combined': 9999},
                                     'minimum_line_reduction': -9999,
                                     'minimum_repo_line_reduction_percent': -9999.0,
                                     'minimum_combined_byte_reduction_percent': -9999.0}}
        cls.manifest_path = cls.base / 'manifest.json'
        cls.manifest_path.write_text(json.dumps(cls.manifest))
        cls.fixture_args = ['--manifest', str(cls.manifest_path), '--ops-repo', str(cls.repos['ops']),
                            '--pixel-repo', str(cls.repos['pixel'])]

    @classmethod
    def tearDownClass(cls):
        print(f'Source footprint actual frozen/native CLI comparisons: {cls.comparisons}')
        cls.owned.cleanup()

    def compare(self, args, expected_exit=None):
        old = subprocess.run([sys.executable, str(self.oracle), *args], capture_output=True, env=self.env)
        new = subprocess.run([str(self.native), 'source-footprint', *args], capture_output=True, env=self.env)
        # Historical tree selection is now explicit from a subtree; the error
        # reports that actual Git flag while preserving the public failure.
        comparable_error = new.stderr.replace(b'ls-tree -r --full-tree ', b'ls-tree -r ')
        self.assertEqual((old.returncode, old.stdout, old.stderr),
                         (new.returncode, new.stdout, comparable_error), f'CLI mismatch for {args}')
        type(self).comparisons += 1
        if expected_exit is not None:
            self.assertEqual(expected_exit, new.returncode)
        return new

    def test_cli_usage_and_errors(self):
        for args, status in [(['--help'], 0), (['-h'], 0), (['--h'], 0),
                             (['--unknown', '--help'], 0), (['-hanything'], 0),
                             (['-h=wrong'], 2), (['--manifest', '-inf'], 2),
                             (['--manifest', '-1e3', '--help'], 0), (['--manifest'], 2),
                             (['--ops-repo', '--json'], 2), (['--pixel-repo'], 2),
                             (['--unknown'], 2), (['plain'], 2), (['--'], 2),
                             (['--', '--json'], 2), (['--json=yes'], 2),
                             (['--check='], 2), (['--help=wrong'], 2),
                             (['--list-files=1'], 2), (['--json', '--what'], 2)]:
            with self.subTest(args=args):
                self.compare(args, status)

    def test_real_tree_selection_lines_protection_and_outputs(self):
        for flags in ([], ['--check'], ['--json'], ['--json', '--list-files', '--check'],
                      ['--list-files'], ['--j', '--l', '--c'], ['--ops-repo', 'wrong', *self.fixture_args]):
            self.compare([*self.fixture_args, *flags], 0)
        payload = json.loads(self.compare([*self.fixture_args, '--json', '--list-files']).stdout)
        paths = payload['repositories']['ops']['current_files']
        self.assertEqual('first', paths['src/specific.sh'])
        self.assertEqual('runtime', paths['src/jauns-ā.rs'])
        self.assertEqual('case-insensitive', paths['src/MyTiCkEt.kt'])
        self.assertIn('src/has\nname.rs', paths)
        self.assertNotIn('src/has\rname.rs', paths)
        self.assertIn('src/untracked.rs', paths)
        self.assertNotIn('src/deleted.rs', paths)
        self.assertNotIn('src/ignored.rs', paths)
        self.assertNotIn('src/dangling.rs', paths)
        self.assertNotIn('src/generated/index.rs', paths)
        self.assertEqual(1, payload['protected_files']['pixel']['unchanged'])
        protected = self.repos['pixel'] / 'src/protected.rs'
        original = protected.read_bytes()
        try:
            protected.write_bytes(b'changed\r\n')
            self.compare([*self.fixture_args, '--json', '--check'], 1)
            protected.unlink()
            self.compare([*self.fixture_args, '--check'], 1)
        finally:
            protected.write_bytes(original)

    def test_manifest_git_errors_and_thresholds(self):
        absent = self.base / 'absent.json'
        self.compare(['--manifest', str(absent)], 2)
        self.compare(['--manifest', str(self.base)], 2)
        for raw in ('', '{', '{"schema_version": 1,}', '{"schema_version" 1}',
                    '{"schema_version": 1} trailing', '"unicode ā" trailing',
                    '{\n "schema_version": 1\n "more": 2\n}', '{"schema_version": 2}'):
            invalid = self.base / 'invalid.json'
            invalid.write_text(raw)
            self.compare(['--manifest', str(invalid)], 2)
        for name, change in [('baseline-drift', lambda m: m['repositories']['ops']['expected_baseline'].update(lines=999)),
                             ('bad-commit', lambda m: m['repositories']['ops'].update(baseline_commit='not-a-commit')),
                             ('failing-caps', lambda m: m['contract']['maximum_lines'].update(ops=0, pixel=0, combined=0)),
                             ('zero-baseline', lambda m: m['repositories']['ops'].update(rules=[], expected_baseline={'files': 0, 'lines': 0, 'bytes': 0}))]:
            manifest = copy.deepcopy(self.manifest)
            change(manifest)
            path = self.base / f'{name}.json'
            path.write_text(json.dumps(manifest))
            status = 2 if name in ('baseline-drift', 'bad-commit') else 1
            self.compare([*self.fixture_args, '--manifest', str(path), '--json', '--check'], status)
        self.compare([*self.fixture_args, '--ops-repo', str(self.base / 'missing')], 2)
        nongit = self.base / 'nongit'
        nongit.mkdir()
        (nongit / '.git').mkdir()
        self.compare([*self.fixture_args, '--pixel-repo', str(nongit)], 2)

    def test_relocated_subtree_preserves_inventory_protection_and_growth(self):
        repo = self.base / 'relocated'
        repo.mkdir()
        def git(*args):
            return subprocess.check_output(['git', '-C', str(repo), *args], text=True).strip()
        git('init', '-q')
        git('config', 'user.email', 'fixture@invalid')
        git('config', 'user.name', 'Owned Fixture')
        historical = 'orchestrator/android-orchestrator/app/Ticket.kt'
        original = repo / historical
        original.parent.mkdir(parents=True)
        original.write_text('protected original\n')
        (repo / 'server.rs').write_text('server\n')
        git('add', '.')
        git('commit', '-qm', 'historical files')
        baseline = git('rev-parse', 'HEAD')
        current = repo / 'pixel/android/app/Ticket.kt'
        current.parent.mkdir(parents=True)
        original.rename(current)
        # This broad source rule would double-count Pixel without its exclusion.
        rules = [{'label': 'source', 'extensions': ['.kt', '.rs']}]
        manifest = copy.deepcopy(self.manifest)
        for name, path, lines, size in [('ops', 'server.rs', 2, 26),
                                        ('pixel', historical, 1, 19)]:
            spec = manifest['repositories'][name]
            spec.update(baseline_commit=baseline,
                        expected_baseline={'files': 2 if name == 'ops' else 1,
                                           'lines': lines, 'bytes': size},
                        rules=rules if name == 'ops' else [{'label': 'source', 'files': [path]}],
                        exclude_files=[], exclude_prefixes=[], exclude_suffixes=[],
                        exclude_path_parts=[], protected_files=[historical] if name == 'pixel' else [])
        manifest['contract'].update(baseline_lines=3,
            maximum_lines={'ops': 2, 'pixel': 1, 'combined': 3})
        path = repo / 'manifest.json'
        path.write_text(json.dumps(manifest))
        args = [str(self.native), 'source-footprint', '--manifest', str(path),
                '--ops-repo', str(repo), '--pixel-repo', str(repo / 'pixel'),
                '--json', '--list-files', '--check']
        result = subprocess.run(args, capture_output=True, env=self.env)
        self.assertEqual(0, result.returncode, result.stderr)
        data = json.loads(result.stdout)
        self.assertEqual({'server.rs': 'source'}, data['repositories']['ops']['current_files'])
        self.assertEqual({historical: 'source'}, data['repositories']['pixel']['current_files'])
        self.assertEqual(1, data['protected_files']['pixel']['unchanged'])
        current.write_text('protected original\npositive growth\n')
        result = subprocess.run(args, capture_output=True, env=self.env)
        self.assertEqual(1, result.returncode, result.stderr)
        data = json.loads(result.stdout)
        self.assertEqual(2, data['repositories']['pixel']['current']['lines'])
        self.assertEqual([historical], data['protected_files']['pixel']['changed'])

    def test_immutable_current_contract_and_public_launcher(self):
        manifest = json.loads((HERE / 'source_manifest.json').read_text())
        contract = manifest['contract']
        self.assertEqual(contract['baseline_lines'], sum(s['expected_baseline']['lines']
                                                       for s in manifest['repositories'].values()))
        self.assertEqual(contract['minimum_line_reduction'],
                         contract['baseline_lines'] - contract['maximum_lines']['combined'])
        args = ['--manifest', str(HERE / 'source_manifest.json'), '--ops-repo', str(ROOT),
                '--pixel-repo', str(ROOT / 'pixel')]
        explicit = subprocess.run([str(self.native), 'source-footprint', *args, '--json', '--list-files', '--check'], capture_output=True, env=self.env)
        self.assertEqual(1, explicit.returncode, explicit.stderr)
        payload = json.loads(explicit.stdout)
        for name in ('ops', 'pixel'):
            self.assertEqual(manifest['repositories'][name]['expected_baseline'],
                             payload['repositories'][name]['baseline'])
        self.assertFalse(payload['passed'])
        defaults = subprocess.run([str(self.native.resolve()), 'source-footprint', '--json', '--check'],
                                  capture_output=True, env=self.env, cwd=self.base)
        explicit = subprocess.run([str(self.native), 'source-footprint', *args, '--json', '--check'], capture_output=True, env=self.env)
        self.assertEqual((explicit.returncode, explicit.stdout, explicit.stderr),
                         (defaults.returncode, defaults.stdout, defaults.stderr))
        # The unchanged public entrypoint really builds and execs the native owner.
        public = subprocess.run([sys.executable, str(HERE / 'source_footprint.py'), '--json', '--check'],
                                capture_output=True, env=self.env, cwd=self.base)
        self.assertEqual((explicit.returncode, explicit.stdout, explicit.stderr),
                         (public.returncode, public.stdout, public.stderr))


if __name__ == '__main__':
    unittest.main()
