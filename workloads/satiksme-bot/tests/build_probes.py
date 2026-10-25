"""Build fixed current-owner probes from disposable public source copies."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT=Path(__file__).resolve().parents[1]
SUPPORT=Path(__file__).resolve().parent/'support'

def build(kind):
    if kind not in ('effects','worker','analyzer','decision','collector','config','catalog','database','telegram','http'):
        raise ValueError('unknown current probe kind')
    binary=ROOT/'bin'/f'satiksme-{kind}-probe'
    binary.parent.mkdir(exist_ok=True)
    environment=os.environ|{'GOTOOLCHAIN':'go1.27.3','GOENV':'off','GOFLAGS':'','GOWORK':'off','CGO_ENABLED':'0','GOOS':'','GOARCH':'','GOAMD64':'v1','GOMAXPROCS':'2'}
    with tempfile.TemporaryDirectory(prefix='satiksme-current-probe-') as raw:
        directory=Path(raw).resolve();source=directory/'satiksme-bot';source.mkdir()
        for name in ('go.mod','go.sum'):shutil.copy2(ROOT/name,source/name)
        ignored=shutil.ignore_patterns('bin','target','node_modules','__pycache__','.env','.git')
        shutil.copytree(ROOT/'internal',source/'internal',ignore=ignored)
        shutil.copytree(ROOT.parent/'shared-go',directory/'shared-go',ignore=ignored)
        for name in ('transit.js','transit.css'):
            shutil.copy2(ROOT.parent/'shared-web'/name,source/'internal/web/static'/name)
        if kind in ('effects','worker','analyzer','decision','collector'):
            fixture=SUPPORT/(f'{kind}_current_probe.go.txt' if kind in ('effects','worker') else f'{kind}_probe.go.txt')
            shutil.copy2(fixture,source/'internal/chatanalyzer/current_probe_test.go')
            command=['go','test','-c','-vet=off','-mod=readonly','-p=1','-trimpath','-tags=timetzdata','-o',str(binary),'./internal/chatanalyzer']
        else:
            package=source/f'cmd/fixture-{kind}';package.mkdir(parents=True)
            shutil.copy2(SUPPORT/f'{kind}_probe.go.txt',package/'main.go')
            command=['go','build','-mod=readonly','-p=1','-trimpath','-tags=timetzdata','-o',str(binary),f'./cmd/fixture-{kind}']
        subprocess.run(command,cwd=source,env=environment,check=True)
    return binary

if __name__=='__main__':
    import sys
    print(build(sys.argv[1]))
