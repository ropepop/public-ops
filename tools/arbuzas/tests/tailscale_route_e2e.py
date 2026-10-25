"""Current route CLI contracts against owned documents; no live route mutation."""
import copy
import json
from pathlib import Path
import subprocess
import tempfile

REPO = Path(__file__).resolve().parents[3]
BIN = REPO / 'tools/example.invalid/go/bin/arbuzas-tailscale-route-native'
PORT, HOST, TARGET = '24680', 'example.invalid', 'http://127.0.0.1:8080'


def main():
    exact = {'TCP': {PORT: {'HTTPS': True}, '10000': {'HTTPS': True}, '24681': {'HTTPS': True}},
             'Web': {HOST + ':' + PORT: {'Handlers': {'/': {'Proxy': TARGET}}},
                     HOST + ':10000': {'Handlers': {'/': {'Proxy': 'http://127.0.0.1:10000'}}}},
             'AllowFunnel': {HOST + ':10000': False}}
    absent = copy.deepcopy(exact)
    del absent['TCP'][PORT]
    del absent['Web'][HOST + ':' + PORT]
    checks = 0
    with tempfile.TemporaryDirectory(prefix='tailscale-route-e2e-') as directory:
        root = Path(directory)
        before, after = root / 'before.json', root / 'after.json'

        def call(command, original, current=None, service='jellyfin', owned='0', allowed=True, output=None):
            nonlocal checks
            before.write_text(json.dumps(original))
            if current is not None:
                after.write_text(json.dumps(current))
            args = [BIN, command]
            if command in ('pre', 'post', 'remove', 'validate'):
                args.append(service)
            args += [PORT, HOST, TARGET, before]
            if current is not None:
                args.append(after)
            if command == 'remove': args.append(owned)
            if command == 'validate': args.append('24681')
            snapshot = {p.name: p.read_bytes() for p in root.iterdir()}
            result = subprocess.run(args, capture_output=True, timeout=5)
            assert (result.returncode == 0) == allowed, (command, service, original, current, result.stderr)
            if output is not None: assert result.stdout == output, result.stdout
            assert {p.name: p.read_bytes() for p in root.iterdir()} == snapshot, 'route check mutated inputs'
            checks += 1

        call('classify', {}, output=b'absent\n')
        call('classify', absent, output=b'absent\n')
        call('classify', exact, output=b'exact\n')
        call('exact', exact)
        call('exact', absent, allowed=False)
        call('absent', absent)
        call('absent', exact, allowed=False)
        for mutation in [
            lambda d: d['TCP'].update({PORT: {'HTTPS': False}}),
            lambda d: d['TCP'].update({PORT: {'TCPForward': 'localhost:123'}}),
            lambda d: d['Web'].update({HOST + ':' + PORT: {'Handlers': {'/': {'Proxy': TARGET + '1'}}}}),
            lambda d: d['Web'].update({'foreign.fixture:' + PORT: {'Handlers': {'/': {'Proxy': TARGET}}}}),
        ]:
            conflict = copy.deepcopy(exact); mutation(conflict)
            call('classify', conflict, output=b'conflict\n')
            call('exact', conflict, allowed=False)
            call('pre', conflict, conflict, allowed=False)
        for service in ('qbittorrent', 'jellyfin'):
            call('validate', exact, service=service)
            call('validate', absent, service=service, allowed=False)
            missing_https = copy.deepcopy(exact); del missing_https['TCP']['10000']; del missing_https['Web'][HOST + ':10000']
            call('validate', missing_https, service=service, allowed=False)
            call('pre', absent, absent, service=service)
            call('pre', absent, exact, service=service, allowed=False)
            call('post', absent, exact, service=service)
            call('post', exact, absent, service=service, allowed=False)
            call('remove', exact, absent, service=service, owned='1')
            call('remove', exact, exact, service=service, owned='1', allowed=False)
            call('remove', exact, exact, service=service, owned='0')
            call('remove', exact, absent, service=service, owned='0', allowed=False)
            changed = copy.deepcopy(exact); changed['TCP']['10000'] = {'HTTPS': False}
            call('post', exact, changed, service=service, allowed=False)
        foreign = copy.deepcopy(exact); foreign['TCP']['30001'] = {'HTTPS': True}
        call('post', exact, foreign, service='jellyfin', allowed=False)
        funnel = copy.deepcopy(exact); funnel['AllowFunnel'][HOST + ':' + PORT] = True
        call('classify', funnel, output=b'exact\n')
        call('post', exact, funnel, service='jellyfin', allowed=False)
        missing_qbit = copy.deepcopy(exact); del missing_qbit['TCP']['24681']
        call('validate', missing_qbit, service='jellyfin', allowed=False)
        for malformed in ('[]', 'null', '{', '{"TCP":null}', '{"Web":[]}'):
            before.write_text(malformed)
            assert subprocess.run([BIN, 'classify', PORT, HOST, TARGET, before], capture_output=True).returncode != 0
            checks += 1
        assert subprocess.run([BIN, 'exact', PORT, HOST, TARGET, '-'], input=json.dumps(exact).encode(), capture_output=True).returncode == 0
        assert subprocess.run([BIN, '--help'], capture_output=True).returncode == 0
        checks += 2
    print(f'PASS {checks} current Tailscale route CLI contracts; no live route mutation')


if __name__ == '__main__': main()
