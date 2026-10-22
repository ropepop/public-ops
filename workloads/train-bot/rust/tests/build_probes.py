#!/usr/bin/env python3
"""Build the three fixed current-owner probes from isolated public source copies."""
import argparse
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile

WORKLOAD = Path(__file__).resolve().parents[2]
SUPPORT = Path(__file__).resolve().parent / 'support'


def source(path):
    info = path.lstat()
    if not stat.S_ISREG(info.st_mode) or not info.st_size:
        raise SystemExit(f'probe source must be a regular non-linked non-empty file: {path}')
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('kind', choices=('http', 'bot', 'runtime'))
    kind = parser.parse_args().kind
    output = WORKLOAD / 'bin' / {'http':'train-http-probe', 'bot':'train-bot-probe', 'runtime':'train-bot-fixture'}[kind]
    output.parent.mkdir(exist_ok=True)
    if output.parent.is_symlink() or output.is_symlink():
        raise SystemExit('prepared probe output must not use a symlink')
    env = dict(os.environ, GOTOOLCHAIN='go1.26.10', GOENV='off', CGO_ENABLED='0', GOFLAGS='', GOWORK='off', GOMAXPROCS='2')
    env.pop('GOOS', None)
    env.pop('GOARCH', None)
    with tempfile.TemporaryDirectory(prefix='train-go-probe-source-') as raw:
        root = Path(raw).resolve()
        module = root / 'train-bot'
        module.mkdir()
        for name in ('go.mod', 'go.sum'):
            shutil.copy2(source(WORKLOAD / name), module / name)
        ignored = shutil.ignore_patterns('node_modules', 'target', 'bin', '.git', '__pycache__', '.env')
        for name in ('cmd', 'internal'):
            shutil.copytree(WORKLOAD / name, module / name, ignore=ignored, symlinks=True)
        shared = WORKLOAD.parent / 'shared-go'
        shared_copy = root / 'shared-go'
        shared_copy.mkdir()
        shutil.copy2(source(shared / 'go.mod'), shared_copy / 'go.mod')
        if (shared / 'go.sum').exists():
            shutil.copy2(source(shared / 'go.sum'), shared_copy / 'go.sum')
        # This workload's single shared Go dependency is the current auth owner.
        shutil.copytree(shared / 'telegramweb', shared_copy / 'telegramweb', ignore=ignored, symlinks=True)
        for name in ('transit.js', 'transit.css'):
            target = module / 'internal/web/static' / name
            if target.is_symlink(): target.unlink()
            shutil.copy2(source(WORKLOAD.parent / 'shared-web' / name), target)
        replace = {}
        if kind == 'http':
            main_source = module / 'cmd/bot/main.go'
            replace[str(main_source)] = str(source(SUPPORT / 'go_http_probe.txt'))
            server = module / 'internal/web/server.go'
            text = source(server).read_text()
            needle = 'ClientID:    botID,'
            if text.count(needle) != 1:
                raise SystemExit('current HTTP JWKS peer boundary changed')
            patched = root / 'http-server.go'
            patched.write_text(text.replace(needle, needle + '\n JWKSURL: os.Getenv("TRAIN_HTTP_TEST_JWKS"),'))
            replace[str(server)] = str(patched)
        elif kind == 'runtime':
            client = module / 'internal/bot/client.go'
            text = source(client).read_text()
            needle = 'fmt.Sprintf("https://api.telegram.org/bot%s", token)'
            if text.count(needle) != 1 or text.count('\t"io"\n') != 1:
                raise SystemExit('current runtime Telegram peer boundary changed')
            endpoint = 'func() string { value := os.Getenv("TRAIN_RUNTIME_TEST_TELEGRAM"); if !strings.HasPrefix(value, "http://127.0.0.1:") { panic("runtime probe requires its loopback Telegram endpoint") }; return value }()'
            patched = root / 'runtime-client.go'
            patched.write_text(text.replace('\t"io"\n', '\t"io"\n\t"os"\n').replace(needle, endpoint))
            replace[str(client)] = str(patched)
        else:
            shutil.copy2(source(SUPPORT / 'go_bot_probe.txt'), module / 'internal/bot/native_probe_test.go')
        overlay = root / 'overlay.json'
        overlay.write_text(json.dumps({'Replace':replace}))
        package = 'github.com/ropepop/ops/workloads/train-bot/internal/version'
        facts = {'Commit':'', 'BuildTime':'2026-10-11T00:00:01Z', 'Dirty':'clean', 'ReleaseID':'release-a', 'SourceSHA256':'ab'*32}
        flags = ' '.join(f'-X {package}.{name}={value}' for name, value in facts.items())
        compiled = root / 'probe'
        verb = ['test','-c'] if kind == 'bot' else ['build']
        command = ['go', *verb, '-mod=readonly', '-p=1', '-buildvcs=false', '-trimpath', '-overlay', str(overlay), '-ldflags', flags, '-o', str(compiled), './internal/bot' if kind == 'bot' else './cmd/bot']
        subprocess.run(command, cwd=module, env=env, check=True)
        compiled.chmod(0o755)
        # Publish only successful output; a failed compile preserves the prior probe.
        with tempfile.NamedTemporaryFile(prefix='.' + output.name + '-', dir=output.parent, delete=False) as pending:
            temporary = Path(pending.name)
        try:
            shutil.copyfile(compiled, temporary)
            temporary.chmod(0o755)
            os.replace(temporary, output)
        finally:
            temporary.unlink(missing_ok=True)
    print(f'Prepared current {kind} probe: {output}')


if __name__ == '__main__':
    main()
