import { build } from 'esbuild';
import {chmodSync} from 'node:fs';
await build({entryPoints: ['src/main.ts'], bundle: true, platform: 'node', target: 'node26', format: 'esm', outfile: 'dist/ticket-remote-spacetime-sidecar', banner:{js:'#!/usr/bin/env node'}, sourcemap: false, minifyWhitespace: true, legalComments: 'inline', packages: 'bundle', logLevel: 'info'});
chmodSync('dist/ticket-remote-spacetime-sidecar',0o755);
