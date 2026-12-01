import test from 'node:test';
import assert from 'node:assert/strict';
import { ColdRestartPage } from './cold-restart.mjs';

const row = phase => ({ coldRestartId: 'operation-a', coldRestartPhase: phase,
  coldRestartStartedAt: new Date(2000).toISOString() });

test('active page pauses once and restarts only after both cold proofs', () => {
  const events = [];
  let remembered = '';
  const c = new ColdRestartPage({ openedAt: 1000, hidden: () => false,
    pause: () => events.push('pause'), restart: () => events.push('restart'),
    recall: () => remembered, remember: id => { remembered = id; } });
  for (const phase of ['quiescing','stopping','stopping','confirmed']) c.update(row(phase));
  assert.deepEqual(events, ['pause']);
  assert.equal(c.blocked,true);
  for (const phase of ['restarting','restarting','live']) c.update(row(phase));
  assert.deepEqual(events,['pause','restart']);
});
