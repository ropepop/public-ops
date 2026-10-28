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
const mapMarkers = [];
const html = (parts, ...values) => { const template = target => mounts.set(target, template); return Object.assign(template, { parts, values }); };
const render = value => Array.isArray(value) ? value.map(render).join('') : value?.parts ? value.parts.map((part, i) => part + (i < value.values.length && !/@\w+="$/.test(part) ? render(value.values[i]) : '')).join('') : typeof value === 'function' ? render(value()) : String(value ?? '');
const chain = new Proxy({}, { get: (_object, key) => key === 'getBounds' ? () => ({ getWest: () => 23, getEast: () => 25, getSouth: () => 56, getNorth: () => 58 }) : () => chain });
const localModules = new Map();
const context = vm.createContext({
  console, URLSearchParams, Map, Set, Date, Intl, Promise, Math, Array, Number, String, JSON,
  exports: {}, require: id => id === '@arrow-js/core' ? { html, reactive: value => value } : id === 'leaflet' ? { map: () => chain, tileLayer: () => chain, layerGroup: () => chain, marker: (_point, options) => { mapMarkers.push(options); return chain; }, divIcon: () => ({}), circleMarker: () => chain } : id === './i18n' ? i18n.exports : localModules.get(id) || {},
  localStorage: { getItem: () => 'lv', setItem: () => {} },
  document: { hidden: false, documentElement: { dataset: {} }, querySelector: selector => selector, getElementById: () => null, addEventListener: () => {}, createElement: () => ({ append() {} }) },
  window: { addEventListener: () => {} }, queueMicrotask: () => {}, setTimeout: () => 1, clearTimeout: () => {}, setInterval: () => 1,
  location: { protocol: 'http:', host: 'localhost' }, navigator: {}, WebSocket: class { static OPEN = 1 },
  fetch: async () => ({ status: 200, ok: true, json: async () => ({ authenticated: false, authEnabled: false }) }),
});
for(const name of ['labels','cases']){const output=ts.transpileModule(fs.readFileSync(new URL(`../src/${name}.ts`,pathToFileURL(`${__dirname}/`)),'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;const exports={};vm.runInContext(`(function(exports,require){${output}\n})`,context)(exports,context.require);localModules.set('./'+name,exports);}
vm.runInContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, esModuleInterop: true } }).outputText, context);
setImmediate(async () => {
  const rows = Array.from({ length: 100 }, (_, index) => ({ id: `m${index + 1}`, sender: 'peer', recipient: 'me', text: `Message ${index + 1}`, createdAt: index + 1, mediaId: index === 0 ? 'private-photo' : '' }));
  const snapshot = messages => ({ me: { id: 'me', locationSet: false }, profiles: [], conversations: [], messages, conversationProfile: { id: 'peer', photos: [], lastSeen: 0 }, myPhotoConsent: true });
  context.fetch = async path => {
    const url = new URL(path, 'http://localhost');
    if(url.pathname==='/api/session')return {status:200,ok:true,json:async()=>({authenticated:true,restricted:false})};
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
    for (const [status, key] of [['cancelled', 'signInCancelled'], ['failed', 'signInFailed'], ['adult-required', 'signInAdultRequired']]) {
      let replaced;
      context.location = { ...context.location, search: `?keep=1&signin=${status}`, pathname: '/', hash: '#nearby' };
      context.window.history = { replaceState: (_state, _title, url) => { replaced = url; } };
      vm.runInContext('signInReturn()', context);
      assert.equal(replaced, '/?keep=1#nearby', 'Only the handled sign-in status leaves the address');
      for (const language of ['lv', 'en', 'ru']) {
        vm.runInContext(`setLanguage('${language}', false)`, context);
        assert(render(mounts.get('#notices')).includes(i18n.exports.translate(key, language)), 'Sign-in returns remain translated in the visible notices');
      }
    }
    context.location.search = '?signin=untrusted';
    vm.runInContext("s.error = ''; signInReturn()", context);
    assert.equal(vm.runInContext('s.error', context), '', 'An unknown sign-in status is never reflected as a message');
    vm.runInContext('s.authenticated = false; s.authEnabled = true', context);
    const gate = render(mounts.get('#gate'));
    assert.equal(Array.from(gate.matchAll(/<input[^>]+type="checkbox"/g)).length, 1, 'Entry has one combined adult/rules confirmation');
    assert(gate.indexOf('href="/auth/login"') > gate.indexOf('</form>'), 'Returning sign-in bypasses the guest entry form');
    const navigation = render(mounts.get('#navigation'));
    assert.equal(Array.from(navigation.matchAll(/<button\b/g)).length, 4, 'Main navigation exposes map, chats, profile and More');
    vm.runInContext('s.authenticated = true', context);
    context.ageProfiles = [{ id: 'unknown-age', name: '', age: 0, bio: '', interests: [], photos: [] }, { id: 'known-age', name: 'Synthetic', age: 25, bio: '', interests: [], photos: [] }];
    vm.runInContext('s.snap.profiles = ageProfiles; s.minAge = 18; s.maxAge = 99; drawMap()', context);
    assert.equal(vm.runInContext('filteredProfiles().length', context), 2, 'Default discovery includes undisclosed ages');
    assert.equal(mapMarkers.at(-2).title, i18n.exports.translate('guest', 'ru'), 'The unnamed marker exposes Guest without a made-up age');
    vm.runInContext('s.minAge = 19', context);
    assert.deepEqual(Array.from(vm.runInContext('filteredProfiles().map(p => p.id)', context)), ['known-age'], 'Narrowed ages exclude undisclosed profiles');
    vm.runInContext('s.minAge = 18; s.maxAge = 98', context);
    assert.deepEqual(Array.from(vm.runInContext('filteredProfiles().map(p => p.id)', context)), ['known-age']);
    vm.runInContext('s.maxAge = 99; latestSnapshot = { ...s.snap, me: { ...s.snap.me, name: "", age: 0, interests: [] } }', context);
    const editor = render(vm.runInContext('editPane()', context));
    assert.match(editor, /name="age"[^>]*value=""/);assert.doesNotMatch(editor, /name="(?:age|name)"[^>]*required/, 'Nickname and age are optional');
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
    context.labelProfiles=[{id:'undisclosed',age:25,interests:[],photos:[]},{id:'woman',age:25,interests:[],photos:[],genders:['woman'],orientations:['bisexual']},{id:'man',age:25,interests:[],photos:[],genders:['man'],orientations:['gay']}];
    vm.runInContext('s.snap.profiles=labelProfiles;s.genderFilters=[];s.orientationFilters=[]',context);
    assert.equal(vm.runInContext('filteredProfiles().length',context),3,'Everyone includes legacy undisclosed profiles');
    vm.runInContext("s.genderFilters=['woman']",context);
    assert.deepEqual(Array.from(vm.runInContext('filteredProfiles().map(p=>p.id)',context)),['woman'],'A specific public label excludes undisclosed by default');
    vm.runInContext('s.genderUndisclosed=true',context);
    assert.deepEqual(Array.from(vm.runInContext('filteredProfiles().map(p=>p.id)',context)),['undisclosed','woman'],'Undisclosed inclusion is explicit');
    vm.runInContext("s.genderFilters=[];s.genderUndisclosed=false;s.orientationFilters=['gay']",context);
    assert.deepEqual(Array.from(vm.runInContext('filteredProfiles().map(p=>p.id)',context)),['man'],'Orientation filters use disclosed labels only');
    assert.doesNotThrow(()=>render(vm.runInContext("avatar({id:'restricted',name:'Synthetic',account:true})",context)),'A restricted identity has no ordinary photo/profile projection');
    context.fetch=async path=>({status:path==='/api/session'?503:401,ok:false,json:async()=>({error:'database_unavailable'})});
    assert.equal(await vm.runInContext("api('/api/snapshot').catch(error=>error.message)",context),'database_unavailable');
    assert.equal(vm.runInContext('s.authenticated',context),true,'An uncertain status probe must not log out a valid guest');
    context.fetch=async path=>path==='/api/session'?{status:200,ok:true,json:async()=>({authenticated:true,restricted:true})}:path.startsWith('/api/account')?{status:200,ok:true,json:async()=>({items:[],nextBefore:''})}:{status:401,ok:false,json:async()=>({error:'not_authenticated'})};
    assert.equal(await vm.runInContext("api('/api/snapshot').catch(error=>error.message)",context),'account_suspended');
    assert.equal(vm.runInContext('s.authenticated && s.restricted && s.pane === "activity"',context),true,'Ordinary access denial opens restricted activity while preserving identity');
    let photoCase={id:'synthetic-case',number:'synthetic-case',category:'photo',status:'open',outcome:'pending',submission:false,ended:false,evidence:[],decisions:[],expiresAt:0};
    const photoUi=localModules.get('./cases').caseInterface({language:()=> 'en',api:async()=>({items:[photoCase],nextBefore:''}),error:error=>{throw error;},changed:async()=>{},restricted:()=>false,deleteAccount:async()=>{},restores:()=>[]});
    const options=()=>Array.from(render(photoUi.pane(true)).matchAll(/<option value="([^"]+)"/g),match=>match[1]);
    await photoUi.load('reports');assert.deepEqual(options(),['dismiss','remove','suspend'],'Ordinary photo reports offer content/report decisions, never publication controls');
    photoCase={...photoCase,submission:true};await photoUi.load('photos');assert.deepEqual(options(),['approve','reject'],'Only public photo submissions offer approval/rejection');
    console.log('PASS: actual app refresh/receiveSnapshot retain 151 messages across 51 sliding windows, deduplicate/order, revoke historical photo access and reset on chat transition.');
  } catch (error) { console.error(error.message); process.exitCode = 1; }
});
