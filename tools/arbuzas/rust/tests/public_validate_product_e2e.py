#!/usr/bin/env python3
"""Run the public CLI inside the existing real product/database journeys.

All state, sessions, keys and providers are disposable. Original checkers and
the older Go client come from Git. The Satiksme overlay uses current Go source
and changes only its fixed provider URL to our loopback feed; no handler, schema
or validation is substituted.
"""
import argparse
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from public_validate_e2e import execute_caller

ROOT = Path(__file__).resolve().parents[4]
BASELINE = 'e51fae56'


def frozen_owners():
    script = subprocess.check_output(['git', 'show', BASELINE + ':tools/example.invalid/deploy.sh'], cwd=ROOT, text=True)
    helper = 'public_probe_transport_python() {' + script.split('public_probe_transport_python() {', 1)[1].split('validate_remote_train_public_hardening() {', 1)[0]
    owners = {}
    for workload in ('train', 'satiksme'):
        for kind in ('public_hardening', 'anonymous_data_denial'):
            name = 'validate_remote_' + workload + '_' + kind
            body = script.split(name + '() {', 1)[1]
            body = body[:body.index('\nvalidate_remote_')]
            program = helper + name + '() {' + body + '\nvalidate_remote_probe() { printf "%s" "$3"; }\nARBUZAS_TRAIN_BOT_HOSTNAME=example.test\nARBUZAS_SATIKSME_BOT_HOSTNAME=example.test\n' + name + ' /release\n'
            generated = subprocess.check_output(['bash', '-c', program], text=True)
            owners[workload, kind] = generated.split("<<'PY'\n", 1)[1].split('\nPY', 1)[0]
    return owners


def materialize_satiksme(directory):
    directory.mkdir()
    archive = subprocess.check_output(['git', 'archive', BASELINE, 'workloads/satiksme-bot', 'workloads/shared-go'], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(archive)) as source:
        source.extractall(directory, filter='data')
    return directory / 'workloads/satiksme-bot'


def product_checks(workload, url, directory, database, name):
    sources = frozen_owners()
    hardening = sources[workload, 'public_hardening'].replace("root = 'https://example.test'", 'root = ' + repr(url)).replace("release_static = pathlib.Path('/release')", 'release_static = pathlib.Path(' + repr(str(ROOT)) + ')')
    old = directory / 'old-public.py'
    old.write_text(hardening)
    original = subprocess.run([sys.executable, '-B', str(old)], capture_output=True, timeout=90)
    if workload == 'train':
        assert original.returncode and b'root shell is missing script nonce' in original.stderr, original.stderr
        print('ORIGINAL TRAIN NONCE REGRESSION: frozen checker rejects valid origin tag with attributes before nonce', flush=True)
        # Explicit reference repair, never reported as original-owner equality.
        for variable in ('body', 'route_body'):
            hardening = hardening.replace("if '<script nonce=' + chr(34) not in " + variable + ':', 'if not re.search(r\'<script\\b[^>]*\\bnonce="\', ' + variable + '):')
        old.write_text(hardening)
        original = subprocess.run([sys.executable, '-B', str(old)], capture_output=True, timeout=90)
    native = subprocess.run([str(BINARY), 'hardening', workload, url, str(ROOT)], capture_output=True, timeout=90)
    assert original.returncode == native.returncode == 0, (original.stderr[-600:], native.stderr[-600:])
    print('PASS actual ' + workload + ' hardening: ' + ('repaired intended-contract reference' if workload == 'train' else 'original frozen owner') + ' and native', flush=True)
    negative_public(workload, url, directory, hardening)
    config, page = directory / 'public-db-config', directory / 'public-page'
    config.write_text(database + '\n' + name + '\n')
    connection = http.client.HTTPConnection(url.split('://')[1]); connection.request('GET', '/')
    page.write_bytes(connection.getresponse().read()); connection.close()
    old.write_text(sources[workload, 'anonymous_data_denial'])
    env = os.environ | {workload.upper() + '_SPACETIME_CONFIG_FILE': str(config), 'TRAIN_PAGE_HTML_FILE': str(page)}
    former = subprocess.run([sys.executable, '-B', str(old)], env=env, capture_output=True, timeout=90)
    native = subprocess.run([str(BINARY), 'anonymous', workload] + ([str(page)] if workload == 'train' else []) + [str(config)], capture_output=True, timeout=90)
    if workload == 'train' and former.returncode and b'Cannot resolve type for literal expression' in former.stderr:
        assert native.returncode and b'public train table trainbot_trip_public: 400' in native.stderr
        print('LOCAL SPACETIMEDB GAP: original/native both deny WHERE 1 = 0 on 2.6.0; actual Maincloud acceptance still required', flush=True)
    else:
        assert former.returncode == native.returncode == 0, (former.stderr[-600:], native.stderr[-600:])
        print('PASS actual ' + workload + ' anonymous private-table/user-procedure denials and public schema', flush=True)
    if DEPLOY:
        execute_caller(DEPLOY, BINARY, workload, 'public_hardening', directory, url, database, page)
        result = execute_caller(DEPLOY, BINARY, workload, 'anonymous_data_denial', directory, url, database, page, expected=native.returncode == 0)
        if native.returncode: assert b'public train table trainbot_trip_public: 400' in result.stderr
        print('PASS actual generated ' + workload + ' hardening/anonymous callers and missing-helper gates' + ('; local SQL gap retained' if native.returncode else ''), flush=True)


