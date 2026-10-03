import test from 'node:test';
import assert from 'node:assert/strict';
import { PageActivity } from './page-activity.mjs';

test('version checks send no measurements, stay single-flight and pause when hidden', async () => {
  let visible = true, calls = [], release;
  const checker = new PageActivity({ config: { pageVersion: 'v1' }, visible: () => visible,
    fetch: async (url, options) => { calls.push({url, options}); await new Promise(resolve => { release = resolve; });
      return {ok:true,json:async()=>({serverVersion:'v1'})}; } });
  const first = checker.tick();
  checker.tick();
  assert.equal(calls.length, 1);
  assert.equal(calls[0].options.body, undefined);
  release(); await first;
  visible = false; await checker.tick(); assert.equal(calls.length, 1);
  checker.stop();
});

test('version notices refresh once, wait until visible, and abandon late HTTP replies', async () => {
  let visible = false, reloads = 0, release;
  const checker = new PageActivity({config:{pageVersion:'v1'}, visible:()=>visible, reload:()=>reloads++,
    fetch:async()=>{await new Promise(resolve=>{release=resolve});return {ok:true,json:async()=>({serverVersion:'v3'})};}});
  await checker.version('v2'); assert.equal(reloads, 0);
  visible=true; await checker.wake(); assert.equal(reloads, 1);
  await checker.version('v3'); assert.equal(reloads, 1);
  const late = new PageActivity({config:{pageVersion:'v1'}, reload:()=>reloads++, visible:()=>true,
    fetch:checker.fetch});
  const flight=late.tick(); late.stop(); release(); await flight; assert.equal(reloads,1);
});
