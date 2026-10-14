import {build} from 'esbuild';
await build({entryPoints:['test/sdk-lifetime-preload.ts'],bundle:true,platform:'node',target:'node26',format:'esm',outfile:'dist/sdk-lifetime-preload.mjs',logLevel:'silent'});
