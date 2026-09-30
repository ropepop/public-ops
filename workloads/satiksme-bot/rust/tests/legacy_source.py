"""Frozen complete Go module context for retained migration comparisons."""
import io
from pathlib import Path
import shutil
import subprocess
import tarfile

ROOT = Path(__file__).resolve().parents[2]

def materialize_legacy(directory, commit):
    directory = Path(directory)
    if directory.exists():
        shutil.rmtree(directory)
    directory.mkdir(parents=True)
    archive = subprocess.check_output(
        ['git', 'archive', commit, 'workloads/satiksme-bot', 'workloads/shared-go'],
        cwd=ROOT.parents[1])
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(directory, filter='data')
    return directory / 'workloads/satiksme-bot'
