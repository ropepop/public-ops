"""Bounded actual-host proof of the current String procedure migration blocker."""
import http.client
import json
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time

PACKAGE=Path(__file__).resolve().parents[1]
TS=PACKAGE.parent/'spacetimedb'

def run(*args,cwd=PACKAGE):
    p=subprocess.run(args,cwd=cwd,capture_output=True,timeout=240)
    if p.returncode:raise RuntimeError(p.stdout.decode()[-2000:]+p.stderr.decode()[-2000:])
    return p.stdout.decode()

def main():
    with tempfile.TemporaryDirectory(prefix='train-procedure-contract-') as temp:
        root=Path(temp);ts=root/'ts';rust=root/'rust';(ts/'src').mkdir(parents=True);(rust/'src').mkdir(parents=True)
        for file in ('package.json','tsconfig.json'):shutil.copy(TS/file,ts/file)
        (ts/'node_modules').symlink_to(TS/'node_modules',target_is_directory=True)
        (ts/'src/index.ts').write_text('''import {schema,t,SenderError} from 'spacetimedb/server';
const db=schema({}); export default db;
export const legacy=db.procedure({fail:t.bool()},t.string(),(_ctx,{fail})=>{
 if(fail)throw new SenderError("disposable procedure failure");
 return '{"ok":true}';
});
''')
        (rust/'Cargo.toml').write_text('''[package]
name="train_procedure_contract"
version="0.1.0"
edition="2024"
[lib]
crate-type=["cdylib"]
[dependencies]
spacetimedb={version="=2.6.1",features=["unstable"]}
''')
        (rust/'src/lib.rs').write_text('''use spacetimedb::ProcedureContext;
#[spacetimedb::procedure]
pub fn legacy(_ctx:&mut ProcedureContext,fail:bool)->String{
 if fail{panic!("disposable procedure failure");}
 r#"{"ok":true}"#.into()
}
#[spacetimedb::procedure]
pub fn typed(_ctx:&mut ProcedureContext,fail:bool)->Result<String,String>{
 if fail{return Err("disposable procedure failure".into());}
 Ok(r#"{"ok":true}"#.into())
}
''')
        run('cargo','build','--release','--target','wasm32-unknown-unknown','-j1','--target-dir',str(PACKAGE/'target'),cwd=rust)
        with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
        url=f'http://127.0.0.1:{port}';args=('--server',url,'--no-config','--yes','--anonymous')
        with (root/'server.log').open('w+') as log:
            process=subprocess.Popen(['spacetime','start','--listen-addr',f'127.0.0.1:{port}','--data-dir',str(root/'data'),'--non-interactive','--page_pool_max_size','134217728'],stdout=log,stderr=log)
            try:
                for _ in range(100):
                    try:
                        c=http.client.HTTPConnection('127.0.0.1',port,timeout=1);c.request('GET','/v1/ping');r=c.getresponse();r.read();c.close()
                        if r.status==200:break
                    except OSError:time.sleep(.1)
                else:raise RuntimeError('isolated server timeout')
                run('spacetime','publish',*args,'--module-path',str(ts),'procedure-ts',cwd=root)
                run('spacetime','publish',*args,'--bin-path',str(PACKAGE/'target/wasm32-unknown-unknown/release/train_procedure_contract.wasm'),'procedure-rust',cwd=root)
                def call(db,fn,fail):
                    c=http.client.HTTPConnection('127.0.0.1',port,timeout=5)
                    try:
                        c.request('POST',f'/v1/database/{db}/call/{fn}',json.dumps([fail]),{'Content-Type':'application/json'});r=c.getresponse();return r.status,r.read().decode()
                    finally:c.close()
                old_ok=call('procedure-ts','legacy',False);new_ok=call('procedure-rust','legacy',False)
                assert old_ok==new_ok and old_ok[0]==200,(old_ok,new_ok)
                old_err=call('procedure-ts','legacy',True);new_err=call('procedure-rust','legacy',True)
                assert old_err[0]==new_err[0]==500,(old_err,new_err)
                assert 'disposable procedure failure' in old_err[1] and 'disposable procedure failure' not in new_err[1],(old_err,new_err)
                typed_ok=call('procedure-rust','typed',False);typed_err=call('procedure-rust','typed',True)
                assert typed_ok[0]==typed_err[0]==200 and json.loads(typed_ok[1])!=json.loads(old_ok[1]),(typed_ok,typed_err)
                result={'host':'SpacetimeDB2.6.0','rustSDK':'2.6.1','stringSuccessCompatible':True,'typescriptError':old_err,
                        'rustPanic':{'status':new_err[0],'retainsMessage':False,'wasmBacktrace':'wasm backtrace' in new_err[1]},
                        'resultSuccess':typed_ok,'resultError':typed_err,'conclusion':'BLOCKED: String error message lost; Result changes success and failure protocol'}
                print(json.dumps(result,indent=2),flush=True)
            finally:
                process.terminate()
                try:process.wait(10)
                except subprocess.TimeoutExpired:process.kill();process.wait()
    print('PASS isolated probe stopped and disposable state removed; this is blocker evidence, not migration acceptance')

if __name__=='__main__':main()
