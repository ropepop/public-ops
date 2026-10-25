#!/usr/bin/env python3
"""Current CLI, HTTP and owned files only."""
import copy
import hashlib
import http.server
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile
import threading
import time
from email.utils import formatdate

ROOT = Path(os.environ['PLATFORM_REPO']) if 'PLATFORM_REPO' in os.environ else Path(__file__).resolve().parents[3]
NATIVE = Path(os.environ.get('PLATFORM_NATIVE', ROOT / 'tools/example.invalid/go/bin/arbuzas-deployment-validate-native'))
SCRIPT, STYLE = 'native-mobile.ABCDEF12.js', 'native-mobile.ABCDEF12.css'
ASSETS = ['app.ABCDEF12.js', 'app.ABCDEF12.css', SCRIPT, STYLE]
VIEWPORT = 'width=device-width, initial-scale=1, viewport-fit=cover'
APP_JS = 'netdataDashboardUi /api/v3/data?contexts=system.cpu /api/v3/data?contexts=cgroup.cpu Containers by memory Core control plane'
APP_CSS = '.summary-grid @media(max-width:720px)'
NATIVE_JS = '#main > [data-testid="collapsible"] [data-testid="sidebar-tabs"] [data-testid="sidebarHeader-icon"] requestAnimationFrame MutationObserver kittyNetdataMobileShim'
NATIVE_CSS = '@media(max-width:700px) [data-testid=dashboard-list] [data-menuid] scroll-snap-type:x mandatory [data-testid=chart][data-chartid]'
DOCUMENT = ('<html><head><!-- arbuzas-native-mobile:start --><meta name="viewport" content="'+VIEWPORT+'">'
            '<link rel="stylesheet" href="/example.invalid/'+STYLE+'" data-kitty-netdata-mobile="stylesheet">'
            '<script defer src="/example.invalid/'+SCRIPT+'" data-kitty-netdata-mobile="script"></script></head></html>')


