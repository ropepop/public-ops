"""Compare the actual CLI with pinned, independently executed deployment policy."""
import copy
import json
from pathlib import Path
import random
import re
import subprocess
import tempfile

REPO = Path(__file__).resolve().parents[4]
BIN = REPO / 'tools/example.invalid/rust/target/release/arbuzas-tailscale-route'
BASELINE = '7d8d7f8e007696c42d77d2ca70724cc61f4c76c9'
PORT, HOST, TARGET = '24680', 'example.invalid', 'http://127.0.0.1:8080'

def block(source, name):
    body = source.split(name + '() {', 1)[1]
    return re.split(r'\n[a-zA-Z_][a-zA-Z0-9_]*\(\) \{', body, maxsplit=1)[0]

def main():
    source = subprocess.check_output(['git', 'show', BASELINE + ':tools/example.invalid/deploy.sh'], cwd=REPO, text=True)
    oracle = {}
    for service in ('qbittorrent', 'jellyfin'):
        publish = block(source, 'publish_remote_' + service + '_tailscale')
        name = 'rollback_release_before_qbittorrent' if service == 'qbittorrent' else 'remove_remote_jellyfin_tailscale_route'
        rollback = block(source, name)
        bodies = lambda value: re.findall(r"python3 - [^\n]* <<'PY'\n(.*?)\nPY", value, re.S)
        pre, post = bodies(publish)
        classify, remove = bodies(rollback)
        label = 'qBittorrent Tailscale route preserves HTTPS :10000' if service == 'qbittorrent' else 'Jellyfin exact Tailscale route and existing routes'
        validate = re.findall(r"python3 - [^\n]* <<'PY'\n(.*?)\nPY", source.split('"' + label + '"', 1)[1], re.S)[0]
        for command, code in [('pre', pre), ('post', post), ('classify', classify), ('remove', remove), ('validate', validate)]:
            for key, value in {f'ARBUZAS_{service.upper()}_TAILSCALE_HTTPS_PORT': PORT,
                               f'ARBUZAS_{service.upper()}_TAILSCALE_HOSTNAME': HOST,
                               f'ARBUZAS_{service.upper()}_' + ('WEBUI_PORT' if service == 'qbittorrent' else 'HOST_PORT'): '8080'}.items():
                code = code.replace('${' + key + '}', value)
            if service == 'jellyfin':
                code = code.replace('${ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT}', '24681')
            oracle[service, command] = code
    exact = {'TCP': {PORT: {'HTTPS': True}, '10000': {'HTTPS': True}},
             'Web': {HOST + ':' + PORT: {'Handlers': {'/': {'Proxy': TARGET}}},
                     HOST + ':10000': {'Handlers': {'/': {'Proxy': 'http://127.0.0.1:10000'}}}},
             'AllowFunnel': {HOST + ':10000': False}}
    absent = copy.deepcopy(exact)
    exact['TCP']['24681'] = {'HTTPS': True}
    absent['TCP']['24681'] = {'HTTPS': True}
    del absent['TCP'][PORT]
    del absent['Web'][HOST + ':' + PORT]
    documents = [{}, absent, exact]
    randomizer = random.Random(46)
    for _ in range(70):
        value = copy.deepcopy(randomizer.choice([absent, exact]))
        mutations = [lambda d: d['TCP'].update({PORT: {'HTTPS': False}}),
                     lambda d: d['TCP'].update({PORT: {'TCPForward': 'localhost:123'}}),
                     lambda d: d['Web'].update({'foreign.fixture:' + PORT: {'Handlers': {'/': {'Proxy': TARGET}}}}),
                     lambda d: d['Web'].update({HOST + ':' + PORT: {'Handlers': {'/': {'Proxy': TARGET + '1'}}}}),
                     lambda d: d['AllowFunnel'].update({HOST + ':' + PORT: True}),
                     lambda d: d['TCP'].update({'10000': {'HTTPS': False}}),
                     lambda d: d['Web'].update({'other.fixture:30001': {'Handlers': {'/': {'Proxy': 'http://other/'}}}})]
        for change in randomizer.sample(mutations, randomizer.randrange(1, 4)):
            change(value)
        documents.append(value)
    checks = 0
    with tempfile.TemporaryDirectory(prefix='tailscale-route-e2e-') as directory:
        root = Path(directory)
        before, after, script = root / 'before.json', root / 'after.json', root / 'oracle.py'
        for service in ('qbittorrent', 'jellyfin'):
            for value in documents:
                before.write_text(json.dumps(value))
                script.write_text(oracle[service, 'classify'])
                old = subprocess.run(['python3', script, before], capture_output=True)
                new = subprocess.run([BIN, 'classify', PORT, HOST, TARGET, before], capture_output=True)
                assert (old.returncode, old.stdout) == (new.returncode, new.stdout), (service, value, old.stdout, new.stdout)
                checks += 1
                script.write_text(oracle[service, 'validate'])
                old = subprocess.run(['python3', script, before], capture_output=True)
                new = subprocess.run([BIN, 'validate', service, PORT, HOST, TARGET, before, '24681'], capture_output=True)
                assert (old.returncode == 0) == (new.returncode == 0), (service, 'validate', value, old.stderr, new.stderr)
                checks += 1
            pairs = [(absent, exact), (exact, absent), (exact, exact), (absent, absent)]
            pairs += [(copy.deepcopy(exact), value) for value in documents]
            pairs += [(value, copy.deepcopy(exact)) for value in documents]
            for command in ('pre', 'post', 'remove'):
                for original, current in pairs:
                    before.write_text(json.dumps(original)); after.write_text(json.dumps(current))
                    for owned in ('0', '1') if command == 'remove' else ('0',):
                        script.write_text(oracle[service, command].replace('${remove_managed_route}', owned))
                        old = subprocess.run(['python3', script, before, after], capture_output=True)
                        args = [BIN, command, service, PORT, HOST, TARGET, before, after]
                        if command == 'remove': args.append(owned)
                        new = subprocess.run(args, capture_output=True)
                        assert (old.returncode == 0) == (new.returncode == 0), (service, command, owned, original, current, old.stderr, new.stderr)
                        checks += 1
        for malformed in ('[]', 'null', '{', '{"TCP":null}', '{"Web":[]}'):
            before.write_text(malformed)
            assert subprocess.run([BIN, 'classify', PORT, HOST, TARGET, before], capture_output=True).returncode != 0
            checks += 1
        before.write_text(json.dumps(exact))
        assert subprocess.run([BIN, 'exact', PORT, HOST, TARGET, '-'], input=before.read_bytes(), capture_output=True).returncode == 0
        assert subprocess.run([BIN, 'absent', PORT, HOST, TARGET, before], capture_output=True).returncode != 0
        assert subprocess.run([BIN, '--help'], capture_output=True).returncode == 0
        checks += 3
    print(f'PASS {checks} independent executable Tailscale route comparisons/CLI cases; no live route mutation')

if __name__ == '__main__': main()
