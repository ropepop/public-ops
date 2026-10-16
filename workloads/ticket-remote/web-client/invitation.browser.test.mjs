import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { build } from 'esbuild';
import { findBraveBrowser, renderBraveDOM } from './brave-browser-test-helper.mjs';

function setup(mode) {
  window.fixtureMode = mode; window.fixtureErrors = []; window.fixtureCalls = []; window.fixtureChanges = [];
  window.fixtureMemberSubmissions = [];
  document.addEventListener('submit', event => {
    if (!event.target.closest('#adminPeople')) return;
    if (!event.defaultPrevented) window.fixtureMemberSubmissions.push(Object.fromEntries(new FormData(event.target)));
    event.preventDefault();
  });
  window.fixtureStartFailure = mode === 'failure';
  localStorage.setItem('ticket.language', 'en');
  addEventListener('error', event => window.fixtureErrors.push(event.message));
  addEventListener('unhandledrejection', event => window.fixtureErrors.push(String(event.reason)));
  Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 15) Chrome/140 Mobile' });
  Object.defineProperty(navigator, 'languages', { value: ['en'] });
  Object.defineProperty(navigator, 'clipboard', { value: { async writeText(value) { window.fixtureClipboard = value; } } });
  if (mode === 'installed') Object.defineProperty(navigator, 'standalone', { value: true });
  if (mode === 'remembered') localStorage.setItem('ticket.invitation.fixture', '1');
  if (mode === 'admin-invalid') localStorage.setItem('ticket.invitationCreatorSettings', '{broken');
  if (mode === 'admin-invalid-values') localStorage.setItem('ticket.invitationCreatorSettings', JSON.stringify({ duration: '999', streamMinutes: '999', customDuration: '-3' }));
  if (mode === 'admin-blocked') Object.defineProperty(window, 'localStorage', { configurable: true, get() { throw Error('Storage blocked'); } });
  window.fixtureTrial = { id: 'fixture', status: mode === 'expired' ? 'registration_only' : 'not_started', streamSecondsRemaining: 900, activationsRemaining: 5, controlCodesRemaining: 5, authUrl: '/api/v1/auth/start?invite=1&returnTo=%2F', inviteCode: '01234567', inviteUrl: location.origin + '/?invite=01234567' };
  let revoked = false;
  window.fetch = async (url, options = {}) => {
    const body = options.body ? JSON.parse(options.body) : undefined; window.fixtureCalls.push({ url, body });
    let data = { ok: true };
    if (url === '/api/v1/invite/open') {
      if (window.fixtureRateLimit) return { ok: false, status: 429, json: async () => ({ ok: false }) };
      data.url = '#invitation-opened';
    }
    if (url === '/api/v1/invite/start') {
      if (window.fixtureStartFailure) return { ok: false, status: 503, json: async () => ({ ok: false }) };
      if (mode === 'takeover' && !body.takeover) return { ok: false, status: 409, json: async () => ({ needsTakeover: true }) };
      if (mode !== 'trial') data.url = '#trial-started'; window.fixtureTrial.needsTakeover = false;
    }
    if (url === '/api/v1/invite/status') data.trial = { ...window.fixtureTrial };
    if (url === '/api/v1/admin/invitations') data = body ? { ok: true, invitation: { id: 'fixture' }, inviteCode: window.fixtureTrial.inviteCode, inviteUrl: window.fixtureTrial.inviteUrl }
      : { ok: true, invitations: [{ ...window.fixtureTrial, label: 'For Mira', createdBy: 'user@example.invalid', createdAt: '2026-09-22T12:00:00Z', trialExpiresAt: '2026-09-25T12:00:00Z', status: revoked ? 'revoked' : 'not_started' }], sources: [{ email: 'user@example.invalid', kind: 'invite', label: 'For Mira', inviter: 'user@example.invalid', registeredAt: '2026-09-22T12:00:00Z' }] };
    if (url.endsWith('/revoke')) revoked = true;
    if (url.endsWith('/share')) {
      if (window.fixtureShareFailure) return { ok: false, status: 503, json: async () => ({ ok: false }) };
      data = { ok: true, inviteCode: window.fixtureTrial.inviteCode, inviteUrl: window.fixtureTrial.inviteUrl };
    }
    return { ok: true, status: 200, json: async () => data };
  };
}
function probe() {
  const checks = [], errors = window.fixtureErrors, pause = () => new Promise(resolve => setTimeout(resolve, 40));
  const check = (value, name) => { if (!value) throw Error(name); checks.push(name); };
  const change = async (node, value) => { node.value = value; node.dispatchEvent(new Event('change', { bubbles: true })); await pause(); };
  const text = selector => document.querySelector(selector)?.textContent || '';
  const button = label => [...document.querySelectorAll('button')].find(node => node.textContent.trim() === label);
  async function run() {
    await pause(); const mode = window.fixtureMode;
    if (mode.startsWith('admin')) {
      check(document.documentElement.dataset.ticketInvitationsUi === 'arrow', 'administrator island mounted');
      check(text('[data-member-source-email]').includes('Invited through For Mira'), 'member source is attributed');
      if (mode === 'admin') {
        const form = document.querySelector('.member-form'), add = form.querySelector('button');
        const email = form.elements.email, role = form.elements.role;
        window.memberListStayed = true;
        const memberCalls = () => window.fixtureCalls.filter(call => call.url === '/api/v1/admin/members');
        const memberRowOf = address => [...document.querySelectorAll('.admin-member')].find(node => node.querySelector('.admin-member-email')?.textContent === address);
        const memberControl = (address, name) => memberRowOf(address)?.querySelector(`button[data-member-action][aria-label*="${name}"][aria-label*="${address}"]`);
        const confirmOf = (address, action) => memberRowOf(address)?.querySelector(`.admin-member-confirm[data-member-confirm="${action}"]:not([hidden])`);
        add.click(); await pause();
        check(add.textContent === 'Add member' && memberCalls().length === 0, 'invalid email cannot arm or submit');
        await change(email, 'user@example.invalid');
        add.click(); await pause();
        check(add.textContent.includes('again') && memberCalls().length === 0, 'first add press only asks for confirmation');
        await change(role, 'admin');
        check(add.textContent === 'Add member', 'changing the role cancels confirmation');
        add.click(); await pause();
        email.value = 'user@example.invalid'; email.dispatchEvent(new Event('input', { bubbles: true })); await pause();
        check(add.textContent === 'Add member', 'editing the email cancels confirmation');
        form.requestSubmit(); await pause();
        check(memberCalls().length === 0, 'keyboard submission also waits for a second press');
        form.requestSubmit(); await pause();
        check(memberCalls().length === 1 && memberCalls()[0].body.email === 'user@example.invalid' && memberCalls()[0].body.role === 'admin' && memberRowOf('user@example.invalid'), 'second add updates the list without leaving the page');
        check(!!memberControl('user@example.invalid', 'Delete') && !confirmOf('user@example.invalid', 'delete'), 'delete is beside pause before any pause');
        const placed = memberRowOf('user@example.invalid'), rowBox = placed.getBoundingClientRect(), emailBox = placed.querySelector('.admin-member-email').getBoundingClientRect(), actionBox = placed.querySelector('.admin-member-actions').getBoundingClientRect();
        const shown = name => getComputedStyle(placed.querySelector(`[data-member-action="${name}"]`).closest('.admin-member-action')).display !== 'none';
        check(shown('pause') && !shown('resume') && shown('delete') && emailBox.bottom <= actionBox.top + 1 && Math.abs(emailBox.left - rowBox.left) <= 2 && Math.abs(emailBox.right - rowBox.right) <= 2, 'address uses its own line and only the relevant actions show');
        memberControl('user@example.invalid', 'Pause').click(); await pause();
        const pauseConfirm = confirmOf('user@example.invalid', 'pause'), pauseBox = memberControl('user@example.invalid', 'Pause').getBoundingClientRect(), confirmBox = pauseConfirm.getBoundingClientRect();
        check(pauseConfirm?.textContent === 'Confirm' && pauseConfirm.parentElement === memberControl('user@example.invalid', 'Pause').parentElement && memberControl('user@example.invalid', 'Pause').textContent === 'Pause' && confirmBox.top >= pauseBox.bottom - 1 && Math.abs(confirmBox.left - pauseBox.left) <= 8 && Math.abs(confirmBox.right - pauseBox.right) <= 8 && memberCalls().length === 1, 'first pause press puts confirm under that button');
        memberControl('user@example.invalid', 'Pause').click(); await pause();
        check(!confirmOf('user@example.invalid', 'pause') && confirmOf('user@example.invalid', 'pause')?.parentElement === memberControl('user@example.invalid', 'Pause').parentElement, 'choosing another member moves confirm under that button');
        confirmOf('user@example.invalid', 'pause').click(); await pause();
        check(memberCalls().at(-1).body.action === 'remove' && memberCalls().at(-1).body.email === 'user@example.invalid' && memberRowOf('user@example.invalid').textContent.includes('Paused') && memberControl('user@example.invalid', 'Resume') && memberControl('user@example.invalid', 'Delete'), 'confirm pause keeps the person and stays on the page');
        memberControl('user@example.invalid', 'Pause').click(); await pause();
        document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await pause();
        check(!confirmOf('user@example.invalid', 'pause') && memberControl('user@example.invalid', 'Pause').textContent === 'Pause', 'Escape cancels confirmation');
        memberControl('user@example.invalid', 'Pause').click(); await pause();
        button('Invitations').click(); await pause(); button('People').click(); await pause();
        check(!confirmOf('user@example.invalid', 'pause'), 'changing views cancels confirmation');
        const owner = memberControl('user@example.invalid', 'Pause');
        owner.click(); await pause();
        check(owner.disabled && memberControl('user@example.invalid', 'Delete').disabled && memberCalls().length === 2, 'protected member remains disabled');
        check(memberControl('user@example.invalid', 'Resume')?.getAttribute('aria-label') === 'Resume user@example.invalid Ticket access', 'paused member stays listed');
        memberControl('user@example.invalid', 'Resume').click(); await pause();
        check(confirmOf('user@example.invalid', 'resume')?.parentElement === memberControl('user@example.invalid', 'Resume').parentElement && memberCalls().length === 2, 'first resume press puts confirm under resume');
        confirmOf('user@example.invalid', 'resume').click(); await pause();
        const resumed = memberCalls().at(-1).body;
        check(resumed.email === 'user@example.invalid' && resumed.role === 'member' && !resumed.action && memberControl('user@example.invalid', 'Pause') && !memberRowOf('user@example.invalid').textContent.includes('Paused'), 'confirm resume restores access without leaving the page');
        const deleteButton = memberControl('user@example.invalid', 'Delete');
        deleteButton.click(); await pause();
        const deleteConfirm = confirmOf('user@example.invalid', 'delete');
        check(deleteConfirm?.parentElement === deleteButton.parentElement && deleteButton.textContent === 'Delete' && memberCalls().length === 3, 'first delete press puts confirm under delete');
        deleteConfirm.click(); await pause();
        const deleted = memberCalls().at(-1)?.body;
        check(deleted.action === 'delete' && deleted.email === 'user@example.invalid' && !memberRowOf('user@example.invalid') && window.memberListStayed, 'confirm delete removes only that person without reloading');
      }
      button('Invitations').click(); await pause();
      check(document.querySelector('#adminPeople').hidden, 'People view closes when Invitations opens');
      check(!!button('Show code, link and QR'), 'saved invitation can be reopened on a fresh page');
      window.fixtureShareFailure = true;
      button('Show code, link and QR').click(); await pause();
      check(document.querySelector('.invitation-created').hidden && [...document.querySelectorAll('[role="status"]')].some(node => node.textContent.includes('Unable')), 'failed retrieval leaves sharing closed and reports the error');
      window.fixtureShareFailure = false;
      button('Show code, link and QR').click(); await pause();
      check(document.querySelector('#createdInvitationCode').value === '01234567' && document.querySelector('#createdInvitationLink').value === window.fixtureTrial.inviteUrl, 'saved code and link reopen without creating an invitation');
      check(!window.fixtureCalls.some(call => call.url === '/api/v1/admin/invitations' && call.body), 'reopening does not create an invitation');
      button('Close').click(); await pause();
      if (mode !== 'admin' || !sessionStorage.getItem('invitationAdminReloaded')) {
        check(document.querySelector('[name="duration"]').value === '', 'no trial duration is preselected');
        check(document.querySelector('[name="streamMinutes"]').value === '', 'no viewing allowance is preselected');
      }
      if (mode === 'admin' && !sessionStorage.getItem('invitationAdminReloaded')) {
        await change(document.querySelector('[name="duration"]'), 'custom');
        check(!document.querySelector('[name="customDuration"]').disabled, 'custom minutes can be edited');
        const custom = document.querySelector('[name="customDuration"]');
        custom.value = '90'; custom.dispatchEvent(new Event('input', { bubbles: true })); await pause();
        await change(document.querySelector('[name="streamMinutes"]'), '30');
        document.querySelector('[name="label"]').value = 'For Mira';
        check(!!localStorage.getItem('ticket.invitationCreatorSettings'), 'creator preferences saved in this browser');
        sessionStorage.setItem('invitationAdminReloaded', '1');
        window.fixtureSkipResult = true; location.reload(); return;
      }
      if (mode === 'admin') {
        check(document.querySelector('[name="duration"]').value === 'custom', 'last trial duration survives refresh');
        check(document.querySelector('[name="customDuration"]').value === '90' && !document.querySelector('[name="customDuration"]').disabled, 'last custom minutes survive refresh');
        check(document.querySelector('[name="streamMinutes"]').value === '30', 'last viewing allowance survives refresh');
        check(document.querySelector('[name="label"]').value === '', 'private label is not remembered');
      } else {
        check(document.querySelector('[name="label"]').value === '', 'invalid or blocked storage leaves private label blank');
        await change(document.querySelector('[name="duration"]'), 'custom');
        const custom = document.querySelector('[name="customDuration"]');
        custom.value = '90'; custom.dispatchEvent(new Event('input', { bubbles: true })); await pause();
        await change(document.querySelector('[name="streamMinutes"]'), '30');
      }
      document.querySelector('[name="label"]').value = 'For Mira';
      document.querySelector('.invitation-create').requestSubmit(); await pause();
      const created = window.fixtureCalls.find(call => call.body?.label);
      check(created.body.durationMinutes === 90 && created.body.streamMinutes === 30, 'create sends exact selected allowances');
      check(document.querySelector('[name="label"]').value === '', 'successful creation clears private label');
      check(document.querySelector('[name="duration"]').value === 'custom' && document.querySelector('[name="streamMinutes"]').value === '30', 'successful creation keeps chosen allowances');
      check(document.querySelector('#createdInvitationCode').value === '01234567' && document.querySelector('#createdInvitationCode').type === 'text', 'leading-zero code shown as text');
      check(document.querySelector('#createdInvitationLink').value === window.fixtureTrial.inviteUrl, 'complete link shown');
      const qr = document.querySelector('#createdInvitationQR');
      check(qr?.getAttribute('src')?.startsWith('data:image/png;base64,') && !qr.closest('.invitation-created').hidden, 'created invitation shows a local QR image');
      await qr.decode();
      check(qr.naturalWidth >= 256 && qr.naturalHeight === qr.naturalWidth, 'QR image renders at scanning size');
      if (typeof BarcodeDetector === 'function' && (await BarcodeDetector.getSupportedFormats()).includes('qr_code')) {
        const detected = await new BarcodeDetector({ formats: ['qr_code'] }).detect(qr);
        check(detected.length === 1 && detected[0].rawValue === window.fixtureTrial.inviteUrl, 'QR decodes to the exact invitation link');
      }
      const firstQR = qr.src;
      button('Copy code').click(); await pause();
      check(window.fixtureClipboard === '01234567' && button('Code copied'), 'copy preserves all eight digits including leading zero');
      button('Copy link').click(); await pause();
      check(window.fixtureClipboard === window.fixtureTrial.inviteUrl && button('Copied'), 'copy returns complete invitation');
      window.fixtureTrial.inviteCode = '87654321'; window.fixtureTrial.inviteUrl = location.origin + '/?invite=87654321';
      document.querySelector('[name="label"]').value = 'For Kai';
      document.querySelector('.invitation-create').requestSubmit(); await pause();
      check(document.querySelector('#createdInvitationCode').value === '87654321' && button('Copy code') && button('Copy link'), 'new invitation replaces code and copy status');
      check(document.querySelector('#createdInvitationLink').value === window.fixtureTrial.inviteUrl, 'new invitation shows its own link');
      check(document.querySelector('#createdInvitationQR')?.src.startsWith('data:image/png;base64,') && document.querySelector('#createdInvitationQR').src !== firstQR, 'new invitation gets a different QR image');
      button('Close').click(); await pause(); check(document.querySelector('#createdInvitationCode').value === '' && document.querySelector('#createdInvitationLink').value === '', 'closing removes code and link');
      check(!document.querySelector('#createdInvitationQR'), 'closing removes QR image');
      button('Show code, link and QR').click(); await pause();
      check(document.querySelector('#createdInvitationCode').value === '87654321' && document.querySelector('#createdInvitationQR')?.src.startsWith('data:image/png;base64,'), 'saved invitation reopens with code and local QR');
      button('Revoke invitation').click(); await pause(); check(text('.invitation-list').includes('Revoked'), 'revocation refreshes status');
      check(document.querySelector('.invitation-created').hidden && !document.querySelector('#createdInvitationQR'), 'revoking clears the open sharing details');
      check([...document.querySelectorAll('.invitation-share')].every(node => node.hidden), 'revoked invitation cannot be shared');
      button('People').click(); await pause(); check(!document.querySelector('#adminPeople').hidden, 'People view remains available');
    } else if (mode === 'complete') {
      check(text('[role="status"]').includes('You’re in.'), 'registration has a friendly confirmation');
      check(!new URL(location.href).searchParams.has('registered'), 'registration query is removed');
      button('Close').click(); await pause(); check(!document.querySelector('[role="status"]'), 'confirmation can be dismissed');
    } else if (mode === 'trial') {
      check(text('.ticket-trial').includes('15:00'), 'compact trial time visible');
      check(text('.ticket-trial strong').includes('Guest trial'), 'trial card names its purpose');
      check(!document.querySelector('.ticket-trial-remaining').hidden, 'remaining allowance is visibly shown');
      window.fixtureTrial.status = 'registration_only'; window.fixtureTrial.resultDeliveryAllowed = true;
      await window.fixtureTrialUI.refresh(); await pause(); check(!document.querySelector('#trialEndDialog').open, 'accepted result delivery stays uncovered');
      window.fixtureTrial.resultDeliveryAllowed = false;
      await window.fixtureTrialUI.refresh(); await pause(); check(document.querySelector('#trialEndDialog').open, 'ending trial presents registration');
      check(getComputedStyle(document.querySelector('.trial-register')).backgroundColor === 'rgb(184, 217, 255)', 'registration is the clear next step after trial');
      check(window.fixtureChanges.at(-1).status === 'registration_only', 'viewer receives server entitlement');
      window.fixtureTrial.status = 'trial_active'; window.fixtureTrial.needsTakeover = true;
      await window.fixtureTrialUI.refresh(); await pause(); check(text('#trialEndDialog').includes('Continue here'), 'other-device trial offers explicit transfer');
      document.querySelector('#trialContinueHere').click(); await pause();
      check(window.fixtureCalls.some(call => call.body?.takeover === true), 'transfer explicitly requested');
      check(!document.querySelector('#trialEndDialog').open, 'successful transfer dismisses prompt');
    } else if (mode.startsWith('entry')) {
      const form = document.querySelector('.invitation-entry'), input = document.querySelector('#invitationLink');
      check(text('label[for="invitationLink"]') === 'Invitation link or code' && text('#invitationLinkHint').includes('8-digit code') && text('#invitationLinkHint').includes('32-character code'), 'entry explains new and older codes');
      if (mode === 'entry') {
        for (const [language, eight, legacy] of [['lv', '8 ciparu', '32 rakstzīmju'], ['ru', '8-значный', '32 символов'], ['en', '8-digit', '32-character']]) {
          await change(document.querySelector('#viewerLanguage'), language);
          check(text('#invitationLinkHint').includes(eight) && text('#invitationLinkHint').includes(legacy), language + ' entry instructions cover both codes');
        }
        input.value = 'https://other.example/?invite=0123456789abcdefghijklmnopqrstuv'; form.requestSubmit(); await pause();
        check(window.fixtureCalls.length === 0 && text('[role="status"]').includes('8-digit'), 'other-origin links rejected');
        for (const invalid of ['0123456', '012345678', '1234abcd', '１２３４５６７８']) {
          input.value = invalid; form.requestSubmit(); await pause();
          check(window.fixtureCalls.length === 0, 'invalid code rejected: ' + invalid);
        }
      }
      if (mode === 'entry-rate-limited') window.fixtureRateLimit = true;
      const value = mode === 'entry-legacy' ? '0123456789abcdefghijklmnopqrstuv'
        : mode === 'entry-link' ? window.fixtureTrial.inviteUrl
        : mode === 'entry-legacy-link' ? location.origin + '/?invite=0123456789abcdefghijklmnopqrstuv' : '01234567';
      input.value = value; form.requestSubmit(); await pause();
      check(window.fixtureCalls.at(-1).body.link === value, 'entry submits the supplied invitation');
      if (mode === 'entry-rate-limited') check(text('#invitationEntryStatus').includes('try again later'), 'throttled entry gives retry guidance without promising a one-minute wait');
    } else if (mode === 'installed' || mode === 'remembered') {
      check(window.fixtureCalls.filter(call => call.url.endsWith('/start')).length === 1, 'existing app or choice resumes trial once');
      check(location.hash === '#trial-started', 'trial resume navigates to viewer');
      check(!document.querySelector('#installTicketDialog')?.open, 'resume skips installation guidance');
    } else if (mode === 'expired') {
      check(text('h1').includes('complete') && !document.querySelector('#inviteTry'), 'expired invitation is registration-only');
      check(document.querySelector('#inviteRegister').href.includes('invite=1'), 'expiry retains registration context');
      check(window.fixtureCalls.length === 0, 'expired welcome starts no trial');
    } else {
      check(document.documentElement.dataset.ticketWelcomeUi === 'arrow', 'invitation entry mounted');
      check(window.fixtureCalls.filter(call => call.url.endsWith('/start')).length === 1, 'fresh invitation starts once without a click');
      if (mode === 'takeover') {
        check(text('#inviteTry').includes('Continue here') && !location.hash, 'conflict waits for explicit takeover');
        document.querySelector('#inviteTry').click(); await pause();
        check(window.fixtureCalls.at(-1).body.takeover === true, 'takeover is explicit');
      } else if (mode === 'failure') {
        check(text('[role="status"]').includes('Please try again') && !location.hash, 'failed automatic start offers retry');
        window.fixtureStartFailure = false;
        document.querySelector('#inviteTry').click(); await pause();
        check(window.fixtureCalls.filter(call => call.url.endsWith('/start')).length === 2, 'retry sends one additional start');
      }
      check(location.hash === '#trial-started', 'automatic entry or explicit recovery reaches viewer');
      check(!document.querySelector('#installTicketDialog')?.open, 'guide does not interrupt entry');
    }
    check(document.documentElement.scrollWidth <= innerWidth, 'page fits viewport');
  }
  run().catch(error => errors.push(error.message)).finally(() => { if (window.fixtureSkipResult) return; const node = document.createElement('pre'); node.id = 'fixtureResult'; node.hidden = true; node.textContent = JSON.stringify({ checks, errors }); document.body.append(node); });
}

