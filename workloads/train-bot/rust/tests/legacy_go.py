"""Materialize the accepted Go release only for disposable comparison tests."""
import io
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

REVISION = "95a32f5d46060c5e6020879ea708d283197369b9"
OPERATOR_REVISION = "cb71307f943eaac3250cb4099dd2ebd5a09c6f74"


def materialize(directory, revision=REVISION):
    directory = Path(directory).resolve()
    directory.mkdir(parents=True, exist_ok=True)
    repo = Path(__file__).resolve().parents[4]
    archive = subprocess.check_output([
        "git", "-C", str(repo), "archive", revision,
        "workloads/train-bot", "workloads/shared-go",
    ])
    with tarfile.open(fileobj=io.BytesIO(archive)) as source:
        source.extractall(directory, filter="data")
    return directory / "workloads/train-bot"


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] == "--test":
        with tempfile.TemporaryDirectory(prefix="train-frozen-go-") as directory:
            module = materialize(directory, OPERATOR_REVISION)
            # The frozen Go importer tests exercise the canonical native
            # process at their original relative artifact path.
            artifact = module / "rust/target/release/train-scrape"
            artifact.parent.mkdir(parents=True)
            shutil.copy2(Path(__file__).resolve().parents[1] / "target/release/train-scrape", artifact)
            subprocess.run(["go", "test", "-p=1", "./..."], cwd=module,
                           env=os.environ | {"GOMAXPROCS": "1"}, check=True)
    elif len(sys.argv) == 2:
        print(materialize(sys.argv[1]))
    else:
        raise SystemExit("usage: legacy_go.py <owned-directory> | --test")