def main():
    counts = {}
    with tempfile.TemporaryDirectory(prefix='deployment-platform-') as tmp:
        root = Path(tmp)
        endpoints, headers, requests = {}, {}, []
        transport_closed = threading.Event()
        transport_started = threading.Event()
        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                requests.append(self.path)
                value = endpoints.get(self.path, b'absent')
                if callable(value): value = value()
                status = 200
                if isinstance(value, tuple): status,value = value
                self.send_response(status)
                for key, item in headers.get(self.path, {}).items(): self.send_header(key, item)
                self.end_headers()
                if value == b'OWNED_STALLED_TRANSFER':
                    self.wfile.write(b'{'); self.wfile.flush()
                    transport_started.set()
                    self.connection.settimeout(10)
                    try:
                        if self.connection.recv(1) == b'': transport_closed.set()
                    except ConnectionResetError:
                        transport_closed.set()
                    return
                self.wfile.write(json.dumps(value).encode() if isinstance(value, dict) else value)
            def log_message(self, *_): pass
        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True); thread.start()
        url = f'http://127.0.0.1:{server.server_port}'
        def contract(label, mode, args, expected=1, env=None, timeout=15, paths=None):
            before = {str(p): (p.read_bytes(), p.stat().st_mode, p.stat().st_uid, p.stat().st_gid)
                      for p in root.rglob('*') if p.is_file() and not p.is_symlink()}
            requests.clear()
            result=subprocess.run([NATIVE,mode,*map(str,args)],env=os.environ|(env or {}),capture_output=True,timeout=timeout)
            assert result.returncode==expected,(label,result)
            assert bool(result.stderr)==bool(expected),(label,result)
            if expected:assert not result.stdout,(label,result)
            if paths is not None:assert requests==paths,(label,requests,paths)
            after = {str(p): (p.read_bytes(), p.stat().st_mode, p.stat().st_uid, p.stat().st_gid)
                     for p in root.rglob('*') if p.is_file() and not p.is_symlink()}
            assert before==after,(label,'unexpected file mutation')
            counts[mode]=counts.get(mode,0)+1
            print('PASS',mode,label)
        report = {'real_pressure_pct': 25.0, 'provider_like_pct': 75.0, 'reclaimable_cache_pct': 50.0,
                  'available_kb': 3000, 'total_kb': 4000,
                  'formulas': {'real_pressure': '(MemTotal - MemAvailable) / MemTotal',
                               'provider_like': '(MemTotal - MemFree - Buffers) / MemTotal'}}
        def memory_case(label, change=lambda v: None, accepted=False):
            value = copy.deepcopy(report); change(value)
            path = root/'memory.json'; path.write_text(json.dumps(value))
            contract(label,'memory-report',[path],0 if accepted else 1)
        memory_case('actual complete report',accepted=True)
        # Current JSON rejects an overflowing number even in a report field
        # whose value is otherwise only tested for presence.
        overflow=root/'overflow-memory.json'
        overflow.write_text(json.dumps(report).replace('"total_kb": 4000', '"total_kb": 1e999'))
        before=overflow.read_bytes()
        denied=subprocess.run([str(NATIVE),'memory-report',str(overflow)],capture_output=True,timeout=5)
        assert denied.returncode and not denied.stdout and overflow.read_bytes()==before, denied
        print('PASS current JSON number admission rejects 1e999 before report policy',flush=True)
        # Current parser bounds ignored JSON too; quoted delimiters do not nest.
        for opening,closing in (('[',']'),('{"nested":','}')):
            for depth in (127,128,129):
                raw=json.dumps(report)[:-1]+',"ignored":'+opening*(depth-1)+'0'+closing*(depth-1)+',"quoted":'+json.dumps('[{"escaped":"\\\\\\""}]'*128)+'}'
                nested=root/'nested-memory.json'; nested.write_text(raw)
                result=subprocess.run([str(NATIVE),'memory-report',str(nested)],capture_output=True,timeout=5)
                assert result.returncode==(0 if depth==127 else 1) and not result.stdout and nested.read_text()==raw, (depth,result)
        print('PASS current JSON nesting127 admitted;128/129 denied before report policy',flush=True)
        for key in ['real_pressure_pct','provider_like_pct','reclaimable_cache_pct','available_kb','total_kb']:
            memory_case('missing '+key, lambda v, k=key: v.pop(k))
        memory_case('all required fields missing', lambda v: v.clear())
        for key in ['real_pressure_pct','provider_like_pct','reclaimable_cache_pct']:
            for value in [-1, 101, 'nan', 'inf', '-inf']:
                memory_case(f'{key} rejects {value}', lambda v,k=key,n=value: v.update({k:n}))
        memory_case('numeric strings admitted', lambda v: v.update(real_pressure_pct='25.0', provider_like_pct='75'),accepted=True)
        memory_case('provider lower than pressure', lambda v: v.update(provider_like_pct=24))
        memory_case('real formula invalid', lambda v: v['formulas'].update(real_pressure='wrong'))
        memory_case('provider formula invalid', lambda v: v['formulas'].update(provider_like='wrong'))
        memory_case('formulas missing', lambda v: v.pop('formulas'))
        # Literal public dashboard routes and required response columns are the fixture contract.
        queries={
          'cpu':('/api/v3/data?contexts=system.cpu&after=-900&points=60&time_group=avg&group_by=dimension',{'user','system'}),
          'memory':('/api/v3/data?contexts=system.ram&after=-900&points=60&time_group=avg&group_by=dimension',{'free','used','cached','buffers'}),
          'load':('/api/v3/data?contexts=system.load&after=-900&points=60&time_group=avg&group_by=dimension',{'load1'}),
          'network':('/api/v3/data?contexts=system.net&after=-900&points=60&time_group=avg&group_by=dimension',{'received','sent'}),
          'disk I/O':('/api/v3/data?contexts=disk.io&instances=disk.sda&after=-900&points=60&time_group=avg&group_by=dimension',{'reads','writes'}),
          'disk utilization':('/api/v3/data?contexts=disk.util&instances=disk_util.sda&after=-900&points=60&time_group=avg&group_by=dimension',{'utilization'}),
          'disk space':('/api/v3/data?contexts=disk.space&instances=disk_space.%2F&after=-60&points=1&time_group=avg&group_by=dimension',{'avail','used','reserved for root'}),
          'uptime':('/api/v3/data?contexts=system.uptime&after=-60&points=1&time_group=avg&group_by=dimension',{'uptime'}),
          'services':('/api/v3/data?contexts=systemd.service_unit_state&after=-60&points=1&time_group=avg&group_by=instance,dimension',set()),
          'container CPU':('/api/v3/data?contexts=cgroup.cpu&after=-60&points=1&time_group=avg&group_by=instance',set()),
          'container memory':('/api/v3/data?contexts=cgroup.mem_usage&after=-60&points=1&time_group=avg&group_by=instance',set()),
        }
        ordered=['/api/v3/nodes','/api/v1/alarms?active',*[value[0] for value in queries.values()]]
        def reset_api():
            endpoints.clear(); headers.clear()
            endpoints['/api/v3/nodes'] = {'nodes':[{'v':'v2.11.0'}]}
            endpoints['/api/v1/alarms?active'] = {'alarms':{}}
            for name,(path, labels) in queries.items():
                if name == 'services': labels = {f'unit_{n}_service_state@host' for n in ['containerd','docker','netdata','ssh','tailscaled']}
                elif name == 'container CPU': labels = {'owned.cpu@host'}
                elif name == 'container memory': labels = {'owned.mem_usage@host'}
                endpoints[path] = {'result':{'labels':['time',*sorted(labels)],'data':[[time.time(),1]]}}
        def api_case(label, change=lambda: None, accepted=False, stop='/api/v3/nodes'):
            reset_api();change()
            paths=ordered if accepted else ordered[:ordered.index(stop)+1]
            contract(label,'netdata-api',[url],0 if accepted else 1,paths=paths)
        api_case('all13 ordered actual HTTP queries',accepted=True)
        api_case('nodes missing', lambda: endpoints.update({'/api/v3/nodes':{}}))
        api_case('nodes empty', lambda: endpoints.update({'/api/v3/nodes':{'nodes':[]}}))
        api_case('node version empty', lambda: endpoints.update({'/api/v3/nodes':{'nodes':[{'v':''}]}}))
        api_case('alarms shape invalid', lambda: endpoints.update({'/api/v1/alarms?active':{'alarms':[]}}),stop='/api/v1/alarms?active')
        for name,(path, labels) in queries.items():
            api_case(name+' empty rows', lambda p=path: endpoints[p]['result'].update(data=[]),stop=path)
            api_case(name+' stale rows', lambda p=path: endpoints[p]['result'].update(data=[[time.time()-122,1]]),stop=path)
            api_case(name+' missing metric labels', lambda p=path: endpoints[p]['result'].update(labels=['time']),stop=path)
        api_case('future sample remains admitted', lambda: endpoints[next(iter(queries.values()))[0]]['result'].update(data=[[time.time()+1000,1]]),accepted=True)
        api_case('numeric string timestamp admitted', lambda: endpoints[next(iter(queries.values()))[0]]['result'].update(data=[[str(time.time()),1]]),accepted=True)
        api_case('nonfinite string timestamps rejected', lambda: endpoints[next(iter(queries.values()))[0]]['result'].update(data=[['nan',1],['inf',1]]),stop=queries['cpu'][0])
        for label,value,response_headers in [
            ('actual HTTP401',(401,b'SHOULD_NOT_LEAK'),{}),
            ('actual malformed JSON',b'SHOULD_NOT_LEAK',{}),
            ('actual truncated HTTP body',b'{"nodes":[{"v":"v2.11.0"}]}',{'Content-Length':'999'}),
        ]:
            endpoints.clear(); headers.clear(); endpoints['/api/v3/nodes'] = value
            headers['/api/v3/nodes'] = response_headers; requests.clear()
            b = subprocess.run([NATIVE,'netdata-api',url],capture_output=True,timeout=15)
            assert b.returncode==1 and not b.stdout and b.stderr,(label,b)
            assert requests==['/api/v3/nodes']
            assert b'SHOULD_NOT_LEAK' not in b.stderr
            counts['transport-failure-denial'] = counts.get('transport-failure-denial',0)+1
            print('PASS upstream transport failure denial',label)
        status = root/'tailscale-status.json'; status.write_text(json.dumps({'Self':{'DNSName':'example.invalid.'}}))
        adapter = root/'tailscale'; adapter.write_text('#!/bin/sh\ncat "'+str(status)+'"\n'); adapter.chmod(0o755)
        route = {'TCP':{'19999':{'HTTPS':True}}, 'Web':{'example.invalid:19999':{'Handlers':{'/':{'Proxy':'http://127.0.0.1:19999'}}}}}
        def route_case(label, change=lambda v: None, accepted=False):
            value = copy.deepcopy(route); change(value); path = root/'serve.json'; path.write_text(json.dumps(value))
            contract(label,'netdata-route',[path,'19999'],0 if accepted else 1, {'NETDATA_SERVE_JSON':json.dumps(value),'NETDATA_PORT':'19999','PATH':str(root)+':'+os.environ['PATH']})
        route_case('exact private route',accepted=True)
        route_case('other port preserved', lambda v: v['TCP'].update({'443':{'HTTPS':True}}),accepted=True)
        route_case('selected TCP missing', lambda v: v['TCP'].pop('19999'))
        route_case('selected HTTPS false', lambda v: v['TCP']['19999'].update(HTTPS=False))
        route_case('numeric HTTPS equivalence retained', lambda v: v['TCP']['19999'].update(HTTPS=1),accepted=True)
        route_case('wrong proxy', lambda v: v['Web']['example.invalid:19999']['Handlers']['/'].update(Proxy='http://wrong'))
        route_case('funnel denied', lambda v: v.update(AllowFunnel={'example.invalid:19999':True}))
        route_case('other port funnel preserved', lambda v: v.update(AllowFunnel={'example.invalid:443':True}),accepted=True)
        route_case('funnel wrong shape', lambda v: v.update(AllowFunnel=['wrong']))
        status.write_text(json.dumps({'Self':{}}))
        route_case('DNS name missing')
        status.write_text(json.dumps({'Self':{'DNSName':'example.invalid.'}}))
        info = {'host_labels':{'_hostname':'example.invalid','environment':'production','role':'application-host','stack':'example.invalid','access':'tailscale-private'}}
        chart_data = {'charts':{name:{'context':name} for name in ['system.cpu','system.ram','disk_space.root','disk.sda','cgroup_owned-container.cpu',
                      *['systemdunits_kitty-gration-core.unit_'+n+'_service_state' for n in ['containerd','docker','netdata','ssh','tailscaled']]]}}
        def charts_case(label, change=lambda i,c: None, accepted=False):
            endpoints.clear(); headers.clear()
            i,c = copy.deepcopy(info),copy.deepcopy(chart_data); change(i,c)
            endpoints['/info'],endpoints['/charts'] = i,c
            contract(label,'netdata-charts',[url+'/info',url+'/charts','owned-container'],0 if accepted else 1,
                    {'NETDATA_INFO_URL':url+'/info','NETDATA_CHARTS_URL':url+'/charts','NETDATA_EXPECTED_CONTAINERS':'owned-container'})
        charts_case('all actual host/service/container charts',accepted=True)
        charts_case('wrong hostname', lambda i,c: i['host_labels'].update(_hostname='wrong'))
        for key in ['environment','role','stack','access']:
            charts_case('wrong host '+key, lambda i,c,k=key: i['host_labels'].update({k:'wrong'}))
        charts_case('all labels missing in former diagnostic order', lambda i,c: i.update(host_labels={'_hostname':'example.invalid'}))
        charts_case('unexpected Docker chart', lambda i,c: c['charts'].update({'docker.owned':{}}))
        charts_case('Docker context rejected', lambda i,c: c['charts'].update({'owned':{'context':'docker.cpu'}}))
        charts_case('optional sensors present', lambda i,c: c['charts'].update({'sensors.temperature':{}}),accepted=True)
        endpoints['/info'] = info
        endpoints['/charts'] = lambda: {'charts':{}} if requests.count('/charts') == 1 else chart_data
        contract('real missing-first chart retry','netdata-charts',[url+'/info',url+'/charts','owned-container'],0,
                {'NETDATA_INFO_URL':url+'/info','NETDATA_CHARTS_URL':url+'/charts','NETDATA_EXPECTED_CONTAINERS':'owned-container'},timeout=20,paths=['/info','/charts','/charts'])
        if os.environ.get('PLATFORM_LONG_RETRY') == '1':
            endpoints['/charts'] = {'charts':{}}
            contract('real90second exhausted chart retry','netdata-charts',[url+'/info',url+'/charts','owned-container'],0,
                    {'NETDATA_INFO_URL':url+'/info','NETDATA_CHARTS_URL':url+'/charts','NETDATA_EXPECTED_CONTAINERS':'owned-container'},timeout=100)
        if os.path.isdir('/proc/self'):
            for name,command in [('native',[str(NATIVE),'netdata-api',url])]:
                for sig in [signal.SIGTERM,signal.SIGKILL]:
                    endpoints.clear(); endpoints['/api/v3/nodes'] = b'OWNED_STALLED_TRANSFER'
                    requests.clear(); transport_closed.clear(); transport_started.clear()
                    process = subprocess.Popen(command, env=os.environ|{'NETDATA_DASHBOARD_API_ROOT':url}, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                    deadline = time.monotonic()+5
                    while not transport_started.is_set():
                        assert process.poll() is None and time.monotonic()<deadline
                        time.sleep(.005)
                    children = sorted({child for task in Path(f'/proc/{process.pid}/task').iterdir()
                                       for child in (task / 'children').read_text().split()})
                    if name == 'native': assert len(children)==1,children
                    process.send_signal(sig); process.communicate(timeout=5)
                    assert process.returncode == -sig,(name,sig,process.returncode)
                    assert transport_closed.wait(5),(name,sig,'read transport survived parent termination')
                    for child in children:
                        childstat = Path(f'/proc/{child}/stat')
                        deadline = time.monotonic()+5
                        while True:
                            try: state = childstat.read_text().split()[2]
                            except (FileNotFoundError, ProcessLookupError): break
                            if state == 'Z': break
                            assert time.monotonic()<deadline,'live orphan transport'
                            time.sleep(.005)
                        try: os.waitpid(int(child),os.WNOHANG)
                        except ChildProcessError: pass
                    print('PASS actual interruption transport closure',name,sig.name)
        if os.geteuid() == 0:
            run_owned_file_cases(root, endpoints, headers, url, contract)
        else:
            print('ROOT_METADATA_CASES_PENDING: run the same fixture in an owned root namespace')
        server.shutdown(); server.server_close(); thread.join()
        print('DEPLOYMENT_PLATFORM_CONTRACT_OK', json.dumps(counts, sort_keys=True))


def run_owned_file_cases(root, endpoints, headers, url, contract):
    web = root/'web'; dashboard = web/'example.invalid'; dashboard.mkdir(parents=True)
    entries = [web/p for p in ['index.html','v3/agent.html','v3/index.html','v3/local-agent.html']]
    for p in entries: p.parent.mkdir(parents=True, exist_ok=True)
    manifest = {'dashboard':'example.invalid Operations','ui':'arrow','api':'netdata-v3','assets':ASSETS,
                'nativeMobile':{'script':SCRIPT,'stylesheet':STYLE,'viewport':VIEWPORT}}
    verify = root/'package-verify'
    def reset():
        endpoints.clear(); headers.clear()
        for p in dashboard.iterdir():
            if p.is_file() or p.is_symlink(): p.unlink()
            else: p.rmdir()
        (dashboard/'build.json').write_text(json.dumps(manifest))
        (dashboard/'index.html').write_text('example.invalid Operations data-dashboard-build="fixture" ./app.ABCDEF12.js ./app.ABCDEF12.css')
        for name,text in zip(ASSETS,[APP_JS,APP_CSS,NATIVE_JS,NATIVE_CSS]): (dashboard/name).write_text(text)
        for p in [dashboard,*dashboard.iterdir()]: os.chown(p,0,0); p.chmod(0o755 if p.is_dir() else 0o644)
        for p in entries:
            if p.is_symlink() or (p.exists() and not p.is_file()):
                p.rmdir() if p.is_dir() and not p.is_symlink() else p.unlink()
            p.write_text(DOCUMENT); os.chown(p,0,0); p.chmod(0o644)
        verify.write_text(''.join('??5?????? '+str(p)+'\n' for p in entries))
        for path in ['/','/v3/agent.html','/v3/','/v3/local-agent.html']: endpoints[path] = DOCUMENT.encode()
        endpoints['/example.invalid/'] = (dashboard/'index.html').read_bytes()
        for name in ASSETS: endpoints['/example.invalid/'+name] = (dashboard/name).read_bytes()
    def native_case(label, change=lambda: None, accepted=False):
        reset(); change(); contract(label,'netdata-native',[web,verify,url],0 if accepted else 1, {'NETDATA_NATIVE_WEB_ROOT':str(web),'NETDATA_PACKAGE_VERIFY':str(verify),'NETDATA_NATIVE_BASE':url})
    native_case('four actual root-owned entrypoints and served assets',accepted=True)
    native_case('wrong owner', lambda: os.chown(entries[0],1001,1001))
    native_case('wrong group', lambda: os.chown(entries[0],0,1001))
    native_case('wrong mode', lambda: entries[0].chmod(0o600))
    native_case('special mode rejected', lambda: entries[0].chmod(0o4644))
    native_case('missing entrypoint', lambda: entries[-1].unlink())
    native_case('directory entrypoint', lambda: (entries[-1].unlink(), entries[-1].mkdir()))
    native_case('FIFO entrypoint', lambda: (entries[-1].unlink(), os.mkfifo(entries[-1])))
    native_case('symlink entrypoint', lambda: (entries[-1].unlink(), entries[-1].symlink_to(entries[0])))
    native_case('nonresponsive viewport', lambda: entries[0].write_text(DOCUMENT.replace('device-width','1280')))
    native_case('duplicate viewport', lambda: entries[0].write_text(DOCUMENT+'<meta name="viewport" content="width=device-width">'))
    native_case('duplicate managed marker', lambda: entries[0].write_text(DOCUMENT+'<!-- arbuzas-native-mobile:start -->'))
    native_case('current script tag absent', lambda: entries[0].write_text(DOCUMENT.replace(SCRIPT,'old.js')))
    native_case('dpkg missing managed file', lambda: verify.write_text(''))
    native_case('dpkg unexpected modified file', lambda: verify.write_text(verify.read_text()+'??5?????? /owned/unexpected\n'))
    native_case('served script missing', lambda: endpoints.update({'/v3/':b'old document'}))
    native_case('combining mark remains a nonword boundary', lambda: entries[0].write_text(DOCUMENT.replace('name="viewport"','\u0301name="viewport"')),accepted=True)
    native_case('Unicode letter blocks false viewport name', lambda: entries[0].write_text(DOCUMENT.replace('name="viewport"','\u00e9name="viewport"')))
    native_case('case and control whitespace viewport preserved', lambda: entries[0].write_text(DOCUMENT.replace('name="viewport"','NAME\x1c=\x1d"VIEWPORT"')),accepted=True)
    native_case('newline-separated script closing tag denied', lambda: entries[0].write_bytes(DOCUMENT.replace('><','>\r\n<').encode()))
    native_case('CRLF outside the exact script tag admitted', lambda: entries[0].write_bytes(DOCUMENT.replace('<head>','<head>\r\n').encode()),accepted=True)
    def dashboard_case(label, change=lambda: None, accepted=False):
        reset(); change(); contract(label,'netdata-dashboard',[dashboard,url+'/example.invalid/'],0 if accepted else 1, {'NETDATA_DASHBOARD_DIR':str(dashboard),'NETDATA_DASHBOARD_URL':url+'/example.invalid/'})
    dashboard_case('current four hashed assets and actual HTTP',accepted=True)
    def manifest_change(change):
        value = copy.deepcopy(manifest); change(value); (dashboard/'build.json').write_text(json.dumps(value))
    dashboard_case('wrong dashboard name', lambda: manifest_change(lambda v: v.update(dashboard='wrong')))
    dashboard_case('wrong UI contract', lambda: manifest_change(lambda v: v.update(ui='wrong')))
    dashboard_case('wrong API contract', lambda: manifest_change(lambda v: v.update(api='wrong')))
    dashboard_case('asset count invalid', lambda: manifest_change(lambda v: v.update(assets=[])))
    dashboard_case('native mobile keys invalid', lambda: manifest_change(lambda v: v['nativeMobile'].update(extra=True)))
    dashboard_case('unsafe native script name', lambda: manifest_change(lambda v: v['nativeMobile'].update(script='../wrong.js')))
    dashboard_case('unsafe native style name', lambda: manifest_change(lambda v: v['nativeMobile'].update(stylesheet='../wrong.css')))
    dashboard_case('native viewport invalid', lambda: manifest_change(lambda v: v['nativeMobile'].update(viewport='wrong')))
    dashboard_case('repeated asset', lambda: manifest_change(lambda v: v.update(assets=[ASSETS[0],ASSETS[0],SCRIPT,STYLE])))
    dashboard_case('root directory mode wrong', lambda: dashboard.chmod(0o700))
    dashboard_case('asset wrong owner', lambda: os.chown(dashboard/ASSETS[0],1001,1001))
    dashboard_case('asset wrong mode', lambda: (dashboard/ASSETS[0]).chmod(0o600))
    dashboard_case('current asset missing', lambda: (dashboard/ASSETS[0]).unlink())
    dashboard_case('invalid retained file', lambda: (dashboard/'unsafe.txt').write_text('owned'))
    dashboard_case('safe retained hashed file', lambda: (dashboard/'app.12345678.js').write_text('owned'),accepted=True)
    dashboard_case('subdirectory rejected', lambda: (dashboard/'unsafe').mkdir())
    dashboard_case('visible title absent', lambda: (dashboard/'index.html').write_text('no title'))
    dashboard_case('app marker absent', lambda: (dashboard/ASSETS[0]).write_text(APP_JS.replace('Core control plane','')))
    dashboard_case('desktop style marker absent', lambda: (dashboard/ASSETS[1]).write_text('no style'))
    dashboard_case('native script marker absent', lambda: (dashboard/SCRIPT).write_text('no shim'))
    dashboard_case('native stylesheet marker absent', lambda: (dashboard/STYLE).write_text('no rules'))
    dashboard_case('served title missing', lambda: endpoints.update({'/example.invalid/':b'wrong'}))
    dashboard_case('served asset empty', lambda: endpoints.update({'/example.invalid/'+ASSETS[0]:b''}))
    dashboard_case('private cache ignores expiry', lambda: headers.update({'/example.invalid/':{'Cache-Control':'private'}}),accepted=True)
    dashboard_case('public cache missing expiry', lambda: headers.update({'/example.invalid/':{'Cache-Control':'public'}}))
    dashboard_case('actual public cache TTL', lambda: headers.update({'/example.invalid/':{'Cache-Control':'public','Expires':formatdate(time.time()+86400,usegmt=True)}}),accepted=True)


if __name__ == '__main__':
    main()
