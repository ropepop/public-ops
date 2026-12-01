#!/usr/bin/env python3
"""Verify public vehicle identifiers and publication against the native CLI."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

NOW = "2026-09-29T11:21:23.123456789+03:00"


def call(binary, operation, **fields):
    return subprocess.run([binary], input=json.dumps(dict(operation=operation, **fields)),
                          capture_output=True, text=True, timeout=10)


def response(result):
    result.check_returncode()
    return json.loads(result.stdout)


def main(binary):
    line = "2,15,24121150,56948109,,270,L,67133,a>b,432,22,\n"
    catalog = {"stops": [{"id": "00432", "liveId": "432a", "name": "Slāvu iela"}]}
    vehicle, = response(call(binary, "parse", raw=line, catalog=catalog, now=NOW))
    assert vehicle["stopName"] == "Slāvu iela" and vehicle["arrivalSeconds"] == 40905
    shifted = dict(vehicle, latitude=vehicle["latitude"] + 0.001)
    original, moved = response(call(binary, "public", vehicles=[vehicle, shifted]))
    assert original["id"] == moved["id"] and "67133" not in original["id"]
    assert "vehicleCode" not in original and "liveRowId" not in original

    with tempfile.TemporaryDirectory(prefix="satiksme-live-") as name:
        root = Path(name)
        active = root / "active.json"
        sentinel = root / "unrelated"
        sentinel.write_text("keep")
        for step in range(3):
            now = f"2026-09-29T11:21:{20 + step:02d}Z"
            current = dict(vehicle, latitude=vehicle["latitude"] + step * 0.001)
            result = response(call(binary, "publish", now=now, vehicles=[current], directory=name, maxFiles=2))
            assert json.loads(active.read_text())["hash"] == result["Hash"]
            assert len(list(root.glob("*.json.js"))) == min(2, step + 1)
        active.write_text("{interrupted")
        assert call(binary, "publish", now=NOW, vehicles=[vehicle], directory=name, maxFiles=2).returncode != 0
        assert active.read_text() == "{interrupted" and sentinel.read_text() == "keep"
    print("PASS: public vehicle identity, snapshot retention and rejection of incomplete state")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
