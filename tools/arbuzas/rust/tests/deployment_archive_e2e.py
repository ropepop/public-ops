#!/usr/bin/env python3
"""Exercise release packaging with the host's real BSD or GNU tar."""
import argparse
import os
from pathlib import Path
import re
import stat
import subprocess
import tempfile
import unicodedata


parser = argparse.ArgumentParser()
parser.add_argument('--deploy', type=Path)
args = parser.parse_args()
repo = Path(__file__).resolve().parents[4]
source = (args.deploy or repo / 'tools/example.invalid/deploy.sh').read_text()


def function(name):
    match = re.search(r'^' + name + r'\(\) \{\n.*?^\}', source, re.M | re.S)
    return match.group() if match else ''


with tempfile.TemporaryDirectory(prefix='deployment-archive-') as raw:
    root = Path(raw)
    tree = root / 'source/workloads/fixture'
    tree.mkdir(parents=True)
    payload = tree / "Rīga 'quoted.bin"
    payload.write_bytes(b'complete\x00\xff source\n')
    payload.chmod(0o755)
    (tree / 'link').symlink_to(payload.name)
    (tree / 'ordinary.txt').write_text('source stays intact\n')
    bot = tree / 'bot'
    bot.write_bytes(b'root bot sentinel\n')
    kept = tree / 'internal/bot/kept.go'
    kept.parent.mkdir(parents=True)
    kept.write_bytes(b'package kept\n')
    for name in ['node_modules', 'target', 'build', 'state', 'output', 'ops/evidence', 'spacetime-sidecar/dist']:
        excluded = tree / name
        excluded.mkdir(parents=True)
        (excluded / 'excluded').write_text('not release source\n')
    for name in ['.env', 'private.secret', 'activity.db']:
        (tree / name).write_text('fixture excluded material\n')
    release = root / 'release'
    release.mkdir()
    script = 'set -euo pipefail\n' + function('archive_tar') + '\n' + function('copy_tree_into_release')
    script += '\nREPO_ROOT=$1; ARBUZAS_RELEASE_DIR=$2; copy_tree_into_release workloads/fixture\n'
    result = subprocess.run(['bash', '-c', script, 'archive', str(root / 'source'), str(release)],
                            capture_output=True, text=True, timeout=20)
    assert result.returncode == 0, result.stderr
    copied = release / 'workloads/fixture'
    names = {unicodedata.normalize('NFC', p.name) for p in copied.iterdir()}
    assert names == {payload.name, 'link', 'ordinary.txt', 'ops', 'internal', 'spacetime-sidecar'}, names
    assert not (copied / 'bot').exists()
    assert (copied / 'internal/bot/kept.go').read_bytes() == b'package kept\n'
    assert bot.read_bytes() == b'root bot sentinel\n'
    assert not list((copied / 'ops').iterdir())
    assert not list((copied / 'spacetime-sidecar').iterdir())
    assert (copied / payload.name).read_bytes() == payload.read_bytes()
    assert stat.S_IMODE((copied / payload.name).stat().st_mode) == 0o755
    assert unicodedata.normalize('NFC', os.readlink(copied / 'link')) == payload.name
    assert (tree / 'private.secret').exists(), 'Packaging removed original private input'
    predecessor = 'd55acc394facf7456afef71197426b61e47eadee'
    if subprocess.run(['git', '-C', str(repo), 'cat-file', '-e', predecessor + '^{commit}'],
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode != 0:
        subprocess.check_call(['git', '-C', str(repo), 'fetch', '--no-tags', 'origin', predecessor])
    old = subprocess.check_output(['git', '-C', str(repo), 'show', predecessor + ':tools/example.invalid/deploy.sh'], text=True)

    def owned(name):
        match = re.search(r'^' + name + r'\(\) \{\n.*?^\}', old, re.M | re.S)
        assert match, name
        return match.group()

    old_release = root / 'old-release'
    old_release.mkdir()
    old_script = 'set -euo pipefail\n' + owned('archive_tar') + '\n' + owned('copy_tree_into_release')
    old_script += '\nREPO_ROOT=$1; ARBUZAS_RELEASE_DIR=$2; copy_tree_into_release workloads/fixture\n'
    old_result = subprocess.run(['bash', '-c', old_script, 'archive', str(root / 'source'), str(old_release)],
                                capture_output=True, text=True, timeout=20)
    assert old_result.returncode == 0, old_result.stderr
    assert (old_release / 'workloads/fixture/bot').read_bytes() == bot.read_bytes(), 'historical owner unexpectedly excluded the root bot sentinel'
    assert (old_release / 'workloads/fixture/internal/bot/kept.go').read_bytes() == b'package kept\n'
print('Release archive bytes, executable mode, links and exclusions passed with real tar.')
