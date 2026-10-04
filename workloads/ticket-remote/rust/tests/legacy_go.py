"""Frozen accepted Go module, used only by disposable migration comparisons."""
import io
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
REVISION = "645ca9031b4a89ad3848591127fbae060bac72d5"


def materialize(directory):
    directory = Path(directory).resolve()
    directory.mkdir(parents=True, exist_ok=True)
    archive = subprocess.check_output([
        "git", "-C", str(ROOT.parents[1]), "archive", REVISION,
        "workloads/ticket-remote/go.mod", "workloads/ticket-remote/go.sum",
        "workloads/ticket-remote/cmd", "workloads/ticket-remote/internal",
        "workloads/ticket-remote/scripts/ldflags.sh",
    ])
    with tarfile.open(fileobj=io.BytesIO(archive)) as source:
        source.extractall(directory, filter="data")
    return directory / "workloads/ticket-remote"


def build_helper(output, amd64=False):
    with tempfile.TemporaryDirectory(prefix="ticket-frozen-auth-") as directory:
        module = materialize(directory)
        helper = module / "rust/tests/go-auth-compat"
        helper.mkdir(parents=True)
        shutil.copy2(ROOT / "rust/tests/go-auth-compat/main.go", helper / "main.go")
        env = {**os.environ, "GOARCH": "amd64", "CGO_ENABLED": "0"} if amd64 else None
        # The archive is identified by REVISION, never by an enclosing checkout.
        subprocess.run(["go", "build", "-buildvcs=false", "-o", str(Path(output).resolve()),
                        "./rust/tests/go-auth-compat"], cwd=module, env=env, check=True)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--helper":
        build_helper(sys.argv[2])
    elif len(sys.argv) == 2 and sys.argv[1] == "--test":
        with tempfile.TemporaryDirectory(prefix="ticket-frozen-go-") as directory:
            subprocess.run(["go", "test", "./..."], cwd=materialize(directory), check=True)
    elif len(sys.argv) == 2:
        print(materialize(sys.argv[1]))
    else:
        raise SystemExit("usage: legacy_go.py <owned-directory> | --helper <output> | --test")
