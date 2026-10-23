import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { build } from 'esbuild';
import { findBraveBrowser, renderBraveDOM } from './brave-browser-test-helper.mjs';

function setup() {
  const fixture = window.fixture = { connections: 0, disconnects: [], requests: [], saves: [], actions: [], schedules: [], online: true, clients: [] };
  fixture.session = { email: 'user@example.invalid', sessionId: 'session', accountScopeId: 'a'.repeat(64),
    state: { ticket: { id: 'ticket' }, phone: { id: 'phone' } } };
  const scenario = new URL(location.href).searchParams.get('scenario');
  const initialSession = scenario === 'departure' ? new Promise(resolve => { fixture.releaseSession = resolve; }) : null;
  window.fetch = async path => {
    fixture.requests.push(path);
    if (path !== '/api/v1/auth/session') throw Error('Unexpected request: ' + path);
    if (initialSession) await initialSession;
    if (fixture.holdSession) await new Promise(resolve => { fixture.releaseActionSession = resolve; });
    return { ok: !fixture.denied, status: fixture.denied ? 401 : 200, json: async () => ({ ...fixture.session,
      spacetime: { token: `fixture-${fixture.requests.length}`, host: fixture.session.host || 'fixture', database: fixture.session.database || 'fixture',
        expiresAt: new Date(Date.now() + 300_000).toISOString() }
    }) };
  };
  window.TicketSpacetime = { create: (config, handlers) => {
    fixture.clients.push(config);
    fixture.handlers ||= handlers;
    fixture.latestHandlers = handlers;
    return {
      get isLive() { return fixture.online; },
      connect: () => { fixture.connections++;fixture.online = true; },
      disconnect: value => { fixture.disconnects.push(value); },
      requestTicketActionV3: async value => {
        fixture.action=value;fixture.actions.push(value);
        if (fixture.rejectAction) throw Error('fixture delivery interrupted');
      },
      scheduleTicketActionV3: async value => { fixture.schedules.push(value);throw Error('fixture schedule rejected'); },
      setLimitPreference: value => {
        fixture.saves.push(value);
        return new Promise((resolve, reject) => { fixture.resolveSave = resolve; fixture.rejectSave = reject; });
      }
    };
  } };
}

