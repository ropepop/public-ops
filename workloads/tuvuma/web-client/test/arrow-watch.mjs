import assert from 'node:assert/strict';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';
import { mkdtemp, mkdir, writeFile, rm } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { tmpdir } from 'node:os';
import { build } from 'esbuild';
import { arrowWatchPatch } from '../src/arrow-watch-patch.mjs';

const runtime = fileURLToPath(new URL('../node_modules/@arrow-js/core/dist/chunks/internal-DchK7S7v.mjs', import.meta.url));
async function lifecycle(plugins = []) {
  const result = await build({ entryPoints: [runtime], bundle: true, format: 'iife', globalName: 'ArrowFixture', write: false, plugins });
  const tasks = [];
  const context = vm.createContext({ queueMicrotask: task => tasks.push(task) });
  vm.runInContext(result.outputFiles[0].text, context);
  const { q: reactive, c: createExpressionBlock, w: writeExpressions, a: watch, j: releaseExpressions } = context.ArrowFixture;
  const flush = () => { while (tasks.length) tasks.shift()(); };
  const state = reactive({ value: 0 }), survivor = reactive({ value: 0 });
  const values = [], survivorValues = [];
  const block = createExpressionBlock(1);
  writeExpressions([() => state.value], block);
  const [, stop] = watch(block + 1, value => values.push(value));
  const [, stopSurvivor] = watch(() => survivor.value, value => survivorValues.push(value));
  state.value = 1;
  flush();
  assert.deepEqual(values, [0, 1], 'active watchers deliver initial values and normal updates');
  state.value = 2;
  survivor.value = 1;
  stop();
  releaseExpressions(block);
  return { flush, values, survivorValues, state, stopSurvivor };
}

const baseline = await lifecycle();
assert.throws(baseline.flush, /expressionPool\[effect\] is not a function/, 'the unchanged pinned dependency reproduces the production failure');
baseline.stopSurvivor();
const candidate = await lifecycle([arrowWatchPatch]);
assert.doesNotThrow(candidate.flush, 'a stopped queued watcher must not run after its expression is released');
assert.deepEqual(candidate.values, [0, 1]);
assert.deepEqual(candidate.survivorValues, [0, 1], 'cancellation must not interrupt another active watcher');
candidate.state.value = 3;
candidate.flush();
assert.deepEqual(candidate.values, [0, 1], 'stopped watchers remain detached');
candidate.stopSurvivor();

await assert.rejects(build({ stdin: { contents: 'export default 0' }, write: false, logLevel: 'silent', plugins: [arrowWatchPatch] }), /queued-watcher patch was not applied/);
const temporary = await mkdtemp(join(tmpdir(), 'tuvuma-arrow-patch-'));
try {
  const unexpected = join(temporary, '@arrow-js/core/dist/chunks/internal-DchK7S7v.mjs');
  await mkdir(dirname(unexpected), { recursive: true });
  await writeFile(unexpected, 'export const unexpected = true;');
  await assert.rejects(build({ entryPoints: [unexpected], bundle: true, write: false, logLevel: 'silent', plugins: [arrowWatchPatch] }), /Unexpected ArrowJS 1.0.6 runtime/);
} finally {
  await rm(temporary, { recursive: true, force: true });
}
console.log('PASS: actual ArrowJS queued watcher cancellation preserves active updates; unexpected or unapplied patches stop the build');