def negative_public(workload, upstream, directory, reference):
    """Mutate actual product responses, asserting the intended denial reason."""
    mode, requests = [''], []
    class Handler(BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.1'
        def log_message(self, *_): pass
        def do_GET(self):
            requests.append((self.command, self.path))
            body = self.rfile.read(int(self.headers.get('Content-Length', 0)))
            connection = http.client.HTTPConnection(upstream.split('://')[1], timeout=10)
            connection.request(self.command, self.path, body or None, dict(self.headers))
            response = connection.getresponse(); data, headers = response.read(), response.getheaders(); connection.close()
            status = response.status
            if mode[0] == 'readiness-recovery' and (self.command, self.path) == ('GET', '/api/v1/health') and requests.count(('GET', self.path)) == 1: status, data = 503, b''
            if mode[0] == 'readiness-deadline' and (self.command, self.path) == ('HEAD', '/app') and requests.count(('HEAD', self.path)) <= 19: headers.append(('X-Frame-Options', ''))
            if self.path == '/':
                if mode[0] == 'csp': headers = [(k, "script-src 'unsafe-inline'; frame-ancestors 'none'" if k.lower() == 'content-security-policy' else v) for k, v in headers]
                if mode[0] == 'cache': headers = [(k, 'public' if k.lower() == 'cache-control' else v) for k, v in headers]
                if mode[0] == 'internal': headers.append(('X-' + workload + '-bot-private', 'not-public'))
                if mode[0] == 'metadata': data += b'<meta property="og:title" content="private">'
                if mode[0] == 'nonce' and self.command != 'HEAD': data = re.sub(rb'\bnonce="[^"]*"', b'', data)
            if mode[0] == 'asset' and self.path == '/assets/app.js': data += b'\nchanged asset bytes\n'
            self.send_response(status)
            for key, value in headers:
                if key.lower() not in ('content-length', 'transfer-encoding', 'connection'): self.send_header(key, value)
            self.send_header('Content-Length', str(len(data))); self.end_headers()
            if self.command != 'HEAD': self.wfile.write(data)
        do_HEAD = do_POST = do_OPTIONS = do_PATCH = do_DELETE = do_GET
    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler); server.daemon_threads = True
    worker = threading.Thread(target=server.serve_forever, daemon=True); worker.start()
    url = f'http://127.0.0.1:{server.server_port}'
    old = directory / 'negative-public.py'; old.write_text(reference.replace('root = ' + repr(upstream), 'root = ' + repr(url)))
    try:
        cases = [('csp', 'CSP'), ('cache', 'no-store'), ('internal', 'header'), ('metadata', 'preview'), ('asset', 'asset')]
        if workload == 'train': cases.append(('nonce', 'nonce'))
        for mutation, marker in cases:
            mode[0] = mutation
            for command in ([sys.executable, '-B', str(old)], [str(BINARY), 'hardening', workload, url, str(ROOT)]):
                result = subprocess.run(command, capture_output=True, timeout=90)
                assert result.returncode, (workload, mutation, 'unsafe product response accepted')
                expected = marker
                assert expected.lower() in result.stderr.decode().lower(), (workload, mutation, result.stderr[-600:])
        print(f'PASS {len(cases)} actual {workload} response mutations: CSP, cache, private headers, metadata, source asset' + (', script nonce' if workload == 'train' else ''), flush=True)
        if workload == 'train':
            for mutation in ['readiness-recovery'] + (['readiness-deadline'] if READINESS_DEADLINE else []):
                mode[0] = mutation; requests.clear(); tick = time.monotonic()
                result = subprocess.run([str(BINARY), 'hardening', workload, url, str(ROOT)], capture_output=True, timeout=120)
                elapsed = time.monotonic() - tick
                assert requests.count(('GET', '/')) == requests.count(('GET', '/api/v1/auth/telegram/config')) == 1, (mutation, 'hardening suite replayed')
                assert requests.count(('POST', '/api/v1/auth/telegram')) == 3, (mutation, 'authentication suite replayed or skipped')
                if mutation == 'readiness-recovery':
                    assert result.returncode == 0 and 5 <= elapsed < 25, (mutation, elapsed, result.stderr[-600:])
                    assert requests[:2] == [('GET', '/api/v1/health')] * 2, (mutation, requests[:2])
                else:
                    assert result.returncode and 90 <= elapsed < 115, (mutation, elapsed, result.stderr[-600:])
                    assert b'Validation failed: train Telegram Mini App embeds in Telegram Web' in result.stderr and b'train public readiness failed' in result.stderr, result.stderr[-600:]
                    assert requests[2:21] == [('HEAD', '/app')] * 19 and requests[21:23] == [('GET', '/api/v1/public/dashboard?limit=3'), ('GET', '/')], requests[:23]
                print(f'PASS actual Train {mutation}: {elapsed:.3f}s; all readiness probes, authentication suite once, aggregate outcome retained', flush=True)
    finally:
        server.shutdown(); server.server_close(); worker.join()


