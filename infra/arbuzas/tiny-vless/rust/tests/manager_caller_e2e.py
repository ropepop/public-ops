#!/usr/bin/env python3
"""Exercise the real deployment caller against disposable source owners.

The SSH adapter executes the actual source query locally. Controlled failures
prove that a broken transport or failed native preparation cannot select Python.
The cache helper and database owner have their separate executable fixtures.
"""
import json
import os
from pathlib import Path
import subprocess
import sys


ROOT = Path('/releases/caller-fixture')
SOURCE = ROOT / 'infra/example.invalid/tiny-vless'
QUERIES = Path('/caller-queries')
EVENTS = Path('/caller-events')


def write(path, content, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content)
    path.chmod(mode)


def main():
    assert Path('/tiny-vless-manager-fixture-only').is_file(), 'requires marked disposable root'
    deploy = Path(sys.argv[1]).read_text()
    start = deploy.index('run_remote_tiny_vless_manager_at_source() {')
    end = deploy.index('\nrun_remote_tiny_vless_manager() {', start)
    function = deploy[start:end]
    harness = '''set -euo pipefail
shell_quote() { printf '%q' "$1"; }
remote_shell() {
  printf '%s\\n' query >> /caller-queries
  local ordinal
  ordinal=$(wc -l < /caller-queries)
  if [[ "$ordinal" == "${CALLER_FAIL_QUERY:-0}" ]]; then return 71; fi
  bash -ec "$1"
}
prepare_remote_tiny_vless_native_at_source() {
  printf '%s\\n' prepare >> /caller-events
  [[ "${CALLER_FAIL_PREPARE:-0}" == 0 ]] || return 73
}
remote_root_command() {
  [[ "$2" == 1 ]] || return 79
  printf '%s\\n' execute >> /caller-events
  bash -ec "$1"
}
docker() {
  if [[ "$1" == compose ]]; then printf '%s\n' 'fixture/vpn@sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
  elif [[ "$1 $2" == 'image inspect' ]]; then return 0;
  else return 90; fi
}
export -f docker
'''+function+'\nrun_remote_tiny_vless_manager_at_source "$1" "$2" full\n'
    owner = "#!/usr/bin/env python3\nimport json,sys\nprint(json.dumps({'owner':OWNER,'argv':sys.argv[1:]}))\n"
    native = ROOT / 'generated/native/tiny-vless-manager'
    legacy = SOURCE / 'manage.py'
    manifest = SOURCE / 'rust/Cargo.toml'
    write(native, owner.replace('OWNER', "'native'"), 0o755)
    write(legacy, owner.replace('OWNER', "'historical'"))
    write(SOURCE / 'docker-compose.yml', 'services:\n  3xui:\n    image: fixture/vpn@sha256:' + 'a' * 64 + '\n')
    write(manifest, '[package]\nname="fixture"\n')

    def invoke(action='validate', source=SOURCE, fail_query=0, fail_prepare=0):
        QUERIES.write_text(''); EVENTS.write_text('')
        env = dict(os.environ, CALLER_FAIL_QUERY=str(fail_query), CALLER_FAIL_PREPARE=str(fail_prepare))
        result = subprocess.run(['bash', '-c', harness, 'fixture', action, str(source)], env=env,
                                capture_output=True, timeout=5)
        return result.returncode, result.stdout, EVENTS.read_text().splitlines()

    count = 0
    for kind in ('native', 'historical'):
        if kind == 'historical': manifest.unlink()
        for action in ('adopt', 'deploy', 'validate', 'rollback', 'abort', 'commit'):
            code, output, events = invoke(action)
            args = [action, '--source-dir', str(SOURCE)]
            if action == 'deploy': args.append('--defer-rollback')
            if action == 'validate': args += ['--level', 'full']
            assert code == 0 and json.loads(output) == dict(owner=kind, argv=args)
            assert events == (['prepare', 'execute'] if kind == 'native' else ['execute'])
            count += 1
    write(manifest, '[package]\nname="fixture"\n')
    for ordinal in (1, 2):
        code, output, events = invoke(fail_query=ordinal)
        assert code == 71 and not output and not events
        count += 1
    code, output, events = invoke(fail_prepare=1)
    assert code == 73 and not output and events == ['prepare']
    count += 1
    saved = manifest.read_text(); manifest.unlink()
    target = ROOT / 'manifest-target'; write(target, saved)
    for variant in ('symlink', 'dangling', 'directory'):
        if variant == 'symlink': manifest.symlink_to(target)
        elif variant == 'dangling': manifest.symlink_to(ROOT / 'missing-target')
        else: manifest.mkdir()
        code, output, events = invoke()
        assert code != 0 and not output and not events
        if variant == 'directory': manifest.rmdir()
        else: manifest.unlink()
        count += 1
    write(manifest, saved)
    binary = native.read_text(); native.unlink()
    code, output, events = invoke()
    assert code != 0 and not output and events == ['prepare', 'execute']
    write(native, binary, 0o755); count += 1
    alias = Path('/releases/caller-current'); alias.symlink_to(ROOT)
    code, output, events = invoke(source=alias / 'infra/example.invalid/tiny-vless')
    assert code == 0 and json.loads(output)['argv'][2] == str(SOURCE)
    assert events == ['prepare', 'execute']; count += 1
    code, output, events = invoke(source=ROOT / 'absent/infra/example.invalid/tiny-vless')
    assert code != 0 and not output and not events; count += 1
    print(f'manager_caller_journeys={count} all_passed=true six_actions_native_historical=true transport_preparation_fail_closed=true live_vpn_mutated=false')


if __name__ == '__main__':
    main()
