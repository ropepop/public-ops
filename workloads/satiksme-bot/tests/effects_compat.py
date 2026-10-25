#!/usr/bin/env python3
"""Current claims, effect requests, retry receipts and batch decisions."""
import copy
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[1]


def command(args, **kwargs):
    result = subprocess.run(args, capture_output=True, timeout=240, **kwargs)
    if result.returncode:
        raise AssertionError(result.stderr.decode()[-5000:] + result.stdout.decode()[-1000:])
    return result.stdout


def build(prepared=None):
    if prepared is not None:return Path(prepared).resolve(strict=True)
    from build_probes import build as current
    return current('effects')


def env(host, database, key, issuer='effects-fixture'):
    return {'PATH': os.environ['PATH'], 'HTTP_PROXY': 'http://127.0.0.1:1', 'HTTPS_PROXY': 'http://127.0.0.1:1', 'NO_PROXY': '127.0.0.1,localhost',
            'SATIKSME_WEB_ENABLED': 'false', 'SATIKSME_CHAT_ANALYZER_ENABLED': 'true', 'SATIKSME_CHAT_ANALYZER_API_ID': '123456', 'SATIKSME_CHAT_ANALYZER_API_HASH': 'disposable-hash', 'SATIKSME_CHAT_ANALYZER_CHAT_ID': 'channel:55', 'SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY': 'disposable-key', 'HTTP_TIMEOUT_SEC': '2',
            'SATIKSME_RUNTIME_SPACETIME_ENABLED': 'true', 'SATIKSME_RUNTIME_SPACETIME_HOST': host, 'SATIKSME_RUNTIME_SPACETIME_DATABASE': database, 'SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE': str(key), 'SATIKSME_RUNTIME_SPACETIME_OIDC_ISSUER': issuer, 'SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE': 'spacetimedb'}


def invoke(executable, query, environment):
    args = [str(executable), '-test.run=^TestEffectsProbe$']
    result = command(args, input=(json.dumps(query) + '\n').encode(), env=environment)
    try:
        return json.loads(result)
    except ValueError:
        raise AssertionError(('invalid probe output', str(executable), result.decode()[:2000]))


