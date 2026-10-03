import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import ts from 'typescript';

const source = readFileSync(process.argv[2] || new URL('../src/app.ts', import.meta.url), 'utf8');
const ast = ts.createSourceFile('app.ts', source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
const callbacks = ast.statements.filter(node => ts.isFunctionDeclaration(node) && ['boot', 'locate', 'saveLocation', 'cancelLocation'].includes(node.name?.text));
const code = ts.transpileModule(callbacks.map(node => node.getText(ast)).join('\n'), { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
const tick = () => new Promise(resolve => setImmediate(resolve));
function setup(authenticated = false) {
  const profile = authenticated ? { id: 'synthetic-owner', language: 'lv', locationSet: false } : null;
  const calls = { requests: [], actions: [], views: [] };
  const s = { authenticated: false, connected: true, busy: false, locating: false, pane: '', selected: '', snap: { me: null }, error: '' };
  const context = vm.createContext({ s, empty: { me: null }, locationSequence: 0, own: () => s.snap.me, t: key => key,
    api: async () => ({ authenticated, profile }), refresh: async () => {}, connectEvents() {}, syncFocus() {}, setLanguage() {}, error: e => { throw e; },
    navigator: { geolocation: { getCurrentPosition: (resolve, reject, options) => calls.requests.push({ resolve, reject, options }) } },
    map: { setView: point => calls.views.push(Array.from(point)) }, action: async (...args) => { calls.actions.push(args); return true; }, close() {}, crypto: { randomUUID: () => 'nonce' } });
  vm.runInContext(code, context);
  return { s, calls, context };
}
const position = { coords: { latitude: 56.94961, longitude: 24.10523 } };
const guest = setup();
await guest.context.boot();
assert.equal(guest.calls.requests.length, 1, 'opening requests location before entry');
assert.equal(guest.s.ready, true, 'entry does not wait for permission');
assert.equal(guest.calls.requests[0].options.maximumAge, 0);
guest.calls.requests[0].resolve(position); await tick();
assert.deepEqual(guest.calls.views, [[56.95, 24.11]]);
assert.equal(guest.calls.actions.length, 0, 'before entry, location is not published');
for (const [code, expected] of [[1, 'locationDenied'], [2, 'locationUnavailable'], [3, 'locationTimeout']]) {
  const x = setup(); await x.context.boot(); x.calls.requests[0].reject({ code }); await tick();
  assert.equal(x.s.error, expected); assert.equal(x.s.locating, false); assert.equal(x.calls.actions.length, 0);
}
const member = setup(true); await member.context.boot();
member.calls.requests[0].resolve(position); await tick();
assert.equal(member.calls.actions[0][0], 'location');
assert.equal(member.calls.actions[0][1].lat, 56.95); assert.equal(member.calls.actions[0][1].lng, 24.11);
assert.equal(member.calls.actions[0][1].source, 'device');
const canceled = setup(true); await canceled.context.boot(); canceled.context.cancelLocation();
canceled.calls.requests[0].resolve(position); await tick(); assert.equal(canceled.calls.actions.length, 0);
const exactGuest = setup(); exactGuest.s.pane = 'chat'; exactGuest.s.selected = 'synthetic-recipient';
await exactGuest.context.locate(true); assert.equal(exactGuest.calls.requests.length, 0);
console.log('PASS automatic location, rounded guest map, permission failures, member save and cancellation');
