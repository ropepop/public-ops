import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import ts from 'typescript';

// Execute the production event callbacks with delayed browser/network boundaries.
// No source assertions, production exports, browser state, or application data.
const source = readFileSync(process.argv[2] || new URL('../src/app.ts', import.meta.url), 'utf8');
const ast = ts.createSourceFile('app.ts', source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
const callbacks = ast.statements.filter(node => ts.isFunctionDeclaration(node) && ['upload', 'saveProfile', 'sendMessage', 'submitPlace', 'reportPane'].includes(node.name?.text));
assert.equal(callbacks.length, 5);
const code = ts.transpileModule(callbacks.map(node => node.getText(ast)).join('\n'), { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
const deferred = () => { let resolve, reject; const promise = new Promise((done, fail) => { resolve = done; reject = fail; }); return { promise, resolve, reject }; };
const tick = () => new Promise(resolve => setImmediate(resolve));
function setup() {
  const converted = deferred(), uploaded = deferred(), sent = deferred();
  const calls = { uploads: [], messages: [], refreshes: 0, errors: [], focus: 0, mapViews: [], panes: [], closes: 0, notices: [], cleanupFailure: undefined };
  const input = { files: [{ type: 'image/png' }], value: 'First message', isConnected: true, focus() { calls.focus++; } };
  const form = { isConnected: true, values: { title: 'Test place', description: 'Synthetic fixture' }, elements: { namedItem: () => input }, contains: node => node === input };
  const s = { authenticated: true, pane: 'chat', selected: 'recipient-A', uploading: false, error: '', snap: { me: { id: 'owner-A' }, ownMedia: [],messages:[] } };
  const context = vm.createContext({ s, locationSequence: 1, messageAttempt: undefined, reportMessages:[],reportPhotos:[],reportContext:{kind:'profile',target:'recipient-A',resourceId:'recipient-A'}, currentProfile:()=>null, own: () => s.snap.me, photoBlob: () => converted.promise, api: (...args) => { calls.uploads.push(args); return args[0] === '/api/action' ? calls.cleanupFailure ? Promise.reject(calls.cleanupFailure) : Promise.resolve({}) : uploaded.promise; }, action: (...args) => { calls.messages.push(args); return sent.promise; }, refresh: async () => { calls.refreshes++; }, notify: key => calls.notices.push(key), error: e => calls.errors.push(e), crypto: { randomUUID: () => 'nonce' }, document: { activeElement: input }, FormData: class { constructor(form) { this.values = form.values; } get(key) { return this.values[key] ?? null; } getAll(key) { return this.values[key]??[]; } }, map: { setView: (...args) => calls.mapViews.push(args) }, close: () => calls.closes++, t: key => key, icon: () => '', html: (_parts, ...values) => values, open: pane => calls.panes.push(pane) });
  vm.runInContext(code, context);
  return { context, calls, input, form, s, converted, uploaded, sent, change() { context.locationSequence++; s.selected = 'recipient-B'; } };
}
const cases = {
  async 'optional profile fields stay empty without inventing a name or age'() {
    const x = setup(); x.s.pane = 'edit'; x.s.snap.me.age = 0;
    x.form.values = { name: '', age: '', bio: '', interests: '' };
    const pending = x.context.saveProfile({ target: x.form, preventDefault() {} });
    const payload = x.calls.messages[0][1];
    assert.equal(payload.name, ''); assert.equal(payload.age, 0); assert.equal(payload.ageDisclosed, undefined);
    x.sent.resolve(true); await pending;
  },
  async 'supplying an optional age explicitly confirms its disclosure'() {
    const x = setup(); x.s.pane = 'edit'; x.s.snap.me.age = 0;
    x.form.values = { name: '', age: '18', bio: '', interests: '' };
    const pending = x.context.saveProfile({ target: x.form, preventDefault() {} });
    assert.equal(x.calls.messages[0][1].age, 18); assert.equal(x.calls.messages[0][1].ageDisclosed, true);
    x.sent.resolve(true); await pending;
  },
  async 'leaving a report form preserves the newer pane after save'() {
    const x = setup(); x.s.pane = 'report';
    const submit = x.context.reportPane()[0];
    const pending = submit({ target: x.form, preventDefault() {} });
    x.s.pane = 'settings'; x.context.locationSequence++; x.form.isConnected = false;
    x.sent.resolve(true); await pending;
    assert.equal(x.calls.closes, 0);
  },
  async 'a report closes its unchanged form after success'() {
    const x = setup(); x.s.pane = 'report';
    const pending = x.context.reportPane()[0]({ target: x.form, preventDefault() {} });
    x.sent.resolve(true); await pending; assert.equal(x.calls.closes, 1);
  },

  async 'a saved profile returns to its profile pane'() {
    const x = setup(); x.s.pane = 'edit';
    const pending = x.context.saveProfile({ target: x.form, preventDefault() {} });
    x.sent.resolve(true); await pending;
    assert.deepEqual(x.calls.panes, ['profile']);
  },
  async 'leaving a profile form prevents a delayed save from navigating'() {
    const x = setup(); x.s.pane = 'edit';
    const pending = x.context.saveProfile({ target: x.form, preventDefault() {} });
    x.s.pane = 'settings'; x.form.isConnected = false; x.context.locationSequence++;
    x.sent.resolve(true); await pending;
    assert.equal(x.calls.panes.length, 0);
  },
  async 'changing account prevents an earlier profile save from navigating'() {
    const x = setup(); x.s.pane = 'edit';
    const pending = x.context.saveProfile({ target: x.form, preventDefault() {} });
    x.s.snap.me = { id: 'owner-B' }; x.sent.resolve(true); await pending;
    assert.equal(x.calls.panes.length, 0);
  },
  async 'private upload stays with the original chat'() {
    const x = setup(); const pending = x.context.upload({ target: x.input }, true);
    x.converted.resolve({}); await tick(); x.uploaded.resolve({ id: 'photo-1' }); await tick();
    assert.equal(x.calls.messages.length, 1); assert.equal(x.calls.messages[0][1].target, 'recipient-A');
    x.sent.resolve(true); await pending; assert.equal(x.s.uploading, false);
  },
  async 'leaving during image conversion sends no upload'() {
    const x = setup(); const pending = x.context.upload({ target: x.input }, true);
    x.change(); x.converted.resolve({}); x.uploaded.resolve({ id: 'photo-1' }); x.sent.resolve(true); await pending;
    assert.equal(x.calls.uploads.length, 0); assert.equal(x.calls.messages.length, 0);
  },
  async 'switching recipient during upload sends no photo message'() {
    const x = setup(); const pending = x.context.upload({ target: x.input }, true);
    x.converted.resolve({}); await tick(); x.change(); x.uploaded.resolve({ id: 'photo-1' }); x.sent.resolve(true); await pending;
    assert.equal(x.calls.uploads.length, 2); assert.equal(x.calls.messages.length, 0);
    assert.equal(x.calls.uploads[1][0], '/api/action');
    assert.equal(x.calls.uploads[1][1].type, 'deleteMedia'); assert.equal(x.calls.uploads[1][1].id, 'photo-1');
    assert.deepEqual(x.calls.notices, ['photoNotSent']);
  },
  async 'closing and reopening the same chat cancels the upload send'() {
    const x = setup(); const pending = x.context.upload({ target: x.input }, true);
    x.converted.resolve({}); await tick(); x.context.locationSequence++; x.uploaded.resolve({ id: 'photo-1' }); x.sent.resolve(true); await pending;
    assert.equal(x.calls.messages.length, 0);
  },
  async 'changing the account during upload cancels the photo send'() {
    const x = setup(); const pending = x.context.upload({ target: x.input }, true);
    x.converted.resolve({}); await tick(); x.s.snap.me = { id: 'owner-B' }; x.uploaded.resolve({ id: 'photo-1' }); x.sent.resolve(true); await pending;
    assert.equal(x.calls.messages.length, 0); assert.equal(x.calls.uploads.length, 1, 'A changed account must not be used to delete the original upload');
  },
  async 'an unconfirmed cleanup asks the owner to check the photo library'() {
    const x = setup(); x.calls.cleanupFailure = new Error('offline');
    const pending = x.context.upload({ target: x.input }, true);
    x.converted.resolve({}); await tick(); x.change(); x.uploaded.resolve({ id: 'photo-1' }); await pending;
    assert.equal(x.calls.messages.length, 0); assert.deepEqual(x.calls.notices, ['photoNotSentRetained']);
  },
  async 'an uncertain photo send never deletes the uploaded photo'() {
    const x = setup(); const pending = x.context.upload({ target: x.input }, true);
    x.converted.resolve({}); await tick(); x.uploaded.resolve({ id: 'photo-1' }); await tick();
    x.change(); x.sent.reject(new Error('response lost')); await pending;
    assert.equal(x.calls.messages.length, 1); assert.equal(x.calls.uploads.length, 1);
  },
  async 'the submitted unchanged draft clears normally'() {
    const x = setup(); const pending = x.context.sendMessage({ target: x.form, preventDefault() {} });
    x.sent.resolve(true); await pending; assert.equal(x.input.value, ''); assert.equal(x.calls.focus, 1);
  },
  async 'a new draft survives an earlier send completing'() {
    const x = setup(); const pending = x.context.sendMessage({ target: x.form, preventDefault() {} });
    x.input.value = 'My next message'; x.sent.resolve(true); await pending;
    assert.equal(x.input.value, 'My next message'); assert.equal(x.calls.focus, 0);
  },
  async 'an earlier chat does not regain focus when its send completes'() {
    const x = setup(); const pending = x.context.sendMessage({ target: x.form, preventDefault() {} });
    x.change(); x.sent.resolve(true); await pending; assert.equal(x.calls.focus, 0); assert.equal(x.input.value, 'First message');
  },
  async 'a detached composer is left untouched'() {
    const x = setup(); const pending = x.context.sendMessage({ target: x.form, preventDefault() {} });
    x.input.isConnected = false; x.sent.resolve(true); await pending; assert.equal(x.calls.focus, 0); assert.equal(x.input.value, 'First message');
  },
  async 'a failed send keeps its draft and retry nonce'() {
    const x = setup(); const pending = x.context.sendMessage({ target: x.form, preventDefault() {} });
    x.sent.resolve(false); await pending; assert.equal(x.input.value, 'First message');
    const attempt = x.context.messageAttempt;
    await x.context.sendMessage({ target: x.form, preventDefault() {} });
    assert.equal(x.calls.messages[1][1], attempt); assert.equal(x.calls.focus, 0);
  },
  async 'a saved place uses its submitted coordinates despite later point changes'() {
    const x = setup(); x.s.pane = 'newPlace'; const point = { lat: 56.95, lng: 24.11 };
    const pending = x.context.submitPlace({ target: x.form, preventDefault() {} }, false, point);
    point.lat = 57.54; point.lng = 25.43; x.sent.resolve(true); await pending;
    assert.equal(x.calls.errors.length, 0); assert.equal(x.calls.messages.length, 1);
    assert.equal(x.calls.messages[0][0], 'place');
    assert.equal(x.calls.messages[0][1].lat, 56.95); assert.equal(x.calls.messages[0][1].lng, 24.11);
    assert.equal(x.calls.mapViews.length, 1); assert.deepEqual(Array.from(x.calls.mapViews[0][0]), [56.95, 24.11]);
    assert.deepEqual(x.calls.panes, ['places']);
  },
  async 'closing a creation form prevents a delayed save from navigating'() {
    const x = setup(); x.s.pane = 'newPlace';
    const pending = x.context.submitPlace({ target: x.form, preventDefault() {} }, false, { lat: 56.95, lng: 24.11 });
    x.form.isConnected = false; x.s.pane = ''; x.context.locationSequence++; x.sent.resolve(true); await pending;
    assert.equal(x.calls.errors.length, 0); assert.equal(x.calls.messages.length, 1);
    assert.equal(x.calls.mapViews.length, 0); assert.equal(x.calls.panes.length, 0);
  },
  async 'opening a new creation form leaves it untouched by an older save'() {
    const x = setup(); x.s.pane = 'newPlace';
    const pending = x.context.submitPlace({ target: x.form, preventDefault() {} }, false, { lat: 56.95, lng: 24.11 });
    x.context.locationSequence += 2;
    x.sent.resolve(true); await pending;
    assert.equal(x.calls.errors.length, 0); assert.equal(x.calls.messages.length, 1);
    assert.equal(x.calls.mapViews.length, 0); assert.equal(x.calls.panes.length, 0);
  },
};
let failures = 0;
for (const [name, test] of Object.entries(cases)) {
  try { await test(); console.log(`PASS ${name}`); }
  catch (error) { failures++; console.log(`FAIL ${name}: ${error.message.split('\n')[0]}`); }
}
console.log(`Async actions: ${Object.keys(cases).length - failures}/${Object.keys(cases).length} passed`);
process.exitCode = failures ? 1 : 0;
