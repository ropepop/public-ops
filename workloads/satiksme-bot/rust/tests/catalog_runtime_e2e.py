#!/usr/bin/env python3
"""Compare the real Go/native catalog owner across HTTP, files and process restart."""
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
from datetime import datetime
import hashlib,json,os,re,subprocess,sys,tempfile,threading,time
from catalog_e2e import STOPS,ROUTES,route,archive
ROOT=Path(__file__).resolve().parents[2]
from legacy_source import materialize_legacy
BASELINE='9251f53f'

def main():
    native=Path(sys.argv[1]).resolve()
    legacy=materialize_legacy(ROOT/'rust/target/catalog-oracle-source',BASELINE)
    baseline=legacy/'rust/target/catalogbaseline';probe=legacy/'rust/target/catalogprobe';probe.mkdir(parents=True,exist_ok=True)
    prefix='workloads/satiksme-bot/internal/'
    paths=subprocess.check_output(['git','ls-tree','-r','--name-only',BASELINE,'--',*[prefix+p for p in ('config','model','runtime','catalog')]],cwd=ROOT.parents[1]).decode().splitlines()
    for name in paths:
        if not name.endswith('.go') or name.endswith('_test.go'):continue
        target=baseline/name.removeprefix(prefix);target.parent.mkdir(parents=True,exist_ok=True)
        target.write_bytes(subprocess.check_output(['git','show',f'{BASELINE}:{name}'],cwd=ROOT).replace(b'satiksmebot/internal/',b'satiksmebot/rust/target/catalogbaseline/'))
    (probe/'main.go').write_bytes((ROOT/'rust/tests/support/catalog_probe.go.txt').read_bytes().replace(b'satiksmebot/internal/',b'satiksmebot/rust/target/catalogbaseline/'))
    old=ROOT/'rust/target/catalog-go-runtime-baseline'
    subprocess.run(['go','build','-o',old,str(probe/'main.go')],cwd=legacy,check=True)
    source={'/stops':(STOPS+'s1;0007;;5690000;2410000;;Snow < & 🚌\n').encode(),'/routes':(ROUTES+route('1','bus','Route "One"','s1')).encode(),'/gtfs':archive({'stops.txt':'stop_id,stop_name,stop_lat,stop_lon\ns1,Station,56.9,24.1\n'})}
    captured=[];failure='';partial='';delay=''
    class Handler(BaseHTTPRequestHandler):
        def log_message(self,*args):pass
        def do_GET(self):
            captured.append(self.path)
            if self.path==delay:time.sleep(.2)
            raw=source[self.path];status=503 if self.path==failure else 200
            self.send_response(status);self.send_header('Content-Length',str(len(raw)));self.end_headers()
            try:self.wfile.write(raw[:5] if self.path==partial else raw)
            except (BrokenPipeError,ConnectionResetError):pass
            self.close_connection=True
    server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    count=0
    try:
      with tempfile.TemporaryDirectory(prefix='satiksme-catalog-runtime-') as temporary:
        root=Path(temporary)
        for scenario in ('fresh','restart','force','fallback','bad-fallback','no-fallback','partial','cancel','gtfs-failure','output-directory','no-gtfs','empty-collections'):
            observations=[]
            for kind,executable in [('old',old),('native',native)]:
                directory=root/scenario/kind;directory.mkdir(parents=True)
                mirror=directory/'source';mirror.mkdir();output=directory/'catalog.json'
                prior={'generatedAt':'2026-07-22T00:00:00Z','stops':[{'id':'old','name':'Retained','latitude':1.0,'longitude':2.0,'modes':None,'routeLabels':None}],'routes':[]}
                old_bytes=json.dumps(prior).encode()
                failure='';partial='';delay='';query={}
                if scenario in ('fallback','bad-fallback','partial','cancel','gtfs-failure'):
                    output.write_bytes(b'broken' if scenario=='bad-fallback' else old_bytes)
                if scenario in ('fallback','bad-fallback','no-fallback'):failure='/stops'
                if scenario=='partial':partial='/stops';(mirror/'stops.txt').write_bytes(b'previous source');os.utime(mirror/'stops.txt',(0,0))
                if scenario=='cancel':delay='/stops';query['cancelMs']=30
                if scenario=='gtfs-failure':failure='/gtfs'
                if scenario=='output-directory':output.mkdir()
                if scenario in ('restart','force'):
                    for path,body in source.items():(mirror/({'/stops':'stops.txt','/routes':'routes.txt','/gtfs':'gtfs.zip'}[path])).write_bytes(body)
                    query['force']=scenario=='force'
                env={'BOT_TOKEN':'123:test','SATIKSME_WEB_ENABLED':'false','HTTP_TIMEOUT_SEC':'1','SATIKSME_CATALOG_MIRROR_DIR':str(mirror),'SATIKSME_CATALOG_OUTPUT_PATH':str(output),'SATIKSME_SOURCE_STOPS_URL':f'http://127.0.0.1:{server.server_port}/stops','SATIKSME_SOURCE_ROUTES_URL':f'http://127.0.0.1:{server.server_port}/routes','SATIKSME_SOURCE_GTFS_URL':f'http://127.0.0.1:{server.server_port}/gtfs','SATIKSME_CATALOG_EXECUTABLE':str(ROOT/'rust/target/release/satiksme-catalog')}
                if scenario=='no-gtfs':env['SATIKSME_SOURCE_GTFS_URL']=''
                original=source.copy()
                if scenario=='empty-collections':source.update({'/stops':STOPS.encode(),'/routes':ROUTES.encode(),'/gtfs':b''})
                captured.clear();started=time.monotonic()
                result=subprocess.run([executable],input=json.dumps(query).encode(),env=env,capture_output=True,check=True,timeout=5)
                elapsed=time.monotonic()-started;source.clear();source.update(original)
                value=json.loads(result.stdout);calls=list(captured)
                if scenario=='cancel':assert elapsed<.18;time.sleep(.22)
                if value['catalog'] is not None:
                    assert value['etag']=='"'+hashlib.sha256(value['bytes'].encode()).hexdigest()+'"'
                    assert json.loads(value['bytes'])==value['catalog']
                if scenario in ('fallback','partial','cancel','gtfs-failure'):
                    assert output.read_bytes()==old_bytes,'failed refresh must retain the prior output'
                    assert value['status']['loadedFromFallback'] and value['catalog']['stops'][0]['id']=='old'
                elif scenario in ('bad-fallback','no-fallback','output-directory'):assert value['error'] and value['catalog'] is None
                else:
                    published=output.read_bytes();assert output.stat().st_mode&0o777==0o644
                    assert json.loads(published)==value['catalog']
                    # Exact indentation and Go escaping are independent stored-file contracts.
                    assert published.startswith(b'{\n  "generatedAt": ') and published.endswith(b'\n}\n')
                    assert b'    {\n      "id":' in published or scenario=='empty-collections'
                    assert not list(directory.glob('.catalog-*'))
                if scenario=='partial':assert (mirror/'stops.txt').read_bytes()==b'previous source'
                if scenario=='restart':assert not calls,'fresh source mirrors must survive process restart'
                if scenario=='force':assert calls==['/stops','/routes','/gtfs']
                if scenario=='no-gtfs':assert calls==['/stops','/routes']
                def norm(item):
                    if isinstance(item,dict):
                        normalized={}
                        for k,v in item.items():
                            if k in ('bytes','etag'):continue
                            if k in ('generatedAt','lastRefreshAttempt','lastRefreshSuccess') and v and v not in (prior['generatedAt'],'0001-01-01T00:00:00Z'):
                                assert abs(datetime.fromisoformat(v.replace('Z','+00:00')).timestamp()-time.time())<30,(k,v)
                                normalized[k]='<current-time>'
                            else:normalized[k]='<io failure>' if k in ('error','lastRefreshError') and v and scenario in ('partial','cancel','output-directory') else norm(v)
                        return normalized
                    if isinstance(item,list):return [norm(v) for v in item]
                    if isinstance(item,str):
                        if scenario in ('partial','cancel','output-directory') and item and ('error' in item.lower() or 'http' in item or 'catalog-' in item or 'canceled' in item):return '<io failure>'
                        return item.replace(str(directory),'<root>')
                    return item
                observations.append((norm(value),calls))
            assert observations[0]==observations[1],(scenario,observations)
            count+=1
            print('PASS',scenario)
        print(f'{count} Go/native catalog HTTP/filesystem/restart journeys passed')
    finally:server.shutdown();server.server_close();thread.join()
if __name__=='__main__':main()
