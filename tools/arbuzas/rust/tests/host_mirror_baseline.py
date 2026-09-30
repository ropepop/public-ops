"""Retrieve the verified legacy command from Git for migration comparisons only."""
from pathlib import Path
import subprocess
import tempfile

BLOB = "1c265e3f9e8deae5d11d66443c14580a800f1a7b"
ROOT = Path(__file__).resolve().parents[4]


def command():
    directory = tempfile.TemporaryDirectory(prefix="mirror-legacy-proof-")
    path = Path(directory.name) / "host_mirror.py"
    try:
        source = subprocess.check_output(["git", "-C", str(ROOT), "show", BLOB])
        path.write_bytes(source)
    except BaseException:
        directory.cleanup()
        raise
    return directory, ["python3", str(path)]
