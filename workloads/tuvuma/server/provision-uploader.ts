// Preserve the documented operator entrypoint; Rust owns provisioning.
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
const root=fileURLToPath(new URL('.',import.meta.url));
execFileSync('cargo',['build','--quiet','--locked','--manifest-path',root+'Cargo.toml','-j','1'],{stdio:['ignore','ignore','inherit']});
process.execve(root+'target/debug/tuvuma-server',['tuvuma-server','provision-uploader',...process.argv.slice(2)],process.env);
