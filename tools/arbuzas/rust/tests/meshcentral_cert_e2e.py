#!/usr/bin/env python3
"""Frozen/native renewal owners in a private Linux mount namespace.

The real kernel, install utility and certificate file operations are exercised.
Docker is an executable adapter, so there is no DNS, ACME or live restart.
"""
import hashlib,json,os,pathlib,resource,signal,subprocess,sys,tempfile,time

REPO=pathlib.Path(__file__).resolve().parents[4]
NATIVE=pathlib.Path(os.environ.get('MESH_NATIVE',REPO/'tools/example.invalid/rust/target/release/arbuzas-meshcentral-renew-cert'))
TARGETS={'state':'/srv/example.invalid/meshcentral/certbot','secrets':'/etc/example.invalid/secrets/meshcentral','current':'/etc/example.invalid/current','run':'/run'}
CASES=['issue','renew','unconfigured','compose-failure','lock-held','certbot-failure','name-conflict','missing-secret','short-write','second-publish-failure','interrupted-certbot','fifo-secret']
TOKEN=b'owned-synthetic-token\r\nnext\n'
PUBLIC=b'owned new certificate\n'*2048
PRIVATE=b'owned new private key\n'

def wait_for(test,timeout=5):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        if test():return
        time.sleep(.01)
    raise AssertionError('owned certificate journey did not reach expected state')

def inside(base,kind,case):
    for name,target in TARGETS.items():
        subprocess.run(['mount','--bind',str(base/name),target],check=True)
    if case=='second-publish-failure':
        subprocess.run(['mount','--bind',str(base/'secrets/webserver-cert-private.key'),'/etc/example.invalid/secrets/meshcentral/webserver-cert-private.key'],check=True)
    environment=dict(os.environ,PATH=str(base/'bin')+os.pathsep+os.environ['PATH'],F_LOG=str(base/'docker.jsonl'),F_BASE=str(base),F_CASE=case)
    directories=[pathlib.Path(TARGETS['state'])/name for name in ['config','work','logs']]+[pathlib.Path(TARGETS['secrets'])]
    directory_owners={str(path):(path.stat().st_uid,path.stat().st_gid) if path.exists() else (0,0) for path in directories}
    command=['/bin/sh',str(base/'old.sh')] if kind=='old' else [str(NATIVE)]
    def cap():
        if case=='short-write':resource.setrlimit(resource.RLIMIT_FSIZE,(2048,2048))
    p=subprocess.Popen(command,env=environment,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True,preexec_fn=cap if case=='short-write' else None)
    elapsed=None
    if case=='fifo-secret':
        try:stdout,stderr=p.communicate(timeout=.4);bounded=True
        except subprocess.TimeoutExpired:
            bounded=False;os.killpg(p.pid,signal.SIGKILL);stdout,stderr=p.communicate(timeout=3)
        assert bounded,(kind,'FIFO credential hung instead of failing before effects')
    elif case=='interrupted-certbot':
        wait_for(lambda:(base/'docker-active').exists())
        start=time.monotonic();p.send_signal(signal.SIGTERM)
        try:stdout,stderr=p.communicate(timeout=1.5);bounded=True
        except subprocess.TimeoutExpired:
            bounded=False;os.killpg(p.pid,signal.SIGKILL);stdout,stderr=p.communicate(timeout=3)
        elapsed=time.monotonic()-start
        assert bounded==(kind=='native'),(kind,bounded)
    else:
        stdout,stderr=p.communicate(timeout=10)
    log=[json.loads(row) for row in (base/'docker.jsonl').read_text().splitlines()] if (base/'docker.jsonl').exists() else []
    success=case in ['issue','renew','unconfigured','compose-failure']
    assert (p.returncode==0)==(success or case=='lock-held'),(kind,case,p.returncode,stderr)
    public=pathlib.Path(TARGETS['secrets'])/'webserver-cert-public.crt'
    private=pathlib.Path(TARGETS['secrets'])/'webserver-cert-private.key'
    old_public=b'previous public certificate\n';old_private=b'previous private key\n'
    restart=any(args[-2:]==['restart','meshcentral'] for args in log)
    assert restart==(case in ['issue','renew']),(case,log)
    if success:
        assert public.read_bytes()==PUBLIC and private.read_bytes()==PRIVATE
        for path in directories:
            m=path.stat();assert (m.st_uid,m.st_gid,m.st_mode&0o7777)==(*directory_owners[str(path)],0o700)
        for path,mode in [(public,0o644),(private,0o600)]:
            m=path.stat();assert (m.st_uid,m.st_gid,m.st_mode&0o7777)==(0,0,mode)
    elif case in ['short-write','second-publish-failure'] and kind=='old':
        assert public.read_bytes()!=old_public
    else:
        assert public.read_bytes()==old_public and private.read_bytes()==old_private
    lock=pathlib.Path('/run/arbuzas-meshcentral-cert-renew.lock')
    if case=='lock-held':assert lock.is_dir() and not log
    elif kind=='native':assert not lock.exists() and not list(pathlib.Path(TARGETS['secrets']).glob('.meshcentral-cert.*'))
    if case in ['missing-secret','fifo-secret'] and kind=='old':assert lock.is_dir()
    cleanup=[args for args in log if args[:2]==['rm','-f']]
    assert bool(cleanup)==(kind=='native' and case in ['certbot-failure','interrupted-certbot']),(case,log)
    if cleanup:assert cleanup==[['rm','-f','c'*64]]
    runs=[args for args in log if args[:1]==['run']]
    if runs:
        args=runs[0]
        assert 'certbot/dns-cloudflare@sha256:ed5e95feb4d64690df77b4628876f3b72ae856d6e0acd51927a2fd45baf1ccd2' in args
        assert ('renew' in args)==(case=='renew')
        assert ('certonly' in args)==(case!='renew')
        if case!='renew':assert args[-2:]==['--domain','example.invalid'] and args[args.index('--rsa-key-size')+1]=='2048'
        assert not any('owned-synthetic-token' in arg for arg in args)
        credential=pathlib.Path(TARGETS['state'])/'cloudflare.ini'
        assert credential.read_bytes()==b'dns_cloudflare_api_token = owned-synthetic-tokennext\n'
        m=credential.stat();assert (m.st_uid,m.st_gid,m.st_mode&0o7777)==(0,0,0o600)
    assert not list(pathlib.Path(TARGETS['state']).glob('.certbot-cid.*'))
    # Check the exact child recorded by the Docker adapter, not a process name.
    if kind=='native' and case=='interrupted-certbot':
        pid=int((base/'docker-active').read_text())
        try:state=pathlib.Path(f'/proc/{pid}/stat').read_text().split(') ')[1].split()[0]
        except (FileNotFoundError,ProcessLookupError):state='gone'
        assert state in ['gone','Z'],state
    return {'case':case,'owner':kind,'exit':p.returncode,'publicSha':hashlib.sha256(public.read_bytes()).hexdigest(),'restart':restart,'stopSeconds':elapsed}

