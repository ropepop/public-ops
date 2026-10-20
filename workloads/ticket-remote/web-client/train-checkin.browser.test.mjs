import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { build } from 'esbuild';
import { findBraveBrowser, renderBraveDOM } from './brave-browser-test-helper.mjs';

function probe() {
  const checks = [], errors = [];
  addEventListener('error', e => errors.push(e.message));
  addEventListener('unhandledrejection', e => errors.push(String(e.reason)));
  const pause = () => new Promise(resolve => setTimeout(resolve, 35));
  const check = (value, name) => { if (!value) throw Error(name); checks.push(name); };
  async function run() {
    const panel = document.querySelector('.checkin-panel'), bar = document.querySelector('.checkin-bar');
    const toggle = document.querySelector('.checkin-toggle'), disclosure = bar.querySelector('.checkin-disclosure');
    const sides = [...bar.querySelectorAll('.checkin-side')], grid = bar.querySelector('.checkin-grid-target');
    const close = () => panel.querySelector('.checkin-close').click();
    const action = name => panel.querySelector('.checkin-' + name);
    const select = (name, value) => panel.querySelector(`input[name=${name}][value="${value}"]`).click();
    const selected = name => panel.querySelector(`input[name=${name}]:checked`)?.value;
    const language = async value => { window.setLanguage(value); await pause(); };
    let baseline = fixture.baseline;
    const sameLayout = () => Object.entries(baseline).every(([id, before]) => {
      const rect = document.getElementById(id).getBoundingClientRect();
      return Math.abs(rect.top + scrollY - before.top) < 1 && Math.abs(rect.height - before.height) < 1;
    });
    const geometry = name => {
      const p = panel.getBoundingClientRect(), b = bar.getBoundingClientRect(), viewport = visualViewport;
      check(b.height === 48 && Math.abs(b.bottom - document.querySelector('.panel').getBoundingClientRect().top) <= 1, name + ' bar remains 48px with existing border overlap');
      check(sameLayout(), name + ' preserves existing document coordinates');
      check(Math.abs(p.bottom - b.top) < 1 && p.top + scrollY >= 0, name + ' natural panel grows upward within reachable document space');
      check(panel.scrollWidth <= panel.clientWidth && document.documentElement.scrollWidth <= innerWidth, name + ' has no horizontal overflow');
      const content = panel.querySelector('.checkin-content'), c = content.getBoundingClientRect();
      check(content.scrollHeight <= content.clientHeight + 1 && panel.scrollHeight <= panel.clientHeight + 1, name + ' all content fits without an internal scroll area');
      content.scrollTop = content.scrollHeight;
      check(content.scrollTop === 0, name + ' details cannot scroll behind the heading');
      const header = panel.querySelector('.checkin-heading').getBoundingClientRect(), footer = panel.querySelector('.checkin-actions').getBoundingClientRect();
      check(header.bottom <= c.top + 1 && c.bottom <= footer.top + 1 && footer.bottom <= p.bottom && [...panel.querySelectorAll('fieldset label')].every(node => { const r=node.getBoundingClientRect(); return r.top >= c.top && r.bottom <= c.bottom; }), name + ' direction and carriage controls never overlap heading or actions');
      check([...panel.querySelectorAll('.checkin-actions button')].filter(node => node.checkVisibility()).every(node => node.getBoundingClientRect().height >= 44), name + ' action buttons retain 44px targets');
      check(p.height + 16 > (viewport?.height || innerHeight) || (p.top >= (viewport?.offsetTop || 0) + 7 && p.bottom <= (viewport?.offsetTop || 0) + (viewport?.height || innerHeight) - 7), name + ' whole panel is visible when it fits the viewport');
    };
    const pointer = (type, target) => target.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, button: 0 }));
    fixture.update(); await pause();
    check(!panel.checkVisibility() && !document.querySelector('dialog') && fixture.actions.length === 0 && fixture.claims.length === 0, 'page opening stays passive and mounts no modal dialog');
    check(bar.getBoundingClientRect().height === 48 && sameLayout(), 'initial 48px bar preserves page layout');
    check(sides[0].textContent.replace(/\s+/g,'').trim() === '+0UzRīgu' && sides[1].textContent.replace(/\s+/g,'').trim() === '+0NoRīgas' && getComputedStyle(sides[1]).flexDirection === 'row-reverse', 'direction targets mirror plus count destination from opposite borders');
    disclosure.click(); await pause();
    check(panel.checkVisibility() && fixture.actions.length === 0 && document.activeElement === panel.querySelector('h2'), 'disclosure opens the panel without checking in');
    check(!grid.checkVisibility() && [...panel.querySelectorAll('fieldset')].every(field => field.disabled) && !action('start').disabled, 'inactive panel has disabled details and explicit start');
    geometry('inactive');
    const closeRect = panel.querySelector('.checkin-close').getBoundingClientRect();
    check(closeRect.width >= 44 && closeRect.height >= 44 && disclosure.getBoundingClientRect().width >= 44, 'close and disclosure meet touch target size');
    document.getElementById('viewerLanguage').focus({preventScroll:true});
    check(document.activeElement.id === 'viewerLanguage' && panel.checkVisibility(), 'focus can leave the nonmodal panel');
    document.dispatchEvent(new KeyboardEvent('keydown', { key:'Escape', bubbles:true })); await pause();
    check(!panel.checkVisibility() && document.activeElement === disclosure && fixture.actions.length === 0, 'Escape only closes and restores focus');
    fixture.hold = true; sides[0].click(); await pause();
    check(fixture.actions.at(-1).operation === 'check_in' && fixture.actions.at(-1).direction === 'towards_riga' && fixture.actions.at(-1).carriage === 0 && !panel.checkVisibility(), 'whole direction side creates direction-only check-in without panel');
    check(bar.querySelector('.checkin-toast').checkVisibility() && bar.querySelector('.checkin-toast').textContent.includes('Saglabā') && sides[0].textContent.includes('0'), 'initial pending start shows saving without panel or optimistic success');
    const firstRequest = fixture.actions.at(-1); fixture.pending.reject(Error('offline')); await pause();
    check(!panel.checkVisibility() && bar.querySelector('.checkin-toast').textContent.includes('Neizdevās'), 'initial uncertain start exposes its error without opening panel');
    fixture.hold = false; disclosure.click(); await pause(); action('retry').click(); await pause(); close(); await pause();
    check(fixture.actions.at(-1).id === firstRequest.id && bar.querySelector('.checkin-toast').checkVisibility() && bar.querySelector('.checkin-toast').textContent.includes('40') && sides[0].textContent.includes('0'), 'acknowledged retry floats confirmation without optimistic counts');
    const started = fixture.actions.length;
    sides[1].click(); await pause();
    check(panel.checkVisibility() && fixture.actions.length === started && selected('checkinDirection') === 'towards_riga' && selected('checkinCarriage') === '0', 'active opposite side only opens management and retains saved details');
    select('checkinCarriage', 3); await pause();
    check(fixture.actions.at(-1).operation === 'update' && fixture.actions.at(-1).carriage === 3 && !action('renew').disabled, 'carriage selection autosaves one detail update');
    const beforeDirection = fixture.actions.length;
    select('checkinDirection', 'away_from_riga'); await pause();
    check(fixture.actions.length === beforeDirection + 1 && fixture.actions.at(-1).direction === 'away_from_riga' && fixture.actions.at(-1).carriage === 0 && selected('checkinCarriage') === '0', 'changing direction clears carriage in the same write');
    select('checkinCarriage', 4); await pause(); select('checkinDirection', ''); await pause();
    check(fixture.actions.at(-1).direction === '' && fixture.actions.at(-1).carriage === 0 && panel.querySelector('input[name=checkinCarriage]').closest('fieldset').disabled, 'clearing direction clears carriage and disables it');
    panel.querySelector('.checkin-view').click(); await pause();
    check(grid.checkVisibility() && !sides[0].checkVisibility() && bar.querySelectorAll('.checkin-bar-count').length === 10, 'header toggles to grid with unknown carriage column');
    fixture.state.checkinGroups = [{id:'a',direction:'towards_riga',carriage:0,count:125,status:'active',latestAtMs:fixture.now},{id:'b',direction:'towards_riga',carriage:1,count:2,status:'active',latestAtMs:fixture.now},{id:'c',direction:'',carriage:0,count:3,status:'active',latestAtMs:fixture.now},{id:'old',direction:'away_from_riga',carriage:4,count:99,status:'expired',latestAtMs:fixture.now}]; fixture.update(); await pause();
    check(bar.querySelector('.checkin-bar-count').textContent === '99+' && bar.querySelector('.checkin-bar-count').getAttribute('aria-label').includes('125'), 'unknown carriage has its own capped display and exact accessible count');
    check(grid.getAttribute('aria-label').includes('125') && grid.getAttribute('aria-label').includes('3') && grid.getAttribute('aria-label').includes('Vagons nav zināms') && bar.querySelector('.checkin-bar-grid-heading').textContent.includes('3'), 'grid includes exact unknown direction and carriage labels');
    close(); await pause();
    check(document.activeElement === disclosure, 'closing after view change returns focus to visible disclosure when original side is hidden');
    grid.querySelectorAll('.checkin-bar-count')[4].click(); await pause();
    check(panel.checkVisibility() && fixture.actions.at(-1).direction === '' && fixture.actions.length === beforeDirection + 3 && grid.checkVisibility(), 'active grid cell opens management without writing or changing view');
    const beforeRenew = fixture.actions.length; action('renew').click(); await pause();
    check(fixture.actions.length === beforeRenew + 1 && fixture.actions.at(-1).operation === 'renew' && fixture.actions.at(-1).direction === '' && fixture.actions.at(-1).carriage === 0, 'only explicit renewal sends renew with canonical unused fields');
    action('checkout').click(); await pause(); close(); await pause();
    const beforeGrid = fixture.actions.length; grid.querySelectorAll('.checkin-bar-count')[8].click(); await pause();
    check(fixture.actions.length === beforeGrid + 1 && fixture.actions.at(-1).operation === 'check_in' && fixture.actions.at(-1).direction === '' && fixture.actions.at(-1).carriage === 0 && !panel.checkVisibility(), 'any inactive grid cell starts unknown both without inferring cell details');
    disclosure.click(); await pause();
    fixture.hold = true; select('checkinDirection','towards_riga'); await pause();
    const held = fixture.pending, heldAction = fixture.actions.at(-1), heldCount = fixture.actions.length;
    check([...panel.querySelectorAll('fieldset')].every(field=>field.disabled) && action('renew').disabled && action('checkout').disabled, 'pending autosave disables details and actions');
    close(); await pause(); toggle.click(); await pause();
    check(fixture.actions.length === heldCount && selected('checkinDirection') === 'towards_riga' && action('renew').disabled, 'close and lower-entry reopen preserve pending identity and details');
    close(); await pause(); const hiddenFocus = document.activeElement; held.resolve(); await pause();
    check(!panel.checkVisibility() && document.activeElement === hiddenFocus && fixture.state.checkin.revision === heldAction.id, 'hidden subscription and receipt completion never reopen or steal focus');
    fixture.hold = false; toggle.click(); await pause(); fixture.lag = true; action('renew').click(); await pause();
    const lagAction = fixture.actions.at(-1), lagCount = fixture.actions.length;
    close(); await pause(); disclosure.click(); await pause(); action('checkout').click(); await pause();
    check(fixture.actions.length === lagCount && action('renew').disabled, 'receipt without subscribed state retains write fence through reopening');
    fixture.state.checkin={...fixture.state.checkin,revision:lagAction.id}; fixture.update(); await pause();
    check(!action('renew').disabled, 'matching subscribed revision releases write fence');
    fixture.lag = false; fixture.fail = true; select('checkinCarriage', 2); await pause();
    const uncertain = fixture.actions.at(-1), uncertainCount = fixture.actions.length;
    check(action('retry').checkVisibility() && action('renew').disabled, 'uncertain save offers explicit retry while blocking other writes');
    close(); await pause(); sides[0].click(); disclosure.click(); await pause();
    check(fixture.actions.length === uncertainCount && selected('checkinCarriage') === '2' && action('retry').checkVisibility(), 'reopening uncertain state never retries automatically');
    fixture.fail = false; action('retry').click(); await pause();
    check(fixture.actions.at(-1).id === uncertain.id && fixture.actions.at(-1).revision === uncertain.revision && !action('retry').checkVisibility(), 'explicit retry keeps original request and expected revision');
    fixture.hold = true; select('checkinCarriage', 4); await pause(); const stale = fixture.pending;
    fixture.state.checkin={...fixture.state.checkin,revision:'other-device',direction:'away_from_riga',carriage:1}; fixture.update(); await pause();
    check(action('renew').disabled && panel.querySelector('[role=alert]').textContent.includes('citā ierīcē'), 'newer subscribed revision blocks reapplication');
    close(); await pause(); disclosure.click(); await pause(); stale.resolve(); await pause();
    check(selected('checkinDirection') === 'away_from_riga' && selected('checkinCarriage') === '1' && !action('renew').disabled && fixture.actions.at(-1).id !== 'other-device', 'late old receipt cannot replace newly opened current details');
    fixture.hold=false; fixture.rejection='checkin_inactive'; action('renew').click(); await pause();
    check(action('start').checkVisibility() && !action('start').disabled && !action('retry').checkVisibility(), 'confirmed expiry ends renewal and permits a new start');
    const expired = fixture.actions.at(-1); fixture.rejection=''; action('start').click(); await pause();
    check(fixture.actions.at(-1).operation === 'check_in' && fixture.actions.at(-1).id !== expired.id && fixture.actions.at(-1).direction === '' && fixture.actions.at(-1).carriage === 0, 'expired check-in needs an explicit fresh unknown start');
    fixture.rejection='checkin_invalid_selection'; select('checkinDirection','towards_riga'); await pause();
    check(!action('retry').checkVisibility() && action('renew').disabled, 'deterministic rejection has no transport retry');
    fixture.rejection=''; close(); await pause(); disclosure.click(); await pause();
    check(!action('renew').disabled && selected('checkinDirection') === '', 'reopening after rejection uses confirmed details');
    fixture.state.checkin={...fixture.state.checkin,activeUntilMs:fixture.now+1};
    fixture.state.checkinGroups=[{id:'boundary',direction:'towards_riga',carriage:0,count:1,status:'active',latestAtMs:fixture.now-2399999}]; fixture.update(); await pause();
    check(!action('renew').disabled && bar.querySelector('.checkin-bar-count').textContent === '1', 'own actions and group count remain active just before forty-minute boundary');
    fixture.hold=true; action('renew').click(); await pause(); const expiringPending=fixture.pending, expiringAction=fixture.actions.at(-1);
    fixture.now+=1; fixture.update(); await pause();
    check(action('start').checkVisibility() && !action('renew').checkVisibility() && !action('checkout').checkVisibility() && bar.querySelector('.checkin-bar-count').textContent === '0', 'local expiry hides active actions and stale group before server row changes');
    fixture.state.checkin={...fixture.state.checkin,revision:expiringAction.id}; fixture.update(); await pause();
    check(panel.querySelector('.checkin-content [role=status]:not([hidden])').textContent.includes('vairs nav aktīva') && !action('start').disabled, 'matching already-expired subscription does not claim fresh forty minutes');
    expiringPending.resolve(); await pause();
    check(!panel.querySelector('.checkin-content [role=status]:not([hidden])').textContent.includes('40 minūtēm'), 'late expired receipt cannot replace expiry message with success');
    fixture.hold=false; fixture.state.checkin={...fixture.state.checkin,revision:'after-boundary',activeUntilMs:fixture.now+2400000}; fixture.update(); await pause();
    pointer('pointerdown',panel); pointer('pointerup',document.getElementById('screen')); await pause();
    check(panel.checkVisibility(), 'inside-to-outside gesture does not close');
    pointer('pointerdown',document.getElementById('screen')); pointer('pointercancel',document); pointer('pointerup',document.getElementById('screen')); await pause();
    check(panel.checkVisibility(), 'cancelled gesture does not close');
    const outsideInput = document.getElementById('outsideInput');
    pointer('pointerdown',outsideInput); outsideInput.focus({preventScroll:true}); pointer('pointerup',outsideInput); await pause();
    document.execCommand('insertText',false,'outside typing');
    check(!panel.checkVisibility() && document.activeElement === outsideInput && outsideInput.value === 'outside typing', 'outside dismissal preserves chosen input focus and typing');
    fixture.ready=false; fixture.update(); disclosure.click(); await pause();
    check(action('renew').disabled && grid.textContent.includes('—'), 'offline data uses unknown counts and disables writes');
    fixture.ready=true; fixture.update();
    for(const lang of ['lv','en','ru']) {
      close(); await language(lang);
      baseline=Object.fromEntries(Object.keys(fixture.baseline).map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [id,{top:r.top+scrollY,height:r.height}]}));
      disclosure.click(); await pause(); geometry(lang + ' grid');
      check(panel.lang === lang && document.documentElement.lang === lang && selected('checkinDirection') === '', lang + ' preserves selection and language');
      panel.querySelector('.checkin-view').click(); await pause(); geometry(lang + ' directions');
      check(sides.every(side=>side.scrollWidth<=side.clientWidth), lang + ' direction targets fit');
      panel.querySelector('.checkin-view').click(); await pause();
    }
    close(); await pause();
    toggle.scrollIntoView({block:'start'}); await pause(); const scrolled = scrollY;
    toggle.click(); await pause(); geometry('scrolled lower entry');
    check(scrollY <= scrolled && sameLayout(), 'lower entry scrolls only as needed without moving document layout');
    check(errors.length === 0 && fixture.claims.length === 0, 'no browser errors or reminder claims');
    return { checks, errors };
  }
  run().catch(error => ({ checks, errors: [...errors, error.message] })).then(result => {
    const node = document.createElement('pre'); node.id = 'fixtureResult'; node.hidden = true;
    node.textContent = JSON.stringify(result); document.body.append(node);
  });
}

