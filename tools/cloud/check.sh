#!/usr/bin/env bash
set -euo pipefail
# Source checks and upstream build programs must not receive deployment credentials.
for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done
unset runtime_input ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN
# Disposable fixture files use their canonical public modes on every host.
umask 022
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
source tools/cloud/env.sh
# Disposable local fixtures must not use a Mac system proxy or a cloud proxy.
export NO_PROXY="127.0.0.1,localhost,::1${NO_PROXY:+,$NO_PROXY}${no_proxy:+,$no_proxy}"
export no_proxy="$NO_PROXY"
server_check() {
  set +x
  umask 077
  local stage="" status=0 server_child=""
  server_child_stop() {
    [[ -n "$server_child" ]] || return 0
    kill -TERM -- -"$server_child" 2>/dev/null || true
    for attempt in {1..60}; do
      kill -0 -- -"$server_child" 2>/dev/null || break
      ops_native sleep 0.05
    done
    kill -KILL -- -"$server_child" 2>/dev/null || true
    for attempt in {1..40}; do
      kill -0 -- -"$server_child" 2>/dev/null || break
      ops_native sleep 0.05
    done
    if kill -0 -- -"$server_child" 2>/dev/null; then
      echo 'Server source child cleanup failed.' >&2
      return 1
    fi
    wait "$server_child" 2>/dev/null || true
    server_child=""
  }
  server_exit() {
    local result=$?
    trap - EXIT INT TERM
    if server_child_stop; then
      if [[ -n "$stage" ]] && ! rm -rf -- "$stage"; then
        echo 'Server source runtime cleanup failed.' >&2
        (( result != 0 )) || result=1
      fi
    elif (( result == 0 )); then result=1
    fi
    exit "$result"
  }
  trap server_exit EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  stage="$(mktemp -d "${TMPDIR:-/tmp}/ops-server-source.XXXXXX")"
  server_child_run() {
    local result=0
    set -m
    ops_native exec "$@" &
    server_child=$!
    set +m
    wait "$server_child" || result=$?
    if ! server_child_stop && (( result == 0 )); then result=1; fi
    return "$result"
  }
  cat > "$stage/source.py" <<'SERVER_SOURCE'
import io, json, os, pathlib, re, shutil, signal, stat, subprocess, sys, tarfile, time

mode, repo, profile, stage = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3], pathlib.Path(sys.argv[4])
os.umask(0o077)
for signum in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
    signal.signal(signum, lambda number, frame: sys.exit(128 + number))
# The manifest admits source roles, never an enclosing private repository.
roots = [
    'tools/cloud', 'tools/example.invalid', 'automation/task-executor/scripts',
    'pixel/android', 'pixel/tools', 'pixel/runtime',
    'infra/example.invalid/docker', 'infra/example.invalid/netdata', 'infra/example.invalid/tiny-vless',
    'infra/example.invalid/qbittorrent', 'infra/example.invalid/meshcentral',
] + ['workloads/' + name for name in (
    'ticket-remote', 'train-bot', 'satiksme-bot', 'tuvuma',
    'qbittorrent-housekeeper', 'operational-logging', 'shared-go', 'shared-web', 'shared-rust')]
extensions = set(('rs toml lock go mod sum py sh bash kt kts java gradle properties '
    'js mjs cjs ts tsx vue css html json yaml yml md txt csv sql xml svg png jpg jpeg '
    'webp c h cpp cmake bat conf in manifest woff woff2 ttf sln csproj cs snap '
    'Dockerfile service timer mount template pro tmpl webmanifest').split())
names = {'Makefile', 'Dockerfile', 'Caddyfile', 'LICENSE', 'gradlew', '.gitignore',
    '.dockerignore', '.gitattributes', 'tiny-vless-abuse-blocks', 'tiny-vless-rate-limit',
    'cleanup-preview-v1'}
templates = {'workloads/train-bot/.env.example', 'workloads/satiksme-bot/.env.example',
    'infra/example.invalid/docker/env/example.invalid.example.env', 'infra/example.invalid/tiny-vless/env.example'}
public_binary = {'pixel/android/gradle/wrapper/gradle-wrapper.jar',
    'pixel/android/app/src/main/assets/runtime/manifest-public-key.pem',
    'pixel/android/app/src/test/resources/ticket/vivi-public-notice.argb.gz',
    'workloads/satiksme-bot/data/catalog/source/gtfs.zip'}
def eligible(path):
    parts = pathlib.PurePosixPath(path).parts
    if not parts or path.startswith('/') or any(p in ('', '.', '..') for p in parts):
        raise ValueError('Invalid public source path')
    name = parts[-1]
    if any(p in parts for p in ('credentials', 'host-mirror', '.git', '.artifacts',
            'target', 'node_modules', '.gradle', 'output', 'dist', 'build',
            'state', 'sessions', 'secrets', 'private')):
        return False
    if 'data' in parts and not (path.startswith('workloads/satiksme-bot/data/catalog/')
            or path.startswith('workloads/satiksme-bot/data/public-bundles/')
            or path == 'workloads/train-bot/data/schedules/README.md'):
        return False
    if name.startswith('.env') or name.endswith('.env'):
        return path in templates
    if name.endswith(('.key', '.jks', '.keystore', '.sqlite', '.db', '.p12', '.pfx', '.pem')):
        return path in public_binary
    if path not in ('.gitignore','.gitattributes') and not any(path == root or path.startswith(root + '/') for root in roots):
        return False
    if name in names or path in public_binary or path in templates or name.rsplit('.', 1)[-1] in extensions:
        return True
    raise ValueError('Unclassified public source role: ' + path)

def native_rows(raw):
    for row in filter(None, raw.split(b'\0')):
        meta, path = row.split(b'\t', 1)
        yield meta.decode().split(), path.decode()

def safe_path(name):
    if not re.fullmatch(r'[A-Za-z0-9_./+-]+', name) or not eligible(name):
        raise ValueError('Public source path is not admitted: ' + name)
    return name

def check_link(name, target):
    if pathlib.PurePosixPath(target).is_absolute():
        raise ValueError('Absolute public source link: ' + name)
    resolved = pathlib.PurePosixPath(os.path.normpath(str(pathlib.PurePosixPath(name).parent / target)))
    if str(resolved).startswith('../') or not eligible(str(resolved)):
        raise ValueError('Public source link leaves the admitted tree: ' + name)

env = {'PATH': os.environ['PATH'], 'LC_ALL': 'C', 'GIT_CONFIG_NOSYSTEM': '1',
    'GIT_CONFIG_GLOBAL': '/dev/null', 'GIT_NO_REPLACE_OBJECTS': '1',
    'GIT_OPTIONAL_LOCKS': '0', 'GIT_TERMINAL_PROMPT': '0'}