def run(workload):
    fixture = ROOT / f'workloads/{workload}-bot/rust/tests/' / ('runtime_journey.py' if workload == 'train' else 'runtime_database.py')
    source = fixture.read_text()
    # Train keeps its published bundle. Satiksme's fixture builds a disposable module.
    if workload == 'train':
        source = '\n'.join(line for line in source.split('\n') if not ('command([' in line and 'spacetime' in line and 'build' in line))
        sys.path.insert(0, str(fixture.parent))
        needle = '        public_incidents = request(anonymous, "/api/v1/public/incidents")'
        source = source.replace(needle, '        product_checks("train", f"http://127.0.0.1:{web_port}", directory, database, "train-runtime-fixture")\n' + needle)
    else:
        issuer = "prefix + 'SPACETIME_OIDC_ISSUER': issuer"
        assert source.count(issuer) == 1, issuer
        feed = '            def do_GET(self):\n                body'
        assert source.count(feed) == 1, feed
        source = source.replace(feed, "            def do_GET(self):\n                if self.path == '/feed':\n                    raw=b'1,3,0,24.12345,56.94567,0,1,20,123,1\\n'; self.send_response(200); self.send_header('Content-Length',str(len(raw))); self.end_headers(); self.wfile.write(raw); return\n                body", 1)
        live = "'SATIKSME_SOURCE_GTFS_URL': '', 'SATIKSME_WEB_LIVE_SNAPSHOT_DIR': '',"
        assert source.count(live) == 1, live
        source = source.replace(live, "'SATIKSME_SOURCE_GTFS_URL': '', 'SATIKSME_WEB_LIVE_SNAPSHOT_DIR': str(d/'live'), 'SATIKSME_LIVE_VEHICLES_SOURCE_URL': f'http://127.0.0.1:{provider.server_port}/feed', 'SATIKSME_WEB_SPACETIME_DIRECT_ONLY': 'false', 'SATIKSME_WEB_LIVE_VIEWER_HEARTBEAT_ENABLED': 'true', 'SATIKSME_LIVE_TRANSPORT_POLL_BASE_SEC': '1', 'SATIKSME_LIVE_TRANSPORT_POLL_MAX_UNCHANGED_SEC': '2',")
        needle = "            for program in ('satiksme-server', 'satiksme-catalog', 'satiksme-live'):"
        assert source.count(needle) == 1, needle
        overlay = """            provider_source = current / 'internal/live/vehicles.go'
            provider_url = 'https://www.saraksti.lv/gpsdata.ashx?gps'
            provider_text = provider_source.read_text()
            assert provider_text.count(provider_url) == 1, provider_url
            provider_source.write_text(provider_text.replace(provider_url, f'http://127.0.0.1:{provider.server_port}/feed'))
"""
        source = source.replace(needle, overlay + needle)
        needle = "            after = call('/api/v1/public/incidents/' + incident)"
        assert source.count(needle) == 1, needle
        source = source.replace(needle, "            deadline=time.monotonic()+20\n            while not (d/'live/active.json').exists():\n                assert time.monotonic()<deadline, 'live snapshot absent'; time.sleep(.1)\n            product_checks('satiksme', f'http://127.0.0.1:{web_port}', d, db_url, database)\n" + needle)
    sys.path.insert(0, str(fixture.parent))
    saved_argv = sys.argv
    if workload == 'train':
        sys.argv = [str(fixture), '--bundle', str(ROOT/'workloads/train-bot/spacetimedb/dist/bundle.js')]
    namespace = globals() | {'__name__': '__main__', '__file__': str(fixture)}
    try:
        exec(compile(source, str(fixture), 'exec'), namespace)
    finally:
        sys.argv = saved_argv


if __name__ == '__main__':
    parser = argparse.ArgumentParser(); parser.add_argument('binary', type=Path); parser.add_argument('workload', choices=('train', 'satiksme')); parser.add_argument('--deploy', type=Path); parser.add_argument('--readiness-deadline', action='store_true')
    args = parser.parse_args(); BINARY = args.binary.resolve(); DEPLOY = args.deploy; READINESS_DEADLINE = args.readiness_deadline; run(args.workload)
