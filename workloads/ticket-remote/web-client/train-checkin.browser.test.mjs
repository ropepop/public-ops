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
  const pause = () => new Promise(resolve => setTimeout(resolve, 30));
  const check = (value, name) => { if (!value) throw Error(name); checks.push(name); };
  const button = text => [...document.querySelectorAll('button')].find(b => b.textContent.includes(text) && b.checkVisibility());
  async function run() {
    const dialog = document.querySelector('.checkin-dialog'), toggle = document.querySelector('.checkin-toggle');
    const bar = document.querySelector('.checkin-bar'), info = bar.querySelector('.checkin-bar-info');
    const plus = [...bar.querySelectorAll('.checkin-plus')], action = bar.querySelector('.checkin-bar-action');
    const close = () => dialog.querySelector('.checkin-heading button').click();
    const pointer = (type, x, y) => dialog.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, button: 0, clientX: x, clientY: y }));
    const lang = async value => { const select = document.querySelector('#viewerLanguage'); select.value = value; select.dispatchEvent(new Event('change', { bubbles: true })); await pause(); };
    const sameLayout = () => Object.entries(fixture.baseline).every(([id, before]) => { const rect = document.getElementById(id).getBoundingClientRect(); return Math.abs(rect.top - before.top) < 1 && Math.abs(rect.height - before.height) < 1; });
    const select = (name, value) => dialog.querySelector(`input[name=${name}][value="${value}"]`).click();
    const save = () => dialog.querySelector('button[type=submit]').click();
    fixture.update(); await pause();
    check(toggle.querySelector('span').textContent === 'Reģistrēšanās vilcienā' && document.querySelector('#activateTicket').textContent === 'Reģistrēt atvērto biļeti tagad', 'Latvian menu labels');
    check(fixture.claims.length === 0 && !dialog.open, 'passive entry makes no opening claim');
    check(bar.getBoundingClientRect().height === 48 && sameLayout(), '48px bar preserves stream and existing menu coordinates');
    const panelTop = document.querySelector('.panel').getBoundingClientRect().top;
    check(Math.abs(bar.getBoundingClientRect().top - (panelTop - 48)) <= 1, 'bar extends above existing menu');
    check(plus[0].compareDocumentPosition(info) & Node.DOCUMENT_POSITION_FOLLOWING && info.compareDocumentPosition(plus[1]) & Node.DOCUMENT_POSITION_FOLLOWING, 'separate plus controls at both outer edges');
    check(info.querySelector('.checkin-bar-totals').textContent.replace(/\s+/g, ' ').trim() === '0 Uz RīguNo Rīgas 0', 'direction counts mirror towards both borders');
    info.click(); await pause();
    check(info.getAttribute('aria-expanded') === 'true' && bar.querySelectorAll('.checkin-bar-count').length === 8, 'information opens all four carriages in both directions');
    check([...bar.querySelectorAll('.checkin-bar-count')].every(node => node.textContent === '0') && action.checkVisibility(), 'ready empty data displays zeroes and separate check-in action');
    check(sameLayout() && bar.getBoundingClientRect().height === 48, 'carriage view preserves geometry');
    fixture.ready = false; fixture.update(); await pause();
    check([...bar.querySelectorAll('.checkin-bar-count')].every(node => node.textContent === '—') && action.disabled, 'disconnected counts are unknown and writes disabled');
    info.click(); await pause();
    check(info.getAttribute('aria-expanded') === 'false' && plus.every(node => node.disabled) && bar.querySelector('.checkin-bar-connection').checkVisibility(), 'offline view can toggle and marks connection state');
    fixture.ready = true; fixture.update(); await pause();
    plus[0].click(); await pause();
    check(dialog.open && document.activeElement === dialog.querySelector('h2'), 'direction plus opens existing form and focuses title');
    check(info.getAttribute('aria-expanded') === 'false' && dialog.querySelector('input[name=checkinDirection]:checked').value === 'towards_riga' && !dialog.querySelector('input[name=checkinCarriage]:checked'), 'plus action does not toggle and preselects only direction');
    const closeRect = dialog.querySelector('.checkin-heading button').getBoundingClientRect();
    check(closeRect.width === 48 && closeRect.height === 48, 'close touch target is 48px square');
    let rect = dialog.getBoundingClientRect();
    pointer('pointerdown', rect.left + 3, rect.top + 3); pointer('pointerup', rect.left + 3, rect.top + 3); await pause();
    check(dialog.open, 'dialog padding does not dismiss');
    pointer('pointerdown', rect.left + 3, rect.top + 3); pointer('pointerup', rect.left - 3, rect.top - 3); await pause();
    check(dialog.open, 'inside-to-outside gesture does not dismiss');
    pointer('pointerdown', rect.left - 3, rect.top - 3); pointer('pointerup', rect.left - 3, rect.top - 3); await pause();
    check(!dialog.open && document.activeElement === plus[0], 'outside down and up dismiss and restore opener focus');
    toggle.click(); await pause();
    check(dialog.textContent.includes('Vēl nav aktīvu'), 'empty summary');
    button('Reģistrēties vilcienā').click(); await pause();
    check(button('Apstiprināt').disabled, 'explicit selection required');
    const carriageField = dialog.querySelector('input[name=checkinCarriage]').closest('fieldset');
    const directionField = dialog.querySelector('input[name=checkinDirection]').closest('fieldset');
    check(carriageField.compareDocumentPosition(directionField) & Node.DOCUMENT_POSITION_FOLLOWING, 'direction follows carriages');
    check(document.activeElement === dialog.querySelector('h2'), 'form focuses the title');
    check(dialog.querySelector('input[name=checkinCarriage]').checkVisibility(), 'carriages visible before direction');
    check([...dialog.querySelectorAll('.checkin-destination')].every(node => !node.checkVisibility()), 'end captions wait for direction');
    select('checkinCarriage', 2); await pause(); select('checkinDirection', 'away_from_riga'); await pause();
    check(dialog.querySelector('input[name=checkinCarriage]:checked').value === '2' && !button('Apstiprināt').disabled, 'first direction keeps carriage');
    check([...dialog.querySelectorAll('.checkin-destination')].map(node => node.textContent).join('|') === 'Prom no Rīgas|Rīga', 'away captions bracket the train');
    for (const direction of ['towards_riga', 'away_from_riga']) {
      select('checkinDirection', direction); await pause();
      check(button('Apstiprināt').disabled, direction + ' requires carriage');
      for (const carriage of [1, 2, 3, 4]) {
        select('checkinCarriage', carriage); await pause();
        check(!button('Apstiprināt').disabled && dialog.querySelector('.checkin-carriage.selected').textContent.includes(`${carriage}.`), direction + ' carriage ' + carriage);
      }
    }
    check(fixture.submissions.length === 0, 'selection does not submit');
    await lang('ru');
    check(toggle.querySelector('span').textContent === 'Отметка в поезде' && document.querySelector('#activateTicket').textContent === 'Зарегистрировать открытый билет сейчас', 'Russian menu labels');
    check(dialog.querySelector('h2').textContent === 'Отметка в поезде' && dialog.lang === 'ru', 'Russian dialog');
    check(dialog.querySelector('input[name=checkinCarriage]:checked').value === '4', 'language preserves selections');
    check(dialog.scrollWidth <= dialog.clientWidth && info.scrollWidth <= info.clientWidth, 'Russian fits narrow screen');
    check(localStorage.getItem('ticket.language') === 'ru', 'language remembered');
    await lang('en');
    check(toggle.querySelector('span').textContent === 'Train check-in' && document.querySelector('#activateTicket').textContent === 'Register open ticket now', 'English menu labels');
    check(button('Confirm check-in') && document.documentElement.lang === 'en', 'English dialog and document language');
    fixture.fail = true; save(); await pause();
    check(dialog.open && dialog.querySelector('[role=alert]').textContent.includes('Could not confirm'), 'unconfirmed save keeps translated error');
    const retryId = fixture.submissions[0][0];
    check(carriageField.disabled && directionField.disabled, 'uncertain save locks its choices');
    close(); await pause(); plus[0].click(); await pause();
    check(dialog.querySelector('input[name=checkinDirection]:checked').value === 'away_from_riga' && dialog.querySelector('input[name=checkinCarriage]:checked').value === '4' && button('Try again'), 'close and opposite entry preserve uncertain selection and retry');
    fixture.fail = false; save(); await pause();
    check(fixture.submissions[1][0] === retryId, 'explicit retry reuses request id');
    check(dialog.open && !dialog.querySelector('.checkin-success').hidden && dialog.querySelector('.checkin-success').textContent.includes('40 minutes'), 'success stays in existing dialog');
    button('View ticket').click(); await pause();
    check(!dialog.open && document.activeElement === plus[0], 'close restores the current opening control');
    fixture.state.checkin = { ...fixture.state.checkin, revision: retryId, direction: 'away_from_riga', carriage: 4, status: 'active', activeUntilMs: fixture.now + 2400000 };
    fixture.state.checkinGroups = ['towards_riga', 'away_from_riga'].flatMap(direction => [1,2,3,4].map(carriage => ({ id:direction+carriage, direction, carriage, status:'active', count:carriage, latestAtMs:fixture.now - 60000 })));
    fixture.state.checkinGroups.push({ id:'expired', direction:'towards_riga',carriage:1,status:'expired',count:80,latestAtMs:fixture.now });
    fixture.state.checkinGroups.push({ id:'out', direction:'towards_riga',carriage:1,status:'checked_out',count:90,latestAtMs:fixture.now });
    fixture.update(); await pause();
    check(!dialog.open && fixture.claims.length === 0, 'arrivals do not interrupt or claim a reminder');
    plus[1].click(); await pause();
    check(dialog.querySelector('input[name=checkinCarriage]:checked').value === '4', 'same-direction entry retains current carriage');
    close(); await pause(); plus[0].click(); await pause();
    check(dialog.querySelector('input[name=checkinDirection]:checked').value === 'towards_riga' && !dialog.querySelector('input[name=checkinCarriage]:checked'), 'opposite-direction entry resets carriage');
    close(); await pause(); info.click(); await pause();
    check(action.textContent === 'Manage' && bar.querySelectorAll('.checkin-bar-own').length === 1 && bar.querySelector('.checkin-bar-own').textContent === '✓4', 'active carriage visibly marked with check and management entry');
    fixture.state.checkinGroups = fixture.state.checkinGroups.map((row, i) => i === 0 ? {...row,count:125} : row); fixture.update(); await pause();
    check(bar.querySelector('.checkin-bar-count').textContent === '99+' && bar.querySelector('.checkin-bar-count').getAttribute('aria-label').includes('125'), 'compact counts cap at 99+ with exact accessible value');
    check(info.getAttribute('aria-label').includes('Carriage 1 · Active check-ins: 125') && info.getAttribute('aria-label').includes('Carriage 4 · Active check-ins: 4 · You are in this carriage'), 'expanded control exposes exact carriage counts and own marker to assistive technology');
    action.click(); await pause();
    check(dialog.querySelectorAll('.checkin-group').length === 2 && dialog.querySelectorAll('.checkin-count').length === 8, 'manage opens existing grouped summary');
    check([...dialog.querySelectorAll('.checkin-count-number')].map(x => x.textContent).join() === '125,2,3,4,1,2,3,4', 'summary retains exact counts and excludes history');
    check(dialog.querySelector('time').title && dialog.querySelector('time').dateTime, 'exact time available');
    const initialTime = dialog.querySelector('time').dateTime;
    fixture.state.checkinGroups = fixture.state.checkinGroups.map((row, i) => i === 0 ? {...row,latestAtMs:fixture.now} : row); fixture.update(); await pause();
    check(dialog.querySelector('time').dateTime !== initialTime && dialog.querySelector('.checkin-count-number').textContent === '125', 'renewal changes latest time without count');
    button('Change check-in').click(); await pause();
    fixture.conflict = true; save(); await pause();
    check(dialog.querySelector('[role=alert]').textContent.includes('another device') && dialog.querySelector('button[type=submit]').disabled, 'cross-device conflict blocks stale submission and explains reopening');
    fixture.conflict = false; close(); await pause(); info.click(); await pause();
    plus[1].click(); await pause(); select('checkinCarriage', 2); await pause(); fixture.hold = 'save'; save(); await pause();
    const pendingSave = fixture.pending, pendingId = fixture.submissions.at(-1)[0], pendingCalls = fixture.submissions.length;
    close(); await pause(); plus[0].click(); await pause();
    check(button('Saving')?.disabled && dialog.querySelector('input[name=checkinDirection]:checked').value === 'away_from_riga' && dialog.querySelector('input[name=checkinCarriage]:checked').value === '2', 'reopening during save retains pending form despite opposite entry');
    save(); await pause();
    check(fixture.submissions.length === pendingCalls, 'in-flight save cannot submit twice');
    close(); await pause(); const hiddenFocus = document.activeElement; pendingSave.resolve(); await pause();
    check(!dialog.open && document.activeElement === hiddenFocus, 'hidden save completion never reopens or moves focus');
    fixture.state.checkin = {...fixture.state.checkin,revision:pendingId,carriage:2}; fixture.update(); await pause();
    plus[0].click(); await pause();
    check(!dialog.querySelector('.checkin-success').hidden && dialog.querySelector('.checkin-success').textContent.includes('details updated'), 'next opening shows hidden detail update without claiming renewal');
    button('Change check-in').click(); await pause();
    check(!dialog.querySelector('form').hidden && dialog.querySelector('input[name=checkinDirection]:checked').value === 'away_from_riga' && dialog.querySelector('input[name=checkinCarriage]:checked').value === '2', 'acknowledged hidden save allows normal change with current selection');
    select('checkinCarriage', 1); await pause(); save(); await pause();
    const uncertainId = fixture.submissions.at(-1)[0]; fixture.pending.reject(Error('offline')); await pause(); close(); await pause(); plus[0].click(); await pause();
    fixture.state.checkin = {...fixture.state.checkin,revision:uncertainId,carriage:1}; fixture.update(); await pause();
    check(!dialog.querySelector('.checkin-success').hidden && !button('Try again'), 'fresh matching revision reconciles uncertain save without replay');
    close(); await pause(); plus[1].click(); await pause(); select('checkinCarriage', 3); await pause(); save(); await pause();
    const superseded = fixture.pending;
    fixture.state.checkin = {...fixture.state.checkin,revision:'newer-device',direction:'towards_riga',carriage:4}; fixture.update(); await pause();
    check(dialog.querySelector('[role=alert]').textContent.includes('another device'), 'fresh newer revision supersedes in-flight save');
    close(); await pause(); plus[0].click(); await pause(); superseded.resolve(); await pause();
    check(dialog.querySelector('.checkin-success').hidden && dialog.querySelector('input[name=checkinCarriage]:checked').value === '4', 'late old receipt cannot replace newer reopened form');
    close(); await pause(); toggle.click(); await pause(); fixture.hold = 'checkout'; button('Check out').click(); await pause();
    const pendingCheckout = fixture.pending, checkoutRevision = fixture.checkouts.at(-1);
    close(); await pause(); plus[1].click(); await pause();
    check(button('Saving')?.disabled && dialog.querySelector('form').hidden, 'reopening during checkout retains pending management view');
    close(); await pause(); const checkoutFocus = document.activeElement; pendingCheckout.resolve(); await pause();
    check(!dialog.open && document.activeElement === checkoutFocus && checkoutRevision === 'newer-device', 'hidden checkout uses original revision and completes without focus change');
    fixture.state.checkin = {...fixture.state.checkin,status:'checked_out'}; fixture.update(); await pause();
    plus[1].click(); await pause();
    check(dialog.querySelector('form').hidden && [...dialog.querySelectorAll('[role=status]')].some(node => node.checkVisibility() && node.textContent === 'You’re checked out.'), 'next opening shows hidden checkout outcome before new selection');
    button('Check in').click(); await pause();
    check(!dialog.querySelector('form').hidden && !dialog.querySelector('input[name=checkinDirection]:checked') && !dialog.querySelector('input[name=checkinCarriage]:checked'), 'acknowledged hidden checkout allows a normal fresh check-in');
    close(); await pause();
    fixture.state.checkin = {...fixture.state.checkin,revision:'checkout-retry',status:'active'}; fixture.update(); toggle.click(); await pause(); button('Check out').click(); await pause();
    fixture.pending.reject(Error('offline')); await pause(); close(); await pause(); plus[1].click(); await pause();
    check(button('Try again') && dialog.querySelector('form').hidden, 'uncertain checkout survives close and new direction entry');
    button('Try again').click(); await pause();
    check(fixture.checkouts.slice(-2).join() === 'checkout-retry,checkout-retry', 'checkout retry retains expected revision');
    const expiredCheckout = fixture.pending;
    fixture.state.checkin = {...fixture.state.checkin,revision:fixture.actions.at(-1).id,status:'expired',activeUntilMs:fixture.now}; fixture.update(); await pause(); expiredCheckout.resolve(); await pause();
    check(dialog.textContent.includes('Your check-in is no longer active.') && !dialog.textContent.includes('You’re checked out.'), 'expiry reconciles checkout without falsely reporting a leave');
    close(); await pause(); plus[0].click(); await pause(); select('checkinCarriage', 1); await pause(); fixture.hold = 'save'; save(); await pause();
    const expiredSave = fixture.pending, expiredId = fixture.submissions.at(-1)[0];
    fixture.state.checkin = {...fixture.state.checkin,revision:expiredId,status:'expired',activeUntilMs:fixture.now}; fixture.update(); await pause(); expiredSave.resolve(); await pause();
    check(dialog.querySelector('.checkin-success').hidden && dialog.textContent.includes('Your check-in is no longer active.'), 'already expired matching save never claims a new forty minutes');
    fixture.state.checkinGroups = [{ id:'boundary',direction:'towards_riga',carriage:2,status:'active',count:1,latestAtMs:fixture.now-2399999 }]; fixture.update(); await pause();
    check(dialog.querySelectorAll('.checkin-count').length === 1, 'visible before forty-minute boundary');
    fixture.now += 1; fixture.update(); await pause();
    check(dialog.querySelectorAll('.checkin-count').length === 0, 'hidden at forty-minute boundary before server update');
    close(); await pause();
    fixture.state.checkin = {...fixture.state.checkin,noticePageId:'old-client-page',noticeUntilMs:fixture.now+7200000}; fixture.update(); await pause();
    check(!dialog.open && fixture.claims.length === 0, 'legacy notice grant never opens this client');
    info.click(); await pause(); action.click(); await pause();
    check(!dialog.querySelector('form').hidden, 'inactive carriage-view check-in opens form');
    fixture.ready = false; fixture.update(); await pause(); select('checkinDirection', 'towards_riga'); select('checkinCarriage', 1); await pause();
    check(button('Confirm check-in').disabled, 'offline submission disabled');
    close(); await pause();
    fixture.ready=true; fixture.hold=''; fixture.state.checkin={id:'self',revision:'partial',direction:'',carriage:0,status:'active',activeUntilMs:fixture.now+1800000};
    fixture.state.checkinGroups=[{id:'unknown',direction:'',carriage:0,status:'active',count:2,latestAtMs:fixture.now},{id:'direction-only',direction:'towards_riga',carriage:0,status:'active',count:3,latestAtMs:fixture.now}];
    fixture.update(); toggle.click(); await pause();
    check(dialog.querySelectorAll('.checkin-group').length===2 && dialog.textContent.includes('Direction unknown') && dialog.textContent.includes('Carriage unknown') && !dialog.textContent.includes('Carriage 0'), 'partial reports have truthful group and own labels');
    button('Change check-in').click(); await pause();
    check(button('Confirm check-in').disabled, 'compatibility creation and details form still requires complete selection');
    button('Back').click(); await pause(); fixture.lag=true;
    const previousGroups=fixture.state.checkinGroups; button('Renew for 40 minutes').click(); await pause();
    const renewal=fixture.actions.at(-1);
    check(renewal.operation==='renew' && renewal.direction==='' && renewal.carriage===0 && dialog.querySelector('.checkin-renew').disabled && fixture.state.checkinGroups===previousGroups, 'renew uses canonical fields and receipt alone does not release write fence or change counts');
    close(); await pause(); toggle.click(); await pause();
    const actionCount=fixture.actions.length; button('Check out').click(); await pause();
    check(fixture.actions.length===actionCount, 'reopening after receipt cannot write against stale own state');
    fixture.state.checkin={...fixture.state.checkin,revision:renewal.id}; fixture.update(); await pause();
    check(!dialog.querySelector('.checkin-renew').disabled && !dialog.querySelector('.checkin-success').textContent.includes('Carriage 0'), 'matching subscribed revision releases write fence with truthful partial success');
    fixture.lag=false; fixture.rejection='checkin_inactive';
    button('Renew for 40 minutes').click(); await pause();
    check(dialog.textContent.includes('Your check-in is no longer active.') && button('Check in') && !button('Try again'), 'server expiry rejection ends pending renewal and permits fresh check-in');
    const rejectedRenewal=fixture.actions.at(-1);
    check(!button('Check in').disabled, 'fresh check-in is enabled after confirmed expiry');
    fixture.rejection=''; button('Check in').click(); await pause(); select('checkinDirection','towards_riga'); select('checkinCarriage',1); await pause(); save(); await pause();
    check(fixture.actions.at(-1).operation==='check_in' && fixture.actions.at(-1).id!==rejectedRenewal.id, 'expiry recovery submits a new check-in with a fresh request identity');
    fixture.state.checkin={...fixture.state.checkin,revision:'partial-again',direction:'',carriage:0,status:'active'}; fixture.update(); await pause();
    button('Change check-in').click(); await pause(); select('checkinDirection','towards_riga'); select('checkinCarriage',1); await pause();
    fixture.rejection='checkin_invalid_selection'; save(); await pause();
    check(!carriageField.disabled && !button('Try again'), 'deterministic selection rejection releases form rather than locking a transport retry');
    fixture.rejection=''; button('Back').click(); await pause();
    fixture.lag=false; button('Check out').click(); await pause();
    check(fixture.actions.at(-1).operation==='check_out' && fixture.state.checkin.status==='checked_out', 'compatibility client can check out unknown details');
    close(); await pause();
    for (const language of ['lv','en','ru']) {
      await lang(language);
      for (let i=0;i<2;i++) {
        info.click(); await pause();
        check(bar.scrollWidth <= bar.clientWidth && info.scrollWidth <= info.clientWidth && bar.getBoundingClientRect().height === 48, language + ' both compact views fit');
      }
    }
    await lang('lv');
    check(document.documentElement.scrollWidth <= innerWidth && toggle.scrollWidth <= toggle.clientWidth, 'no horizontal page overflow');
    check(errors.length === 0, 'no browser errors');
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
    const fixture = window.fixture = { now:Date.now(), ready:true, claims:[], submissions:[], checkouts:[], state:{checkin:{id:'self',revision:''},checkinGroups:[]}, baseline:Object.fromEntries(['screen','identity','trainCheckinMount','activateTicket'].map(id=>{const rect=document.getElementById(id).getBoundingClientRect();return [id,{top:rect.top,height:rect.height}]})) }; document.querySelector('#trainCheckinMount').replaceChildren();
    const island=mountTrainCheckin(document.querySelector('#trainCheckinMount'),()=>({
      claimCheckinNotice:async id=>{fixture.claims.push(id)}, checkinAction:async (id,revision,operation,direction,carriage)=>{
        fixture.actions ||= []; fixture.actions.push({id,revision,operation,direction,carriage});
        const checkout = operation === 'check_out';
        if(checkout) fixture.checkouts.push(revision); else fixture.submissions.push([id,revision,direction,carriage]);
        if(fixture.rejection) throw Error(fixture.rejection); if(fixture.conflict) throw Error('checkin_changed'); if(fixture.fail) throw Error('offline');
        if(fixture.hold===(checkout?'checkout':'save')) await new Promise((resolve,reject)=>{fixture.pending={resolve,reject}});
        if(!fixture.lag && fixture.state.checkin.revision===revision){
          const own=fixture.state.checkin;
          fixture.state.checkin={...own,revision:id,direction:checkout||operation==='renew'?own.direction:direction,carriage:checkout||operation==='renew'?own.carriage:carriage,status:checkout?'checked_out':'active',activeUntilMs:operation==='check_in'||operation==='renew'?fixture.now+2400000:own.activeUntilMs};
          fixture.update();
        }
      }

    })); fixture.update=()=>island.update(fixture.state,fixture.ready,fixture.now);`, resolveDir: new URL('.', import.meta.url).pathname }, bundle: true, write: false, format: 'iife' });
  const server = createServer((req, res) => {
    res.setHeader('Content-Type', 'text/html; charset=utf-8');
    res.end(`<!doctype html><html lang="lv"><meta name="viewport" content="width=device-width,initial-scale=1"><style>${style}${pageStyle}</style><body class="details-visible"><div id="screen" style="height:220px;width:100%;background:#000"></div><aside class="panel" style="min-height:0;margin-top:48px"><div id="identity" class="identity"><span>Ticket</span><div id="viewerLanguageMount"></div></div><div id="trainCheckinMount"><button type="button" class="checkin-toggle"><span>Reģistrēšanās vilcienā</span><small>Atsevišķi no ViVi biļetes reģistrācijas.</small><span class="checkin-chevron" aria-hidden="true">›</span></button></div>${actions}</aside><script>${bundle.outputFiles[0].text}</script>${req.url.includes('probe') ? `<script>(${probe})();</script>` : `<script>(${preview})();</script>`}</body></html>`);
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  return { url: `http://127.0.0.1:${server.address().port}`, close: () => new Promise(resolve => server.close(resolve)) };
}
if (process.argv.includes('--serve')) console.log((await startFixture()).url);
else test('voluntary train check-in browser journey', { timeout: 60000 }, async () => {
  const browser = await findBraveBrowser(), fixture = await startFixture();
  assert.ok(browser, 'Brave required');
  try {
    for (const width of [320, 390, 1440]) {
      const result = await renderBraveDOM(browser, fixture.url + '/?probe', { windowSize: `${width},850`, waitExpression: '!!document.querySelector("#fixtureResult")' });
      const match = result.stdout.match(/<pre id="fixtureResult" hidden="">([^<]+)<\/pre>/);
      assert.ok(match, 'browser report missing');
      const report = JSON.parse(match[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&'));
      assert.deepEqual(report.errors, [], JSON.stringify(report));
      console.log(`${width}px: ${report.checks.length} checks passed`);
    }
  } finally { await fixture.close(); }
});