async function startFixture() {
  const browser = await findBraveBrowser(); assert.ok(browser, 'Brave required');
  const template = await readFile(new URL('../internal/web/welcome/index.html.tmpl', import.meta.url), 'utf8');
  const adminTemplate = await readFile(new URL('../internal/web/static/admin.html.tmpl', import.meta.url), 'utf8');
  const addMember = adminTemplate.match(/<form class="member-form"[\s\S]+?<\/form>/)[0].replaceAll('{{if .IsOwner}}', '').replaceAll('{{end}}', '');
  const removeMember = adminTemplate.match(/<form class="admin-member"[\s\S]+?<\/form>/)[0];
  const memberRow = (email, role, { paused = false, disabled = false } = {}) => {
    let form = removeMember.replaceAll('{{.Email}}', email).replaceAll('{{.Role}}', role).replaceAll('{{.UpdatedAt}}', '')
      .replaceAll('{{if not .CanRemove}}disabled{{end}}', !paused && disabled ? 'disabled' : '')
      .replaceAll('{{if not .CanResume}}disabled{{end}}', paused && disabled ? 'disabled' : '')
      .replaceAll('{{if not .CanDelete}}disabled{{end}}', disabled ? 'disabled' : '')
      .replace(/\{\{if not \.Active\}\}([\s\S]*?)\{\{end\}\}/, paused ? '$1' : '');
    const branch = form.match(/\{\{if \.Active\}\}([\s\S]*?)\{\{else\}\}([\s\S]*?)\{\{end\}\}/);
    return form.replace(branch[0], paused ? branch[2] : branch[1]);
  };
  const people = addMember + `<div class="admin-list">${[memberRow('user@example.invalid', 'member'), memberRow('user@example.invalid', 'member'), memberRow('user@example.invalid', 'owner', { disabled: true }), memberRow('user@example.invalid', 'member', { paused: true })].join('')}</div>`;
  const bundles = await Promise.all(['welcome-source.js', 'admin-invitations-source.js'].map(entry => build({ entryPoints: [new URL('./' + entry, import.meta.url).pathname], bundle: true, write: false, format: 'iife' })));
  const trialBundle = await build({ stdin: { contents: `import {mountTrial,showRegistrationComplete} from './invitation-ui.mjs'; if(window.fixtureMode==='complete')showRegistrationComplete(document.querySelector('#trial'));else{window.fixtureTrial.status='trial_active';window.fixtureTrialUI=mountTrial(document.querySelector('#trial'),window.fixtureTrial,next=>window.fixtureChanges.push(next));}`, resolveDir: new URL('.', import.meta.url).pathname }, bundle: true, write: false, format: 'iife' });
  const server = createServer(async (req, res) => {
    const url = new URL(req.url, 'http://localhost');
    if (url.pathname.endsWith('.js')) { res.setHeader('Content-Type', 'text/javascript'); res.end(url.pathname.includes('admin') ? bundles[1].outputFiles[0].text : url.pathname.includes('trial') ? trialBundle.outputFiles[0].text : bundles[0].outputFiles[0].text); return; }
    if (url.pathname.endsWith('.css')) { res.setHeader('Content-Type', 'text/css'); res.end(await readFile(new URL('../internal/web' + url.pathname, import.meta.url))); return; }
    const publicImages = new Set(['icon-192.png', 'icon-512.png', 'icon-maskable.png', 'apple-touch-icon.png', 'install-apple.png', 'install-safari-steps.jpg', 'install-safari-add.jpg', 'install-firefox.png', 'install-chrome-choice.png', 'install-chrome-confirm.png']);
    const publicFile = url.pathname.slice('/pwa/'.length);
    if (url.pathname.startsWith('/pwa/') && publicImages.has(publicFile)) {
      res.setHeader('Content-Type', publicFile.endsWith('.png') ? 'image/png' : 'image/jpeg');
      res.end(await readFile(new URL('../internal/web/' + (publicFile.startsWith('install-') ? 'static/' : 'pwa/') + publicFile, import.meta.url))); return;
    }
    if (url.pathname === '/manifest.webmanifest') { res.setHeader('Content-Type', 'application/manifest+json'); res.end(await readFile(new URL('../internal/web/pwa/manifest.webmanifest', import.meta.url))); return; }
    if (url.pathname === '/favicon.ico') { res.writeHead(204); res.end(); return; }
    const mode = url.searchParams.get('mode') || 'welcome';
    const before = `<script>(${setup})(${JSON.stringify(mode)});</script>`, after = url.searchParams.has('preview') ? '' : `<script>addEventListener('DOMContentLoaded',()=>(${probe})());</script>`;
    let page;
    if (mode.startsWith('admin')) page = `<html><head><meta name="viewport" content="width=device-width,initial-scale=1"><link rel="stylesheet" href="/static/app.css"><link rel="stylesheet" href="/static/admin-statistics.css"><link rel="stylesheet" href="/static/admin-invitations.css"></head><body class="admin-page"><main class="admin-shell"><section class="admin-section"><div id="adminInvitations"></div><div id="adminPeople">${people}</div></section></main>${before}<script defer src="/admin.js"></script>${after}</body></html>`;
    else if (mode === 'trial' || mode === 'complete') page = `<html><head><meta name="viewport" content="width=device-width,initial-scale=1"><link rel="stylesheet" href="/pwa/install-guide.css"></head><body><div id="trial"></div>${before}<script defer src="/trial.js"></script>${after}</body></html>`;
    else {
      const trial = { id: 'fixture', status: mode === 'expired' ? 'registration_only' : 'not_started', streamSecondsRemaining: 900, activationsRemaining: 5, controlCodesRemaining: 5, authUrl: '/api/v1/auth/start?invite=1&returnTo=%2F', inviteUrl: `http://127.0.0.1:${server.address().port}/?invite=01234567` };
      page = template.replaceAll('{{.InvitationJSON}}', mode.startsWith('entry') ? 'null' : JSON.stringify(trial)).replaceAll('{{.InvitationEntry}}', String(mode.startsWith('entry'))).replaceAll('{{.AuthURL}}', '/api/v1/auth/start').replaceAll('{{.ManifestURL}}', '/manifest.webmanifest').replace(/\{\{[^}]+\}\}/g, '').replace('</head>', before + '</head>').replace('</body>', after + '</body>');
    }
    res.setHeader('Content-Type', 'text/html; charset=utf-8'); res.end(page);
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  return { server, browser, url: `http://127.0.0.1:${server.address().port}` };
}

if (process.argv.includes('--serve')) {
  const fixture = await startFixture(); console.log(fixture.url + '/?mode=welcome&preview');
} else test('invitation onboarding, transfer, registration boundary and administrator journey', { timeout: 120000 }, async () => {
  const {server, browser} = await startFixture();
  try {
    for (const mode of ['welcome', 'failure', 'takeover', 'expired', 'installed', 'remembered', 'entry', 'entry-link', 'entry-legacy', 'entry-legacy-link', 'entry-rate-limited', 'trial', 'complete', 'admin', 'admin-invalid', 'admin-invalid-values', 'admin-blocked']) {
      const result = await renderBraveDOM(browser, `http://127.0.0.1:${server.address().port}/?mode=${mode}${mode === 'complete' ? '&registered=1' : ''}`, { windowSize: '390,850', waitExpression: '!!document.querySelector("#fixtureResult")' });
      const match = result.stdout.match(/<pre id="fixtureResult" hidden="">([^<]+)<\/pre>/); assert.ok(match, mode + ': missing report');
      const report = JSON.parse(match[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&'));
      assert.deepEqual(report.errors, [], mode + ': ' + report.checks.join(', ')); console.log(mode + ': ' + report.checks.length + ' checks passed');
    }
  } finally { await new Promise(resolve => server.close(resolve)); }
});