function probe() {
  const checks = [], errors = [];
  addEventListener('error', event => errors.push(event.message));
  addEventListener('unhandledrejection', event => errors.push(String(event.reason)));
  const pause = () => new Promise(resolve => setTimeout(resolve, 20));
  const check = (value, name) => { if (!value) throw Error(name); checks.push(name); };
  const state = obeyLimits => ({ memberLimits: { canBypass: true, obeyLimits }, phoneControlState: { busy: false } });
  async function run() {
    await pause();
    const scenario = new URL(location.href).searchParams.get('scenario');
    const cold = document.querySelector('#ticketAdminColdRestart button');
    const toggle = document.querySelector('#adminObeyMemberLimits');
    const redetect=document.querySelector('#immediateRedetect');
    if (scenario === 'departure') {
      check(fixture.connections === 0, 'initial session remains pending');
      dispatchEvent(new Event('pagehide'));fixture.releaseSession();await pause();
      check(fixture.connections === 0 && fixture.actions.length === 0, 'late session response cannot open a connection after departure');
      return { checks, errors };
    }
    check(fixture.connections === 1 && fixture.requests.length === 1, 'one shared authenticated state connection');
    if (scenario === 'identity' || scenario === 'denied') {
      if (scenario === 'identity') {
        const field = new URL(location.href).searchParams.get('field');
        if (field === 'backend') fixture.session.state.phone.id = 'other-phone';
        else if (field === 'ticket') fixture.session.state.ticket.id = 'other-ticket';
        else fixture.session[field] = field === 'accountScopeId' ? 'b'.repeat(64) : 'changed';
      } else fixture.denied = true;
      redetect.requestSubmit();await pause();
      check(fixture.actions.length === 0 && fixture.connections === 1, 'changed or unavailable authentication cannot submit or open a replacement identity');
      check(fixture.disconnects.length === 1 && cold.disabled, 'authentication failure retires the old connection and cold readiness');
      return { checks, errors };
    }
    if (scenario === 'action-departure') {
      fixture.holdSession = true;redetect.requestSubmit();await pause();
      check(fixture.actions.length === 0, 'action waits for fresh authentication');
      dispatchEvent(new Event('pagehide'));fixture.releaseActionSession();await pause();
      check(fixture.actions.length === 0 && fixture.connections === 1 && fixture.disconnects.length === 1, 'late action authentication cannot submit after departure');
      return { checks, errors };
    }
    if (scenario === 'auth-result') {
      fixture.rejectAction = true;redetect.requestSubmit();await pause();
      const id = fixture.action.actionId;
      fixture.holdSession = true;redetect.requestSubmit();await pause();
      fixture.handlers.onState({ticketActions:[{actionId:id,target:'redetect_latest',status:'succeeded'}]});await pause();
      check(!redetect.dataset.ticketActionStatus && redetect.querySelector('button').disabled, 'terminal observation waits for this request authentication');
      fixture.releaseActionSession();await pause();
      check(redetect.dataset.ticketActionStatus === 'succeeded' && fixture.actions.length === 1, 'fresh authentication settles exact cached terminal without resubmission');
      dispatchEvent(new Event('pagehide'));return { checks, errors };
    }
    if (scenario === 'expired' || scenario === 'expired-offline') {
      if (scenario === 'expired-offline') { fixture.online = false;fixture.latestHandlers.onStatus('reconnecting'); }

      const originalNow = Date.now;Date.now = () => originalNow() + 301_000;
      redetect.requestSubmit();await pause();
      const replaced = scenario === 'expired-offline' ? 1 : 0;
      check(fixture.connections === 1 + replaced && fixture.disconnects.length === replaced,
        replaced ? 'expired disconnected client is replaced once' : 'expired admission token keeps an already live connection');
      check(fixture.requests.length === 2 && fixture.actions.length === 1, 'expired token still requires fresh authentication before a single submission');
      if (replaced) check(fixture.clients[1].token !== fixture.clients[0].token, 'offline replacement uses the newly authenticated token');
      const id = fixture.action.actionId;
      fixture.latestHandlers.onState({ ticketActions: [{ actionId: id, target: 'redetect_latest', status: 'succeeded' }] });await pause();
      check(redetect.dataset.ticketActionStatus === 'succeeded' && fixture.disconnects.length === replaced, 'replacement connection remains owned by the page after terminal result');
      Date.now = originalNow;dispatchEvent(new Event('pagehide'));await pause();
      check(fixture.disconnects.length === 1 + replaced, 'departure retires the current connection once');
      return { checks, errors };
    }
    if (cold) {
      check(cold.disabled, 'cold control waits for state');
      fixture.handlers.onState({ phoneControlState: { busy: false } }); await pause();
      check(!cold.disabled, 'real cold mount becomes ready without limit state');
      fixture.handlers.onState({ phoneControlState: { busy: true } }); await pause();
      check(cold.disabled, 'phone busy keeps cold control disabled');
      fixture.handlers.onStatus('offline'); await pause();
      check(cold.disabled && document.querySelector('#ticketAdminColdRestart').textContent.includes('temporarily unavailable'), 'offline disables cold control');
      fixture.handlers.onState({ phoneControlState: { busy: false } }); await pause();
      check(!cold.disabled, 'new state restores cold control');
    }
    redetect.requestSubmit();await pause();
    check(fixture.action?.target==='redetect_latest'&&Number(redetect.dataset.ticketActionIntentEpochMillis)>0,'admin actual submit records exact id and monotonic-origin click');
    check(fixture.connections === 1 && fixture.requests.length === 2, 'explicit action revalidates session without another handshake despite token rotation');
    const id=fixture.action.actionId;
    fixture.latestHandlers.onState({ticketActions:[{actionId:'other',target:'redetect_latest',status:'succeeded'}]});await pause();
    check(!redetect.dataset.ticketActionTerminalEpochMillis,'unrelated terminal cannot finish admin measurement');
    fixture.latestHandlers.onState({ticketActions:[{actionId:id,target:'redetect_latest',status:'succeeded'}]});await pause();
    check(redetect.dataset.ticketMeasuredActionId===id&&redetect.dataset.ticketActionStatus==='succeeded'&&Number(redetect.dataset.ticketActionTerminalEpochMillis)>=Number(redetect.dataset.ticketActionIntentEpochMillis),'admin exact terminal survives request-ledger cleanup for offline ready join');
    check(fixture.disconnects.length === 0, 'terminal action does not disconnect page state');
    fixture.rejectAction = true;redetect.requestSubmit();await pause();
    const uncertainId = fixture.action.actionId;
    check(uncertainId !== id && fixture.actions.length === 2 && redetect.dataset.ticketActionId === uncertainId, 'uncertain submission retains its exact request id');
    fixture.handlers.onState({ticketActions:[{actionId:uncertainId,target:'redetect_latest',status:'succeeded'}]});await pause();
    fixture.rejectAction = false;redetect.requestSubmit();await pause();
    check(fixture.actions.length === 2 && redetect.dataset.ticketActionStatus === 'succeeded', 'retained exact terminal settles without repeating uncertain submission');
    redetect.requestSubmit();await pause();
    const nextId = fixture.action.actionId;
    check(nextId !== uncertainId && fixture.actions.length === 3 && fixture.connections === 1, 'next deliberate action reuses connection with a new id');
    fixture.handlers.onStatus('reconnecting');await pause();
    check(redetect.querySelector('button').disabled, 'reconnecting cannot replay or release pending action');
    fixture.handlers.onState({ticketActions:[{actionId:nextId,target:'redetect_latest',status:'succeeded'}]});await pause();
    const schedule=document.querySelector('#scheduleRedetect');schedule.requestSubmit();await pause();
    check(fixture.schedules.length === 1 && fixture.connections === 1 && fixture.disconnects.length === 0, 'schedule shares the connection and rejection leaves it available');
    if (toggle) {
      check(toggle.disabled, 'preference waits for authorized state');
      fixture.handlers.onState(state(false)); await pause();
      check(!toggle.disabled && !toggle.checked, 'settings reflect saved preference independently');
      toggle.click(); await pause();
      check(toggle.disabled && fixture.saves.length === 1 && fixture.saves[0], 'preference submits once and disables while saving');
      fixture.resolveSave(); await pause();
      check(!toggle.disabled && toggle.checked, 'confirmed preference remains selected');
      toggle.click(); await pause();
      fixture.rejectSave(Error('fixture rejected')); await pause();
      check(!toggle.disabled && toggle.checked, 'failed save restores confirmed preference');
      toggle.click(); await pause();
      fixture.handlers.onStatus('reconnecting'); await pause();
      fixture.resolveSave(); await pause();
      check(toggle.disabled, 'save completion cannot enable an offline control');
      fixture.handlers.onState(state(false)); await pause();
      check(!toggle.disabled && !toggle.checked, 'fresh subscribed state restores preference control');
      fixture.handlers.onState({ memberLimits: { canBypass: false } }); await pause();
      check(toggle.disabled, 'privilege loss disables preference');
    }
    check(fixture.requests.length === 6 && fixture.actions.length === 3, 'each deliberate request revalidates authentication without automatic retries');
    dispatchEvent(new Event('pagehide')); await pause();
    check(fixture.disconnects.length === 1 && fixture.disconnects.every(value=>value===false), 'pagehide disconnects the shared state connection once');
    const restores = Number(sessionStorage.getItem('adminRestoreCount') || 0);
    if (restores < 2) {
      sessionStorage.setItem('adminRestoreCount', String(restores + 1));
      dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true }));
      await new Promise(resolve => setTimeout(resolve, 200));
      check(false, 'cached Back/Forward return reloads authenticated state');
    }
    check(restores === 2, 'repeated cached returns rebuild a working authenticated page');
    return { checks, errors };
  }
  run().catch(error => ({ checks, errors: [...errors, error.message] })).then(result => {
    const node = document.createElement('pre'); node.id = 'fixtureResult'; node.hidden = true;
    node.textContent = JSON.stringify(result); document.body.append(node);
  });
}

