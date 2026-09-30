const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const ts = require('typescript');
const { pathToFileURL } = require('node:url');
// Run the shipped script against the server's latest-50 response contract.
// Rendering is inert here; browser layout and focus have separate live checks.
const source = fs.readFileSync(new URL('../src/app.ts', pathToFileURL(`${__dirname}/`)), 'utf8');
const chain = new Proxy({}, { get: (_object, key) => key === 'getBounds' ? () => ({ getWest: () => 23, getEast: () => 25, getSouth: () => 56, getNorth: () => 58 }) : () => chain });
const context = vm.createContext({
  console, URLSearchParams, Map, Set, Date, Intl, Promise, Math, Array, Number, String, JSON,
  exports: {}, require: id => id === '@arrow-js/core' ? { html: () => () => {}, reactive: value => value } : id === 'leaflet' ? { map: () => chain, tileLayer: () => chain, layerGroup: () => chain, marker: () => chain, circleMarker: () => chain } : id === './i18n' ? { translate: key => key } : {},
  localStorage: { getItem: () => 'lv', setItem: () => {} },
  document: { hidden: false, documentElement: { dataset: {} }, querySelector: () => null, getElementById: () => null, addEventListener: () => {} },
  window: { addEventListener: () => {} }, queueMicrotask: () => {}, setTimeout: () => 1, clearTimeout: () => {}, setInterval: () => 1,
  location: { protocol: 'http:', host: 'localhost' }, navigator: {}, WebSocket: class { static OPEN = 1 },
  fetch: async () => ({ status: 200, ok: true, json: async () => ({ authenticated: false, authEnabled: false }) }),
});
vm.runInContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, esModuleInterop: true } }).outputText, context);
setImmediate(async () => {
  const rows = Array.from({ length: 100 }, (_, index) => ({ id: `m${index + 1}`, sender: 'peer', recipient: 'me', text: `Message ${index + 1}`, createdAt: index + 1, mediaId: index === 0 ? 'private-photo' : '' }));
  const snapshot = messages => ({ me: { id: 'me', locationSet: false }, profiles: [], conversations: [], messages, conversationProfile: { id: 'peer' }, myPhotoConsent: true });
  context.fetch = async path => {
    const url = new URL(path, 'http://localhost');
    const before = Number(url.searchParams.get('before') || 0);
    const messages = rows.filter(row => !before || row.createdAt < before).slice(-50);
    return { status: 200, ok: true, json: async () => structuredClone(snapshot(messages)) };
  };
  try {
    await vm.runInContext("s.authenticated = true; s.pane = 'chat'; s.selected = 'peer'; refresh()", context);
    assert.equal(vm.runInContext('s.snap.messages.length', context), 50);
    await vm.runInContext('refresh(51)', context);
    assert.equal(vm.runInContext('s.snap.messages.length', context), 100);
    for (let i = 101; i <= 151; i++) {
      rows.push({ id: `m${i}`, sender: 'peer', recipient: 'me', text: `Message ${i}`, createdAt: i });
      await vm.runInContext('refresh()', context);
      assert.equal(vm.runInContext('s.snap.messages.length', context), i, `Previously displayed messages must survive latest-50 window ${i}`);
    }
    assert.deepEqual(Array.from(vm.runInContext('s.snap.messages.map(message => message.id)', context)), rows.map(message => message.id));
    context.incoming = snapshot(rows.slice(-50)); context.incoming.myPhotoConsent = false;
    vm.runInContext('receiveSnapshot(incoming)', context);
    assert.equal(vm.runInContext('s.snap.messages[0].mediaId', context), '', 'Revoking consent must also remove media from loaded history');
    vm.runInContext("open('chat', 'other')", context);
    assert.equal(vm.runInContext('history.length', context), 0, 'Changing chat must clear loaded history');
    console.log('PASS: actual app refresh/receiveSnapshot retain 151 messages across 51 sliding windows, deduplicate/order, revoke historical photo access and reset on chat transition.');
  } catch (error) { console.error(error.message); process.exitCode = 1; }
});
