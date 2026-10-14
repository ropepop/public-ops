import {build} from 'esbuild';
import {chmodSync,readFileSync,statSync} from 'node:fs';
import {createRequire} from 'node:module';
import {dirname,join} from 'node:path';
const require=createRequire(import.meta.url),sdk=join(dirname(require.resolve('spacetimedb')),'..');
const helper=join(sdk,'src/sdk/websocket_decompress_adapter.ts');
if(JSON.parse(readFileSync(join(sdk,'package.json'),'utf8')).version!=='2.6.1'||!statSync(helper).isFile())throw Error('Pinned SDK decompression source is missing');
await build({entryPoints:['src/index.ts'],bundle:true,platform:'node',target:'node26',format:'esm',outfile:'dist/tuvuma-server',
  banner:{js:'#!/usr/bin/env node'},external:['sharp','ws'],sourcemap:false,minifyWhitespace:true,legalComments:'inline',
  plugins:[{name:'pinned-sdk-transport',setup(build){build.onResolve({filter:/^tuvuma-sdk-decompression$/},()=>({path:helper}));}}]});
chmodSync('dist/tuvuma-server',0o755);
