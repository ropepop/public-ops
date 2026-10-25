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
repo = Path(__file__).resolve().parents[3]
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
print('Release archive bytes, executable mode, links and exclusions passed with real tar.')
