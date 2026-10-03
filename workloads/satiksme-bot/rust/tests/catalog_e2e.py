#!/usr/bin/env python3
"""Exercise the importer process with disposable source files and optional Go parity."""
import argparse
import io
import json
from pathlib import Path
import subprocess
import tempfile
import time
import warnings
import zipfile


STOPS = "ID;SiriID;Direction;Lat;Lng;Stops;Name\n"
ROUTES = "Route;Authority;City;Mode;Operator;Validity;Dates;Tag;Type;Commercial;Name;Days;Street;Stops;Platforms\n"


def route(label, mode, name, stops, fallback=False):
    row = [""] * 15
    row[0], row[3], row[10], row[13 if fallback else 14] = label, mode, name, stops
    return ";".join(row) + "\n"


def archive(files, compression=zipfile.ZIP_DEFLATED, streamed=False):
    class Stream(io.BytesIO):
        def seek(self, *_):
            raise io.UnsupportedOperation("streaming ZIP uses data descriptors")
    output = Stream() if streamed else io.BytesIO()
    with warnings.catch_warnings(), zipfile.ZipFile(output, "w", compression) as zipped:
        warnings.simplefilter("ignore", UserWarning)  # Intentional duplicate archive members.
        for name, content in files.items() if isinstance(files, dict) else files:
            zipped.writestr(name, content)
    return output.getvalue()


def normalize(data):
    assert data.pop("generatedAt"), "missing generation timestamp"
    # Go sorted by mode/label only, leaving same-label directions unordered.
    data["routes"].sort(key=lambda row: (row["mode"], row["label"], row["name"]))
    return data


def run(binary, paths, success):
    started = time.monotonic()
    result = subprocess.run([binary, *map(str, paths)], capture_output=True, timeout=15)
    assert (result.returncode == 0) == success, (binary, result.returncode, result.stderr.decode())
    if not success:
        assert result.stderr and not result.stdout, result
        return None, time.monotonic() - started
    return normalize(json.loads(result.stdout)), time.monotonic() - started


