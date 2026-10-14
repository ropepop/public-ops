#!/usr/bin/env python3
"""Real old/new CLI parity, private identity redaction and atomic file lifecycle."""
import argparse
import json
import os
from pathlib import Path
import random
import stat
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
from legacy_source import materialize_legacy
BASELINE = "e8c59de8"
NOW = "2026-09-29T11:21:23.123456789+03:00"


def baseline():
    legacy = materialize_legacy(ROOT / "rust/target/live-oracle-source", BASELINE)
    directory = legacy / "rust/target/livebaseline"
    directory.mkdir(parents=True, exist_ok=True)
    for name in ("vehicles.go", "snapshot.go"):
        path = f"workloads/satiksme-bot/internal/live/{name}"
        (directory/name).write_bytes(subprocess.check_output(["git", "show", f"{BASELINE}:{path}"], cwd=ROOT))
    source = legacy / "rust/target/liveprobe/main.go"
    source.parent.mkdir(parents=True, exist_ok=True)
    source.write_text('''package main
import("encoding/json";"fmt";"os";"time";live "satiksmebot/rust/target/livebaseline";"satiksmebot/internal/model")
func main(){var q struct{Operation string;Raw string;Catalog *model.Catalog;Now time.Time;Vehicles []model.LiveVehicle;Sightings []model.PublicVehicleSighting;Incidents []model.IncidentSummary;Directory string;MaxFiles int;Index int};if e:=json.NewDecoder(os.Stdin).Decode(&q);e!=nil{panic(e)};var out any;var err error;switch q.Operation{case "parse":out=live.ParseVehicles(q.Raw,q.Catalog,q.Now);case "public":if q.Sightings!=nil||q.Incidents!=nil{live.ApplyVehicleSightingCounts(q.Vehicles,q.Sightings);live.ApplyVehicleIncidents(q.Vehicles,q.Incidents)};v:=make([]model.LiveVehicle,0,len(q.Vehicles));for i,item:=range q.Vehicles{v=append(v,live.PublicLiveVehicle(item,i+q.Index))};out=v;case "publish":out,err=live.NewSnapshotPublisher(q.Directory,q.MaxFiles).Publish(q.Now,q.Vehicles);default:err=fmt.Errorf("unknown operation")};if err==nil{err=json.NewEncoder(os.Stdout).Encode(out)};if err!=nil{fmt.Fprintln(os.Stderr,err);os.Exit(1)}}
''')
    executable = ROOT / "rust/target/live-go-baseline"
    subprocess.run(["go", "build", "-o", str(executable), str(source)], cwd=legacy, check=True)
    return executable


