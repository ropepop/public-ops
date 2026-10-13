#!/usr/bin/env python3
"""Real canonical SSH and archive extraction, only owned disposable releases."""
import hashlib
import os
from pathlib import Path
import re
import shlex
import subprocess
import tempfile

REPO = Path(__file__).resolve().parents[4]
HOST = 'user@example.invalid'
CURRENT = (REPO/'tools/example.invalid/deploy.sh').read_text()
FROZEN = subprocess.check_output(['git','show','be01e299:tools/example.invalid/deploy.sh'],cwd=REPO,text=True)

def function(source, name):
    start = source.index(name+'() {')
    end = re.search(r'^\w+\(\) \{|^while \(\(',source[start+len(name)+5:],re.M)
    return source[start:start+len(name)+5+end.start()] if end else source[start:]

def ssh(script):
    return subprocess.check_output(['ssh','-T',HOST,'bash -se'],input=script.encode(),stderr=subprocess.PIPE)

remote = ssh('umask 077; mktemp -d /tmp/release-owner-e2e.XXXXXXXX\n').decode().strip()
assert re.fullmatch(r'/tmp/release-owner-e2e\.[A-Za-z0-9]+',remote)
q=shlex.quote
checks=0
def check(value, message):
    global checks
    assert value,message
    checks+=1

try:
    with tempfile.TemporaryDirectory(prefix='release-owner-local.') as raw:
        local=Path(raw);local.chmod(0o700)
        release=local/'release';release.mkdir(mode=0o700)
        env=release/'release.env';env.write_text('SYNTHETIC_OWNER_TEST=1\n');env.chmod(0o600)
        for path in ['infra/example.invalid/docker/compose.yml', *[f'workloads/{service}/internal/web/static/app.js' for service in ('train-bot','satiksme-bot','ticket-remote')]]:
            p=release/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text('synthetic owned source\n')
        def invoke(source, name, fast=False):
            names=['archive_tar','pack_runtime_release','clone_reused_tiny_release_artifacts','shell_quote','remote_shell','upload_remote_file','copy_fast_release_overlay_to_remote' if fast else 'copy_release_to_remote']
            script='set -euo pipefail\numask 077\n'+''.join(function(CURRENT if n in ['archive_tar','pack_runtime_release','clone_reused_tiny_release_artifacts','shell_quote','remote_shell','upload_remote_file'] else source,n) for n in names)
            script+=f'''\nremote_target() {{ printf '%s' {q(HOST)}; }}
run_ssh() {{ ssh "$@"; }}
require_cmd() {{ command -v "$1" >/dev/null; }}
build_deployment_validator() {{ :; }}
log() {{ :; }}
harden_remote_release_env_permissions() {{ :; }}
clone_retained_component_artifacts() {{ :; }}
SCRIPT_DIR={q(str(REPO/'tools/example.invalid'))}
DEPLOYMENT_VALIDATE_LOCAL_TOOL={q(str(REPO/'tools/example.invalid/go/bin/arbuzas-deployment-validate-native'))}
DEPLOYMENT_VALIDATE_REMOTE_TOOL=/usr/local/libexec/arbuzas-deployment-validate
ARBUZAS_HOST=example.invalid
VALIDATE_TINY_VLESS=0
ARBUZAS_RELEASE_ID={q(name)}
ARBUZAS_RELEASE_DIR={q(str(release))}
REMOTE_RELEASES_ROOT={q(remote+'/releases')}
REMOTE_CURRENT_LINK={q(remote+'/current')}
FAST_RELEASE_OVERLAY_PATHS=(release.env infra workloads)
{'copy_fast_release_overlay_to_remote' if fast else 'copy_release_to_remote'}
'''
            return subprocess.run(['/bin/bash','-c',script],cwd=REPO,capture_output=True,timeout=45)
        old=invoke(FROZEN,'old')
        check(old.returncode!=0 and b'missing release.env' in old.stderr,'Frozen private Mac directory reproduced unreadable archive')
        current=invoke(CURRENT,'native')
        check(current.returncode==0,'Current actual upload and extraction succeeds')
        metadata=ssh(f'''set -eu
uid=$(id -u); gid=$(id -g)
[ "$(stat -c %u:%g:%a {q(remote+'/releases/native')})" = "$uid:$gid:700" ]
[ "$(stat -c %u:%g:%a {q(remote+'/releases/native/release.env')})" = "$uid:$gid:600" ]
sha256sum {q(remote+'/releases/native/release.env')}
''').decode()
        check(metadata.split()[0]==hashlib.sha256(env.read_bytes()).hexdigest(),'Actual600 output exact and deploy-owned')
        ssh(f'''set -eu
ln -s {q(remote+'/releases/native')} {q(remote+'/current')}
mkdir -m700 {q(remote+'/releases/native/retained')}
printf unchanged > {q(remote+'/releases/native/retained/keep')}
chmod640 {q(remote+'/releases/native/retained/keep')}
stat -c '%i:%u:%g:%a' {q(remote+'/releases/native/retained/keep')} > {q(remote+'/retained-before')}
'''.replace('chmod640','chmod 640'))
        fast=invoke(CURRENT,'fast',True)
        check(fast.returncode==0,'Actual incremental hard-link seed upload succeeds')
        ssh(f'''set -eu
[ "$(stat -c '%i:%u:%g:%a' {q(remote+'/releases/fast/retained/keep')})" = "$(cat {q(remote+'/retained-before')})" ]
[ "$(stat -c '%i:%u:%g:%a' {q(remote+'/releases/native/retained/keep')})" = "$(cat {q(remote+'/retained-before')})" ]
[ "$(cat {q(remote+'/releases/fast/retained/keep')})" = unchanged ]
[ "$(stat -c '%u:%g:%a' {q(remote+'/releases/fast/release.env')})" = "$(id -u):$(id -g):600" ]
[ "$(stat -c %u {q(remote+'/releases/fast/retained')})" = "$(id -u)" ]
''')
        check(True,'Retained hard-link inode/owner/mode/content unchanged; new directories accessible')
    print(f'PASS {checks} actual SSH normal/incremental ownership checks; no canonical release changed')
finally:
    # Exact owned scratch, including the deliberately inaccessible frozen archive.
    ssh(f'set -eu; sudo -n rm -rf -- {q(remote)}; test ! -e {q(remote)}\n')
