#!/usr/bin/env python3
"""Current cleanup CLI over disposable Git/filesystem contracts."""
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

REPO = Path(__file__).resolve().parents[2]
NATIVE = REPO / 'tools/go/bin/pixel-workspace-cleanup'



def fixture(root, tracked=False):
    subprocess.run(['git', '-C', str(root), 'init', '-q'], check=True)
    (root / 'workloads').mkdir()
    for name in ['output/mixed/drop.txt', 'output/mixed/keep.txt', 'state/browser-use/keep',
                 'ops/evidence/keep', 'outside/keep']:
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b'fixture payload')
        if name != 'output/mixed/keep.txt':
            os.utime(path, (1, 1))
    if tracked:
        subprocess.run(['git', '-C', str(root), 'add', '-f', 'output/mixed/drop.txt'], check=True)


def snapshot(root):
    files = {}
    for path in root.rglob('*'):
        name = path.relative_to(root)
        if '.git' in name.parts:
            continue
        if path.is_symlink():
            files[name] = ('link', os.readlink(path))
        else:
            files[name] = ('file', path.read_bytes()) if path.is_file() else ('dir',)
    return files


with tempfile.TemporaryDirectory(prefix='pixel-cleanup-tracked-') as raw:
    root = Path(raw)
    fixture(root, tracked=True)
    before = snapshot(root)
    for flags, expected in [(['--dry-run'], 0), ([], 1)]:
        result = subprocess.run([str(NATIVE), 'workspace', str(root), *flags], capture_output=True, timeout=20)
        assert result.returncode == expected, result.stderr
        assert snapshot(root) == before

# Verify unsafe retention and linked paths have no effects. All
# effects are confined to this helper-owned directory.
for defect in ('nan', 'linked-root', 'linked-workload'):
    with tempfile.TemporaryDirectory(prefix='pixel-cleanup-guard-') as raw:
        root = Path(raw)
        fixture(root)
        outside=root/'outside';victim=outside/'stale';victim.write_bytes(b'keep')
        os.utime(victim,(time.time()-300000,)*2)
        target=root/'output'
        hours='nan' if defect=='nan' else '72'
        if defect=='linked-root':
            target=root/'linked-root';target.symlink_to('outside',target_is_directory=True)
        if defect=='linked-workload':
            victim=outside/'output/stale';victim.parent.mkdir();victim.write_bytes(b'keep')
            os.utime(victim,(time.time()-300000,)*2)
            (root/'workloads/linked').symlink_to('../outside',target_is_directory=True)
            args=[str(NATIVE),'workspace',str(root)]
        else:args=[str(NATIVE),'retention',hours,str(target)]
        result=subprocess.run(args,capture_output=True,timeout=20)
        assert result.returncode==0,result.stderr
        if defect=='nan':
            assert (root/'output/mixed/keep.txt').exists()
        else:assert victim.exists()

for sig in (signal.SIGTERM,signal.SIGINT,signal.SIGHUP):
    with tempfile.TemporaryDirectory(prefix='pixel-cleanup-interruption-') as raw:
        root=Path(raw);fixture(root)
        paths=[]
        for i in range(2500):
            path=root/'output'/f'interrupt-{i:04}';path.write_bytes(b'old')
            os.utime(path,(time.time()-300000,)*2);paths.append(path)
        # The public retention command owns the same deletion loop as packaging.
        process=subprocess.Popen([str(NATIVE),'retention','72',str(root/'output')],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,start_new_session=True)
        deadline=time.monotonic()+10
        while process.poll() is None and all(p.exists() for p in paths) and time.monotonic()<deadline:time.sleep(.001)
        assert process.poll() is None,'fixture must interrupt a real in-flight deletion'
        os.killpg(process.pid,sig);process.communicate(timeout=10)
        assert process.returncode<0 and (root/'output/mixed/keep.txt').exists()
        result=subprocess.run([str(NATIVE),'workspace',str(root)],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,timeout=20)
        assert result.returncode==0 and not any(p.exists() for p in paths),result.stderr
        assert (root/'state/browser-use/keep').exists() and (root/'ops/evidence/keep').exists()
print('WORKSPACE_CLEANUP_INTERRUPTION_OK signals=3 actual_partial_deletion_restart=true')
with tempfile.TemporaryDirectory(prefix='pixel-cleanup-index-failure-') as raw:
    root=Path(raw);fixture(root,tracked=True)
    (root/'.git/index').write_bytes(b'corrupt index\n')
    assert subprocess.run(['git','-C',str(root),'rev-parse','--is-inside-work-tree'],capture_output=True).returncode==0
    assert subprocess.run(['git','-C',str(root),'ls-files','--','output'],capture_output=True).returncode!=0
    before=snapshot(root)
    result=subprocess.run([str(NATIVE),'workspace',str(root)],capture_output=True,timeout=20)
    assert result.returncode==2 and b'unable to inspect tracked generated paths' in result.stderr
    assert snapshot(root)==before
print('WORKSPACE_CLEANUP_FAILED_INDEX_QUERY_OK zero_effects=true')

# A Pixel subtree shares Git metadata with the servers, but owns only its
# generated outputs. Private material inside its scratch root stays protected.
with tempfile.TemporaryDirectory(prefix='pixel-cleanup-monorepo-') as raw:
    root = Path(raw)
    subprocess.run(['git', '-C', str(root), 'init', '-q'], check=True)
    pixel = root / 'pixel'
    paths = ['pixel/output/stale.txt', 'pixel/.artifacts/host-mirror/config',
             'pixel/.artifacts/evidence/proof', 'pixel/.artifacts/state/saved',
             'pixel/.artifacts/access/key', 'pixel/.artifacts/secrets/key',
             'pixel/.artifacts/recovery/pre-migration.apk',
             'workloads/server/output/keep', '.artifacts/server/keep',
             'infra/host-mirror/keep', 'ops/evidence/keep', 'state/keep']
    for rel in paths:
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text('owned synthetic data\n')
        os.utime(path, (1, 1))
    result = subprocess.run([str(NATIVE), 'workspace', str(pixel)],
                            capture_output=True, timeout=20)
    assert result.returncode == 0, result.stderr
    assert not (pixel / 'output/stale.txt').exists()
    assert all((root / rel).read_text() == 'owned synthetic data\n' for rel in paths[1:])
print('WORKSPACE_CLEANUP_MONOREPO_ISOLATION_OK private_mirror_evidence_state_and_servers_preserved=true')