def call(binary, payload, ok=True):
    process = subprocess.run([str(binary)], input=json.dumps(payload, ensure_ascii=False, allow_nan=False).encode(), capture_output=True, timeout=10)
    assert (process.returncode == 0) == ok, (str(binary), payload, process.returncode, process.stderr.decode())
    if not ok:
        assert process.stderr and not process.stdout
        return None
    return json.loads(process.stdout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--compare", type=Path)
    args = parser.parse_args()
    native, old = args.binary.resolve(), args.compare.resolve() if args.compare else baseline()
    count = 0

    def compare(value, ok=True):
        nonlocal count
        a, b = call(old, value, ok), call(native, value, ok)
        assert a == b, (value, a, b)
        count += 1
        return a

    catalog = {"stops":[{"id":"00432","liveId":"432a","name":"Slāvu iela"},{"id":"432","name":"Wrong later alias"}]}
    line = "2,15,24121150,56948109,,270,L,67133,a>b,432,22,\n"
    vehicle = compare({"operation":"parse","now":NOW,"catalog":catalog,"raw":line})[0]
    assert vehicle["stopName"] == "Slāvu iela" and vehicle["arrivalSeconds"] == 40905
    for raw in ("", "broken", "\r\n"+line+line, line.replace("67133",""), line.replace("67133"," ").replace(",L,",",, ").replace("15,","10,"), line.replace("24121150","1e999"), line.replace(",22,",",-86399,"), line.replace(",22,",",9223372036854775808,")):
        compare({"operation":"parse","now":NOW,"raw":raw,"catalog":catalog})
    for bad in ("NaN","Inf","-Inf"):
        compare({"operation":"parse","now":NOW,"raw":line.replace("24121150",bad)},False)
    for number in ("+NaN", "-NaN", "1_000", "1__2", "1_.0", "1e-999", "-0", "0x1.8p24", "0x_1.8p+24", "0x1.80000000000008p24", "0x1.8", "0x1p2_4", "0x1p_24", "0x1p9999"):
        compare({"operation":"parse","now":NOW,"raw":line.replace("24121150",number)})
    rng = random.Random(94023)
    for _ in range(250):
        rows=[]
        for index in range(rng.randrange(1,20)):
            rows.append(','.join([str(rng.randrange(9)),rng.choice(["1","10","22"," 5 "]),str(rng.randrange(-180_000_000,180_000_000)),str(rng.randrange(-90_000_000,90_000_000)),"",str(rng.randrange(-999,1000)),rng.choice(["L","I","","l"]),str(rng.randrange(10)),rng.choice(["a-b","a>b",""," µ "]),rng.choice(["432","00432","432a","","0"]),str(rng.randrange(-200_000,200_000)),""]))
        compare({"operation":"parse","now":NOW,"raw":"\n".join(rows),"catalog":catalog})
    public = compare({"operation":"public","vehicles":[vehicle]})[0]
    moved = dict(vehicle,latitude=vehicle["latitude"]+.001,stopId="next",arrivalSeconds=1)
    assert compare({"operation":"public","vehicles":[moved],"index":9})[0]["id"] == public["id"]
    assert "67133" not in public["id"] and "vehicleCode" not in public and "liveRowId" not in public
    for identity in ({"id":""},{"id":"","liveRowId":""},{"id":"","liveRowId":"","vehicleCode":""}):
        compare({"operation":"public","vehicles":[dict(vehicle,**identity)],"index":7})
    incident = {"id":"incident","scope":"vehicle","subjectId":"private-subject","subjectName":"Bus","lastReportName":"check","lastReportAt":NOW,"lastReporter":"private-synthetic","commentCount":0,"votes":{"ongoing":1,"cleared":0},"active":True,"resolved":False,"vehicle":{"scopeKey":"private-scope","liveRowId":"private-row","stopId":"0432","mode":"bus","routeLabel":"15","direction":"a-b","departureSeconds":40905}}
    shown=compare({"operation":"public","vehicles":[vehicle,moved],"sightings":[incident["vehicle"]],"incidents":[incident]})
    assert shown[0]["sightingCount"]==1 and "subjectId" not in shown[0]["incidents"][0]
    assert "scopeKey" not in shown[0]["incidents"][0]["vehicle"] and "liveRowId" not in shown[0]["incidents"][0]["vehicle"]
    with tempfile.TemporaryDirectory(prefix="satiksme-live-e2e-") as temporary:
        roots=[Path(temporary)/"old",Path(temporary)/"rust"]
        for root in roots:root.mkdir();(root/"unrelated.txt").write_text("retained")
        for step in range(4):
            values=[]
            for binary,root in zip((old,native),roots):
                value=call(binary,{"operation":"publish","now":f"2026-09-29T11:21:{step+20:02d}.123456789Z","vehicles":[dict(vehicle,latitude=56.9+step*.00001)],"directory":str(root),"maxFiles":2})
                values.append(value)
                active=json.loads((root/"active.json").read_text());body=json.loads((root/Path(value["Path"]).name).read_text())
                assert active["hash"]==value["Hash"] and body["version"]==value["Version"]
                assert stat.S_IMODE((root/"active.json").stat().st_mode)==0o644
                assert len(list(root.glob("*.json.js")))==min(step+1,2) and (root/"unrelated.txt").read_text()=="retained"
                assert "67133" not in json.dumps(body)
            assert values[0]==values[1], values
            count+=1
        # New process reads the previous pointer and preserves its original publication time.
        for binary,root in zip((old,native),roots):
            original=(root/"active.json").read_bytes()
            value=call(binary,{"operation":"publish","now":"2026-09-29T15:00:00Z","vehicles":[dict(vehicle,latitude=56.9+3*.00001)],"directory":str(root),"maxFiles":2})
            assert not value["Changed"] and (root/"active.json").read_bytes()==original
            # A failed later commit cannot truncate the active pointer.
            (root/"active.json.tmp").mkdir()
            call(binary,{"operation":"publish","now":NOW,"vehicles":[moved],"directory":str(root),"maxFiles":2},False)
            assert (root/"active.json").read_bytes()==original
            (root/"active.json.tmp").rmdir()
            # Restart can complete publication after the obstruction disappears.
            assert call(binary,{"operation":"publish","now":NOW,"vehicles":[moved],"directory":str(root),"maxFiles":2})["Changed"]
            (root/"active.json").write_text("{interrupted")
            call(binary,{"operation":"publish","now":NOW,"vehicles":[vehicle],"directory":str(root),"maxFiles":2},False)
            assert (root/"active.json").read_text()=="{interrupted"
            count+=4
        # Killing a process blocked on a caller's incomplete input has no publication effects.
        empty=Path(temporary)/"interrupted";empty.mkdir()
        process=subprocess.Popen([native],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        process.stdin.write(json.dumps({"operation":"publish","directory":str(empty)}).encode()[:-1]);process.stdin.flush();time.sleep(.03)
        process.terminate();process.communicate(timeout=2);assert not list(empty.iterdir());count+=1
    print(f"PASS {count} live process parity/lifecycle checks; disposable snapshots and processes removed")


if __name__ == "__main__":main()
