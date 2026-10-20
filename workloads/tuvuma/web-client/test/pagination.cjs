const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const ts = require('typescript');
const { pathToFileURL } = require('node:url');
// Run the shipped script against the server's latest-50 response contract.
// Rendering is inert here; browser layout and focus have separate live checks.
const source = fs.readFileSync(process.argv[2] || new URL('../src/app.ts', pathToFileURL(`${__dirname}/`)), 'utf8');
const i18n = { exports: {} };
vm.runInNewContext(ts.transpileModule(fs.readFileSync(new URL('../src/i18n.ts', pathToFileURL(`${__dirname}/`)), 'utf8'), { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText, { exports: i18n.exports });
const mounts = new Map();
const html = (parts, ...values) => { const template = target => mounts.set(target, template); return Object.assign(template, { parts, values }); };
const render = value => Array.isArray(value) ? value.map(render).join('') : value?.parts ? value.parts.map((part, i) => part + (i < value.values.length && !/@\w+="$/.test(part) ? render(value.values[i]) : '')).join('') : typeof value === 'function' ? render(value()) : String(value ?? '');
const chain = new Proxy({}, { get: (_object, key) => key === 'getBounds' ? () => ({ getWest: () => 23, getEast: () => 25, getSouth: () => 56, getNorth: () => 58 }) : () => chain });
const context = vm.createContext({
  console, URLSearchParams, Map, Set, Date, Intl, Promise, Math, Array, Number, String, JSON,
  exports: {}, require: id => id === '@arrow-js/core' ? { html, reactive: value => value } : id === 'leaflet' ? { map: () => chain, tileLayer: () => chain, layerGroup: () => chain, marker: () => chain, circleMarker: () => chain } : id === './i18n' ? i18n.exports : {},
  localStorage: { getItem: () => 'lv', setItem: () => {} },
  document: { hidden: false, documentElement: { dataset: {} }, querySelector: selector => selector, getElementById: () => null, addEventListener: () => {} },
  window: { addEventListener: () => {} }, queueMicrotask: () => {}, setTimeout: () => 1, clearTimeout: () => {}, setInterval: () => 1,
  location: { protocol: 'http:', host: 'localhost' }, navigator: {}, WebSocket: class { static OPEN = 1 },
  fetch: async () => ({ status: 200, ok: true, json: async () => ({ authenticated: false, authEnabled: false }) }),
});
vm.runInContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, esModuleInterop: true } }).outputText, context);
setImmediate(async () => {
  const rows = Array.from({ length: 100 }, (_, index) => ({ id: `m${index + 1}`, sender: 'peer', recipient: 'me', text: `Message ${index + 1}`, createdAt: index + 1, mediaId: index === 0 ? 'private-photo' : '' }));
  const snapshot = messages => ({ me: { id: 'me', locationSet: false }, profiles: [], conversations: [], messages, conversationProfile: { id: 'peer', photos: [], lastSeen: 0 }, myPhotoConsent: true });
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
    assert(render(vm.runInContext('chatPane()', context)).includes(i18n.exports.translate('loadEarlier', 'lv')), 'Available earlier history exposes its control');
    await vm.runInContext('refresh(1)', context);
    assert(!render(vm.runInContext('chatPane()', context)).includes(i18n.exports.translate('loadEarlier', 'lv')), 'An exhausted history must stop offering empty earlier pages');
    await vm.runInContext('refresh()', context);
    assert(!render(vm.runInContext('chatPane()', context)).includes(i18n.exports.translate('loadEarlier', 'lv')), 'A current-page refresh preserves the exhausted history boundary');
    vm.runInContext("open('chat', 'other')", context);
    assert.equal(vm.runInContext('history.length', context), 0, 'Changing chat must clear loaded history');
    assert.equal(vm.runInContext('s.historyExhausted', context), false, 'A new chat can load its own earlier history');
    vm.runInContext("error(new Error('database_unavailable'))", context);
    for (const language of ['lv', 'en', 'ru']) {
      vm.runInContext(`setLanguage('${language}', false)`, context);
      assert(render(mounts.get('#notices')).includes(i18n.exports.translate('databaseUnavailable', language)), 'An existing failure must retain its meaning in the selected language');
    }
    for (const [code, isPrivate, key] of [['photo_limit', true, 'privatePhotosLimit'], ['photo_limit', false, 'photosLimit'], ['daily_upload_limit', false, 'dailyUploadLimit']]) {
      vm.runInContext(`error(new Error('${code}'), ${isPrivate})`, context);
      assert(render(mounts.get('#notices')).includes(i18n.exports.translate(key, 'ru')), `Failure ${code} must explain the applicable upload limit`);
    }
    const focusNode = (insideSheet = false) => ({ isConnected: true, closest: selector => insideSheet && selector === '.sheet' ? {} : null, focus() { if (this.isConnected) context.document.activeElement = this; } });
    const body = focusNode(), opener = focusNode(), nestedButton = focusNode(true), outsideControl = focusNode(), fallback = focusNode();
    context.document.body = body;
    const querySelector = context.document.querySelector;
    context.document.querySelector = selector => selector === '#navigation button' ? fallback : querySelector(selector);
    context.document.activeElement = opener;
    vm.runInContext("s.pane = ''; open('profile', 'peer')", context);
    context.document.activeElement = nestedButton;
    vm.runInContext("open('chat', 'peer')", context);
    nestedButton.isConnected = false; context.document.activeElement = body;
    vm.runInContext('close()', context);
    assert.equal(context.document.activeElement, opener, 'Closing nested panes returns focus to the original live opener');
    context.document.activeElement = opener; vm.runInContext("open('settings')", context);
    context.document.activeElement = outsideControl; vm.runInContext('close()', context);
    assert.equal(context.document.activeElement, outsideControl, 'Closing a pane must not steal focus from another outside control');
    context.document.activeElement = opener; vm.runInContext("open('settings')", context);
    opener.isConnected = false; context.document.activeElement = body; vm.runInContext('close()', context);
    assert.equal(context.document.activeElement, fallback, 'A removed opener falls back to a live navigation control');
    console.log('PASS: actual app refresh/receiveSnapshot retain 151 messages across 51 sliding windows, deduplicate/order, revoke historical photo access and reset on chat transition.');
  } catch (error) { console.error(error.message); process.exitCode = 1; }
});
