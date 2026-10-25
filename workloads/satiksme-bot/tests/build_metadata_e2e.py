#!/usr/bin/env python3
"""Current Satiksme/Train metadata launchers and real Go artifact readback."""
import json,os,shutil,subprocess,sys,tempfile
from datetime import datetime,timezone
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3]
FIELDS=['Commit','BuildTime','Dirty','ReleaseID','SourceSHA256']

def main():
 count=0
 with tempfile.TemporaryDirectory(prefix='public-build-metadata-') as temporary:
  base=Path(temporary).resolve()
  for workload,prefix,module,toolchain in [('satiksme-bot','SATIKSME','satiksmebot','go1.27.3'),('train-bot','TRAIN','github.com/ropepop/ops/workloads/train-bot','go1.26.10')]:
   root=base/workload;(root/'scripts').mkdir(parents=True);(root/'internal/version').mkdir(parents=True)
   shutil.copy2(ROOT/'workloads'/workload/'scripts/ldflags.sh',root/'scripts/ldflags.sh')
   shutil.copy2(ROOT/'workloads'/workload/'internal/version/version.go',root/'internal/version/version.go')
   (root/'go.mod').write_text('module '+module+'\n\ngo 1.26.0\n')
   (root/'main.go').write_text('package main\nimport("encoding/json";"os";v "'+module+'/internal/version")\nfunc main(){json.NewEncoder(os.Stdout).Encode(map[string]string{"Commit":v.Commit,"BuildTime":v.BuildTime,"Dirty":v.Dirty,"ReleaseID":v.ReleaseID,"SourceSHA256":v.SourceSHA256})}\n')
   clocks=root/'clock';clocks.mkdir();date=clocks/'date';date.write_text('#!/bin/sh\nprintf "%s\\n" "$METADATA_CLOCK"\nexit "${METADATA_DATE_EXIT:-0}"\n');date.chmod(0o755)
   compiler=root/'compiler';compiler.write_text('#!'+sys.executable+'\nimport os,json,sys\nprint(json.dumps({"args":sys.argv[1:],"cwd":os.getcwd()}))\nsys.exit(int(os.environ.get("COMPILER_EXIT","0")))\n');compiler.chmod(0o755)
   env={k:v for k,v in os.environ.items() if not k.startswith(('ARBUZAS_RELEASE_','SATIKSME_','TRAIN_','GO'))};env.update(PATH=str(clocks)+os.pathsep+os.environ['PATH'],METADATA_CLOCK='2026-09-30T01:02:03Z',TZ='Pacific/Honolulu',GOTOOLCHAIN=toolchain,GOENV='off',GOFLAGS='',GOWORK='off',CGO_ENABLED='0')
   script=root/'scripts/ldflags.sh'
   def capture(changes=None,code=0,args=None):
    nonlocal count
    command=['bash',str(script),*(args if args is not None else ['--go',str(compiler),'build','-o','output with space','line\nnext'])]
    result=subprocess.run(command,cwd=root,env=env|(changes or {}),capture_output=True,text=True,timeout=20);count+=1
    assert result.returncode==code,(prefix,changes,result)
    if code:assert not result.stdout,(prefix,changes,result.stdout);return
    reply=json.loads(result.stdout);arguments=reply['args'];assert reply['cwd']==str(root) and arguments[:2]==['build','-ldflags'] and arguments[3:]==['-o','output with space','line\nnext']
    flags=arguments[2].split();facts={}
    for index,flag in enumerate(flags):
     if flag=='-X':
      key,value=flags[index+1].split('=',1);assert key.startswith(module+'/internal/version.');facts[key.rsplit('.',1)[1]]=value
    assert set(facts)==set(FIELDS),facts
    return facts
   assert capture()==dict(zip(FIELDS,['nogit',env['METADATA_CLOCK'],'unknown','unknown','unknown']))
   for raw,wanted in [('clean','clean'),('dirty','dirty'),('unknown','unknown'),('false','clean'),('0','clean'),('no','clean'),('False','dirty'),(' DIRTY ','dirty')]:assert capture({'ARBUZAS_RELEASE_SOURCE_COMMIT':'release-1','ARBUZAS_RELEASE_SOURCE_DIRTY':raw})['Dirty']==wanted
   for field in ('SOURCE_COMMIT','ID','SOURCE_SHA256'):
    for bad in ('a b','a\nnext','$(touch invalid)','Rīga','a"b'):
     capture({'ARBUZAS_RELEASE_'+field:bad},code=2)
   for args in ([],['--rust'],['--go'],['--go',str(compiler),'version']):capture(args=args,code=2)
   capture({'METADATA_DATE_EXIT':'23'},code=23)
   result=subprocess.run(['bash',str(script),'--go',str(compiler),'build'],cwd=root,env=env|{'COMPILER_EXIT':'37'},capture_output=True);assert result.returncode==37;count+=1
   partial=capture({'ARBUZAS_RELEASE_SOURCE_COMMIT':'provided'});assert partial['Commit']=='provided' and partial['Dirty']=='unknown'
   subprocess.run(['git','init','-q'],cwd=root,check=True)
   unborn=capture();assert unborn['Commit']=='nogit' and unborn['Dirty']=='dirty'
   subprocess.run(['git','-c','user.name=Fixture','-c','user.email=user@example.invalid','add','.'],cwd=root,check=True)
   subprocess.run(['git','-c','user.name=Fixture','-c','user.email=user@example.invalid','commit','-qm','synthetic baseline'],cwd=root,check=True)
   commit=subprocess.check_output(['git','rev-parse','--short=12','HEAD'],cwd=root,text=True).strip()
   facts=capture();assert facts['Commit']==commit and facts['Dirty']=='clean'
   partial=capture({'ARBUZAS_RELEASE_SOURCE_COMMIT':'provided'});assert partial['Commit']=='provided' and partial['Dirty']=='clean'
   partial=capture({'ARBUZAS_RELEASE_SOURCE_DIRTY':'dirty'});assert partial['Commit']==commit and partial['Dirty']=='dirty'
   (root/'untracked').write_text('synthetic');assert capture()['Dirty']=='clean'
   (root/'main.go').write_text((root/'main.go').read_text()+'\n');assert capture()['Dirty']=='dirty'
   subprocess.run(['git','add','main.go'],cwd=root,check=True);assert capture()['Dirty']=='dirty'
   subprocess.run(['git','checkout','--detach','-q'],cwd=root,check=True);assert capture()['Commit']==commit
   explicit={'ARBUZAS_RELEASE_SOURCE_COMMIT':'accepted-release','ARBUZAS_RELEASE_SOURCE_DIRTY':'clean','ARBUZAS_RELEASE_ID':'fixture-release','ARBUZAS_RELEASE_SOURCE_SHA256':'ab'*32}
   artifact=root/'artifact'
   subprocess.run(['bash',str(script),'--go',shutil.which('go'),'build','-mod=readonly','-o',str(artifact),'.'],cwd=root,env=env|explicit,capture_output=True,check=True,timeout=90)
   readback=json.loads(subprocess.check_output([str(artifact)],env=env|{prefix+'_COMMIT':'must-not-override'}));assert readback==dict(zip(FIELDS,['accepted-release',env['METADATA_CLOCK'],'clean','fixture-release','ab'*32])),readback;count+=1
   print('PASS',prefix,'current public metadata argv/admission/Git and real Go artifact readback')
 print(f'PASS {count} current metadata contracts; no retired compiler or artifact required')
if __name__=='__main__':main()