def git(where, args, data=None, required=True):
    command = ['git', '-c', 'core.hooksPath=/dev/null', '-c', 'core.fsmonitor=false', *args]
    child = subprocess.Popen(command, cwd=where, env=env, stdin=subprocess.PIPE,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, close_fds=True, start_new_session=True)
    def finish():
        try: os.killpg(child.pid, signal.SIGTERM)
        except ProcessLookupError: pass
        try: child.communicate(timeout=3)
        except subprocess.TimeoutExpired: pass
        try: os.killpg(child.pid, signal.SIGKILL)
        except ProcessLookupError: pass
        try: child.communicate(timeout=3)
        except subprocess.TimeoutExpired:
            for stream in (child.stdin,child.stdout,child.stderr):
                if stream is not None: stream.close()
            print('Server source Git cleanup failed.',file=sys.stderr)
            return False
        deadline=time.monotonic()+2
        while True:
            try: os.killpg(child.pid,0)
            except ProcessLookupError: return child.poll() is not None
            if time.monotonic()>=deadline:
                print('Server source Git cleanup failed.',file=sys.stderr)
                return False
            time.sleep(.02)
    try:
        out, error = child.communicate(data, timeout=60)
    except BaseException as error:
        clean=finish()
        if not clean and not isinstance(error,(SystemExit,KeyboardInterrupt)):
            raise ValueError('Server source Git cleanup failed.') from None
        raise
    if not finish(): raise ValueError('Server source Git cleanup failed.')
    if required and child.returncode:
        raise ValueError('Native Git source admission failed: ' + args[0])
    return child.returncode, out

def public_objects(where, objects):
    if not objects: raise ValueError('Empty public object admission')
    actual = git(where, ['cat-file','--batch-check=%(objectname) %(objecttype)'],
        ''.join(oid+'\n' for oid in objects).encode())[1].decode().splitlines()
    if actual != [oid+' blob' for oid in objects]:
        raise ValueError('Missing admitted public object; authentication and payload transfer were not run')

history = '''
2dc90853ac48a5f2a55cfc7c119bc3b62c2dc496 85fa84f5a9cc56a1c3d38aa89444b24cd7376e49
d953ff9946f7cc2325fa69161d225176298c6869 3ec2e937ff853c7d6fcc69ce8afb3fc0f0f0cd08
ea2e6df935807aa15a6f20f2d99dff499d9ff69b dd41627b4b99b873c8923ed2cc2bb897a61d23fb
d6a6bbbf9f605b7110ff6c3613c52d65cf3ac3b2 c66dc93b63306f948fa3b2276d6c6e70ce78db0b
9d1aa2142b456996f498e4bf74256e2d8aa0a71e b4a66c24979136be2b95f8e923568e64a80bb945
62d10237733b7e81e07706990e06a2f466e44988 076d0ffc3b7684d5a013f2be04257c071af2e93d
2e7e783984128799c77bc9f897f7dbee2a2f20f7 645ca9031b4a89ad3848591127fbae060bac72d5
95a32f5d46060c5e6020879ea708d283197369b9 cb71307f943eaac3250cb4099dd2ebd5a09c6f74
429965af750a7c7a2395f95de614c5081007bfc3 e8c59de862f7d835958537d44edfdcaa0605565f
2e63151e8835890e5df02b0ec52af573ded7b4ef f5d84eab6a0ec4e9446977b02764eb5e8073a9da
d55acc394facf7456afef71197426b61e47eadee 16f37b6c3bcc9b9502fd6e0000bc13cffd399433
bebfb8c9659a132a0e089ecf673b310a49a95fe2 2bb58075c1b537676b9ee3c1d71831ce68d08937
8589d879a351b09d7ab8c164443e9735e1308b79 2cb5a13795c8acd1e01564b223c17ec5ea23f7b9
01caa654b79c42ba62e8aed5340ee53d0be20fd6 e51fae56f9adf2334c5ab4640970ecf6d8b1b670
af78e96f2882d51e0d96a18b202cd2bb0954c5ef 2762d220045464de79d2c1e9fe20f8439b9aa2b5
ab1aab551cf5cd7924c38cca339c17620c1fb4cf 7d8d7f8e007696c42d77d2ca70724cc61f4c76c9
'''.split()
refs = {ref[:7]: ref for ref in history}
records, archive_roots = [], []
def admit(ref, paths, archive=False):
    for path in paths:
        rows = list(native_rows(git(repo, ['ls-tree', '-rz', ref, '--', path])[1]))
        if not rows: raise ValueError('Missing admitted public source: ' + path)
        for (mode, kind, oid), name in rows:
            # Historical source has retired names; use its declared caller role.
            current_name = name.replace('orchestrator/android-orchestrator/', 'pixel/android/')
            current_name = current_name.replace('orchestrator/scripts/android/', 'pixel/tools/')
            if name.startswith('tools/pixel/') or name.startswith('tools/observability/'):
                current_name = 'pixel/tools/' + name.rsplit('/', 1)[-1]
            if eligible(current_name):
                if kind != 'blob' or mode not in ('100644', '100755', '120000'):
                    raise ValueError('Unsupported public source mode: ' + name)
                if mode == '120000':
                    check_link(current_name, git(repo, ['cat-file','blob',oid])[1].decode())
                records.append({'ref': ref, 'path': name, 'mode': mode, 'oid': oid})
        if archive: archive_roots.append([ref, path])
        # Archive/checkout attributes must be present even when not exported.
        parent = pathlib.PurePosixPath(path)
        for directory in [pathlib.PurePosixPath('.'), *parent.parents, parent]:
            attr = str(directory / '.gitattributes').removeprefix('./')
            row = git(repo, ['ls-tree', ref, '--', attr])[1]
            if row:
                meta, raw = row.rstrip(b'\n').split(b'\t', 1)
                mode, kind, oid = meta.decode().split()
                if kind != 'blob':
                    raise ValueError('Missing admitted public attributes')
                records.append({'ref': ref, 'path': raw.decode(), 'mode': mode, 'oid': oid})

