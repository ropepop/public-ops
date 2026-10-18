import { build } from 'esbuild';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { arrowWatchPatch } from './src/arrow-watch-patch.mjs';
await mkdir(new URL('./dist/', import.meta.url), { recursive: true });
const result = await build({ entryPoints: ['src/app.ts'], bundle: true, minify: true, sourcemap: false, metafile: true, outdir: 'dist', entryNames: '[name]-[hash]', target: ['es2022'], loader: { '.png': 'file' }, assetNames: 'assets/[name]-[hash]', plugins: [arrowWatchPatch] });
const [script, output] = Object.entries(result.metafile.outputs).find(([, value]) => value.entryPoint === 'src/app.ts');
const page = await readFile(new URL('./index.html', import.meta.url), 'utf8');
await writeFile(new URL('./dist/index.html', import.meta.url), page.replace('/app.js', `/${basename(script)}`).replace('/app.css', `/${basename(output.cssBundle)}`));
