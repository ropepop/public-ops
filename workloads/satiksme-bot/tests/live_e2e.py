#!/usr/bin/env python3
"""Current live feed decoding, private identity redaction and atomic file lifecycle."""
import argparse
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
NOW = "2026-09-29T11:21:23.123456789+03:00"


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
    args = parser.parse_args()
    native = args.binary.resolve()
    count = 0

    def compare(value, ok=True):
        nonlocal count
        a = call(native, value, ok)
        count += 1
        return a

    catalog = {"stops":[{"id":"00432","liveId":"432a","name":"Slāvu iela"},{"id":"432","name":"Wrong later alias"}]}
    line = "2,15,24121150,56948109,,270,L,67133,a>b,432,22,\n"
    vehicle = compare({"operation":"parse","now":NOW,"catalog":catalog,"raw":line})[0]
    assert vehicle["stopName"] == "Slāvu iela" and vehicle["arrivalSeconds"] == 40905
    for raw,expected_count,expected_id,arrival in (("",0,None,None),("broken",0,None,None),("\r\n"+line+line,1,"bus:15:67133",40905),(line.replace("67133",""),1,"bus:15:L",40905),(line.replace("67133"," ").replace(",L,",",, ").replace("15,","10,"),1,"bus:10:10",40905),(line.replace("24121150","1e999"),0,None,None),(line.replace(",22,",",-86399,"),1,"bus:15:67133",40884),(line.replace(",22,",",9223372036854775808,"),1,"bus:15:67133",None)):
        values=compare({"operation":"parse","now":NOW,"raw":raw,"catalog":catalog})
        assert len(values)==expected_count,(raw,values)
        if values:assert values[0]['id']==expected_id and values[0].get('arrivalSeconds')==arrival,(raw,values)
    for bad in ("NaN","Inf","-Inf"):
        compare({"operation":"parse","now":NOW,"raw":line.replace("24121150",bad)},False)
    for number,longitude in (("+NaN",None),("-NaN",None),("1_000",.001),("1__2",None),("1_.0",None),("1e-999",0),("-0",0),("0x1.8p24",25.165824),("0x_1.8p+24",25.165824),("0x1.80000000000008p24",25.165824),("0x1.8",None),("0x1p2_4",16.777216),("0x1p_24",None),("0x1p9999",None)):
        values=compare({"operation":"parse","now":NOW,"raw":line.replace("24121150",number)})
        assert values==[] if longitude is None else len(values)==1 and values[0]['longitude']==longitude,(number,values)
    public = compare({"operation":"public","vehicles":[vehicle]})[0]
    moved = dict(vehicle,latitude=vehicle["latitude"]+.001,stopId="next",arrivalSeconds=1)
    assert compare({"operation":"public","vehicles":[moved],"index":9})[0]["id"] == public["id"]
    assert "67133" not in public["id"] and "vehicleCode" not in public and "liveRowId" not in public
    for identity,expected_id in (({"id":""},"vehicle:pub-ef77e45a"),({"id":"","liveRowId":""},"vehicle:pub-cd237c8d"),({"id":"","liveRowId":"","vehicleCode":""},"vehicle:pub-af76450f")):
        value=compare({"operation":"public","vehicles":[dict(vehicle,**identity)],"index":7})[0]
        assert value["id"]==expected_id and "vehicleCode" not in value and "liveRowId" not in value,value
    incident = {"id":"incident","scope":"vehicle","subjectId":"private-subject","subjectName":"Bus","lastReportName":"check","lastReportAt":NOW,"lastReporter":"private-synthetic","commentCount":0,"votes":{"ongoing":1,"cleared":0},"active":True,"resolved":False,"vehicle":{"scopeKey":"private-scope","liveRowId":"private-row","stopId":"0432","mode":"bus","routeLabel":"15","direction":"a-b","departureSeconds":40905}}
    shown=compare({"operation":"public","vehicles":[vehicle,moved],"sightings":[incident["vehicle"]],"incidents":[incident]})
    assert shown[0]["sightingCount"]==1 and "subjectId" not in shown[0]["incidents"][0]
    assert "scopeKey" not in shown[0]["incidents"][0]["vehicle"] and "liveRowId" not in shown[0]["incidents"][0]["vehicle"]
    with tempfile.TemporaryDirectory(prefix="satiksme-live-e2e-") as temporary:
        roots=[Path(temporary)/"current"]
        for root in roots:root.mkdir();(root/"unrelated.txt").write_text("retained")
        for step in range(4):
            values=[]
            for binary,root in zip((native,),roots):
                value=call(binary,{"operation":"publish","now":f"2026-09-29T11:21:{step+20:02d}.123456789Z","vehicles":[dict(vehicle,latitude=56.9+step*.00001)],"directory":str(root),"maxFiles":2})
                values.append(value)
                active=json.loads((root/"active.json").read_text());body=json.loads((root/Path(value["Path"]).name).read_text())
                assert active["hash"]==value["Hash"] and body["version"]==value["Version"]
                assert stat.S_IMODE((root/"active.json").stat().st_mode)==0o644
                assert len(list(root.glob("*.json.js")))==min(step+1,2) and (root/"unrelated.txt").read_text()=="retained"
                assert "67133" not in json.dumps(body)
            count+=1
        # New process reads the previous pointer and preserves its original publication time.
        for binary,root in zip((native,),roots):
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
    print(f"PASS {count} live process contract/lifecycle checks; disposable snapshots and processes removed")


if __name__ == "__main__":main()