def receive():
    manifest = json.loads((stage/'manifest.json').read_text())
    repo.mkdir(mode=0o700)
    empty = repo.parent/'receiver-template'; empty.mkdir(mode=0o700)
    git(repo, ['init','--template='+str(empty),'.'])
    git(repo, ['bundle','unbundle',str(stage/'metadata.bundle')])
    git(repo, ['index-pack','--stdin'], (stage/'public.pack').read_bytes())
    admitted = {r['oid'] for r in manifest['records']} | {r['oid'] for r in manifest['index']}
    actual = git(repo, ['cat-file','--batch-all-objects','--batch-check=%(objectname) %(objecttype)'])[1]
    if {line.split()[0].decode() for line in actual.splitlines() if line.endswith(b' blob')} != admitted:
        raise ValueError('Receiver object inventory differs from admitted public blobs')
    public_objects(repo, sorted(admitted))
    actual = git(repo,['cat-file','--batch-check=%(objectname) %(objecttype)'],
        ''.join(r['ref']+':'+r['path']+'\n' for r in manifest['records']).encode())[1].decode().splitlines()
    if actual != [r['oid']+' blob' for r in manifest['records']]:
        raise ValueError('Receiver historical/current public tree identity differs')
    (repo/'.git/info').mkdir(mode=0o700, exist_ok=True)
    (repo/'.git/info/attributes').write_bytes((stage/'attributes').read_bytes())
    git(repo, ['symbolic-ref','HEAD','refs/heads/server-source'])
    git(repo, ['update-ref','HEAD',manifest['head']])
    git(repo, ['sparse-checkout','init','--no-cone'])
    current = [r for r in manifest['records'] if r['ref']==manifest['head']]
    git(repo, ['sparse-checkout','set','--no-cone','--stdin'],
        ''.join('/'+r['path']+'\n' for r in current).encode())
    git(repo, ['read-tree','-mu','HEAD'])
    for record in current:
        path=repo/record['path']
        if record['mode']!='120000': path.chmod(0o755 if record['mode']=='100755' else 0o644)
    index = {r['path']:r for r in manifest['index']}
    update = ''.join('0 '+ '0'*40+'\t'+r['path']+'\n' for r in current if r['path'] not in index)
    update += ''.join(r['mode']+' '+r['oid']+'\t'+r['path']+'\n' for r in index.values())
    git(repo, ['update-index','--index-info'], update.encode())
    for name in manifest['deleted']:
        path = repo/safe_path(name)
        if path.exists() or path.is_symlink(): path.unlink()
    with tarfile.open(stage/'overlay.tar') as archive:
        for member in archive:
            name = safe_path(member.name)
            destination = repo/name
            if not (member.isreg() or member.issym()) or member.size > 67108864:
                raise ValueError('Unsupported public overlay member: '+name)
            for parent in destination.parents:
                if parent == repo: break
                if parent.is_symlink(): raise ValueError('Linked public overlay parent: '+name)
            destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
            if destination.exists() or destination.is_symlink(): destination.unlink()
            if member.issym():
                check_link(name, member.linkname)
                destination.symlink_to(member.linkname)
            else:
                with destination.open('xb') as output: shutil.copyfileobj(archive.extractfile(member), output)
                destination.chmod(0o755 if member.mode & 0o111 else 0o644)
    for ref, root in manifest['archive_roots']:
        native = git(repo, ['archive','--format=tar',ref,'--',root])[1]
        allowed = {r['path'] for r in manifest['records'] if r['ref']==ref}
        with tarfile.open(fileobj=io.BytesIO(native)) as archive:
            for member in archive:
                if not member.isdir() and member.name not in allowed:
                    raise ValueError('Historical archive contains an excluded path')
    if git(repo, ['rev-parse','HEAD'])[1].decode().strip() != manifest['head']:
        raise ValueError('Receiver changed the real source commit')
    if (repo/'.git/objects/info/alternates').exists() or git(repo,['remote'])[1]:
        raise ValueError('Receiver imported authentication or alternates')
    print('Native public source, history, index and archive admission passed.')

