#!/usr/bin/env python3
"""Real report transactions and native delivery over disposable database/Telegram owners."""
import base64
import hashlib
import hmac
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time
from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo
from runtime_journey import Browser, command, port, wait as await_condition

def wait(check, seconds=40):
    return await_condition(check, seconds)

WORKLOAD = Path(__file__).resolve().parents[2]
ROOT = WORKLOAD / 'rust'
BASELINE = '429965af750a7c7a2395f95de614c5081007bfc3'


def main():
    children, servers, logs = [], [], []
    with tempfile.TemporaryDirectory(prefix='train-notifications-') as temp:
        d = Path(temp)
        def launch(args, env=None):
            log = (d / f'process-{len(logs)}.log').open('w+')
            logs.append(log)
            process = subprocess.Popen(args, env=env, stdout=log, stderr=log)
            children.append(process)
            return process
        def stop(process):
            if process.poll() is None:
                process.terminate()
                process.wait(8)
        def serve(handler):
            server = ThreadingHTTPServer(('127.0.0.1', 0), handler)
            server.daemon_threads = True
            servers.append(server)
            threading.Thread(target=server.serve_forever, daemon=True).start()
            return server
        try:
            key = d / 'key.pem'
            command(['openssl', 'genrsa', '-out', str(key), '2048'])
            key.chmod(0o600)
            der = command(['openssl', 'rsa', '-in', str(key), '-RSAPublicKey_out', '-outform', 'DER'])
            modulus = bytes.fromhex(command(['openssl', 'rsa', '-in', str(key), '-noout', '-modulus']).decode().strip().split('=', 1)[1])
            enc = lambda b: base64.urlsafe_b64encode(b).decode().rstrip('=')
            jwk = {'kty': 'RSA', 'alg': 'RS256', 'use': 'sig', 'kid': hashlib.sha256(der).hexdigest()[:16], 'n': enc(modulus), 'e': 'AQAB'}
            sent, behavior = [], ['ok']
            blocked, release = threading.Event(), threading.Event()
            class Provider(BaseHTTPRequestHandler):
                def log_message(self, *_): pass
                def reply(self, value, status=200):
                    raw = json.dumps(value).encode()
                    self.send_response(status); self.send_header('Content-Length', str(len(raw))); self.end_headers()
                    try: self.wfile.write(raw)
                    except (BrokenPipeError, ConnectionResetError): pass
                def do_GET(self):
                    if '/getUpdates' in self.path:
                        time.sleep(.2)
                        self.reply({'ok': True, 'result': []})
                    elif self.path.endswith('/keys'): self.reply({'keys': [jwk]})
                    else: self.reply({'issuer': issuer, 'jwks_uri': issuer + '/keys', 'id_token_signing_alg_values_supported': ['RS256']})
                def do_POST(self):
                    body = json.loads(self.rfile.read(int(self.headers.get('Content-Length', 0))))
                    if not self.path.endswith('/sendMessage'): return self.reply({'ok': True, 'result': True})
                    sent.append((time.monotonic(), body))
                    if behavior[0] == 'blocked': blocked.set(); release.wait(6)
                    if behavior[0] == '429':
                        behavior[0] = 'ok'
                        return self.reply({'ok': False, 'error_code': 429, 'description': 'Too Many Requests', 'parameters': {'retry_after': 3}}, 429)
                    if behavior[0] == '503': return self.reply({'ok': False, 'error_code': 503, 'description': 'temporary'}, 503)
                    if behavior[0] == 'permanent': return self.reply({'ok': False, 'error_code': 403, 'description': 'Forbidden: bot was blocked by the user'}, 403)
                    if behavior[0] == 'malformed':
                        behavior[0] = 'ok'
                        return self.reply({'ok': True, 'result': {}})
                    self.reply({'ok': True, 'result': {'message_id': len(sent)}})
            provider = serve(Provider)
            issuer = f'http://127.0.0.1:{provider.server_port}/issuer'
            fixtures = (ROOT / 'tests/support/notification_fixture.ts').read_text()
            modules = []
            for name, source in [('baseline', command(['git', 'show', f'{BASELINE}:workloads/train-bot/spacetimedb/src/index.ts']).decode()), ('candidate', (WORKLOAD / 'spacetimedb/src/index.ts').read_text())]:
                module = d / name
                (module / 'src').mkdir(parents=True)
                for file in ('package.json', 'package-lock.json', 'tsconfig.json'): shutil.copy2(WORKLOAD / 'spacetimedb' / file, module / file)
                (module / 'node_modules').symlink_to(WORKLOAD / 'spacetimedb/node_modules', target_is_directory=True)
                (module / 'src/index.ts').write_text(source + '\n' + (fixtures.split('export const fixtureNotificationDeadlines')[0] if name == 'baseline' else fixtures))
                command(['spacetime', 'build', '--module-path', str(module)])
                modules.append(module / 'dist/bundle.js')
            db_port, web_port = port(), port()
            db_url = f'http://127.0.0.1:{db_port}'
            db = launch(['spacetime', 'start', '--listen-addr', f'127.0.0.1:{db_port}', '--data-dir', str(d / 'database'), '--page_pool_max_size', '134217728', '--non-interactive'])
            wait(lambda: Browser(db_port).request('/v1/ping')[0] == 200 and db.poll() is None)
            cli_config = d / 'cli.toml'
            def publish(bundle, name, anonymous=False):
                args = ['spacetime'] + ([] if anonymous else [f'--config-path={cli_config}'])
                command(args + ['publish', '--server', db_url, '--no-config'] + (['--anonymous'] if anonymous else []) + ['--yes', '--js-path', str(bundle), '--delete-data=never', name], cwd=d)
            publish(modules[0], 'train-owner-fixture', True)
            identity = d / 'identity.ts'
            identity.write_text(f'''import {{writeFileSync}} from "node:fs";
import {{DbConnection}} from {json.dumps(str(WORKLOAD / 'web-client/src/generated/index.ts'))};
const conn=DbConnection.builder().withUri(process.argv[2]).withDatabaseName("train-owner-fixture")
.onConnect((c,_i,token)=>{{writeFileSync(process.argv[3],token,{{mode:0o600}});c.disconnect();}}).onConnectError(()=>process.exit(2)).build();
setTimeout(()=>{{conn.disconnect();process.exit(3);}},10000).unref();''')
            identity_js, token_file = d / 'identity.mjs', d / 'owner-token'
            command([str(WORKLOAD / 'web-client/node_modules/.bin/esbuild'), str(identity), '--bundle', '--platform=node', '--format=esm', f'--outfile={identity_js}'])
            command(['node', str(identity_js), db_url, str(token_file)])
            command(['spacetime', f'--config-path={cli_config}', 'login', '--token', token_file.read_text()], cwd=d)
            database = 'train-notification-fixture'
            publish(modules[0], database)
            def token(user=None):
                now = int(time.time())
                header = enc(json.dumps({'alg': 'RS256', 'kid': jwk['kid']}).encode())
                payload = enc(json.dumps({'iss': issuer, 'aud': ['train-bot-web'], 'sub': f'telegram:{user}' if user else 'service:train-bot', 'roles': ['train_user'] if user else ['train_service'], 'iat': now, 'exp': now + 300}).encode())
                signature = command(['openssl', 'dgst', '-sha256', '-sign', str(key)], input=(header + '.' + payload).encode())
                return header + '.' + payload + '.' + enc(signature)
            def call(name, args=(), user=None, expected=200):
                status, _, value = Browser(db_port).request(f'/v1/database/{database}/call/trainbot_{name}', 'POST', list(args), {'Authorization': 'Bearer ' + token(user)})
                assert status == expected, (name, status, value)
                if isinstance(value, bytes): value = value.decode()
                if isinstance(value, str):
                    try: return json.loads(value)
                    except ValueError: pass
                return value
            now = datetime.now(ZoneInfo('Europe/Riga'))
            old, future = (now - timedelta(hours=2)).isoformat(), (now + timedelta(hours=2)).isoformat()
            date = now.date().isoformat()
            stations = [{'id': v, 'name': n, 'normalizedKey': v} for v, n in [('riga', 'Rīga'), ('ogre', 'Ogre'), ('jelgava', 'Jelgava')]]
            trains = []
            for id, names in [('train-0', ['Rīga', 'Ogre']), ('reverse', ['Ogre', 'Rīga']), ('branch', ['Rīga', 'Jelgava'])]:
                trains.append({'id': id, 'serviceDate': date, 'fromStationName': names[0], 'toStationName': names[-1], 'departureAt': now.isoformat(), 'arrivalAt': future,
                    'stops': [{'stationId': n.lower().replace('ī', 'i'), 'stationName': n, 'seq': i + 1, 'departureAt': (now + timedelta(minutes=10 * i)).isoformat()} for i, n in enumerate(names)]})
            call('service_replace_schedule_batch', [date, 'fixture', json.dumps(stations), json.dumps(trains), True, True])
            people = {}
            for user in range(77, 89):
                people[user] = {'stableId': f'telegram:{user}', 'telegramUserId': str(user), 'nickname': 'fixture', 'createdAt': old, 'updatedAt': old, 'lastSeenAt': old,
                    'settings': {'alertsEnabled': user != 82, 'alertStyle': 'DISCREET' if user == 83 else 'DETAILED', 'language': 'LV' if user == 83 else 'EN', 'updatedAt': old}, 'favorites': [], 'mutes': [], 'subscriptions': []}
            for user, train in [(77, 'train-0'), (78, 'reverse'), (81, 'train-0'), (82, 'train-0'), (83, 'train-0'), (84, 'train-0'), (85, 'branch')]:
                people[user]['currentRide'] = {'trainInstanceId': train, 'boardingStationId': '', 'checkedInAt': old, 'autoCheckoutAt': future}
            people[81]['mutes'] = [{'trainInstanceId': 'train-0', 'mutedUntil': future, 'createdAt': old}]
            people[86]['subscriptions'] = [{'trainInstanceId': 'train-0', 'expiresAt': future, 'isActive': True, 'createdAt': old, 'updatedAt': old}]
            for user in (79, 87): people[user]['favorites'] = [{'fromStationId': 'riga', 'fromStationName': 'Rīga', 'toStationId': 'ogre', 'toStationName': 'Ogre', 'createdAt': old}]
            for person in people.values(): call('service_put_rider', [json.dumps(person)])
            call('service_put_rider', [json.dumps(dict(people[78], stableId='retired-fixture', telegramUserId='not-a-telegram-id'))])
            for user in (80, 87): call('service_upsert_route_checkin', [f'telegram:{user}', 'ogre', 'Ogre', json.dumps(['riga', 'ogre']), old, future])
            assert 'accepted report has no durable notification' in call('fixture_notification_report', ['baseline', 'report', 0, False], expected=500), 'baseline must fail at the absent durable enqueue'
            print('PASS pre-fix accepted report lacks durable notification', flush=True)
            before = call('service_get_rider', ['telegram:77'])
            publish(modules[1], database)
            assert call('service_get_rider', ['telegram:77']) == before
            call('fixture_notification_report', ['cutover', 'report', 0, False])
            assert call('service_next_notification_event')['event'] is None, 'unconfigured target must not mean disabled history'
            call('service_configure_notifications', ['-500'])
            assert json.loads(call('service_next_notification_event')['event']['snapshotJson'])['dumpChatId'] == '-500'
            assert call('fixture_notification_report', ['atomic', 'report', 0, False])['id'] == 'atomic'
            rows = lambda: call('fixture_notification_rows')
            assert len(rows()['events']) == 2
            assert 'fixture abort after report and notification' in call('fixture_notification_report', ['abort', 'report', 0, True], expected=500)
            assert not any(e['id'] == 'abort' for e in rows()['events'])
            print('PASS populated additive upgrade, accepted enqueue, and rollback', flush=True)
            # Existing native runtime probe substitutes only the Telegram endpoint.
            command(['cargo', 'build', '--locked', '--manifest-path', str(ROOT / 'Cargo.toml'), '--bins', '-j1'])
            built = command(['cargo', 'test', '--locked', '--manifest-path', str(ROOT / 'Cargo.toml'), '--lib', '--no-run', '--message-format=json', '-j1'])
            native = next(json.loads(line)['executable'] for line in built.splitlines() if json.loads(line).get('executable'))
            snapshot = {'source_version': 'fixture', 'trains': [{'id': t['id'], 'service_date': date, 'from_station': t['fromStationName'], 'to_station': t['toStationName'], 'departure_at': t['departureAt'], 'arrival_at': t['arrivalAt'], 'stops': [{'station_name': s['stationName'], 'seq': s['seq'], 'departure_at': s['departureAt']} for s in t['stops']]} for t in trains]}
            schedules = d / 'schedules'; schedules.mkdir(); (schedules / (date + '.json')).write_text(json.dumps(snapshot))
            secret = d / 'session-secret'; secret.write_text('disposable-session-secret-more-than32'); secret.chmod(0o600)
            fail_receipt = [False]
            class Proxy(BaseHTTPRequestHandler):
                def log_message(self, *_): pass
                def do_POST(self):
                    raw = self.rfile.read(int(self.headers.get('Content-Length', 0)))
                    if fail_receipt[0] and self.path.endswith('/trainbot_service_finish_notification'):
                        self.send_response(503); self.send_header('Content-Length', '0'); self.end_headers(); return
                    c = http.client.HTTPConnection('127.0.0.1', db_port, timeout=5)
                    try:
                        c.request('POST', self.path, raw, {'Authorization': self.headers.get('Authorization', ''), 'Content-Type': 'application/json'})
                        response = c.getresponse(); body = response.read()
                        self.send_response(response.status); self.send_header('Content-Length', str(len(body))); self.end_headers(); self.wfile.write(body)
                    finally: c.close()
            proxy = serve(Proxy)
            env = {'PATH': os.environ['PATH'], 'TZ': 'Europe/Riga', 'BOT_TOKEN': '123:disposable', 'SINGLE_INSTANCE_LOCK_PATH': str(d / 'owner.lock'),
                'SCHEDULE_DIR': str(schedules), 'TRAIN_RUNTIME_CACHE_PATH': str(d / 'cache.db'), 'SCRAPER_VIVI_GTFS_URL': f'http://127.0.0.1:{provider.server_port}/not-feed', 'REPORT_DUMP_CHAT_ID': '-500',
                'SCRAPER_EXECUTABLE': str(ROOT / 'target/debug/train-scrape'), 'SCRAPER_OUTPUT_DIR': str(schedules),
                'TRAIN_BUNDLE_EXECUTABLE': str(ROOT / 'target/debug/train-bundle'), 'TRAIN_WEB_BUNDLE_DIR': str(d / 'bundles'),
                'TRAIN_RUNTIME_SPACETIME_HOST': f'http://127.0.0.1:{proxy.server_port}', 'TRAIN_RUNTIME_SPACETIME_DATABASE': database,
                'TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE': str(key), 'TRAIN_RUNTIME_SPACETIME_OIDC_ISSUER': issuer, 'TRAIN_RUNTIME_SPACETIME_OIDC_AUDIENCE': 'train-bot-web',
                'TRAIN_RUNTIME_TEST_TELEGRAM': f'http://127.0.0.1:{provider.server_port}/botfixture', 'HTTP_TIMEOUT_SEC': '2', 'LONG_POLL_TIMEOUT': '0',
                'TRAIN_WEB_ENABLED': 'true', 'TRAIN_WEB_BIND_ADDR': '127.0.0.1', 'TRAIN_WEB_PORT': str(web_port), 'TRAIN_WEB_PUBLIC_BASE_URL': f'http://127.0.0.1:{web_port}',
                'TRAIN_WEB_SESSION_SECRET_FILE': str(secret), 'TRAIN_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE': str(key), 'TRAIN_WEB_SPACETIME_OIDC_ISSUER': issuer,
                'TRAIN_WEB_SPACETIME_HOST': db_url, 'TRAIN_WEB_SPACETIME_DATABASE': database, 'TRAIN_WEB_SPACETIME_OIDC_AUDIENCE': 'train-bot-web'}
            def start():
                service = launch([native, '--exact', 'runtime::tests::probe', '--ignored', '--nocapture'], env)
                wait(lambda: service.poll() is None and Browser(web_port).request('/api/v1/health')[0] == 200)
                return service
            def done(id):
                values = [v for v in rows()['deliveries'] if v['eventId'] == id]
                return values and all(v['status'] != 'pending' for v in values)
            service = start()
            wait(lambda: done('atomic') and done('cutover'))
            delivered = [v for v in rows()['deliveries'] if v['eventId'] == 'atomic']
            assert sorted(int(v['recipientId']) for v in delivered) == [-500, 77, 78, 79, 80, 83, 84, 87]
            assert all(v['status'] == 'sent' for v in delivered)
            count = len(sent)
            call('fixture_notification_report', ['atomic', 'report', 0, False])
            time.sleep(.5); assert len(sent) == count, 'completed report was queued again'
            stop(service)
            # At acceptance old choices are frozen; later opt-in adds nobody.
            call('fixture_notification_report', ['snapshot', 'station_sighting', 0, False])
            people[82]['settings']['alertsEnabled'] = True
            call('service_put_rider', [json.dumps(people[82])])
            people[77]['settings']['alertsEnabled'] = False
            call('service_put_rider', [json.dumps(people[77])])
            people[79]['mutes'] = [{'trainInstanceId': 'train-0', 'mutedUntil': future, 'createdAt': old}]
            call('service_put_rider', [json.dumps(people[79])])
            call('service_checkout_route_checkin', ['telegram:80'])
            people[84]['currentRide']['autoCheckoutAt'] = (datetime.now(timezone.utc) - timedelta(seconds=1)).isoformat()
            call('service_put_rider', [json.dumps(people[84])])
            service = start(); wait(lambda: done('snapshot'))
            snapshot_rows = [v for v in rows()['deliveries'] if v['eventId'] == 'snapshot']
            assert not any(v['recipientId'] == '82' for v in snapshot_rows)
            assert next(v for v in snapshot_rows if v['recipientId'] == '77')['status'] == 'expired'
            assert all(next(v for v in snapshot_rows if v['recipientId'] == str(user))['status'] == 'expired' for user in (79, 80, 84))
            reverse = [body for _, body in sent if body['chat_id'] == 78 and 'Platform' in body['text']][-1]
            assert 'status:view:reverse' in json.dumps(reverse), 'corridor sighting must link the recipient train'
            stop(service)
            call('fixture_notification_report', ['nearby', 'nearby', 0, False])
            service = start(); wait(lambda: done('nearby'))
            branch = [body for _, body in sent if body['chat_id'] == 85 and 'Platform' in body['text']][-1]
            assert 'status:view:branch' in json.dumps(branch), 'unmatched sighting must link the nearby recipient train'
            stop(service)
            # The original timestamp, not retry/startup time, owns warning expiry.
            call('fixture_notification_report', ['stale-train', 'report', 15 * 60000 + 1, False])
            call('fixture_notification_report', ['stale-station', 'station_sighting', 30 * 60000 + 1, False])
            service = start(); wait(lambda: done('stale-train') and done('stale-station'))
            for id in ('stale-train', 'stale-station'):
                values = [v for v in rows()['deliveries'] if v['eventId'] == id]
                assert all(v['status'] == ('sent' if v['watchKind'] == 'history' else 'expired') for v in values)
            print('PASS native audience/wording, receipt replay, frozen preferences, restart and stale-warning/history split', flush=True)
            # A slow provider must not delay a report response.
            browser = Browser(web_port)
            payload = enc(json.dumps({'user_id': 84, 'iat': int(time.time()), 'exp': int(time.time()) + 300, 'language': 'EN'}, separators=(',', ':')).encode())
            signature = enc(hmac.new(secret.read_bytes(), base64.urlsafe_b64decode(payload + '=' * (-len(payload) % 4)), hashlib.sha256).digest())
            browser.cookies['train_app_session'] = payload + '.' + signature
            behavior[0] = 'blocked'; release.clear(); blocked.clear()
            started = time.monotonic()
            status, _, value = browser.request('/api/v1/trains/train-0/reports', 'POST', {'signal': 'INSPECTION_ENDED'})
            assert status == 200 and value['accepted'] and time.monotonic() - started < 1, (status, value)
            assert blocked.wait(5)
            release.set(); behavior[0] = 'ok'
            wait(lambda: all(v['status'] != 'pending' for v in rows()['deliveries']))
            assert not any(v['recipientId'] == '84' and v['eventId'] == value['event']['id'] for v in rows()['deliveries']), 'reporter received their own alert'
            # Persist a global provider pause and resume it after restarting the owner.
            stop(service)
            behavior[0] = '429'
            call('fixture_notification_report', ['rate', 'station_sighting', 0, False])
            service = start()
            wait(lambda: any(v['eventId'] == 'rate' and v['attempts'] == 1 and not v['leaseUntil'] for v in rows()['deliveries']))
            last = sent[-1][0]; stop(service)
            call('fixture_notification_report', ['rate-new', 'station_sighting', 0, False])
            service = start(); time.sleep(.5)
            assert sent[-1][0] == last, 'new arrival/restart bypassed Telegram pause'
            wait(lambda: done('rate') and done('rate-new'))
            assert next(at for at, _ in sent if at > last) - last >= 2.9
            # Receipt persistence errors retry only the receipt, never the message.
            stop(service)
            fail_receipt[0] = True
            call('fixture_notification_report', ['receipt', 'report', 0, False])
            service = start()
            wait(lambda: any(v['eventId'] == 'receipt' and v['leaseUntil'] for v in rows()['deliveries']))
            time.sleep(.4); count = len(sent); time.sleep(2)
            assert len(sent) == count, 'receipt failure resent a message'
            fail_receipt[0] = False; wait(lambda: done('receipt'))
            stop(service)
            behavior[0] = 'permanent'
            call('fixture_notification_report', ['permanent', 'report', 0, False])
            service = start()
            wait(lambda: done('permanent'))
            assert all(v['status'] == 'failed' for v in rows()['deliveries'] if v['eventId'] == 'permanent')
            print('PASS prompt report response, persisted global429 pause, receipt-only retry and permanent rejection', flush=True)
            stop(service)
            behavior[0] = 'malformed'
            call('fixture_notification_report', ['malformed', 'report', 0, False])
            service = start(); wait(lambda: done('malformed')); stop(service)
            assert max(v['attempts'] for v in rows()['deliveries'] if v['eventId'] == 'malformed') == 2
            assert all(v['messageId'] for v in rows()['deliveries'] if v['eventId'] == 'malformed')
            assert call('fixture_notification_deadlines')['checks'] == 8
            print('PASS exact claim/pre-send/post-retry deadlines and uncapped history retries', flush=True)
            print(json.dumps({'notification_contracts': 'passed', 'populated_upgrade': True, 'live_messages': False}), flush=True)
        except Exception:
            for log in logs:
                log.flush(); log.seek(0); print(log.read()[-2500:])
            raise
        finally:
            release.set()
            for process in reversed(children):
                if process.poll() is None:
                    process.terminate()
                    try: process.wait(8)
                    except subprocess.TimeoutExpired: process.kill(); process.wait()
            for server in servers: server.shutdown(); server.server_close()
            for log in logs: log.close()


if __name__ == '__main__': main()
