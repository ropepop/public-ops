#!/usr/bin/env python3
"""Build and launch the existing native source-footprint owner."""
import os
from pathlib import Path
import subprocess
import sys

script = Path(__file__).resolve()
crate = script.parents[1] / "example.invalid" / "rust"
build = subprocess.run([
    "cargo", "build", "--quiet", "--locked", "--release", "--manifest-path",
    str(crate / "Cargo.toml"), "--target-dir", str(crate / "target"),
    "--bin", "arbuzas-deployment-validate", "-j", "1",
])
if build.returncode:
    raise SystemExit(build.returncode)
os.environ["SOURCE_FOOTPRINT_SCRIPT_DIR"] = str(script.parent)
os.execv(crate / "target/release/arbuzas-deployment-validate", [
    "arbuzas-deployment-validate", "source-footprint", *sys.argv[1:],
])