try:
    if mode == 'receive':
        receive()
        sys.exit(0)
    if mode != 'prepare': raise ValueError('Unknown source operation')
    head = git(repo, ['rev-parse', 'HEAD'])[1].decode().strip()
    for ref in history: git(repo, ['cat-file', '-e', ref + '^{commit}'])
    admit(head, roots)
    for path in ('.gitignore','.gitattributes'):
        if git(repo,['ls-tree',head,'--',path])[1]: admit(head,[path])
    for key in ('95a32f5', 'cb71307'):
        admit(refs[key], ['workloads/train-bot', 'workloads/shared-go'], archive=True)
    admit(refs['e8c59de'], ['workloads/satiksme-bot', 'workloads/shared-go'], archive=True)
    admit(refs['645ca90'], ['workloads/ticket-remote/' + part for part in
        ('go.mod', 'go.sum', 'cmd', 'internal', 'scripts/ldflags.sh')], archive=True)
    android = 'orchestrator/android-orchestrator/'
    app = android + 'app/src/main/java/lv/jolkins/pixelorchestrator/app/'
    leaves = {
        '2dc9085': [android+'health/src/main/kotlin/lv/jolkins/pixelorchestrator/health/RuntimeHealthChecker.kt'],
        '85fa84f': [app+'ticket/'+n+'.java' for n in ('TicketVisualDateGlyphRecognizer','TicketVisualActionClassifier','TicketControlCodeVisualClassifier')],
        'd953ff9': [android+'core-config/src/main/kotlin/lv/jolkins/pixelorchestrator/coreconfig/'+n+'.kt' for n in ('StackStore','LegacyConfigCompat','SecretRedactor')],
        '3ec2e93': [app+'ticket/'+n+'.java' for n in ('TicketH264EncoderOutputAssembler','TicketH264FrameRecord','TicketTsf3FrameEnvelope')],
        'ea2e6df': [android+'supervisor/src/main/kotlin/lv/jolkins/pixelorchestrator/supervisor/SupervisorEngine.kt'],
        'dd41627': [app+'OrchestratorFacade.kt', android+'runtime-installer/src/main/kotlin/lv/jolkins/pixelorchestrator/runtimeinstaller/ArtifactSyncer.kt', android+'runtime-installer/src/main/kotlin/lv/jolkins/pixelorchestrator/runtimeinstaller/RuntimeInstaller.kt', app+'telemetry/OrchestratorTelemetry.kt'] + [app+'ticket/'+n for n in ('TicketCaptureCadenceScheduler.java','TicketCaptureDemandProtocol.kt','TicketProofStreamCleanupPolicy.kt','TicketSpacetimeCommandSubscription.kt','TicketSpacetimeWorker.kt','TicketEncoderStartupPrimer.java','TicketCodecInputLedger.java','TicketCaptureVisibilityClassifier.java','TicketStreamStartupRecoveryPolicy.kt','TicketMonitoring.kt','TicketPhoneControlState.kt','TicketVisualAction.kt')],
        'd6a6bbb': [app+'ticket/TicketActivationCheckpoint.kt'],
        'c66dc93': [app+'ticket/TicketSpacetimeCommandSubscription.kt'],
        '9d1aa21': [app+'phoneautomation/'+n+'.kt' for n in ('TouchBrightnessRuntime','ScreenBrightnessControl')] + [app+n+'.kt' for n in ('NightlyCleanupSupport','RuntimeCleanupComponentController','WeeklyCleanupSchedulePolicy','WeeklyCleanupScheduler')] + [android+'supervisor/src/main/kotlin/lv/jolkins/pixelorchestrator/supervisor/BackoffPolicy.kt', android+'app/src/main/assets/runtime/entrypoints/pixel-runtime-cleanup.sh'],
        'b4a66c2': [app+'OrchestratorFacade.kt', android+'app/src/main/assets/runtime/entrypoints/pixel-management-health.sh'],
        '62d1023': ['tools/pixel/cleanup_workspace.sh','tools/pixel/artifact_retention.sh'],
        '076d0ff': ['tools/observability/ticket_health_monitor.py'],
        '2e7e783': ['orchestrator/scripts/android/deploy_orchestrator_apk.sh'],
        'cb71307': ['tools/example.invalid/deploy.sh'],
        '429965a': ['workloads/train-bot/spacetimedb/src/index.ts'],
        '2e63151': ['workloads/tuvuma/spacetimedb/'+n for n in ('Cargo.toml','Cargo.lock','src/lib.rs')],
        'f5d84ea': ['workloads/operational-logging/scripts/report-deployment.sh'],
        '8589d87': ['infra/example.invalid/qbittorrent/reconcile-config.py','tools/example.invalid/render_cloudflared_config.py'],
        '01caa65': ['infra/example.invalid/netdata/native-dashboard/arbuzas_netdata_native_dashboard.py'],
        'ab1aab5': ['infra/example.invalid/docker/images/qbittorrent-memory-health.sh'],
    }
    for ref in history:
        key = ref[:7]
        if key in leaves: admit(ref, leaves[key])
        elif key not in ('645ca90','95a32f5','cb71307','e8c59de'):
            admit(ref, ['tools/example.invalid/deploy.sh'])
    records = list({(r['ref'], r['path']): r for r in records}.values())
    index = []
    for (file_mode, oid, index_stage), name in native_rows(git(repo,['ls-files','--stage','-z'])[1]):
        if not eligible(name): continue
        safe_path(name)
        if index_stage != '0' or file_mode not in ('100644','100755','120000'):
            raise ValueError('Unresolved or unsupported public source index: '+name)
        if file_mode=='120000': check_link(name,git(repo,['cat-file','blob',oid])[1].decode())
        index.append({'path':name,'mode':file_mode,'oid':oid})
    blobs = sorted({r['oid'] for r in records+index})
    public_objects(repo, blobs)
    template = stage/'empty-template'; template.mkdir()
    exporter = stage/'exporter.git'; exporter.mkdir()
    git(exporter, ['init','--bare','--template='+str(template),'.'])
    objects = git(repo, ['rev-parse','--git-path','objects'])[1].decode().strip()
    objects = (repo/pathlib.Path(objects)).resolve()
    (exporter/'objects/info/alternates').write_text(str(objects)+'\n')
    all_refs = [head, *history]
    for i, ref in enumerate(all_refs): git(exporter, ['update-ref','refs/heads/source-'+str(i),ref])
    git(exporter, ['bundle','create','--version=3',str(stage/'metadata.bundle'),
        '--filter=blob:none', *['refs/heads/source-'+str(i) for i in range(len(all_refs))]])
    (stage/'public.pack').write_bytes(git(repo, ['pack-objects','--no-reuse-delta','--stdout'],
        ('\n'.join(blobs)+'\n').encode())[1])
    current = {r['path']: r for r in records if r['ref']==head}
    changed = git(repo,['diff','--name-only','--no-renames','-z','HEAD','--',*roots,'.gitignore','.gitattributes'])[1]
    changed += git(repo,['ls-files','--others','--exclude-standard','-z','--',*roots,'.gitignore','.gitattributes'])[1]
    changed = {name.decode() for name in changed.split(b'\0') if name and eligible(name.decode())}
    deleted = []
    with tarfile.open(stage/'overlay.tar', 'w') as overlay:
        for name in sorted(changed):
            safe_path(name)
            path = repo/name
            for parent in path.parents:
                if parent == repo: break
                if parent.is_symlink(): raise ValueError('Linked public source parent: '+name)
            if not path.exists() and not path.is_symlink(): deleted.append(name); continue
            info = path.lstat()
            if stat.S_ISLNK(info.st_mode):
                target = os.readlink(path)
                check_link(name, target)
            elif not stat.S_ISREG(info.st_mode): raise ValueError('Public source is not a regular file: '+name)
            overlay.add(path, arcname=name, recursive=False)
    manifest = {'head':head,'profile':profile,'records':records,'index':index,'deleted':deleted,
        'archive_roots':archive_roots,'scope':'public source; excluded private inputs are not represented'}
    (stage/'manifest.json').write_text(json.dumps(manifest)+'\n')
    archive_paths = {r['path'] for r in records}
    archive_paths.update(str(parent) for name in list(archive_paths)
        for parent in pathlib.PurePosixPath(name).parents if str(parent) != '.')
    if any(not re.fullmatch(r'[A-Za-z0-9_./+-]+', name) for name in archive_paths):
        raise ValueError('Public archive attributes need a safely quoted path')
    (stage/'attributes').write_text('* export-ignore\n' + ''.join(
        name+' -export-ignore\n' for name in sorted(archive_paths)))
    (stage/'Dockerfile').write_text('''FROM --platform=linux/amd64 rust:1.94.0-bookworm@sha256:365468470075493dc4583f47387001854321c5a8583ea9604b297e67f01c5a4f
RUN test "$(cat /sys/fs/cgroup/memory.max)" = 1073741824 && test "$(cat /sys/fs/cgroup/cpu.max)" = '100000 100000'
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \\
    python3 python3-venv make curl jq tar xz-utils openssl openssh-client openssh-server \\
    build-essential pkg-config libssl-dev unzip bzip2 ripgrep procps netcat-openbsd expect openjdk-17-jdk-headless \\
    && rm -f /etc/ssh/ssh_host_* && rm -rf /var/lib/apt/lists/*
RUN curl -fsSLo /usr/share/keyrings/brave-browser-archive-keyring.gpg https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg \\
    && curl -fsSLo /etc/apt/sources.list.d/brave-browser-release.sources https://brave-browser-apt-release.s3.brave.com/brave-browser.sources \\
    && apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends brave-browser \\
    && rm -rf /var/lib/apt/lists/*
RUN rustup component add rustfmt clippy --toolchain 1.94.0 \\
    && rustup target add wasm32-unknown-unknown aarch64-linux-android --toolchain 1.94.0 \\
    && chmod -R go-w /usr/local/rustup /usr/local/cargo \\
    && groupadd --gid 1001 ops && useradd --uid 1001 --gid 1001 --create-home ops \\
    && install -d -m 0700 -o 1001 -g 1001 /home/example/.cargo /work
ENV HOME=/home/ops CARGO_HOME=/home/example/.cargo RUSTUP_HOME=/usr/local/rustup RUSTUP_TOOLCHAIN=1.94.0
USER 1001:1001
WORKDIR /work
''')
    (stage/'dispatcher.py').write_text(r'''import os, pathlib, shlex, signal, subprocess, sys, time, hashlib
remote = r"""import fcntl, hashlib, json, os, pathlib, shutil, signal, stat, subprocess, sys, tarfile, tempfile, time
os.umask(0o077)
task = None
container = None
lock = None
def stop(number, frame): raise SystemExit(128+number)
for number in (signal.SIGINT,signal.SIGTERM,signal.SIGHUP,signal.SIGALRM): signal.signal(number,stop)
def owned(path):
    home=pathlib.Path.home()
    for parent in reversed((path,*path.parents)):
        if parent!=home and home not in parent.parents: continue
        if not parent.exists() and not parent.is_symlink(): parent.mkdir(mode=0o700)
        info=parent.lstat()
        if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid():
            raise ValueError('Server development directory has an unsafe owner or link')
    path.chmod(0o700)
def available():
    return int(next(line.split()[1] for line in pathlib.Path('/proc/meminfo').read_text().splitlines()
        if line.startswith('MemAvailable:')))*1024
def run(command, seconds, environment=None):
    process=subprocess.Popen(command, env=environment, close_fds=True, start_new_session=True)
    deadline=time.monotonic()+seconds
    status=None
    try:
        while True:
            if time.monotonic() >= deadline: raise ValueError('Server development stage exceeded its deadline')
            if shutil.disk_usage(task).free < 8*1024**3 or available() < 512*1024**2:
                raise ValueError('Server development reserve fell below its admission limit')
            try:
                status=process.wait(timeout=1)
                return status
            except subprocess.TimeoutExpired: pass
    finally:
        clean=True
        try: os.killpg(process.pid,signal.SIGTERM)
        except ProcessLookupError: pass
        try: process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            try: os.killpg(process.pid,signal.SIGKILL)
            except ProcessLookupError: pass
            try: process.wait(timeout=3)
            except subprocess.TimeoutExpired: clean=False
        try: os.killpg(process.pid,signal.SIGKILL)
        except ProcessLookupError: pass
        deadline=time.monotonic()+2
        while True:
            try: os.killpg(process.pid,0)
            except ProcessLookupError: break
            if time.monotonic()>=deadline: clean=False; break
            time.sleep(.02)
        if not clean:
            print('Server development command cleanup failed.',file=sys.stderr)
            if status==0: raise ValueError('Server development command cleanup failed.')
try:
    if os.getuid()!=1001 or os.getgid()!=1001: raise ValueError('Server development requires its admitted regular user')
    home=pathlib.Path.home()
    state=home/'.local/state/ops-cloud/server-development'; owned(state)
    lock=os.open(state/'owner.lock',os.O_CREAT|os.O_RDWR|os.O_NOFOLLOW,0o600)
    info=os.fstat(lock)
    if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode)!=0o600:
        raise ValueError('Server development lock is not private')
    fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
    cache=home/'.local/share/ops-cloud/server-development'; owned(cache)
    for child in ('home','cargo'): owned(cache/child)
    task=pathlib.Path(tempfile.mkdtemp(prefix='task-',dir=state))
    payload=task/'payload.tar'
    if len(sys.argv)!=3: raise ValueError('Invalid public source payload receipt')
    length=int(sys.argv[1]); expected_hash=sys.argv[2]
    if not 0 < length <= 80*1024**2: raise ValueError('Public source payload exceeds its transport limit')
    if len(expected_hash)!=64 or any(c not in '0123456789abcdef' for c in expected_hash):
        raise ValueError('Invalid public source payload receipt')
    signal.alarm(60)
    receipt=hashlib.sha256()
    with payload.open('xb') as output:
        total=0
        while total < length:
            chunk=sys.stdin.buffer.read(min(1048576,length-total))
            if not chunk: raise ValueError('Incomplete public source payload')
            total+=len(chunk); receipt.update(chunk); output.write(chunk)
    if receipt.hexdigest()!=expected_hash: raise ValueError('Public source payload receipt mismatch')
    signal.alarm(0)
    expected={'source.py','metadata.bundle','public.pack','overlay.tar','manifest.json','attributes','Dockerfile'}
    with tarfile.open(payload) as archive:
        members=archive.getmembers()
        if {m.name for m in members}!=expected or len(members)!=len(expected) or any(not m.isreg() for m in members):
            raise ValueError('Unexpected public source payload member')
        for member in members:
            with (task/member.name).open('xb') as output: shutil.copyfileobj(archive.extractfile(member),output)
    payload.unlink()
    manifest=json.loads((task/'manifest.json').read_text())
    profile=manifest['profile']
    if profile not in ('ticket-web','ticket','train','satiksme','tuvuma','housekeeper','logging','infra','automation','pixel-android','pixel-runtime','pixel-access','pixel-tools'):
        raise ValueError('Unsupported ordinary server profile')
    memory=4*1024**3 if profile=='pixel-android' else 1024**3
    if available() < memory+512*1024**2 or shutil.disk_usage(task).free < 8*1024**3:
        raise ValueError('Server development HOLD: insufficient measured memory or disk reserve for the unchanged profile')
    recipe=hashlib.sha256((task/'Dockerfile').read_bytes()).hexdigest()
    image='ops-server-development:'+recipe
    build=task/'image'; build.mkdir(mode=0o700); shutil.copyfile(task/'Dockerfile',build/'Dockerfile')
    if subprocess.run(['docker','image','inspect',image],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=10).returncode:
        environment=os.environ.copy(); environment['DOCKER_BUILDKIT']='0'
        status=run(['docker','build','--no-cache','--force-rm','--memory=1g','--memory-swap=1g',
            '--cpu-period=100000','--cpu-quota=100000','--label','ops.server-development='+recipe,
            '--tag',image,str(build)],900,environment=environment)
        if status: raise SystemExit(status)
    configuration=json.loads(subprocess.check_output(['docker','image','inspect','--format','{{json .Config}}',image],timeout=10))
    if configuration.get('User')!='1001:1001' or configuration.get('Labels',{}).get('ops.server-development')!=recipe:
        raise ValueError('Server development image does not match its public recipe or regular user')
    workspace=task/'workspace'; owned(workspace)
    container='ops-server-development-'+task.name
    command=['docker','create','--name',container,'--init','--user','1001:1001',
        '--cpus=1','--memory='+str(memory),'--memory-swap='+str(memory),'--pids-limit=256',
        '--read-only','--network=bridge','--cap-drop=ALL','--security-opt=no-new-privileges',
        '--tmpfs','/tmp:rw,nosuid,nodev,size=268435456,mode=1770,uid=1001,gid=1001',
        '--mount','type=bind,src='+str(task)+',dst=/input,readonly',
        '--mount','type=bind,src='+str(workspace)+',dst=/work',
        '--mount','type=bind,src='+str(cache)+',dst=/cache',
        '--env','HOME=/cache/home','--env','CARGO_HOME=/cache/cargo',
        '--env','GIT_CONFIG_NOSYSTEM=1','--env','GIT_CONFIG_GLOBAL=/dev/null',
        '--env','GIT_TERMINAL_PROMPT=0','--env','GIT_NO_REPLACE_OBJECTS=1',
        image,'bash','-c','test "$(id -u)" = 1001 && test "$(cat /sys/fs/cgroup/memory.max)" = "$2" && test "$(cat /sys/fs/cgroup/memory.swap.max)" = 0 && test "$(cat /sys/fs/cgroup/pids.max)" = 256 && test "$(cat /sys/fs/cgroup/cpu.max)" = "100000 100000" && python3 /input/source.py receive /work/repo "$1" /input && cd /work/repo && bash tools/cloud/setup.sh "$1" && bash tools/cloud/check.sh "$1"','_',profile,str(memory)]
    status=run(command,30)
    if status: raise SystemExit(status)
    status=run(['docker','start','--attach',container],1800)
    if status: raise SystemExit(status)
except (OSError,ValueError) as error:
    print(str(error),file=sys.stderr); raise SystemExit(1)
finally:
    cleanup_ok=True
    if container:
        try:
            removed=subprocess.run(['docker','rm','--force',container],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True,timeout=30)
            absent=subprocess.run(['docker','container','inspect',container],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True,timeout=10)
            cleanup_ok=removed.returncode==0 and absent.returncode==1 and absent.stderr.strip()=='Error response from daemon: No such container: '+container
            if removed.returncode: print('Owned server development container removal failed.',file=sys.stderr)
        except (OSError,subprocess.TimeoutExpired): cleanup_ok=False
    if task and cleanup_ok: shutil.rmtree(task)
    if lock is not None: os.close(lock)
    if not cleanup_ok: raise SystemExit('Owned server development container cleanup failed; its private task was retained')
"""
payload=pathlib.Path(sys.argv[1])
process=None
status=1
def stop(number, frame): raise SystemExit(128+number)
for number in (signal.SIGINT,signal.SIGTERM,signal.SIGHUP): signal.signal(number,stop)
try:
    # The identity probe already ran; only the admitted child opens payload stdin.
    with payload.open('rb') as source:
        length=os.fstat(source.fileno()).st_size
        if not 0 < length <= 80*1024**2: raise SystemExit('Public source payload exceeds its transport limit')
        receipt=hashlib.sha256()
        for chunk in iter(lambda: source.read(1048576),b''): receipt.update(chunk)
        source.seek(0)
        # Complete bytes are sufficient; an SSH stdin EOF is not an admission prerequisite.
        command='python3 -c '+shlex.quote(remote)+' '+str(length)+' '+receipt.hexdigest()
        process=subprocess.Popen(['ssh','-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes',
            'example.invalid',command],stdin=source,start_new_session=True,close_fds=True)
        status=process.wait(timeout=2880)
        raise SystemExit(status)
except SystemExit as error:
    status=error.code if isinstance(error.code,int) else 1
    raise
except subprocess.TimeoutExpired:
    print('Server development SSH stage timed out.',file=sys.stderr)
    raise SystemExit(124)
finally:
    clean=True
    if process is not None:
        try: os.killpg(process.pid,signal.SIGTERM)
        except ProcessLookupError: pass
        try: process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            try: os.killpg(process.pid,signal.SIGKILL)
            except ProcessLookupError: pass
            try: process.wait(timeout=3)
            except subprocess.TimeoutExpired: clean=False
        try: os.killpg(process.pid,signal.SIGKILL)
        except ProcessLookupError: pass
        deadline=time.monotonic()+2
        while True:
            try: os.killpg(process.pid,0)
            except ProcessLookupError: break
            if time.monotonic()>=deadline: clean=False; break
            time.sleep(.02)
        if not clean:
            print('Server development SSH cleanup failed.',file=sys.stderr)
            if status==0: raise SystemExit(1)
''')
    with tarfile.open(stage/'payload.tar','w') as payload:
        for name in ('source.py','metadata.bundle','public.pack','overlay.tar','manifest.json','attributes','Dockerfile'):
            payload.add(stage/name,arcname=name,recursive=False)
    if (stage/'payload.tar').stat().st_size > 80*1024**2:
        raise ValueError('Public source payload exceeds its transport limit')
    receive_repo = stage/'admission-workspace'
    original_repo = repo
    repo = receive_repo
    receive()
    repo = original_repo
    shutil.rmtree(receive_repo)
    shutil.rmtree(stage/'receiver-template')
    print(json.dumps({'public_source_head':head,'public_objects':len(blobs),
        'current_public_paths':len(current),'required_history_commits':len(history),
        'status':'PUBLIC_SOURCE_ADMITTED_SERVER_EXECUTION_PENDING'}))
