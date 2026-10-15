#!/usr/bin/env python3
"""Private claims and public receipts against an unchanged disposable database."""
import base64
import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import socket
import shutil
import subprocess
import tempfile
import threading
import time
from effects_compat import ROOT, build, command, env, invoke


def port():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            process.kill();process.wait()
            raise AssertionError('database did not stop')


@contextmanager
def fixture():
    """Shared real module + independent OIDC signer; all state is temporary."""
    with tempfile.TemporaryDirectory(prefix='satiksme-effects-db-') as tmp:
        directory = Path(tmp)
        cli = ['spacetime', f"--config-path={directory / 'cli.toml'}"]
        module = directory / 'module'; module.mkdir()
        shutil.copytree(ROOT / 'spacetimedb/src', module / 'src')
        for name in ('package.json', 'package-lock.json', 'tsconfig.json'):
            shutil.copy2(ROOT / 'spacetimedb' / name, module / name)
        (module / 'node_modules').symlink_to((ROOT / 'spacetimedb/node_modules').resolve(strict=True), target_is_directory=True)
        key = directory / 'key.pem'
        command(['openssl', 'genrsa', '-out', str(key), '2048'])
        key.chmod(0o600)
        public = command(['openssl', 'rsa', '-in', str(key), '-RSAPublicKey_out', '-outform', 'DER'])
        modulus = bytes.fromhex(command(['openssl', 'rsa', '-in', str(key), '-noout', '-modulus']).decode().strip().split('=', 1)[1])
        encode = lambda raw: base64.urlsafe_b64encode(raw).decode().rstrip('=')
        jwk = {'kty': 'RSA', 'alg': 'RS256', 'use': 'sig', 'kid': hashlib.sha256(public).hexdigest()[:16], 'n': encode(modulus), 'e': 'AQAB'}

        class Issuer(BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def do_GET(self):
                raw = json.dumps({'keys': [jwk]} if self.path.endswith('/keys') else {'issuer': issuer, 'jwks_uri': issuer + '/keys', 'id_token_signing_alg_values_supported': ['RS256']}).encode()
                self.send_response(200);self.send_header('Content-Length', str(len(raw)));self.send_header('Content-Type', 'application/json');self.end_headers();self.wfile.write(raw)

        provider = ThreadingHTTPServer(('127.0.0.1', 0), Issuer)
        provider.daemon_threads = True
        issuer = f'http://127.0.0.1:{provider.server_port}/issuer'
        thread = threading.Thread(target=provider.serve_forever, daemon=True);thread.start()
        db_port = port()
        host = f'http://127.0.0.1:{db_port}'
        database = 'satiksme-effects-fixture'
        children = []

        def start():
            with (directory / 'database.log').open('a') as log:
                child = subprocess.Popen([*cli, 'start', '--listen-addr', f'127.0.0.1:{db_port}', '--data-dir', str(directory / 'database'), '--jwt-pub-key-path', str(directory / 'id_ecdsa.pub'), '--jwt-priv-key-path', str(directory / 'id_ecdsa'), '--page_pool_max_size', '134217728', '--non-interactive'], cwd=directory, stdout=log, stderr=log)
            children.append(child)
            deadline = time.monotonic() + 30
            while time.monotonic() < deadline:
                if child.poll() is not None:
                    raise AssertionError((directory / 'database.log').read_text()[-4000:])
                try:
                    connection = http.client.HTTPConnection('127.0.0.1', db_port, timeout=1)
                    connection.request('GET', '/v1/ping');response = connection.getresponse();response.read();connection.close()
                    if response.status == 200: return child
                except OSError: pass
                time.sleep(.05)
            raise AssertionError('database startup timeout')

        try:
            command([*cli, 'build', '--module-path', str(module)], cwd=directory)
            child = start()
            command([*cli, 'publish', '--server', host, '--no-config', '--anonymous', '--yes', '--js-path', str(module / 'dist/bundle.js'), '--delete-data=never', database], cwd=directory)
            yield {'directory': directory, 'key': key, 'host': host, 'db_url': host, 'database': database, 'db_name': database, 'issuer': issuer, 'db_port': db_port, 'start': start, 'process': child}
        finally:
            for child in reversed(children): stop(child)
            provider.shutdown();provider.server_close();thread.join()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--baseline-probe', type=Path)
    parser.add_argument('--current-probe', type=Path)
    args = parser.parse_args()
    old, native = build(args.baseline_probe, args.current_probe)
    checks = 0
    with fixture() as state:
        environment = env(state['host'], state['database'], state['key'], state['issuer'])

        def call(executable, query, override=None):
            nonlocal checks
            result = invoke(executable, query, override or environment)
            assert 'error' not in result, (query, result)
            checks += 1
            return result['value']

        now = datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace('+00:00', 'Z')
        message = {'id': 'channel:55:10', 'chatId': 'channel:55', 'messageId': 10, 'senderId': 77, 'text': 'kontrole Alpha', 'messageDate': now, 'receivedAt': now}
        candidates = {'stops': [{'id': 'alpha', 'name': 'Alpha', 'score': 20}], 'vehicles': [], 'incidents': []}
        item = {'Message': message, 'Candidates': candidates}
        decision = {'reports': [{'id': 'report-1', 'action': 'sighting', 'targetType': 'stop', 'targetId': 'alpha', 'confidence': .95, 'sourceMessageIds': [10]}]}
        query = {'operation': 'evaluate', 'items': [item], 'decision': decision, 'batchId': 'durable-batch', 'now': now, 'minimum': .82, 'maxAge': 86400_000_000_000}
        assert call(old, {'operation': 'enqueue', 'item': message})
        before = call(old, query)
        action = before['outcomes']['10']['appliedActionId']
        assert before['stats']['applied'] == 1 and action.startswith('chat-action-')
        pending = call(native, {'operation': 'pending'})
        assert len(pending) == 1 and pending[0]['appliedActionId'] == action
        assert json.loads(pending[0]['analysisJson'])['processingAttempt'] == 1
        assert call(native, {'operation': 'committed', 'ids': [action], 'since': now}) == [action]
        # Finalization failed after a Go public commit; Rust preserves that receipt.
        after = call(native, query)
        assert after == before
        saved = call(native, {'operation': 'events', 'since': now})
        assert sum(row['id'] == action for row in saved) == 1

        # Both source-vote implementations write canonical origin and durable IDs.
        for executable, user, value in [(native, 88, 'CLEARED'), (old, 99, 'ONGOING')]:
            event = f'durable-vote-{user}'
            call(executable, {'operation': 'vote', 'incident': 'stop:alpha', 'user': user, 'value': value, 'source': 'telegram_chat', 'eventId': event, 'now': now})
            assert call(native, {'operation': 'committed', 'ids': [event]}) == [event]
        # Same source report replay reconciles in both directions for private aliases.
        for operation, input_value, user in [
            ('submitVehicle', {'mode': 'bus', 'routeLabel': '3', 'direction': 'A', 'liveRowId': 'DISPOSABLE-PRIVATE'}, 101),
            ('submitArea', {'latitude': 56.95, 'longitude': 24.12, 'radiusMeters': 100, 'description': 'derived location'}, 102)]:
            submitted = {'operation': operation, 'input': input_value, 'user': user, 'now': now, 'options': {'source': 'telegram_chat', 'idempotencyKey': f'channel:55:{user}'}}
            first = call(native, submitted)
            replay = call(old, submitted)
            assert replay['reconciled'] and replay['item'] == first['item'] and replay['result'] == first['result']

        # Forward and commit the real mutation, then deliberately lose its reply.
        mutations = []
        class Proxy(BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def do_POST(self):
                raw = self.rfile.read(int(self.headers['Content-Length']))
                connection = http.client.HTTPConnection('127.0.0.1', state['db_port'], timeout=5)
                connection.request('POST', self.path, raw, {'Authorization': self.headers['Authorization'], 'Content-Type': self.headers['Content-Type']})
                response = connection.getresponse();body = response.read();connection.close()
                if self.path.endswith('record_stop_sighting_with_vote'):
                    assert response.status == 200, body
                    mutations.append(json.loads(raw));self.close_connection = True;return
                self.send_response(response.status);self.send_header('Content-Length', str(len(body)));self.send_header('Content-Type', 'application/json');self.end_headers();self.wfile.write(body)
        proxy = ThreadingHTTPServer(('127.0.0.1', 0), Proxy);proxy.daemon_threads = True
        thread = threading.Thread(target=proxy.serve_forever, daemon=True);thread.start()
        try:
            proxied = env(f'http://127.0.0.1:{proxy.server_port}', state['database'], state['key'], state['issuer'])
            receipt = call(native, {'operation': 'submitStop', 'stop': 'lost-ack', 'user': 103, 'now': now, 'options': {'source': 'telegram_chat', 'idempotencyId': 'durable-lost-ack'}}, proxied)
            assert receipt['reconciled'] and len(mutations) == 1
            assert call(old, {'operation': 'committed', 'ids': ['durable-lost-ack']}) == ['durable-lost-ack']
        finally:
            proxy.shutdown();proxy.server_close();thread.join()

        stop(state['process']);state['start']()
        assert call(old, {'operation': 'committed', 'ids': [action, 'durable-lost-ack']}) == sorted([action, 'durable-lost-ack'])
        assert call(native, {'operation': 'pending'})[0]['appliedActionId'] == action
        print(f'PASS {checks} populated actual database journeys: Go claim/commit -> Rust reconciliation, canonical source votes, vehicle/area alias replay, committed-but-lost reply and persisted database restart')
    print('PASS disposable database, issuer, proxy, keys and processes cleaned')


if __name__ == '__main__':
    main()