if len(sys.argv)>1 and sys.argv[1]=='inside':
    NATIVE=pathlib.Path(sys.argv[5])
    print(json.dumps(inside(pathlib.Path(sys.argv[2]),sys.argv[3],sys.argv[4])));sys.exit()

RESULTS=[]
with tempfile.TemporaryDirectory(prefix='mesh-cert-cli-') as temporary:
    root=pathlib.Path(temporary)
    supplied=os.environ.get('MESH_OLD')
    old=pathlib.Path(supplied).read_bytes() if supplied else subprocess.check_output(['git','-C',str(REPO),'show','af78e96f:infra/example.invalid/meshcentral/renew-cert.sh'])
    for case in CASES:
        for kind in ['old','native']:
            base=root/(case+'-'+kind);base.mkdir()
            for name in TARGETS:(base/name).mkdir()
            (base/'state/config/live/mesh-jolkins').mkdir(parents=True)
            (base/'state/config/live/mesh-jolkins/fullchain.pem').write_bytes(PUBLIC)
            (base/'state/config/live/mesh-jolkins/privkey.pem').write_bytes(PRIVATE)
            if case=='renew':
                (base/'state/config/renewal').mkdir();(base/'state/config/renewal/mesh-jolkins.conf').touch()
            (base/'secrets/cloudflare-api-token').write_bytes(TOKEN)
            (base/'secrets/webserver-cert-public.crt').write_bytes(b'previous public certificate\n')
            (base/'secrets/webserver-cert-private.key').write_bytes(b'previous private key\n')
            (base/'secrets/webserver-cert-private.key').chmod(0o600)
            (base/'secrets/cloudflare-api-token').chmod(0o600)
            if case=='lock-held':(base/'run/arbuzas-meshcentral-cert-renew.lock').mkdir()
            if case=='missing-secret':(base/'secrets/cloudflare-api-token').unlink()
            if case=='fifo-secret':
                (base/'secrets/cloudflare-api-token').unlink();os.mkfifo(base/'secrets/cloudflare-api-token',0o600)
            (base/'old.sh').write_bytes(old)
            bin=base/'bin';bin.mkdir()
            docker=bin/'docker'
            docker.write_text('''#!'''+sys.executable+'''
import json,os,pathlib,sys,time
args=sys.argv[1:];base=pathlib.Path(os.environ['F_BASE']);case=os.environ['F_CASE']
with open(os.environ['F_LOG'],'a') as f:f.write(json.dumps(args)+'\\n')
if args[:1]==['run']:
    if case=='name-conflict':sys.exit(125)
    if '--cidfile' in args:pathlib.Path(args[args.index('--cidfile')+1]).write_text('c'*64)
    if case=='interrupted-certbot':
        (base/'docker-active').write_text(str(os.getpid()));time.sleep(30)
    if case=='certbot-failure':sys.exit(17)
elif args[-2:]==['config','--services']:
    if case=='compose-failure':sys.exit(17)
    print('other' if case=='unconfigured' else 'other\\nmeshcentral')
elif args[:2]==['rm','-f']:pass
''');docker.chmod(0o755)
            try:
                # All files and kernel mount points are owned by this fixture.
                subprocess.run(['sudo','-n','chown','-R','0:0',str(base/'secrets')],check=True)
                r=subprocess.run(['sudo','-n','unshare','-m','--propagation','private',sys.executable,'-B',str(pathlib.Path(__file__).resolve()),'inside',str(base),kind,case,str(NATIVE)],env=os.environ,capture_output=True,text=True,timeout=20)
                assert r.returncode==0,(case,kind,r.stdout,r.stderr)
                RESULTS.append(json.loads(r.stdout))
            finally:
                subprocess.run(['sudo','-n','chown','-R',str(os.getuid())+':'+str(os.getgid()),str(base)],check=True)
print(json.dumps({'namespaceCliCases':len(RESULTS),'passed':RESULTS,'liveDnsAcmeRestarts':False},indent=2))