except (OSError, ValueError) as error:
    print(str(error), file=sys.stderr)
    sys.exit(1)
SERVER_SOURCE
  server_child_run python3 "$stage/source.py" prepare "$ROOT" "$1" "$stage" || status=$?
  (( status == 0 )) || exit "$status"
  local provider=cloud
  [[ "$(uname -s)" != Darwin ]] || provider=mac
  server_child_run bash "$ROOT/tools/cloud/deploy-env.sh" "$provider" server -- python3 "$stage/dispatcher.py" "$stage/payload.tar" || status=$?
  exit "$status"
}
if [[ "${1:-}" == --server ]]; then
  [[ "$#" == 2 ]] || { echo 'Usage: check.sh --server PROFILE' >&2; exit 2; }
  case "$2" in
    ticket-web|ticket|train|satiksme|tuvuma|housekeeper|logging|infra|automation|pixel-android|pixel-runtime|pixel-access|pixel-tools) ;;
    *) echo 'Server checks require one ordinary profile; the protected keyboard gate stays standalone.' >&2; exit 2 ;;
  esac
  server_check "$2"
  exit $?
fi
components="$(cloud_components "${1:-all}")"
shared_web_check() {
  if [[ "${TRANSIT_WEB_CHECKED:-0}" != 1 ]]; then
    export TRANSIT_WEB_CHECKED=1
    node --test --test-isolation=none workloads/shared-web/transit.test.js
  fi
}
if [[ "${1:-all}" == all || "${1:-all}" == pixel ]]; then
  failed=()
  if [[ "${1:-all}" == all ]] && ! shared_web_check; then failed+=(shared-web); fi
  for component in $components; do
    if ! bash "$ROOT/tools/cloud/check.sh" "$component"; then failed+=("$component"); fi
  done
  if [[ "${#failed[@]}" != 0 ]]; then
    printf 'Source checks failed: %s\n' "${failed[*]}" >&2
    exit 1
  fi
  echo 'Selected active component source checks passed. The Pixel keyboard container gate, live deployment, signed-in sessions and phone behavior require separate verification.'
  exit 0
