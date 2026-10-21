import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import ts from 'typescript';

const source = readFileSync(process.argv[2] || new URL('../src/app.ts', import.meta.url), 'utf8');
const ast = ts.createSourceFile('app.ts', source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
const callbacks = ast.statements.filter(node => ts.isFunctionDeclaration(node) && ['boot', 'enter', 'publishEntryLocation', 'refreshVisible', 'refreshLocation', 'locate', 'saveLocation', 'cancelLocation'].includes(node.name?.text));
const code = ts.transpileModule(callbacks.map(node => node.getText(ast)).join('\n'), { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
const interval=ast.statements.find(node=>ts.isExpressionStatement(node)&&ts.isCallExpression(node.expression)&&node.expression.expression.getText(ast)==='setInterval');
const periodic=ts.transpileModule('globalThis.periodic='+interval.expression.arguments[0].getText(ast),{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
const tick = () => new Promise(resolve => setImmediate(resolve));
function setup(authenticated = false, locationSet = false) {
  const profile = authenticated ? { id: 'synthetic-owner', language: 'lv', locationSet,locationSource:locationSet?'device':'' } : null;
  const calls = { requests: [], actions: [], views: [], redirects: [], timers: [], queries:0, permissionState:"prompt", refreshes:0, now:0 };
  const s = { authenticated: false, connected: true, busy: false, locating: false, pane: '', selected: '', snap: { me: null }, error: '' };
  const context = vm.createContext({ s, empty: { me: null }, locationSequence: 0, entryLocation: undefined,lastVisibleRefresh:0,refreshingLocation:false, document:{hidden:false},socket:{readyState:1},WebSocket:{OPEN:1},lastSelection:0,Date:{now:()=>calls.now},setTimeout:(callback,ms)=>{calls.timers.push({callback,ms});return calls.timers.length;},clearTimeout(){},own: () => s.snap.me, t: key => key,
    api: async (_path, body) => body ? {} : ({ authenticated, profile }), refresh: async () => { calls.refreshes++;if(s.authenticated&&!s.snap.me)s.snap.me={id:'synthetic-new',locationSet:false}; }, open: pane => { context.cancelLocation();s.pane=pane; }, connectEvents() {}, syncFocus() {}, setLanguage() {}, error: e => { throw e; },
    location: {assign: url => calls.redirects.push(url)}, navigator: { permissions:{query:()=>{calls.queries++;return calls.permissionWait||Promise.resolve({state:calls.permissionState});}},geolocation: { getCurrentPosition: (resolve, reject, options) => calls.requests.push({ resolve, reject, options }) } },
    map: { setView: point => calls.views.push(Array.from(point)) }, action: async (...args) => { calls.actions.push(args); return true; }, close() {}, crypto: { randomUUID: () => 'nonce' } });
  vm.runInContext(code+periodic, context);
  return { s, calls, context };
}
const entryEvent={preventDefault(){}};
const position = { coords: { latitude: 56.94961, longitude: 24.10523 } };
const guest = setup();
await guest.context.boot();
assert.equal(guest.calls.requests.length, 1, 'opening requests location before entry');
assert.equal(guest.s.ready, true, 'entry does not wait for permission');
assert.equal(guest.calls.requests[0].options.maximumAge, 0);
guest.calls.requests[0].resolve(position); await tick();
assert.deepEqual(guest.calls.views, [[56.95, 24.11]]);
assert.equal(guest.calls.actions.length, 0, 'before entry, location is not published');
await guest.context.enter(entryEvent); await tick();
assert.equal(guest.calls.requests.length,1,'adult entry reuses the acquired point without asking again');
assert.equal(guest.calls.actions.length,1,'adult entry publishes the already acquired location');
assert.equal(guest.calls.actions[0][1].lat,56.95);assert.equal(guest.calls.actions[0][1].lng,24.11);
const signin=setup();await signin.context.boot();signin.s.authEnabled=true;signin.calls.requests[0].resolve(position);await tick();await signin.context.enter({preventDefault(){},submitter:{getAttribute:()=> 'signin'}});assert.equal(signin.calls.actions.length,1,'sign-in publishes the adult guest point before full navigation');assert.deepEqual(signin.calls.redirects,['/auth/login']);
const signinTimeout=setup();await signinTimeout.context.boot();signinTimeout.s.authEnabled=true;const redirecting=signinTimeout.context.enter({preventDefault(){},submitter:{getAttribute:()=> 'signin'}});await tick();assert.equal(signinTimeout.calls.timers[0].ms,15000);signinTimeout.calls.timers[0].callback();await redirecting;assert.deepEqual(signinTimeout.calls.redirects,['/auth/login'],'unanswered location cannot indefinitely block sign-in');assert.equal(signinTimeout.calls.actions.length,0);
const retry=setup();await retry.context.boot();await retry.context.boot();assert.equal(retry.calls.requests.length,1,'boot retry preserves the existing native request');retry.calls.requests[0].resolve(position);await tick();await retry.context.enter(entryEvent);await tick();assert.equal(retry.calls.actions.length,1);
const inFlight=setup();await inFlight.context.boot();await inFlight.context.enter(entryEvent);
assert.equal(inFlight.calls.actions.length,0);inFlight.calls.requests[0].resolve(position);await tick();
assert.equal(inFlight.calls.requests.length,1);assert.equal(inFlight.calls.actions.length,1,'in-flight pre-entry position publishes after adult entry opens edit');
const changed=setup();await changed.context.boot();await changed.context.enter(entryEvent);changed.s.snap.me={id:'different-account',locationSet:false};changed.calls.requests[0].resolve(position);await tick();assert.equal(changed.calls.actions.length,0,'a different account cannot inherit the pending location');
const saved=setup(true,true);await saved.context.boot();assert.equal(saved.calls.requests.length,0,'a located session reload uses its saved location without a new permission request');
for (const [code, expected] of [[1, 'locationDenied'], [2, 'locationUnavailable'], [3, 'locationTimeout']]) {
  const x = setup(); await x.context.boot(); x.calls.requests[0].reject({ code }); await tick();
  assert.equal(x.s.error, expected); assert.equal(x.s.locating, false); assert.equal(x.calls.actions.length, 0);
  await x.context.enter(entryEvent);await tick();assert.equal(x.calls.requests.length,1,'entry does not repeat a failed permission request');assert.equal(x.calls.actions.length,0);
}
const manual=saved.context.locate();assert.equal(saved.calls.requests.length,1,'manual device refresh remains available');saved.calls.requests[0].resolve(position);await manual;
const restricted=setup();await restricted.context.boot();await restricted.context.enter(entryEvent);restricted.s.restricted=true;restricted.calls.requests[0].resolve(position);await tick();assert.equal(restricted.calls.actions.length,0,'restriction prevents pending location publication');
const member = setup(true); member.calls.permissionState="granted";await member.context.boot();await tick();
member.calls.requests[0].resolve(position); await tick();
assert.equal(member.calls.actions[0][0], 'location');
assert.equal(member.calls.actions[0][1].lat, 56.95); assert.equal(member.calls.actions[0][1].lng, 24.11);
assert.equal(member.calls.actions[0][1].source, 'device');
const canceled = setup(true);canceled.calls.permissionState="granted";await canceled.context.boot();await tick();canceled.context.cancelLocation();
canceled.calls.requests[0].resolve(position); await tick(); assert.equal(canceled.calls.actions.length, 0);
for(const state of ['prompt','denied']){const x=setup(true);x.calls.permissionState=state;await x.context.boot();await tick();await x.context.refreshVisible();await tick();assert.equal(x.calls.requests.length,0,'authenticated boot/foreground never prompts for '+state);}
const unsupported=setup(true);delete unsupported.context.navigator.permissions;await unsupported.context.boot();await unsupported.context.refreshVisible();assert.equal(unsupported.calls.requests.length,0,'unsupported Permissions API skips automatic GPS');
const background=setup(true);await background.context.boot();background.context.document.hidden=true;background.calls.permissionState='granted';const queries=background.calls.queries,refreshes=background.calls.refreshes;await background.context.refreshVisible();assert.equal(background.calls.queries,queries);assert.equal(background.calls.refreshes,refreshes);
const overlap=setup(true);await overlap.context.boot();let permission;overlap.calls.permissionWait=new Promise(resolve=>permission=resolve);const permissionRead=overlap.context.refreshLocation();await overlap.context.refreshLocation();assert.equal(overlap.calls.queries,2,'one boot query plus one overlapping refresh query');overlap.s.snap.me={id:'different-account'};permission({state:'granted'});await permissionRead;assert.equal(overlap.calls.requests.length,0,'account change during permission query cancels GPS');
const periodicOwner=setup(true,true);await periodicOwner.context.boot();const initialRefresh=periodicOwner.calls.refreshes;periodicOwner.calls.now=59999;periodicOwner.context.periodic();assert.equal(periodicOwner.calls.refreshes,initialRefresh);periodicOwner.calls.now=60000;periodicOwner.context.periodic();await tick();assert.equal(periodicOwner.calls.refreshes,initialRefresh+1,'visible minute refreshes data using the existing timer');periodicOwner.context.document.hidden=true;periodicOwner.calls.now=120000;periodicOwner.context.periodic();assert.equal(periodicOwner.calls.refreshes,initialRefresh+1);
const foreground=setup(true,true);await foreground.context.boot();foreground.calls.permissionState='granted';await foreground.context.refreshVisible();await tick();assert.equal(foreground.calls.requests.length,1);foreground.calls.requests[0].resolve(position);await tick();assert.equal(foreground.calls.actions.length,1);assert.equal(foreground.calls.actions[0][2],undefined,'automatic refresh has no repeated success notice');
for(const change of ['hidden','restricted']){const x=setup(true);await x.context.boot();x.calls.permissionState='granted';const pending=x.context.refreshLocation();await tick();if(change==='hidden')x.context.document.hidden=true;else x.s.restricted=true;x.calls.requests[0].resolve(position);await pending;assert.equal(x.calls.actions.length,0,'automatic GPS completion rechecks '+change);}
for(const source of ['city','map']){const x=setup(true,true);await x.context.boot();x.s.snap.me.locationSource=source;x.calls.permissionState='granted';await x.context.refreshVisible();await tick();assert.equal(x.calls.requests.length,0,'automatic GPS preserves an explicit '+source+' pin');const manual=x.context.locate();x.calls.requests[0].resolve(position);await manual;assert.equal(x.calls.actions[0][1].source,'device','manual device selection can replace the pin');}
const hiddenEntry=setup();hiddenEntry.context.document.hidden=true;await hiddenEntry.context.boot();assert.equal(hiddenEntry.calls.requests.length,0,'a background-opened page does not request GPS');hiddenEntry.context.document.hidden=false;hiddenEntry.calls.now=60000;await hiddenEntry.context.refreshVisible();assert.equal(hiddenEntry.context.lastVisibleRefresh,60000,'anonymous foreground advances the shared refresh deadline');await hiddenEntry.context.refreshVisible();assert.equal(hiddenEntry.calls.requests.length,1,'foreground starts the initial anonymous request only once');hiddenEntry.calls.requests[0].resolve(position);await tick();await hiddenEntry.context.enter(entryEvent);await tick();assert.equal(hiddenEntry.calls.actions.length,1);
const exactGuest = setup(); exactGuest.s.pane = 'chat'; exactGuest.s.selected = 'synthetic-recipient';
await exactGuest.context.locate(true); assert.equal(exactGuest.calls.requests.length, 0);
console.log('PASS pre-entry and in-flight adult location handoff, located reload without GPS, failures, account/restriction guards, member save and cancellation');
