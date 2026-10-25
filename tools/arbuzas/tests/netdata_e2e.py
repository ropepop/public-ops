#!/usr/bin/env python3
"""Current Netdata CLI/filesystem contracts; no production seam or source-shape assertion.

This owns the managed HTML bytes, all-entrypoint planning, metadata and failure
contract. A missed Unicode viewport, premature write or non-atomic replacement
changes observable output/files. Assertions use public process results and filesystem state.
"""
import json,os,pathlib,resource,stat,subprocess,sys,tempfile

REPO=pathlib.Path(__file__).resolve().parents[3]
NATIVE=pathlib.Path(os.environ.get('NETDATA_NATIVE',REPO/'tools/example.invalid/go/bin/arbuzas-netdata-dashboard-native'))
ENTRIES=['index.html','v3/agent.html','v3/index.html','v3/local-agent.html']
SCRIPT='native-mobile.ABCDEF12.js';CSS='native-mobile.ABCDEF12.css'
VIEWPORT='width=device-width, initial-scale=1, viewport-fit=cover'
MANIFEST={'assets':[SCRIPT,CSS],'nativeMobile':{'script':SCRIPT,'stylesheet':CSS,'viewport':VIEWPORT}}
BASE='<html><head><title>upstream stays</title></head><body>native dashboard</body></html>'
BLOCK='<!-- arbuzas-native-mobile:start --><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><link rel="stylesheet" href="/example.invalid/native-mobile.ABCDEF12.css" data-kitty-netdata-mobile="stylesheet"><script defer src="/example.invalid/native-mobile.ABCDEF12.js" data-kitty-netdata-mobile="script"></script><!-- arbuzas-native-mobile:end -->'

def setup(root,document=BASE):
    (root/'example.invalid').mkdir(parents=True)
    (root/'example.invalid/build.json').write_text(json.dumps(MANIFEST))
    for name in [SCRIPT,CSS]: (root/'example.invalid'/name).write_text('real built fixture asset')
    for name in ENTRIES:
        p=root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(document);p.chmod(0o640)

def snapshot(root):
    out={}
    for p in sorted(root.rglob('*')):
        m=p.lstat();key=str(p.relative_to(root))
        value={'mode':stat.S_IMODE(m.st_mode),'uid':m.st_uid,'gid':m.st_gid,'type':stat.S_IFMT(m.st_mode)}
        if p.is_symlink(): value['link']=os.readlink(p).replace(str(root),'<ROOT>')
        elif stat.S_ISREG(m.st_mode): value['bytes']=p.read_bytes().hex()
        out[key]=value
    return out

def invoke(command,root,action='apply',extra=(),limit=None):
    def cap():
        if limit is not None: resource.setrlimit(resource.RLIMIT_FSIZE,(limit,limit))
    extra=[x.replace('{ROOT}',str(root)) for x in extra]
    r=subprocess.run([*command,action,'--web-root',str(root),*extra],capture_output=True,preexec_fn=cap if limit is not None else None,timeout=30)
    return {'rc':r.returncode,'stdout':r.stdout.replace(os.fsencode(root),b'<ROOT>'),'stderr':bool(r.stderr),'files':snapshot(root)}

def case(name,prepare=lambda root:None,actions=('apply',),document=BASE,extra=(),limit=None,expect=None):
    results=[]
    with tempfile.TemporaryDirectory(prefix='netdata-cli-') as temporary:
        base=pathlib.Path(temporary)
        for index,command in enumerate(COMMANDS):
            root=base/str(index);setup(root,document);prepare(root)
            initial=snapshot(root)
            outputs=[]
            for action in actions: outputs.append(invoke(command,root,action,extra,limit))
            if expect: expect(root,outputs)
            results.append(outputs)
    if expect is None:
        assert all(row['rc']==0 for row in results[0]), (name, results[0])
        for action,row in zip(actions,results[0]):
            if action in ('apply','check') and row['rc']==0:
                for entry in ENTRIES:
                    assert 'arbuzas-native-mobile:start' in bytes.fromhex(row['files'][entry]['bytes']).decode(), (name,entry)
                    expected_mode=initial[entry]['mode']&~0o4000
                    if sys.platform!='linux' or expected_mode&0o010:expected_mode&=~0o2000
                    assert row['files'][entry]['mode']==expected_mode and row['files'][entry]['uid']==initial[entry]['uid']
                    if 'original.html' in initial:assert row['files']['original.html']==initial['original.html']
            if action=='remove':
                assert all('arbuzas-native-mobile:start' not in bytes.fromhex(row['files'][entry]['bytes']).decode() for entry in ENTRIES)

    CASES.append(name)

