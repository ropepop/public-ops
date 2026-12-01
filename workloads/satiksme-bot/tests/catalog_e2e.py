#!/usr/bin/env python3
"""Exercise the catalog importer with local stop, route and GTFS files."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import time
import zipfile

NAMES = ("stops.txt", "routes.txt", "gtfs.zip")


def read(binary, paths):
    result = subprocess.run([binary, *paths], capture_output=True, check=True, timeout=15, text=True)
    data = json.loads(result.stdout)
    assert data["generatedAt"]
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--production-sources", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="satiksme-catalog-") as name:
        stops, routes, gtfs = [Path(name, p) for p in NAMES]
        stops.write_text("ID;SiriID;Direction;Lat;Lng;Stops;Name\ns1;live1;;5690000;2410000;;123\n")
        routes.write_text("Route;Authority;City;Mode;Operator;Validity;Dates;Tag;Type;Commercial;Name;Days;Street;Stops;Platforms\n"
                          "10;;;bus;;;;;;;Downtown;;;;s1\n")
        with zipfile.ZipFile(gtfs, "w") as feed:
            feed.writestr("stops.txt", "stop_id,stop_name,stop_lat,stop_lon\ns1,Central,56.9,24.1\n")
        catalog = read(args.binary, [stops, routes, gtfs])
        stop, = catalog["stops"]
        assert (stop["name"], stop["liveId"], stop["routeLabels"]) == ("Central", "live1", ["10"])
        gtfs.write_bytes(b"incomplete archive")
        failed = subprocess.run([args.binary, stops, routes, gtfs], capture_output=True, timeout=15)
        assert failed.returncode and failed.stderr and not failed.stdout
    if args.production_sources:
        started = time.monotonic()
        data = read(args.binary, [args.production_sources / f"satiksme-source-{p}" for p in NAMES])
        assert data["stops"] and data["routes"]
        print(json.dumps({"production_stops": len(data["stops"]), "production_routes": len(data["routes"]),
                          "seconds": round(time.monotonic() - started, 3)}))
    print("PASS: stop merge, route membership and truncated archive rejection")


if __name__ == "__main__":
    main()
