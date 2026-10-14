"""Frozen source context for retained migration comparisons and Rust units."""
import io
from pathlib import Path
import shutil
import subprocess
import tarfile

ROOT = Path(__file__).resolve().parents[2]
RUST_BASELINE = "bcb740e06b343c37f1ecc859fe9d24d13f728f79"

def materialize_legacy(directory, commit):
    directory = Path(directory)
    if directory.exists():
        shutil.rmtree(directory)
    directory.mkdir(parents=True)
    paths = ['workloads/satiksme-bot', 'workloads/shared-go']
    if commit == RUST_BASELINE:
        paths += ['workloads/shared-rust', 'workloads/shared-web']
    archive = subprocess.check_output(
        ['git', 'archive', commit, *paths],
        cwd=ROOT.parents[1])
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(directory, filter='data')
    return directory / 'workloads/satiksme-bot'


if __name__ == "__main__":
    source = materialize_legacy(ROOT / "rust/target/unit-oracle-source", RUST_BASELINE)
    subprocess.run(["cargo", "test", "--locked", "--manifest-path", str(source / "rust/Cargo.toml"),
                    "--features", "server", "-p", "satiksme-catalog", "-p", "satiksme-server",
                    "--target-dir", str(ROOT / "rust/target"), "-j", "1"], check=True)