def failure(root,outputs): assert all(o['rc']==1 and not o['stdout'] and o['stderr'] for o in outputs)
def assert_code(outputs,code): assert all(o['rc']==code and not o['stdout'] and o['stderr'] for o in outputs)
def injected(root,outputs):
    assert outputs[0]['rc']==0
    assert all((root/p).read_text()==BASE.replace('<head>','<head>'+BLOCK) for p in ENTRIES)

def best_effort(root,outputs):
    row=outputs[0]
    assert row['rc']==0 and row['stderr']
    for entry in ENTRIES[:-1]:
        assert (root/entry).read_text()==BASE.replace('<head>','<head>'+BLOCK)
    final=root/ENTRIES[-1]
    if final.is_symlink():assert os.readlink(final)=='../original.html' and (root/'original.html').read_text()==BASE
    elif final.exists():assert final.read_bytes() in (b'<no-head/>',b'\xff')

COMMANDS=[[str(NATIVE)]];CASES=[]
case('complete managed injection',expect=injected)
case('apply retry/check/remove retry',actions=('apply','apply','check','remove','remove'))
case('check missing managed block',actions=('check',),expect=failure)
case('remove requires no manifest',prepare=lambda r:(r/'example.invalid/build.json').unlink(),actions=('remove',))
case('upstream responsive viewport',document=BASE.replace('<head>','<head><meta name="viewport" content="initial-scale=2,width=device-width">'),actions=('apply','check','apply','remove'))
case('existing managed refresh',document=BASE.replace('<head>','<head>'+BLOCK.replace('ABCDEF12','OLDOLD12')),actions=('apply','check','apply','remove'))
for label,document in [
    ('no head',BASE.replace('<head>','<section>').replace('</head>','</section>')),
    ('duplicate head',BASE.replace('<head>','<head><head>')),
    ('fixed upstream viewport',BASE.replace('<head>','<head><meta name="viewport" content="width=1000">')),
    ('duplicate viewport',BASE.replace('<head>','<head><meta name="viewport" content="width=device-width"><meta name="viewport" content="width=device-width">')),
    ('duplicate markers',BASE.replace('<head>','<head>'+BLOCK+BLOCK)),
    ('missing end marker',BASE.replace('<head>','<head><!-- arbuzas-native-mobile:start -->')),
    ('reversed markers',BASE.replace('<head>','<head><!-- arbuzas-native-mobile:end --><!-- arbuzas-native-mobile:start -->')),
]: case(label,document=document,expect=failure)
for space in ['\t','\n','\u0085','\u00a0','\u2003','\u001c','\u001f']:
    case(f'head/attribute whitespace {ord(space):x}',document=BASE.replace('<head>',f'<head{space}x="y"><meta name{space}={space}"viewport" content="width{space}={space}device-width">'),actions=('apply','check','remove'))
for delimiter in ['\u0301','\u203f','²','λ','\U0002ebf0','😀']:
    case(f'viewport Unicode boundary {ord(delimiter):x}',document=BASE.replace('<head>',f'<head><meta{delimiter} name="viewport" content="width=device-width">'),actions=('apply','check','remove'))
    case(f'attribute Unicode boundary {ord(delimiter):x}',document=BASE.replace('<head>',f'<head><meta x{delimiter}name="viewport" content="width=device-width">'),actions=('apply','check','remove'))
for letter in ['i','I','İ','ı']:
    case(f'casefold I {ord(letter):x}',document=BASE.replace('<head>',f'<head><meta name="v{letter}ewport" content="w{letter}dth=dev{letter}ce-w{letter}dth">'),actions=('apply','check','remove'))
for mode in [0o400,0o600,0o644,0o6755,0o2640,0o1644]:
    case(f'entrypoint mode {mode:o}',prepare=lambda r,m=mode:[(r/p).chmod(m) for p in ENTRIES],actions=('apply','check','remove'))
case('CRLF normalization',document=BASE.replace('<head>','<head>\r\n').replace('</head>','\r</head>'),actions=('apply','check','remove'))
case('planning rejects last bad entry before first write',prepare=lambda r:(r/ENTRIES[-1]).write_text('<no-head/>'),expect=failure)
case('best effort commits valid entries',prepare=lambda r:(r/ENTRIES[-1]).write_text('<no-head/>'),extra=('--best-effort',),expect=best_effort)
case('missing entrypoint',prepare=lambda r:(r/ENTRIES[-1]).unlink(),expect=failure)
case('missing entrypoint best effort',prepare=lambda r:(r/ENTRIES[-1]).unlink(),extra=('--best-effort',),expect=best_effort)
case('non-UTF8 entrypoint',prepare=lambda r:(r/ENTRIES[-1]).write_bytes(b'\xff'),expect=failure)
case('non-UTF8 entrypoint best effort',prepare=lambda r:(r/ENTRIES[-1]).write_bytes(b'\xff'),extra=('--best-effort',),expect=best_effort)
def link(root):
    p=root/ENTRIES[-1];p.rename(root/'original.html');p.symlink_to('../original.html')