function preview() {
  fixture.state.checkinGroups = [1,4].map(carriage => ({ id:String(carriage),direction:'towards_riga',carriage,status:'active',count:carriage===1?2:1,latestAtMs:fixture.now-120000 }));
  fixture.update();
}

async function startFixture() {
  const style = await readFile(new URL('../internal/web/static/app.css', import.meta.url), 'utf8');
  const template = await readFile(new URL('../internal/web/static/index.html.tmpl', import.meta.url), 'utf8');
  const pageStyle = template.match(/<style[^>]*>([\s\S]*?)<\/style>/)[1];
  const actions = template.match(/<section class="ticket-reset-row"[\s\S]*?<\/section>/)[0];
  const bundle = await build({ stdin: { contents: `import { mountTrainCheckin } from './train-checkin.mjs'; import { mountLanguage, setLanguage, translatePage } from './viewer-language.mjs';
    mountLanguage(document.querySelector('#viewerLanguageMount')); translatePage(); document.addEventListener('ticket:language', () => translatePage()); window.setLanguage=setLanguage;
    const fixture = window.fixture = { now:Date.now(), ready:true, actions:[], claims:[], submissions:[], checkouts:[], state:{checkin:{id:'self',revision:''},checkinGroups:[]}, baseline:Object.fromEntries(['screen','identity','trainCheckinMount','activateTicket'].map(id=>{const rect=document.getElementById(id).getBoundingClientRect();return [id,{top:rect.top+scrollY,height:rect.height}]})) }; document.querySelector('#trainCheckinMount').replaceChildren();
    const island=mountTrainCheckin(document.querySelector('#trainCheckinMount'),()=>({
      claimCheckinNotice:async id=>{fixture.claims.push(id)}, checkinAction:async (id,revision,operation,direction,carriage)=>{
        fixture.actions ||= []; fixture.actions.push({id,revision,operation,direction,carriage});
        const checkout = operation === 'check_out';
        if(checkout) fixture.checkouts.push(revision); else fixture.submissions.push([id,revision,direction,carriage]);
        if(fixture.rejection) throw Error(fixture.rejection); if(fixture.conflict) throw Error('checkin_changed'); if(fixture.fail) throw Error('offline');
        if(fixture.hold) await new Promise((resolve,reject)=>{fixture.pending={resolve,reject}});
        if(!fixture.lag && fixture.state.checkin.revision===revision){
          const own=fixture.state.checkin;
          fixture.state.checkin={...own,revision:id,direction:checkout||operation==='renew'?own.direction:direction,carriage:checkout||operation==='renew'?own.carriage:carriage,status:checkout?'checked_out':'active',activeUntilMs:operation==='check_in'||operation==='renew'?fixture.now+2400000:own.activeUntilMs};
          fixture.update();
        }
      }

    })); fixture.update=()=>island.update(fixture.state,fixture.ready,fixture.now);`, resolveDir: new URL('.', import.meta.url).pathname }, bundle: true, write: false, format: 'iife' });
  const server = createServer((req, res) => {
    res.setHeader('Content-Type', 'text/html; charset=utf-8');
    res.end(`<!doctype html><html lang="lv"><meta name="viewport" content="width=device-width,initial-scale=1"><style>${style}${pageStyle}</style><body class="details-visible" style="padding-bottom:900px"><div id="screen" style="position:relative;height:100vh;width:100%;background:#000"></div><aside class="panel" style="min-height:0;margin-top:100vh"><div id="identity" class="identity"><span>Ticket</span><div id="viewerLanguageMount"></div></div><div id="trainCheckinMount"><button type="button" class="checkin-toggle"><span>Reģistrēšanās vilcienā</span><small>Atsevišķi no ViVi biļetes reģistrācijas.</small><span class="checkin-chevron" aria-hidden="true">›</span></button></div>${actions}</aside><input id="outsideInput" aria-label="Outside input"><script>${bundle.outputFiles[0].text}</script>${req.url.includes('probe') ? `<script>(${probe})();</script>` : `<script>(${preview})();</script>`}</body></html>`);
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  return { url: `http://127.0.0.1:${server.address().port}`, close: () => new Promise(resolve => server.close(resolve)) };
}
if (process.argv.includes('--serve')) console.log((await startFixture()).url);
else test('voluntary train check-in browser journey', { timeout: 60000 }, async () => {
  const browser = await findBraveBrowser(), fixture = await startFixture();
  assert.ok(browser, 'Brave required');
  try {
    for (const [width,height] of [[320,850],[390,850],[320,360],[1440,850]]) {
      const result = await renderBraveDOM(browser, fixture.url + '/?probe', { windowSize: `${width},${height}`, waitExpression: '!!document.querySelector("#fixtureResult")' });
      const match = result.stdout.match(/<pre id="fixtureResult" hidden="">([^<]+)<\/pre>/);
      assert.ok(match, 'browser report missing');
      const report = JSON.parse(match[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&'));
      assert.deepEqual(report.errors, [], JSON.stringify(report));
      console.log(`${width}×${height}: ${report.checks.length} checks passed`);
    }
  } finally { await fixture.close(); }
});
