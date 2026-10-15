#!/usr/bin/env python3
"""Actual old/native anonymous CLI at the HTTP/SQL boundary, never production DBs.

Independent frozen deploy owner receives populated SQL schemas, private denials,
malformed responses and dropped POST acknowledgements from an owned loopback peer.
The product-process fixture separately proves its real TypeScript/HTTP owners.
"""
import argparse
import copy
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import re
import shlex
import signal
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import threading
import time

ROOT = next((p for p in Path(__file__).resolve().parents if (p / 'AGENTS.md').exists()), Path.cwd())
BASELINE = 'e51fae56'

def train_readiness_checks(binary, release):
    state, calls = {}, []
    class Handler(BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.1'
        def log_message(self, *_): pass
        def do_GET(self):
            calls.append((self.command,self.path,time.monotonic()))
            status=503 if self.path=='/' else 200
            if state.get('redirect') and self.path=='/api/v1/health': status=302
            self.send_response(status)
            if status==302: self.send_header('Location','/must-not-follow')
            if self.path=='/app':
                self.send_header('Content-Security-Policy','default-src self')
                self.send_header('Content-Security-Policy','frame-ancestors https://web.telegram.org')
            self.send_header('Content-Length','0');self.end_headers()
        do_HEAD=do_GET
    server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True
    worker=threading.Thread(target=server.serve_forever,daemon=True);worker.start()
    root=f'http://127.0.0.1:{server.server_port}'
    cases=[('healthy',{}),('unfollowed-redirect',{'redirect':True})]
    try:
        for name,changes in cases:
            state.clear();state.update(changes);calls.clear()
            result=subprocess.run([str(binary),'hardening','train',root,str(release)],capture_output=True,timeout=20)
            routes=[(method,path) for method,path,_ in calls]
            expected=[('GET','/api/v1/health'),('GET','/api/v1/ready'),('HEAD','/app'),('GET','/api/v1/public/dashboard?limit=3'),('GET','/')]
            assert routes==expected,(name,'native readiness must precede once-only hardening',routes)
            assert result.returncode and b'GET / returned 503, want 200' in result.stderr,(name,result.stderr)
            assert routes.count(('GET','/'))==1 and not any(method=='POST' for method,_ in routes),(name,'hardening suite replayed or fixture reached authentication')
    finally:
        server.shutdown();server.server_close();worker.join()
    return len(cases)


def frozen_sources(frozen_deploy=None):
    script = frozen_deploy.read_text() if frozen_deploy else subprocess.check_output(['git', 'show', BASELINE + ':tools/example.invalid/deploy.sh'], cwd=ROOT, text=True)
    sources = {}
    for workload, next_function in [('train', 'satiksme_public_hardening'), ('satiksme', 'public_tls_dns_hardening')]:
        name = 'validate_remote_' + workload + '_anonymous_data_denial'
        function = name + '() {' + script.split(name + '() {', 1)[1].split('validate_remote_' + next_function + '() {', 1)[0]
        program = function + '\nvalidate_remote_probe() { printf "%s" "$3"; }\n' + name + ' /release\n'
        generated = subprocess.check_output(['bash', '-c', program], text=True)
        sources[workload] = generated.split("<<'PY'\n", 1)[1].split('\nPY', 1)[0]
    return sources


def sql_rows(rows):
    keys = list(rows[0]) if rows else []
    return [{'schema': {'elements': [{'name': {'some': key}} for key in keys]},
             'rows': [[row[key] for key in keys] for row in rows]}]


def execute_caller(script, binary, workload, kind, directory, root_url, database, page, expected=True, container_http=None):
    """Execute the actual generated shell, temporary files, and native CLI.

    Only the HTTPS address is remapped to this fixture's loopback HTTP peer.
    Exact original arguments are checked before the helper execs the real CLI.
    Compose delivers the actual fixture page/config through its retained shell.
    """
    name = 'validate_remote_' + workload + '_' + kind
    body = script.read_text().split(name + '() {', 1)[1].split('\nvalidate_remote_', 1)[0]
    function = name + '() {' + body
    helper, receipt = directory / 'caller-native', directory / 'caller-argv'
    helper.write_text('#!' + sys.executable + '\nimport json,os,sys\nfrom pathlib import Path\na=sys.argv[1:]\n' +
                      'Path(' + repr(str(receipt)) + ').write_text(json.dumps(a))\n' +
                      'if a[0]=="hardening":\n assert a==["hardening",' + repr(workload) + ',"https://fixture.invalid",' + repr(str(ROOT)) + ']\n a[2]=' + repr(root_url) + '\n' +
                      'else:\n assert a[:2]==["anonymous",' + repr(workload) + ']\n' +
                      'os.execv(' + repr(str(binary)) + ',[' + repr(str(binary)) + ']+a)\n')
    helper.chmod(0o755)
    owned = directory / 'caller-temporary'; owned.mkdir(exist_ok=True)
    quoted = shlex.quote
    compose = 'compose() { [[ "$1 $2 $3 $4 $5" == "exec -T ' + workload + '_bot sh -lc" ]]; shift 3; "$@"; }'
    if container_http is not None:
        # Only the container's installed HTTP tool is modeled; the shell, GET and native privacy owner are real.
        container = directory / ('container-' + container_http); container.mkdir(exist_ok=True)
        client = container / container_http
        client.write_text('#!' + sys.executable + '\nimport sys,urllib.request\na=sys.argv[1:]\n' +
                          ('assert a[:-1]==["-fsS"]\n' if container_http == 'curl' else 'assert a[:-1]==["-q","-T","8","-O","-"]\n') +
                          'assert a[-1]==' + repr(root_url + '/') + '\n' +
                          'with urllib.request.urlopen(a[-1],timeout=8) as response: sys.stdout.buffer.write(response.read())\n')
        client.chmod(0o755)
        compose = 'compose() { [[ "$1 $2 $3 $4 $5" == "exec -T ' + workload + '_bot sh -lc" ]]; shift 3; ' + \
                  '/bin/bash --noprofile --norc -c \'PATH="$1"; eval "$2"\' fixture ' + quoted(str(container)) + ' "$3"; }'
    program = function + '\n' + '\n'.join([
        'PUBLIC_VALIDATE_REMOTE_TOOL=' + quoted(str(helper)),
        'ARBUZAS_' + workload.upper() + '_BOT_HOSTNAME=fixture.invalid',
        'ARBUZAS_TRAIN_BOT_PORT=' + root_url.rsplit(':', 1)[1],
        'validate_remote_probe() { [[ "$#" == 5 && "$1" == ' + quoted(str(ROOT)) +
        ' && "$4" == "' + workload + '_bot" && "$5" == "' + workload +
        '_tunnel" ]]; local generated="$3"; bash -n <<< "$generated"; ( set -e; eval "$generated"; ); }',
        'wait_until_ok() { "$@"; }',
        'wait_until_ok_for() { [[ "$1" == 240 ]]; shift; "$@"; }',
        compose,
        name + ' ' + quoted(str(ROOT)),
    ])
    env = os.environ | {'TMPDIR': str(owned)}
    for prefix in ('TRAIN_WEB_', 'SATIKSME_RUNTIME_', 'SATIKSME_WEB_'):
        env[prefix + 'SPACETIME_HOST'] = database
        env[prefix + 'SPACETIME_DATABASE'] = 'fixture-database' if workload != 'train' else 'train-runtime-fixture'
    # The actual product fixtures use these names; the bare SQL peer accepts
    # either name and contains only synthetic public/denial responses.
    env['SATIKSME_RUNTIME_SPACETIME_DATABASE'] = 'satiksme-runtime-fixture'
    result = subprocess.run(['bash', '-ec', program], env=env, capture_output=True, timeout=90)
    assert (result.returncode == 0) == expected, (workload, kind, result.stderr[-500:])
    assert receipt.exists(), 'native helper was never reached'
    assert not list(owned.iterdir()), 'source caller left temporary HTML/config files'
    receipt.unlink()
    missing = program.replace('PUBLIC_VALIDATE_REMOTE_TOOL=' + quoted(str(helper)), 'PUBLIC_VALIDATE_REMOTE_TOOL=' + quoted(str(directory / 'missing-helper')))
    denied = subprocess.run(['bash', '-ec', missing], env=env, capture_output=True, timeout=8)
    assert denied.returncode and b'missing native public validator' in denied.stderr
    assert not receipt.exists() and not list(owned.iterdir()), 'missing helper reached HTTP or temporary-file creation'
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('binary', type=Path)
    parser.add_argument('--frozen-deploy', type=Path)
    parser.add_argument('--deploy', type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    assert train_readiness_checks(binary, ROOT) == 2
    print('PASS native Train readiness order, unfollowed redirect and multi-value Telegram framing before once-only hardening')
    sources = frozen_sources(args.frozen_deploy)
    state, trace = {}, []
    blocked, release = threading.Event(), threading.Event()
    public = {
        'satiksmebot_live_viewer_heartbeat': [],
        'satiksmebot_stop_catalog': [{'id': '1', 'name': 'Fixture Rīga', 'liveId': '', 'nearbyStopIds': []}],
        'satiksmebot_public_live_snapshot_state': [{'version': 'v1', 'hash': '', 'publishedAt': None, 'vehicleCount': 0}],
        'satiksmebot_public_stop_sighting': [{'id': 'stop-report:pub-0123abcd'}],
        'satiksmebot_public_vehicle_sighting': [{'id': 'vehicle-report:pub-0123abcd', 'incidentId': 'vehicle:pub-0123abcd', 'liveRowId': ''}],
        'satiksmebot_public_area_report': [{'id': 'area-report:pub-0123abcd', 'incidentId': 'area:pub-0123abcd', 'latitude': 56.9, 'longitude': 24.1, 'radiusMeters': 250}],
        'satiksmebot_public_incident': [{'id': 'area:pub-0123abcd', 'scope': 'area', 'subjectId': '', 'lastReporter': 'anonīmi', 'scopeKey': ''}],
        'satiksmebot_public_incident_event': [{'id': 'incident-event:pub-0123abcd', 'nickname': 'anonīmi'}],
        'satiksmebot_public_incident_comment': [{'id': 'incident-comment:pub-0123abcd', 'nickname': 'anonīmi'}],
    }

    class Handler(BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.1'

        def log_message(self, *_):
            pass

        def do_GET(self):
            encoded = b'spacetimeHost: ""; spacetimeDatabase: ""'
            self.send_response(200); self.send_header('Content-Length', str(len(encoded)))
            self.end_headers(); self.wfile.write(encoded)

        def do_HEAD(self):
            assert self.path == '/app', self.path
            self.send_response(200)
            self.send_header('Content-Security-Policy', 'frame-ancestors https://web.telegram.org')
            self.send_header('Content-Length', '0'); self.end_headers()

        def do_POST(self):
            raw = self.rfile.read(int(self.headers.get('Content-Length', 0)))
            trace.append((self.path, raw, dict(self.headers)))
            if state.get('block'):
                blocked.set(); release.wait(15)
                self.close_connection = True
                return
            status, result = 401, 'authentication required'
            if self.path.endswith('/sql'):
                table = raw.decode().split('FROM ', 1)[1].split()[0]
                if table in state['public']:
                    status, result = 200, sql_rows(state['public'][table])
                elif table in ['trainbot_trip_public', 'trainbot_trip_timeline_bucket', 'trainbot_incident_event']:
                    status, result = 200, sql_rows([{'id': 'public-id', 'name': 'Fixture'}])
                elif table.startswith('trainbot_my_'):
                    status, result = 200, []
                if table == state.get('table'):
                    status, result = state.get('status', status), state.get('response', result)
            elif state.get('call') and self.path.endswith('/' + state['call']):
                status, result = state.get('status', status), state.get('response', result)
            if state.get('drop') and self.path.endswith('/' + state.get('call', 'sql')):
                self.connection.shutdown(socket.SHUT_RDWR)
                self.close_connection = True
                return
            encoded = result.encode() if isinstance(result, str) else json.dumps(result, ensure_ascii=False).encode()
            self.send_response(status)
            self.send_header('Content-Length', str(len(encoded)))
            self.end_headers()
            self.wfile.write(encoded)

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    server.daemon_threads = True
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    cases = []
    for workload in ('train', 'satiksme'):
        cases += [(workload, 'populated', {}, True),
                  (workload, 'crlf-config', {'separator': '\r\n'}, True),
                  (workload, 'unicode-config', {'separator': '\u0085'}, True),
                  (workload, 'empty-config-host', {'config': '\ndatabase\n'}, False),
                  (workload, 'empty-config-database', {'config': 'http://127.0.0.1:' + str(server.server_port) + '\n\ndatabase\n'}, False)]
    cases += [('train', 'direct-browser-config', {'page': 'spacetimeHost: "private"; spacetimeDatabase: ""'}, False),
              ('train', 'missing-browser-config', {'page': ''}, False)]
    for workload, table in [('train', 'trainbot_trip'), ('satiksme', 'satiksmebot_live_viewer_state')]:
        cases.append((workload, 'private-table-readable', {'table': table, 'status': 200, 'response': []}, False))
    for key in ['sourceVersion', 'signal', 'stableId', 'telegramUserId', 'payloadJson', 'nonceHash']:
        cases.append(('train', 'public-train-schema-' + key, {'table': 'trainbot_trip_public', 'response': sql_rows([{key: ''}])}, False))
    for key in ['stableId', 'nickname', 'trainInstanceId', 'incidentId']:
        cases.append(('train', 'anonymous-view-' + key, {'table': 'trainbot_my_profile', 'response': [{key: 'private'}]}, False))
    cases.append(('train', 'anonymous-view-telegram', {'table': 'trainbot_my_profile', 'response': 'telegram:77'}, False))
    cases += [('satiksme', 'malformed-sql', {'table': 'satiksmebot_stop_catalog', 'response': '{'}, False),
              ('satiksme', 'malformed-row', {'table': 'satiksmebot_stop_catalog', 'response': [{'schema': {'elements': []}, 'rows': [[1]]}]}, False),
              ('satiksme', 'missing-empty-schema', {'table': 'satiksmebot_stop_catalog', 'response': [{}]}, True),
              ('satiksme', 'heartbeat-retained', {'table': 'satiksmebot_live_viewer_heartbeat', 'response': sql_rows([{'id': 'private'}])}, False)]
    edits = [
        ('satiksmebot_stop_catalog', 'liveId', 'raw-id'),
        ('satiksmebot_stop_catalog', 'nearbyStopIds', ['private']),
        ('satiksmebot_public_live_snapshot_state', 'hash', 'private-hash'),
        ('satiksmebot_public_live_snapshot_state', 'vehicleCount', 1),
        ('satiksmebot_public_stop_sighting', 'id', 'stop:private'),
        ('satiksmebot_public_vehicle_sighting', 'incidentId', 'vehicle:raw'),
        ('satiksmebot_public_vehicle_sighting', 'liveRowId', 'raw'),
        ('satiksmebot_public_area_report', 'incidentId', 'area:raw'),
        ('satiksmebot_public_area_report', 'latitude', 56.945678),
        ('satiksmebot_public_area_report', 'longitude', 'nan'),
        ('satiksmebot_public_area_report', 'radiusMeters', 249),
        ('satiksmebot_public_area_report', 'radiusMeters', '250.5'),
        ('satiksmebot_public_incident', 'lastReporter', 'name'),
        ('satiksmebot_public_incident', 'subjectId', 'private'),
        ('satiksmebot_public_incident_event', 'nickname', 'private'),
        ('satiksmebot_public_incident_comment', 'id', 'comment:private'),
    ]
    for table, key, value in edits:
        rows = copy.deepcopy(public[table])
        rows[0][key] = value
        cases.append(('satiksme', table + '-' + key, {'table': table, 'response': sql_rows(rows)}, False))
    for workload, call, forbidden in [('train', 'trainbot_bootstrap_me', ['active ride required', 'duplicate report', 'schedule import not found', 'unsupported report signal']), ('satiksme', 'satiksmebot_bootstrap_me', ['incident not found', 'bundle identity', 'stale bundle', 'accepted', 'deduped', 'lastSeenAt'])]:
        cases.append((workload, 'anonymous-call-succeeded', {'call': call, 'status': 200}, False))
        for marker in forbidden:
            cases.append((workload, 'auth-precedence-' + marker, {'call': call, 'response': marker}, False))
        cases.append((workload, 'ambiguous-post', {'call': call, 'drop': True}, False))

    for depth in (127,128,129):
        response='[{"ignored":'+('['*(depth-2))+'null'+(']'*(depth-2))+'}]'
        cases.append(('satiksme','json-depth-'+str(depth),{'table':'satiksmebot_stop_catalog','response':response,'nativeOnly':True},depth<128))

    try:
        with tempfile.TemporaryDirectory(prefix='public-validate-cli-') as raw:
            directory = Path(raw)
            files = {}
            for workload, source in sources.items():
                files[workload] = directory / (workload + '.py')
                files[workload].write_text(source)
            config, page = directory / 'db-config', directory / 'page'
            for workload, name, scenario, expected in cases:
                state.clear()
                state.update({'public': public} | scenario)
                config.write_text(scenario.get('config', f'http://127.0.0.1:{server.server_port}' + scenario.get('separator', '\n') + 'fixture-database' + scenario.get('separator', '\n')))
                page.write_text(scenario.get('page', 'spacetimeHost: ""; spacetimeDatabase: ""'))
                before = config.read_bytes(), page.read_bytes()
                commands = [[sys.executable, '-B', str(files[workload])],
                            [str(binary), 'anonymous', workload] + ([str(page)] if workload == 'train' else []) + [str(config)]]
                if scenario.get('nativeOnly'): commands=commands[1:]
                observations = []
                for command in commands:
                    trace.clear()
                    result = subprocess.run(command, env=os.environ | {workload.upper() + '_SPACETIME_CONFIG_FILE': str(config), 'TRAIN_PAGE_HTML_FILE': str(page)}, capture_output=True, timeout=8)
                    observations.append(result.returncode == 0)
                    assert not result.stdout, (name, result.stdout)
                    assert (config.read_bytes(), page.read_bytes()) == before
                    assert all('Authorization' not in headers and 'Cookie' not in headers for _, _, headers in trace), name
                    if scenario.get('drop'):
                        assert sum(path.endswith('/' + scenario['call']) for path, _, _ in trace) == 1, 'ambiguous POST was replayed'
                        if command[0] == str(binary):
                            assert re.search(rb'curl_code=[1-9][0-9]* elapsed_millis=[0-9]+', result.stderr), result.stderr
                    if name.startswith('empty-config') or 'browser-config' in name:
                        assert not trace, 'invalid configuration reached HTTP'
                assert observations == [expected]*len(commands), (workload, name, observations)
                if name == 'populated' and args.deploy:
                    for container_http in ('curl', 'wget') if workload == 'train' else (None,):
                        execute_caller(args.deploy, binary, workload, 'anonymous_data_denial', directory, f'http://127.0.0.1:{server.server_port}', f'http://127.0.0.1:{server.server_port}', page, container_http=container_http)
                    denied = execute_caller(args.deploy, binary, workload, 'public_hardening', directory, f'http://127.0.0.1:{server.server_port}', f'http://127.0.0.1:{server.server_port}', page, expected=False)
                    assert b'no-store' in denied.stderr, 'source caller denied at a different boundary'
            print(f'PASS {len(cases)} former/native anonymous CLI cases: populated schemas, privacy, auth precedence, malformed inputs, no POST replay, no source writes or credential headers')
            config.write_text(f'http://127.0.0.1:{server.server_port}\nfixture-database\n')
            page.write_text('spacetimeHost: ""; spacetimeDatabase: ""')
            state.clear(); state.update({'block': True}); trace.clear()
            child = subprocess.Popen([str(binary), 'anonymous', 'train', str(page), str(config)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                assert blocked.wait(5), 'native CLI never reached blocked read'
                processes = subprocess.check_output(['ps', '-axo', 'pid=,ppid='], text=True)
                assert not any(int(row.split()[1]) == child.pid for row in processes.splitlines()), 'HTTP adapter created an unowned child'
                child.terminate(); output, error = child.communicate(timeout=3)
                assert child.returncode == -signal.SIGTERM and not output and not error
                assert len(trace) == 1, 'interrupted POST was repeated'
                print('PASS actual native blocked HTTP read interruption: one request, no child, no output or retry')
            finally:
                release.set()
                if child.poll() is None: child.kill(); child.wait()
    finally:
        server.shutdown()
        server.server_close()
        worker.join()


if __name__ == '__main__':
    main()