case('final symlink refusal',prepare=link,expect=failure)
case('final symlink best effort',prepare=link,extra=('--best-effort',),expect=best_effort)
def parent_link(root):
    (root/'v3').rename(root/'actual-v3');(root/'v3').symlink_to('actual-v3',target_is_directory=True)
def linked_parent(root,outputs):
    for action,row in zip(('apply','check','remove'),outputs):
        assert row['rc']==0 and row['files']['v3']['link']=='actual-v3'
        for entry in ['index.html','actual-v3/agent.html','actual-v3/index.html','actual-v3/local-agent.html']:
            present='arbuzas-native-mobile:start' in bytes.fromhex(row['files'][entry]['bytes']).decode()
            assert present==(action!='remove'),(action,entry)
case('parent directory symlink accepted',prepare=parent_link,actions=('apply','check','remove'),expect=linked_parent)
def alias_parent(root):
    setup(root/'v3');(root/'v3/nested').mkdir();(root/'alias').symlink_to('v3/nested',target_is_directory=True)
def selected_parent(root,outputs):
    files=outputs[0]['files']
    assert bytes.fromhex(files['index.html']['bytes']).decode()==BASE,'unselected root was changed by lexical path cleanup'
    assert BLOCK in bytes.fromhex(files['v3/index.html']['bytes']).decode(),'kernel-selected parent was not patched'
case('web-root symlink parent traversal retains selected directory',prepare=alias_parent,actions=('apply','check','remove'),extra=('--web-root={ROOT}/alias/..',),expect=selected_parent)
case('hardlink old inode retained',prepare=lambda r:(r/'original.html').hardlink_to(r/'index.html'),actions=('apply','check','apply'))
case('FIFO entrypoint refused',prepare=lambda r:((r/ENTRIES[-1]).unlink(),os.mkfifo(r/ENTRIES[-1])),expect=failure)
for label,data in [('malformed JSON','{'),('wrong native contract','{}'),('unsafe asset',json.dumps({**MANIFEST,'nativeMobile':{**MANIFEST['nativeMobile'],'script':'../escape.js'}}))]:
    for effort in [False,True]:
        case(f'{label} best_effort={effort}',prepare=lambda r,d=data:(r/'example.invalid/build.json').write_text(d),extra=('--best-effort',) if effort else (),expect=(lambda r,o: assert_code(o,0)) if effort else failure)
case('empty actual asset',prepare=lambda r:(r/'example.invalid'/SCRIPT).write_bytes(b''),expect=failure)
case('real short write preserves destinations',document=BASE.replace('<body>','<body>'+('x'*16384)),limit=4096,expect=failure)
case('CLI equals web-root',extra=('--web-root={ROOT}',),expect=injected)
case('CLI option prefix',extra=('--web={ROOT}',),expect=injected)
case('CLI missing option value',extra=('--manifest',),expect=lambda r,o:assert_code(o,2))
case('CLI option is not a filename value',extra=('--manifest','--best-effort'),expect=lambda r,o:assert_code(o,2))
case('non-object manifest remains fatal with best effort',prepare=lambda r:(r/'example.invalid/build.json').write_text('[]'),extra=('--best-effort',),expect=failure)
# Current CLI distinguishes omitted from explicitly empty manifest paths.
with tempfile.TemporaryDirectory(prefix='netdata-empty-manifest-') as tmp:
    root=pathlib.Path(tmp);setup(root);before=snapshot(root)
    result=invoke([str(NATIVE)],root,extra=('--manifest=',))
    assert result['rc']==1 and result['stderr'] and not result['stdout']
    assert snapshot(root)==before,'explicit missing manifest must deny before any write'
CASES.append('explicit empty manifest denies before writes')
with tempfile.TemporaryDirectory(prefix='netdata-number-argument-') as tmp:
    root=pathlib.Path(tmp);setup(root);before=snapshot(root)
    result=invoke([str(NATIVE)],root,extra=('--manifest','-0x1p0'))
    assert result['rc']==2 and result['stderr'] and not result['stdout']
    assert snapshot(root)==before
CASES.append('current CLI rejects Go-only negative number spelling')
print(json.dumps({'cliFilesystemCases':len(CASES),'passed':CASES},indent=2))
