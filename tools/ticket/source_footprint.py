#!/usr/bin/env python3
"""Build and launch the existing native source-footprint owner."""
import os
from pathlib import Path
import subprocess
import sys

script = Path(__file__).resolve()
package = script.parents[1] / "example.invalid" / "go"
build = subprocess.run(["make", "--silent", "--no-print-directory", "-C", str(package), "build-validator"],
                       stdout=sys.stderr)
if build.returncode:
    raise SystemExit(build.returncode)
os.environ["SOURCE_FOOTPRINT_SCRIPT_DIR"] = str(script.parent)
os.execv(package / "bin/arbuzas-deployment-validate-native", [
    "arbuzas-deployment-validate", "source-footprint", *sys.argv[1:],
])