test('admin ticket and settings tabs receive state without each other’s controls', { timeout: 60000 }, async () => {
  const browser = await findBraveBrowser();
  assert.ok(browser, 'Brave is required');
  const bundle = await build({ entryPoints: [new URL('./admin-schedule-source.js', import.meta.url).pathname], bundle: true, write: false, format: 'iife' });
  const server = createServer((req, res) => {
    const mode = new URL(req.url, 'http://fixture').searchParams.get('mode');
    const cold = mode !== 'settings' ? '<section id="ticketAdminColdRestart"></section>' : '';
    const limits = mode !== 'tickets' ? '<input id="adminObeyMemberLimits" type="checkbox" checked disabled><p id="adminLimitPreferenceStatus"></p>' : '';
    res.setHeader('Content-Type', 'text/html; charset=utf-8');
    res.end(`<!doctype html><html><body>${cold}${limits}<form id="immediateRedetect" class="admin-redetect-form" data-direct-ticket-action-v3="true"><button type="submit">Find latest</button><p class="admin-action-status"></p></form><form id="scheduleRedetect" class="admin-schedule-form" data-direct-ticket-action-v3="true"><input name="date" value="2030-01-01"><input name="time" value="12:00"><button type="submit">Schedule</button><p class="admin-action-status"></p></form><script>(${setup})();</script><script>${bundle.outputFiles[0].text}</script><script>(${probe})();</script></body></html>`);
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  try {
    const cases = ['mode=tickets', 'mode=settings', 'mode=both', 'mode=tickets&scenario=expired', 'mode=tickets&scenario=expired-offline',
      'mode=tickets&scenario=denied', 'mode=tickets&scenario=departure',
      'mode=tickets&scenario=action-departure', 'mode=tickets&scenario=auth-result',
      ...['email', 'sessionId', 'accountScopeId', 'ticket', 'backend', 'host', 'database'].map(field => `mode=tickets&scenario=identity&field=${field}`)];
    for (const mode of cases) {
      const result = await renderBraveDOM(browser, `http://127.0.0.1:${server.address().port}/?${mode}`, { windowSize: '390,850', waitExpression: '!!document.querySelector("#fixtureResult")' });
      const match = result.stdout.match(/<pre id="fixtureResult" hidden="">([^<]+)<\/pre>/);
      assert.ok(match, `${mode}: missing browser report`);
      const report = JSON.parse(match[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&'));
      assert.deepEqual(report.errors, [], `${mode}: ${JSON.stringify(report)}`);
      console.log(`${mode}: ${report.checks.length} checks passed`);
    }
  } finally { await new Promise(resolve => server.close(resolve)); }
});