fi
fixture_history() {
  local revision
  for revision in "$@"; do
    git cat-file -e "$revision^{commit}" 2>/dev/null || git fetch --no-tags origin "$revision"
  done
}
pixel_history() {
  fixture_history 2dc90853ac48a5f2a55cfc7c119bc3b62c2dc496 85fa84f5a9cc56a1c3d38aa89444b24cd7376e49 d953ff9946f7cc2325fa69161d225176298c6869 3ec2e937ff853c7d6fcc69ce8afb3fc0f0f0cd08 ea2e6df935807aa15a6f20f2d99dff499d9ff69b dd41627b4b99b873c8923ed2cc2bb897a61d23fb d6a6bbbf9f605b7110ff6c3613c52d65cf3ac3b2 c66dc93b63306f948fa3b2276d6c6e70ce78db0b 9d1aa2142b456996f498e4bf74256e2d8aa0a71e b4a66c24979136be2b95f8e923568e64a80bb945 62d10237733b7e81e07706990e06a2f466e44988 076d0ffc3b7684d5a013f2be04257c071af2e93d
}
tuvuma_integration() (
  local temporary database_pid='' port ready=0
  temporary="$(mktemp -d "${TMPDIR:-/tmp}/ops-tuvuma-check.XXXXXX")"
  trap 'if [[ -n "$database_pid" ]]; then kill "$database_pid" 2>/dev/null || true; wait "$database_pid" 2>/dev/null || true; fi; rm -rf "$temporary"' EXIT
  port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')"
  (umask 077 && : > "$temporary/cli.toml")
  spacetime --config-path "$temporary/cli.toml" start --listen-addr "127.0.0.1:$port" --data-dir "$temporary/database" --non-interactive >"$temporary/database.log" 2>&1 &
  database_pid=$!
  for attempt in {1..100}; do
    if curl -fsS "http://127.0.0.1:$port/v1/ping" >/dev/null 2>&1; then ready=1; break; fi
    kill -0 "$database_pid" 2>/dev/null || break
    sleep 0.1
  done
  [[ "$ready" == 1 ]] || { echo 'Disposable Tuvuma database failed to start.' >&2; return 1; }
  SPACETIME_URL="http://127.0.0.1:$port" make -C workloads/tuvuma integration-test
)
for component in $components; do
  printf 'Checking %s source and disposable fixtures\n' "$component"
  case "$component" in
    ticket-web)
      require_brave
      make -C workloads/ticket-remote web-client-build SPACETIME="$(command -v spacetime)"
      (cd workloads/ticket-remote/web-client && npm test) ;;
    ticket)
      fixture_history 645ca9031b4a89ad3848591127fbae060bac72d5
      require_brave
      make -C workloads/ticket-remote test spacetime-build web-client-build SPACETIME="$(command -v spacetime)" ;;
    train)
      shared_web_check
      fixture_history 95a32f5d46060c5e6020879ea708d283197369b9 cb71307f943eaac3250cb4099dd2ebd5a09c6f74 429965af750a7c7a2395f95de614c5081007bfc3
      mkdir -p output/rust-migration
      make -C workloads/train-bot spacetime-build test build runtime-test SPACETIME="$(command -v spacetime)"
      (cd workloads/train-bot/web-client && npm run build:arrow) ;;
    satiksme)
      shared_web_check
      fixture_history e8c59de862f7d835958537d44edfdcaa0605565f
      make -C workloads/satiksme-bot test live-client-build
      (cd workloads/satiksme-bot/web-client && npm run build:arrow)
      cargo test --locked --manifest-path workloads/satiksme-bot/spacetimedb-rust/Cargo.toml ;;
    tuvuma)
      if [[ -z "${TUVUMA_BASELINE_WASM:-}" ]]; then fixture_history 2e63151e8835890e5df02b0ec52af573ded7b4ef; fi
      make -j2 -C workloads/tuvuma check
      cargo test --locked --manifest-path workloads/tuvuma/server/Cargo.toml
      cargo test --locked --manifest-path workloads/tuvuma/spacetimedb/Cargo.toml
      spacetime build --module-path workloads/tuvuma/spacetimedb
      tuvuma_integration ;;
    housekeeper) make -j2 -C workloads/qbittorrent-housekeeper check ;;
    logging)
      fixture_history f5d84eab6a0ec4e9446977b02764eb5e8073a9da
      make -C workloads/operational-logging test build ;;
    infra)
      if [[ -L infra || -L infra/example.invalid || -L infra/example.invalid/host-mirror ]]; then
        echo 'Private host-mirror permissions require local, non-symlink directories.' >&2
        exit 1
      fi
      bash tools/example.invalid/host-mirror.sh permissions --profile example.invalid --mirror-root infra/example.invalid/host-mirror
      python3 tools/cloud/test_deploy_env.py
      fixture_history d55acc394facf7456afef71197426b61e47eadee
      python3 tools/example.invalid/rust/tests/deployment_archive_e2e.py
      python3 tools/example.invalid/test_deployment_failure_propagation.py
      fixture_history 16f37b6c3bcc9b9502fd6e0000bc13cffd399433 bebfb8c9659a132a0e089ecf673b310a49a95fe2 2bb58075c1b537676b9ee3c1d71831ce68d08937
      fixture_history 8589d879a351b09d7ab8c164443e9735e1308b79 2cb5a13795c8acd1e01564b223c17ec5ea23f7b9 01caa654b79c42ba62e8aed5340ee53d0be20fd6 e51fae56f9adf2334c5ab4640970ecf6d8b1b670 af78e96f2882d51e0d96a18b202cd2bb0954c5ef cb71307f943eaac3250cb4099dd2ebd5a09c6f74 2762d220045464de79d2c1e9fe20f8439b9aa2b5 ab1aab551cf5cd7924c38cca339c17620c1fb4cf 7d8d7f8e007696c42d77d2ca70724cc61f4c76c9
      cargo test --locked --manifest-path tools/example.invalid/rust/Cargo.toml
      cargo build --locked --release --manifest-path tools/example.invalid/rust/Cargo.toml --bins
      python3 tools/example.invalid/rust/tests/config_e2e.py
      python3 tools/example.invalid/rust/tests/config_policy_e2e.py
      python3 tools/example.invalid/rust/tests/netdata_e2e.py
      python3 tools/example.invalid/rust/tests/deployment_validate_e2e.py --native tools/example.invalid/rust/target/release/arbuzas-deployment-validate --candidate-deploy tools/example.invalid/deploy.sh
      python3 tools/example.invalid/rust/tests/meshcentral_validate_e2e.py --native tools/example.invalid/rust/target/release/arbuzas-deployment-validate --candidate tools/example.invalid/deploy.sh
      python3 tools/example.invalid/rust/tests/deployment_service_plan_e2e.py
      python3 tools/example.invalid/rust/tests/deployment_pure_policy_e2e.py tools/example.invalid/rust/target/release/arbuzas-deployment-validate
      python3 tools/example.invalid/rust/tests/qbittorrent_runtime_e2e.py
      python3 tools/example.invalid/rust/tests/tailscale_route_e2e.py
      cargo test --locked --manifest-path workloads/shared-rust/telegramweb/Cargo.toml --all-features
      cargo test --locked --manifest-path infra/example.invalid/tiny-vless/rust/Cargo.toml
      cargo build --locked --release --manifest-path infra/example.invalid/tiny-vless/rust/Cargo.toml
      python3 infra/example.invalid/tiny-vless/test_rate_limit.py
      python3 infra/example.invalid/tiny-vless/test_host_policy.py
      (cd infra/example.invalid/netdata/web-client && npm test && npm run build)
      python3 tools/example.invalid/test_compose_rollback.py
      bash tools/example.invalid/test_host_mirror_secret_policy.sh
      python3 tools/example.invalid/rust/tests/release_env_e2e.py
      bash tools/example.invalid/test_satiksme_analyzer_secret_migration.sh ;;
    automation)
      bash -n "$ROOT/tools/cloud/test_env.sh" || exit $?
      bash tools/cloud/test_env.sh
      bash automation/task-executor/scripts/drain_runner_smoke_test.sh ;;
    pixel-android)
      pixel_environment
      provenance_status=0
      provenance_output="$(bash "$ROOT/pixel/tools/build_orchestrator_apk.sh" --print-provenance)" || provenance_status=$?
      if (( provenance_status != 0 )); then
        exit "$provenance_status"
      fi
      provenance_count=0
      while IFS='=' read -r provenance_field provenance_value || [[ -n "$provenance_field" ]]; do
        case "$provenance_field" in
          '') continue ;;
          ORCHESTRATOR_RELEASE_ID|ORCHESTRATOR_SOURCE_COMMIT|ORCHESTRATOR_SOURCE_DIRTY|ORCHESTRATOR_BUILD_TIME)
            [[ -n "$provenance_value" ]] || { echo 'Incomplete orchestrator provenance.' >&2; exit 1; }
            export "$provenance_field=$provenance_value"
            provenance_count=$((provenance_count + 1))
            ;;
          *)
            echo 'Incomplete orchestrator provenance.' >&2
            exit 1
            ;;
        esac
      done <<<"$provenance_output"
      if (( provenance_count != 4 )); then
        echo 'Incomplete orchestrator provenance.' >&2
        exit 1
      fi
      pixel_history
      if [[ "${PIXEL_HEALTH_MEASURE:-0}" == 1 || "${PIXEL_MEDIA_MEASURE:-0}" == 1 || "${PIXEL_STORE_MEASURE:-0}" == 1 || "${PIXEL_SUPERVISOR_MEASURE:-0}" == 1 || "${PIXEL_VISUAL_MEASURE:-0}" == 1 ]]; then
        (cd pixel/android && ./gradlew test :app:assembleDebug :app:assembleDebugAndroidTest --console=plain)
        for parity in pixel/android/pixel-health/tests/run-*.sh; do
          printf 'Checking Pixel JNI parity: %s\n' "${parity##*/}"
          PIXEL_PARITY_PREPARE_ONLY=0 bash "$parity"
        done
      else
        parity_inits=()
        parity_status=0
        for parity in pixel/android/pixel-health/tests/run-*.sh; do
          printf 'Checking Pixel JNI parity: %s\n' "${parity##*/}"
          parity_output="$(PIXEL_PARITY_PREPARE_ONLY=1 bash "$parity")" || parity_status=$?
          parity_count=0
          parity_init=""
          if [[ -n "$parity_output" ]]; then
            while IFS= read -r parity_line || [[ -n "$parity_line" ]]; do
              case "$parity_line" in
                PIXEL_PARITY_INIT_SCRIPT=*)
                  parity_count=$((parity_count + 1))
                  parity_init="${parity_line#PIXEL_PARITY_INIT_SCRIPT=}"
                  ;;
                *)
                  printf '%s\n' "$parity_line"
                  ;;
              esac
            done <<<"$parity_output"
          fi
          if (( parity_status != 0 )); then
            echo "Parity prepare failed for ${parity##*/}." >&2
            break
          fi
          if (( parity_count != 1 )) || [[ "$parity_init" != /* || -L "$parity_init" || ! -f "$parity_init" || ! -r "$parity_init" ]]; then
            echo "Parity prepare for ${parity##*/} did not emit exactly one readable init script." >&2
            parity_status=1
            break
          fi
          parity_inits+=("--init-script" "$parity_init")
        done
        if (( parity_status == 0 )); then
          for parity_init in "${parity_inits[@]}"; do
            [[ "$parity_init" == --init-script ]] && continue
            if [[ "$parity_init" != /* || -L "$parity_init" || ! -f "$parity_init" || ! -r "$parity_init" ]]; then
              echo 'A parity init script changed before Gradle.' >&2
              parity_status=1
              break
            fi
          done
        fi
        if (( parity_status == 0 )); then
          (cd pixel/android && ./gradlew "${parity_inits[@]}" test :app:assembleDebug :app:assembleDebugAndroidTest :app:visualVerifyRestartIdentity --console=plain) || parity_status=$?
        fi
        if (( parity_status != 0 )); then
          exit "$parity_status"
        fi
      fi ;;
    pixel-runtime)
      pixel_environment
      pixel_history
      cargo test --locked --manifest-path pixel/android/pixel-health/Cargo.toml --all-features
      cargo build --locked --release --manifest-path pixel/android/pixel-health/Cargo.toml --features ticket-health-monitor,workspace-cleanup --bins
      for fixture in pixel/android/runtime-tests/test_*.sh; do
        printf 'Checking Pixel runtime fixture: %s\n' "${fixture##*/}"
        if [[ "${fixture##*/}" == test_pixel_management_health_contract.sh ]]; then
          PIXEL_MANAGEMENT_HEALTH_EXECUTABLE="$ROOT/pixel/android/pixel-health/target/release/pixel-runtime-cleanup" bash "$fixture"
        else
          bash "$fixture"
        fi
      done
      python3 pixel/android/pixel-health/tests/runtime_cleanup_e2e.py pixel/android/pixel-health/target/release/pixel-runtime-cleanup
      ;;
    pixel-access)
      pixel_environment
      bash pixel/tools/test_transport.sh
      python3 pixel/tools/test_mirror_pull.py
      python3 pixel/tools/test_adb_boot.py
      bash pixel/tools/build_dropbear_android_prebuilt.sh --ndk-root "$ANDROID_NDK_HOME" --out-dir "$ROOT/pixel/.artifacts/access/dropbear/2025.89"
      bash pixel/tools/build_tailscale_android_bundle.sh --version v1.80.3 --out-dir "$ROOT/pixel/.artifacts/access/tailscale/v1.80.3" ;;
    pixel-tools)
      pixel_environment
      pixel_history
      python3 pixel/tools/sync_component_registry.py --check
      python3 pixel/tools/validate_contracts.py
      python3 pixel/tools/tests/test_ticket_health_monitor_rust.py
      python3 pixel/tools/tests/test_workspace_cleanup_rust.py
      python3 pixel/tools/tests/test_control_code_cleanup_handoff.py ;;
    pixel-keyboard-container)
      require_tool docker
      docker info >/dev/null
      docker run --rm --init --network none --cpus=1 --memory=1g --memory-swap=1g \
        -v "$ROOT/pixel/android/ticket-root-keyboard:/input:ro" -w /work "rust:$CLOUD_RUST_VERSION-bookworm" \
        bash -c 'cp -R /input/. /work/ && cargo build --locked --offline --release && python3 tests/process_contract.py target/release/ticket-root-keyboard' ;;
  esac
done
echo 'Selected source checks passed. Builds can refresh tracked generated assets; inspect the diff before saving. Live deployment, signed-in sessions and phone behavior require separate verification.'