def main():
    native = build()
    requests, plan = [], []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def do_POST(self):
            body = self.rfile.read(int(self.headers['Content-Length']))
            requests.append((self.path.rsplit('/', 1)[-1], json.loads(body)))
            response = plan.pop(0) if plan else {}
            if response == 'lostACK':
                self.close_connection = True
                return
            status, value = response if isinstance(response, tuple) else (200, response)
            raw = (value if isinstance(value, str) else json.dumps(value)).encode()
            self.send_response(status)
            self.send_header('Content-Length', str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    server.daemon_threads = True
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    checks = 0
    try:
        with tempfile.TemporaryDirectory(prefix='satiksme-effects-') as tmp:
            key = Path(tmp) / 'key.pem'
            command(['openssl', 'genrsa', '-out', str(key), '2048'])
            key.chmod(0o600)
            environment = env(f'http://127.0.0.1:{server.server_port}', 'effects-fixture', key)

            def compare(query, responses=(), error=False):
                nonlocal checks
                requests.clear()
                plan[:] = copy.deepcopy(responses)
                result = invoke(native, query, environment)
                calls = copy.deepcopy(requests)
                assert not plan, ('unused replies', query, plan, calls)
                assert ('error' in result) == error, (query, result)
                assert all(name.startswith('satiksmebot_') for name, _ in calls), calls
                checks += 1
                return result, calls

            votes, count = {'votes': []}, {'count': 0}
            vehicle = {'mode': 'bus', 'routeLabel': '3', 'direction': 'A', 'liveRowId': 'PRIVATE-ROW'}
            area = {'latitude': 56.95, 'longitude': 24.12, 'radiusMeters': 100, 'description': 'derived area'}
            for operation, extra, list_field in [('submitStop', {'stop': ' alpha '}, 'sightings'), ('submitVehicle', {'input': vehicle}, 'sightings'), ('submitArea', {'input': area}, 'reports')]:
                query = dict(operation=operation, user=77, options={'source': 'telegram_chat', 'idempotencyId': ' exact-action ', 'idempotencySince': '2026-09-29T12:00:00Z'}, **extra)
                before = [{list_field: []}] + ([] if operation == 'submitStop' else [{list_field: []}])
                responses = before + [votes, count, votes, {'deduped': False}]
                result, calls = compare(query, responses)
                item = result['value']['item']
                assert item['id'] == 'exact-action'
                written = calls[-1][1]
                assert json.loads(written[2])['source'] == 'telegram_chat'
                # Replayed source returns the original target even after caller regrouping.
                result, calls = compare(query, [{list_field: [item]}])
                assert result['value']['reconciled'] and len(calls) == 1
                for boundary in ['lostACK', (503, 'write rejected')]:
                    result, calls = compare(query, before + [votes, count, votes, boundary, {list_field: [item]}])
                    assert result['value']['reconciled']
                    assert sum('record_' in path for path, _ in calls) == 1
                compare(query, before + [votes, count, votes, 'lostACK', {list_field: []}], True)
                hidden = dict(query, options=dict(query['options'], hidden=True))
                result, calls = compare(hidden, before + [{}])
                assert json.loads(calls[-1][1][0])['hidden'] and all('vote' not in path for path, _ in calls)
                for key_value in [' channel:55:42 ', 'snow雪\x00<&>']:
                    keyed = dict(hidden, options={'hidden': True, 'idempotencyKey': key_value})
                    result, _ = compare(keyed, before + [{}])
                    assert len(result['value']['item']['id']) == 24
                future = dict(hidden, options=dict(hidden['options'], idempotencySince='2099-01-01T00:00:00Z'))
                _, calls = compare(future, before + [{}])
                assert calls[0][1][0] == '1970-01-01T00:00:00Z'
            compare({'operation': 'committed', 'ids': [' ', '']})
            result, _ = compare({'operation': 'committed', 'ids': [' action-a ', 'action-a', 'action-b']}, [{'events': [{'id': ' action-a '}, {'id': 'unrelated'}]}])
            assert result['value'] == ['action-a']
            summary = {'summary': {'id': 'stop:alpha', 'scope': 'stop'}}
            for source in ['', 'telegram_chat', 'map_report', 'other']:
                responses = [summary, votes] + ([count, count] if source in ('', 'telegram_chat') else []) + [votes, {}, votes]
                compare({'operation': 'vote', 'user': 77, 'incident': 'stop:alpha', 'value': 'ONGOING', 'source': source, 'eventId': 'same-event'}, responses)
            message = {'id': 'channel:55:10', 'chatId': 'channel:55', 'messageId': 10, 'senderId': 77, 'text': 'kontrole alpha', 'messageDate': '2026-09-29T12:59:00Z', 'receivedAt': '2026-09-29T13:00:00Z'}
            candidates = {'stops': [{'id': 'alpha', 'name': 'Alpha', 'score': 20}], 'vehicles': [], 'incidents': []}
            items = [{'Message': message, 'Candidates': candidates}]
            report = {'id': 'report-1', 'action': 'sighting', 'targetType': 'stop', 'targetId': 'alpha', 'confidence': .95, 'sourceMessageIds': [10]}
            query = {'operation': 'evaluate', 'items': items, 'decision': {'reports': [report]}, 'batchId': 'batch-fixed', 'dryRun': True, 'minimum': .82}
            result, _ = compare(query, [count])
            assert result['value']['stats']['wouldApply'] == 1
            live = dict(query, dryRun=False)
            responses = [count, {}, {'sightings': []}, votes, count, votes, {'deduped': False}]
            result, calls = compare(live, responses)
            outcome = result['value']['outcomes']['10']
            assert outcome['status'] == 'applied' and outcome['appliedActionId'].startswith('chat-action-')
            assert calls[1][0].endswith('mark_chat_analyzer_message_processed')
            assert calls[1][1][3] == outcome['appliedActionId']
            assert json.loads(calls[1][1][2])['processingAttempt'] == 1
            # A partial group claim fails before any public mutation; its ID survives.
            group = copy.deepcopy(live)
            second = copy.deepcopy(items[0]);second['Message'].update(id='channel:55:11', messageId=11)
            group['items'].append(second);group['decision']['reports'][0]['sourceMessageIds'] = [11, 10]
            result, calls = compare(group, [count, {}, (503, 'claim failed')])
            assert result['value']['outcomes']['10']['status'] == 'pending' and len(calls) == 3
            assert result['value']['outcomes']['10']['appliedActionId'] == result['value']['outcomes']['11']['appliedActionId']
            expiry = dict(live, maxAge=60_000_000_000, effectNow='2026-09-29T13:00:00.000000001Z')
            result, calls = compare(expiry, [count, {}])
            assert result['value']['stats']['expired'] == 1 and len(calls) == 2
            # Definitive rejection clears the claim; ambiguous errors preserve it.
            for write, expected in [({'deduped': True}, 'uncertain'), ('lostACK', 'pending')]:
                result, _ = compare(live, [count, {}, {'sightings': []}, votes, count, votes, write, {'sightings': []}])
                outcome = result['value']['outcomes']['10']
                assert outcome['status'] == expected and bool(outcome['appliedActionId']) == (expected == 'pending')
            for confidence in [.0, .8, .82, .95]:
                changed = copy.deepcopy(query);changed['decision']['reports'][0]['confidence'] = confidence
                compare(changed, [count] if confidence >= .82 else [])
            for action in ['ignore', 'cleared', 'bad', 'notice', 'confirmation']:
                changed = copy.deepcopy(query);changed['decision']['reports'][0]['action'] = action
                compare(changed, [count] if action in ('notice', 'confirmation') else [])
            # Genuine report-reference voting has its distinct grounding and threshold.
            second = copy.deepcopy(items[0]);second['Message'].update(id='channel:55:11', messageId=11, senderId=88, text='clean', replyToMessageId=10)
            voted = copy.deepcopy(query);voted['items'].append(second)
            voted['decision']['votes'] = [{'action': 'confirmation', 'targetType': 'report', 'targetId': 'report-1', 'confidence': .91, 'sourceMessageIds': [11]}]
            compare(voted, [count, count])
            for target in ['missing', 'report-1']:
                changed = copy.deepcopy(voted);changed['items'][1]['Message']['replyToMessageId'] = 0;changed['items'][1]['Candidates'] = {};changed['decision']['votes'][0]['targetId'] = target
                compare(changed, [count])
            # Omitted fallback uses real candidate scores and suppresses nearby repeats.
            fallback = dict(query, decision={})
            compare(fallback, [count])
            rng = random.Random(829)
            for _ in range(80):
                changed = copy.deepcopy(query)
                changed['items'][0]['Message']['senderId'] = rng.choice([0, -1, 77])
                changed['decision']['reports'][0]['confidence'] = rng.choice([.1, .8, .82, .94])
                changed['decision']['reports'][0]['targetId'] = rng.choice(['alpha', 'missing'])
                valid = changed['items'][0]['Message']['senderId'] > 0 and changed['decision']['reports'][0]['confidence'] >= .82 and changed['decision']['reports'][0]['targetId'] == 'alpha'
                compare(changed, [count] if valid else [])
            print(f'PASS {checks} current effect request and outcome contracts, claims, source votes, lost acknowledgements, expiry, grouping, grounded votes and fallback')
    finally:
        server.shutdown();server.server_close();thread.join()


if __name__ == '__main__':
    main()
