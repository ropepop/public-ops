"""Disposable HTTP proof of the String procedure error compatibility blocker.

The unchanged canonical TS module is compared with the documented Rust error pattern.
No production publication, tokens, account data, or browser sessions are used.
"""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

PACKAGE = Path(__file__).resolve().parents[1]
TYPESCRIPT = PACKAGE.parent / 'spacetimedb'

def run(*args, cwd=None, env=None):
    result = subprocess.run(args,cwd=cwd,capture_output=True,text=True,timeout=240,env=env)
    if result.returncode:raise RuntimeError(result.stdout+result.stderr)
    return result.stdout

def main():
    with tempfile.TemporaryDirectory(prefix='satiksme-procedure-errors-') as temporary:
        root=Path(temporary); module=root/'rust';shutil.copytree(PACKAGE/'src',module/'src')
        for name in ('Cargo.toml','Cargo.lock'):shutil.copy2(PACKAGE/name,module/name)
        with (module/'src/lib.rs').open('a') as out:
            out.write('''
#[spacetimedb::procedure(name="satiksmebot_bootstrap_me")]
pub fn fixture_bootstrap(ctx:&mut spacetimedb::ProcedureContext)->String {
    ctx.try_with_tx(|tx| -> Result<String,String> {
        tx.sender_auth().jwt().filter(|jwt|jwt.subject().starts_with("telegram:")).ok_or_else(||"telegram auth required".to_string())?;
        Ok("authenticated fixture".to_string())
    })
       .unwrap_or_else(|error|panic!("{error}"))
}
#[spacetimedb::procedure(name="satiksmebot_schema_info")]
pub fn fixture_schema(_ctx:&mut spacetimedb::ProcedureContext)->String {
    r#"{"module":"satiksme-bot","schemaVersion":"2026-05-11-public-direct-privacy-v2"}"#.to_string()
}
#[spacetimedb::procedure(name="fixture_typed_result")]
pub fn fixture_typed(ctx:&mut spacetimedb::ProcedureContext)->Result<String,String> {
    ctx.try_with_tx(|tx| -> Result<String,String> {
        tx.sender_auth().jwt().filter(|jwt|jwt.subject().starts_with("telegram:")).ok_or_else(||"telegram auth required".to_string())?;
        Ok("authenticated fixture".to_string())
    })
}
''')
        target=PACKAGE/'target/procedure-error-fixture'
        run('cargo','build','--locked','--release','--target','wasm32-unknown-unknown','-j1',cwd=module,
            env={**os.environ,'CARGO_TARGET_DIR':str(target)})
        wasm=target/'wasm32-unknown-unknown/release/satiksmebot_spacetimedb.wasm'
        with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
        url=f'http://127.0.0.1:{port}';name='satiksme-procedure-errors'
        args=('--server',url,'--no-config','--yes')
        with (root/'server.log').open('w+') as log:
            process=subprocess.Popen(['spacetime','start','--listen-addr',f'127.0.0.1:{port}','--data-dir',str(root/'data'),'--page_pool_max_size','134217728','--non-interactive'],stdout=log,stderr=log)
            try:
                for _ in range(150):
                    try:urllib.request.urlopen(url+'/v1/ping',timeout=1).close();break
                    except OSError:
                        if process.poll() is not None:log.seek(0);raise RuntimeError(log.read())
                        time.sleep(.1)
                else:raise RuntimeError('database startup timed out')
                def call(procedure):
                    req=urllib.request.Request(url+f'/v1/database/{name}/call/{procedure}',data=b'[]',headers={'Content-Type':'application/json'})
                    try:
                        with urllib.request.urlopen(req,timeout=20) as response:return response.status,response.read().decode()
                    except urllib.error.HTTPError as response:return response.code,response.read().decode()
                run('spacetime','publish',*args,'--delete-data=never','--module-path',str(TYPESCRIPT),name,cwd=root)
                old_success=call('satiksmebot_schema_info')
                assert old_success[0]==200
                old=call('satiksmebot_bootstrap_me')
                assert old[0]==500 and 'auth required' in old[1],old
                run('spacetime','publish',*args,'--delete-data=never','--bin-path',str(wasm),name,cwd=root)
                new_success=call('satiksmebot_schema_info')
                assert new_success==old_success,'normal String return changed'
                new=call('satiksmebot_bootstrap_me');typed=call('fixture_typed_result')
                assert new[0]==500 and 'auth required' not in new[1] and 'wasm' in new[1].lower(),new
                assert typed[0]==200 and 'auth required' in typed[1],typed
                print(json.dumps({'stringSuccessPreserved':True,'typescript':{'status':old[0],'body':old[1]},'rust_string':{'status':new[0],'body':new[1]},'rust_result':{'status':typed[0],'body':typed[1]},'compatibility':'BLOCKED: String panic loses auth error; typed Result changes success/error status and return ABI'},ensure_ascii=False))
                run('spacetime','publish',*args,'--delete-data=never','--module-path',str(TYPESCRIPT),name,cwd=root)
                assert call('satiksmebot_bootstrap_me')==old,'rollback error contract changed'
                print('PASS: TypeScript rollback restores exact error; owned process and temporary database cleaned')
            finally:
                process.terminate()
                try:process.wait(10)
                except subprocess.TimeoutExpired:process.kill();process.wait()

if __name__=='__main__':main()