def cases():
    source = STOPS + "s1;live1;;5690000;2410000; other ,near;123\ns2;live2;;0;0;;Named\nnear;live3;;56.90001;24.10001;;Nearby\nunknown;;;;;;\n"
    routes = ROUTES + route("10", "bus", "Bus", "s1") + route("", "", "", "s2", True) + route("1", "tram", "Tram East", "s2")
    files = {
        "stops.txt": "stop_id,stop_name,stop_lat,stop_lon\ns1,Central,56.9,24.1\ns2,Wrong name,57,25\nonly,GTFS only,58,26\n",
        "routes.txt": "route_id,route_short_name,route_long_name,route_type\nr1,1,Tram East,0\nr2,,Wire,800\nr3,7,,3\n",
        "trips.txt": "trip_id,route_id\nt1,r1\nt2,r2\nt3,r3\nmissing,absent\n",
        "stop_times.txt": "trip_id,stop_id\nt1,s1\nt1,s1\nt2,s2\nt3,only\nmissing,s1\n",
    }
    expected = {
        "stops": [
            dict(id="s1",liveId="live1",name="Central",latitude=56.9,longitude=24.1,modes=["bus","tram"],routeLabels=["1","10"],nearbyStopIds=["other","near"]),
            dict(id="only",liveId="",name="GTFS only",latitude=58,longitude=26,modes=["bus"],routeLabels=["7"]),
            dict(id="s2",liveId="live2",name="Named",latitude=57,longitude=25,modes=["bus","tram","trol"],routeLabels=["1","10","Wire"]),
            dict(id="near",liveId="live3",name="Nearby",latitude=56.90001,longitude=24.10001,modes=["tram"],routeLabels=["1"]),
            dict(id="unknown",liveId="",name="Stop unknown",latitude=0,longitude=0,modes=None,routeLabels=None),
        ],
        "routes": [
            dict(label="10",mode="bus",name="Bus",stopIds=["s1"]),
            dict(label="7",mode="bus",name="7",stopIds=["only"]),
            dict(label="1",mode="tram",name="Tram East",stopIds=["s2"]),
            dict(label="Wire",mode="trol",name="Wire",stopIds=["s2"]),
        ],
    }
    yield "merge-live-ids-fallback-nearest-route-identity", source, routes, archive(files), True, expected
    yield "missing-optional-gtfs", STOPS + "s;;1;56;24;;Name\n", ROUTES, None, True, None
    yield "empty-catalog", STOPS, ROUTES, b"", True, {"stops":[],"routes":[]}
    yield "partial-gtfs-no-mappings", source, routes, archive({"stops.txt":files["stops.txt"]}), True, None
    yield "nested-zip-entries-ignored", source, routes, archive({"nested/stops.txt":"broken"}), True, None
    yield "bom-crlf", source.replace("\n","\r\n"), "\ufeff"+routes.replace("\n","\r\n"), archive({k:"\ufeff"+v.replace("\n","\r\n") for k,v in files.items()}), True, expected
    yield "quoted-stop-semicolon", STOPS+'s;live;;56;24;;"A; B"\n', ROUTES, b"", True, None
    yield "lazy-stop-bare-quote", STOPS+'s;live;;56;24;;A"B\n', ROUTES, b"", True, None
    yield "lazy-stop-unclosed-quote", STOPS+'s;live;;56;24;;"A\nB', ROUTES, b"", True, None
    yield "lazy-stop-embedded-quote", STOPS+'s;live;;56;24;;"A"x\n', ROUTES, b"", True, None
    yield "lazy-stop-embedded-multiline", STOPS+'s;live;;56;24;;"A"x\ns2;live;;56;24;;Name\n', ROUTES, b"", True, None
    yield "duplicate-zip-first-entry", STOPS, ROUTES, archive([
        ("stops.txt", "stop_id,stop_name,stop_lat,stop_lon\ns,First,56,24\n"),
        ("stops.txt", "stop_id,stop_name,stop_lat,stop_lon\ns,Second,57,25\n"),
    ]), True, None
    yield "stored-zip", source, routes, archive(files, zipfile.ZIP_STORED), True, expected
    streamed = archive(files, streamed=True)
    yield "streamed-zip-descriptors", source, routes, streamed, True, expected
    damaged = bytearray(streamed)
    damaged[damaged.index(b"PK\x07\x08")+4] ^= 1
    yield "bad-zip-descriptor", source, routes, damaged, False, None
    damaged = bytearray(archive(files))
    crc = damaged.index(b"PK\x01\x02")+16
    damaged[crc] ^= 1
    yield "bad-zip-checksum", source, routes, damaged, False, None
    damaged[crc:crc+4] = bytes(4)
    yield "unset-zip-checksum", source, routes, damaged, True, expected
    yield "truncated-zip", source, routes, archive(files)[:-20], False, None
    yield "gtfs-bare-quote", source, routes, archive({"stops.txt":'stop_id,stop_name\ns,ba"d\n'}), False, None
    yield "gtfs-unclosed-quote", source, routes, archive({"stops.txt":'stop_id,stop_name\ns,"bad\n'}), False, None
    yield "gtfs-trailing-quote-content", source, routes, archive({"stops.txt":'stop_id,stop_name\ns,"bad"x\n'}), False, None
    yield "gtfs-doublequote-multiline", source, routes, archive({"stops.txt":'stop_id,stop_name\ns,"A ""B""\r\nC"\n'}), True, None
    yield "gtfs-final-cr", STOPS, ROUTES, archive({"stops.txt":'stop_id,stop_name\ns,"Name"\r'}), True, None
    yield "route-line-too-large", source, ROUTES + "x"*65536, b"", False, None
    yield "coordinate-overflow-falls-back", STOPS+'s;live;;1e999;24;;Name\n', ROUTES, b"", True, None
    yield "nan-coordinate-rejected", STOPS+'s;live;;NaN;24;;Name\n', ROUTES, b"", False, None
    yield "gtfs-overflow-rejected", STOPS, ROUTES, archive({"stops.txt":"stop_id,stop_lat\ns,1e999\n"}), False, None
    yield "invalid-utf8-replaced", (STOPS+'s;live;;56;24;;Bad').encode()+b'\xff\n', ROUTES, b"", True, None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary")
    parser.add_argument("--compare")
    parser.add_argument("--production-sources", type=Path)
    args = parser.parse_args()
    binaries = [str(Path(args.binary).resolve())]
    if args.compare:
        binaries.append(str(Path(args.compare).resolve()))
    with tempfile.TemporaryDirectory(prefix="satiksme-catalog-e2e-") as tmp:
        paths = [Path(tmp)/name for name in ("stops.txt","routes.txt","gtfs.zip")]
        for name, stops, routes, zipped, success, expected in cases():
            for path, content in zip(paths, (stops,routes,zipped)):
                if content is None:
                    path.unlink(missing_ok=True)
                else:
                    path.write_bytes(content.encode() if isinstance(content,str) else content)
            outputs = [run(binary,paths,success)[0] for binary in binaries]
            if expected is not None:
                assert outputs[0] == expected, (name, outputs[0], expected)
            expected_names = {"quoted-stop-semicolon":"A; B", "lazy-stop-bare-quote":'A"B',
                              "lazy-stop-unclosed-quote":"A\nB", "gtfs-doublequote-multiline":'A "B"\nC',
                              "lazy-stop-embedded-quote":'A"x',
                              "lazy-stop-embedded-multiline":'A"x\ns2;live;;56;24;;Name',
                              "duplicate-zip-first-entry":"First",
                              "invalid-utf8-replaced":"Bad\ufffd"}
            if name in expected_names:
                assert next(stop for stop in outputs[0]["stops"] if stop["id"] == "s")["name"] == expected_names[name]
            if name == "coordinate-overflow-falls-back":
                assert outputs[0]["stops"][0]["latitude"] == 0
            assert all(output == outputs[0] for output in outputs), (name, outputs)
            print("PASS", name, flush=True)
    if args.production_sources:
        paths = [args.production_sources/f"satiksme-source-{name}" for name in ("stops.txt","routes.txt","gtfs.zip")]
        outputs = [run(binary,paths,True) for binary in binaries]
        assert all(output[0] == outputs[0][0] for output in outputs), "production source parity"
        print(json.dumps({"production_stops":len(outputs[0][0]["stops"]),"production_routes":len(outputs[0][0]["routes"]),"seconds":[round(o[1],3) for o in outputs]}))


if __name__ == "__main__":
    main()
