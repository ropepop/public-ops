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
import shutil
import stat
import shlex
import sys


ROOT = Path('/releases/caller-fixture')
SOURCE = ROOT / 'infra/example.invalid/tiny-vless'
QUERIES = Path('/caller-queries')
EVENTS = Path('/caller-events')


def write(path, content, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content)
    path.chmod(mode)


def full_cli_denials(deploy, validator):
    """The complete rollback CLI must admit its target before changing live state."""
    base=Path('/releases/full-cli-fixture');base.mkdir()
    releases=base/'releases';releases.mkdir()
    accepted=releases/'accepted';accepted.mkdir()
    (accepted/'release.env').write_text('SYNTHETIC=preserved\n');(accepted/'release.env').chmod(0o640)
    current=base/'current';current.symlink_to(accepted)
    service=base/'service-state';service.write_text('running fixture service\n')
    retired=releases/'retired';(retired/'infra/example.invalid/tiny-vless').mkdir(parents=True)
    (retired/'infra/example.invalid/tiny-vless/manage.py').write_text('raise SystemExit(99)\n')
    broken=releases/'corrupt';shutil.copytree('/fixture/go-release',broken)
    (broken/'generated/native/tiny-vless-binaries.sha256').write_text('corrupt receipt\n')
    adapters=base/'bin';adapters.mkdir();effects=base/'effects';effects.write_text('')
    for name in ('go','make','scp','curl','docker','systemctl'):
        content='#!/bin/sh\nexit 0\n' if name in ('go','make') else '#!/bin/sh\nprintf "%s\\n" '+shlex.quote(name)+' >> '+shlex.quote(str(effects))+'\nexit 91\n'
        write(adapters/name,content,0o755)
    write(adapters/'ssh','#!/bin/sh\nexec /bin/bash -s\n',0o755)
    settings=base/'settings.env'
    settings.write_text('\n'.join(key+'='+shlex.quote(str(value)) for key,value in {
        'REMOTE_RELEASES_ROOT':releases,'REMOTE_CURRENT_LINK':current,
        'DEPLOYMENT_VALIDATE_LOCAL_TOOL':validator,'ARBUZAS_HOST':'fixture.invalid','ARBUZAS_USER':'root',
        'DEPLOYMENT_TIMING_REPORTER':base/'absent-reporter',
    }.items())+'\n')
    before=(current.readlink(),(accepted/'release.env').read_bytes(),stat.S_IMODE((accepted/'release.env').stat().st_mode),service.read_bytes())
    for target in ('missing','retired','corrupt'):
        result=subprocess.run(['bash',str(deploy),'rollback','--services','tiny_vless','--validation-profile','standard','--release-id',target,'--env-file',str(settings)],
            env=dict(os.environ,USER=os.environ.get('USER','root'),PATH=str(adapters)+':'+os.environ['PATH']),capture_output=True,timeout=15)
        assert result.returncode != 0 and not result.stdout, (target,result.stdout,result.stderr)
        after=(current.readlink(),(accepted/'release.env').read_bytes(),stat.S_IMODE((accepted/'release.env').stat().st_mode),service.read_bytes())
        assert before==after and not effects.read_text(), (target, 'rollback denied after an effect', result.stderr)
        assert b'Tiny-VLESS' in result.stderr or target=='missing', (target,result.stderr)
    return 3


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
    manifest = ROOT / 'tools/example.invalid/go/Makefile'
    write(native, owner.replace('OWNER', "'native'"), 0o755)
    write(legacy, owner.replace('OWNER', "'historical'"))
    write(SOURCE / 'docker-compose.yml', 'services:\n  3xui:\n    image: fixture/vpn@sha256:' + 'a' * 64 + '\n')
    write(manifest, 'OPS_PROGRAMS := tiny-vless-manager tiny-vless-host-policy\n')

    def invoke(action='validate', source=SOURCE, fail_query=0, fail_prepare=0):
        QUERIES.write_text(''); EVENTS.write_text('')
        env = dict(os.environ, CALLER_FAIL_QUERY=str(fail_query), CALLER_FAIL_PREPARE=str(fail_prepare))
        result = subprocess.run(['bash', '-c', harness, 'fixture', action, str(source)], env=env,
                                capture_output=True, timeout=5)
        return result.returncode, result.stdout, EVENTS.read_text().splitlines()

    count = 0
    for kind in ('native',):
        for action in ('adopt', 'deploy', 'validate', 'rollback', 'abort', 'commit'):
            code, output, events = invoke(action)
            args = [action, '--source-dir', str(SOURCE)]
            if action == 'deploy': args.append('--defer-rollback')
            if action == 'validate': args += ['--level', 'full']
            assert code == 0 and json.loads(output) == dict(owner=kind, argv=args)
            assert events == (['prepare', 'execute'] if kind == 'native' else ['execute'])
            count += 1
    manifest.unlink()
    for action in ('adopt', 'deploy', 'validate', 'rollback', 'abort', 'commit'):
        code, output, events = invoke(action)
        assert code != 0 and not output and not events
        count += 1
    write(manifest, 'OPS_PROGRAMS := tiny-vless-manager tiny-vless-host-policy\n')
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
    count+=full_cli_denials(Path(sys.argv[1]),Path(sys.argv[2]))
    print(f'manager_caller_journeys={count} all_passed=true six_actions_native_legacy_denied=true transport_preparation_fail_closed=true live_vpn_mutated=false')


if __name__ == '__main__':
    main()
