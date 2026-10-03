import { html, reactive, watch } from '@arrow-js/core';
import QRCode from 'qrcode';

const mount = document.querySelector('#adminInvitations');
const people = document.querySelector('#adminPeople');
const memberConfirmation = reactive({ index: -1 });
const memberButtons = [];
let memberFields = '';
function cancelMemberConfirmation() {
  memberConfirmation.index = -1; memberFields = '';
}
for (const [index, form] of [...people.querySelectorAll('form')].entries()) {
  const button = form.querySelector('button[type="submit"]');
  if (!button || button.disabled) continue;
  memberButtons[index] = button;
  const label = button.textContent.trim(), accessibleLabel = button.getAttribute('aria-label') || label;
  button.replaceChildren();
  html`${() => memberConfirmation.index === index ? 'Press again to confirm' : label}`(button);
  watch(() => button.setAttribute('aria-label', memberConfirmation.index === index ? `Press again to confirm: ${accessibleLabel}` : accessibleLabel));
  form.addEventListener('submit', event => {
    const fields = new URLSearchParams(new FormData(form)).toString();
    if (memberConfirmation.index === index && memberFields === fields) {
      cancelMemberConfirmation(); return;
    }
    event.preventDefault(); memberFields = fields; memberConfirmation.index = index;
  });
}
people.addEventListener('input', cancelMemberConfirmation);
people.addEventListener('change', cancelMemberConfirmation);
document.addEventListener('click', event => {
  if (!memberButtons[memberConfirmation.index]?.contains(event.target)) cancelMemberConfirmation();
}, true);
document.addEventListener('keydown', event => { if (event.key === 'Escape') cancelMemberConfirmation(); });
document.addEventListener('visibilitychange', () => { if (document.hidden) cancelMemberConfirmation(); });
window.addEventListener('pagehide', cancelMemberConfirmation);
const settingsKey = 'ticket.invitationCreatorSettings';
const validCustom = value => typeof value === 'string' && /^\d+$/.test(value) && Number(value) >= 1 && Number(value) <= 525600;
const savedSettings = (() => {
  try {
    const saved = JSON.parse(localStorage.getItem(settingsKey) || '{}');
    return {
      duration: ['1440', '4320', '7200', 'custom'].includes(saved?.duration) ? saved.duration : '',
      streamMinutes: ['5', '15', '30'].includes(saved?.streamMinutes) ? saved.streamMinutes : '',
      customDuration: validCustom(saved?.customDuration) ? saved.customDuration : ''
    };
  } catch { return { duration: '', streamMinutes: '', customDuration: '' }; }
})();
const state = reactive({ view: new URL(location.href).searchParams.get('view') === 'invitations' ? 'invitations' : 'people',
  rows: [], loading: false, loaded: false, busy: false, sharing: '', inviteId: '', ...savedSettings, error: '', inviteCode: '', inviteUrl: '', qrDataUrl: '', qrError: '', codeCopied: false, copied: false, revoking: '' });
const rememberSettings = () => {
  try { localStorage.setItem(settingsKey, JSON.stringify({ duration: state.duration, streamMinutes: state.streamMinutes, customDuration: state.customDuration })); } catch {}
};
const statuses = { not_started: 'Not started', trial_active: 'Trial active', registration_only: 'Registration only', registered: 'Registered', revoked: 'Revoked' };
const date = value => value ? new Date(value).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' }) : '—';
const time = value => `${Math.floor(value / 60)}:${String(value % 60).padStart(2, '0')}`;
async function api(body, path = '/api/v1/admin/invitations') {
  const response = await fetch(path, { credentials: 'same-origin', cache: 'no-store', ...(body === undefined ? {} : { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }) });
  const data = await response.json();
  if (!response.ok || data.ok === false) throw Error('Unable to update invitations. Please try again.');
  return data;
}
function applySources(sources) {
  const byEmail = new Map(sources.map(source => [source.email.toLowerCase(), source]));
  for (const node of document.querySelectorAll('[data-member-source-email]')) {
    const source = byEmail.get(node.dataset.memberSourceEmail.toLowerCase());
    const description = source?.kind === 'invite' ? `Invited through ${source.label || source.invitationId || 'invitation'}${source.inviter ? ' · ' + source.inviter : ''}${source.registeredAt ? ' · ' + date(source.registeredAt) : ''}`
      : source?.kind === 'manual' ? 'Added manually' : 'Existing member';
    node.replaceChildren(); html`${description}`(node);
  }
}
async function load() {
  if (state.loading) return;
  state.loading = true; state.error = '';
  try { const data = await api(); state.rows = data.invitations || []; applySources(data.sources || []); state.loaded = true; }
  catch (error) { state.error = error.message; }
  finally { state.loading = false; }
}
function clearInvitation() {
  state.inviteId = ''; state.inviteCode = ''; state.inviteUrl = ''; state.qrDataUrl = ''; state.qrError = ''; state.codeCopied = false; state.copied = false;
}
function showInvitation(result, id) {
  state.inviteId = id; state.inviteCode = result.inviteCode; state.inviteUrl = result.inviteUrl;
  QRCode.toDataURL(result.inviteUrl, { width: 256, margin: 4 }).then(image => {
    if (state.inviteUrl === result.inviteUrl) state.qrDataUrl = image;
  }).catch(() => {
    if (state.inviteUrl === result.inviteUrl) state.qrError = 'QR code unavailable. Copy the link instead.';
  });
  queueMicrotask(() => document.querySelector('#createdInvitationLink')?.focus());
}
async function shareInvitation(row) {
  if (state.busy || state.sharing || state.revoking) return;
  state.sharing = row.id; state.error = ''; clearInvitation();
  try { showInvitation(await api({ id: row.id }, '/api/v1/admin/invitations/share'), row.id); }
  catch (error) { state.error = error.message; }
  finally { state.sharing = ''; }
}
function select(view) {
  state.view = view; people.hidden = view !== 'people';
  const url = new URL(location.href); if (view === 'people') url.searchParams.delete('view'); else url.searchParams.set('view', view);
  history.replaceState(null, '', url);
}
html`<nav class="invitation-tabs" aria-label="Member views"><button type="button" aria-pressed="${() => state.view === 'people'}" @click="${() => select('people')}">People</button><button type="button" aria-pressed="${() => state.view === 'invitations'}" @click="${() => select('invitations')}">Invitations</button></nav>
  <div hidden="${() => state.view !== 'invitations'}">
    <form class="invitation-create" @submit="${async event => {
      event.preventDefault(); if (state.busy || state.sharing) return;
      const form = event.currentTarget, fields = new FormData(form);
      state.busy = true; state.error = ''; clearInvitation();
      try {
        const durationMinutes = state.duration === 'custom' ? Number(fields.get('customDuration')) : Number(state.duration);
        const result = await api({ label: String(fields.get('label') || '').trim(), durationMinutes, streamMinutes: Number(fields.get('streamMinutes')) });
        form.elements.namedItem('label').value = '';
        showInvitation(result, result.invitation.id);
        await load();
      } catch (error) { state.error = error.message; }
      finally { state.busy = false; }
    }}">
      <h2>Create invitation</h2><p class="admin-muted">One shared trial and one new member. After the trial ends, the link still lets them register until you revoke it.</p>
      <label><span>Private label <span class="admin-muted">(optional)</span></span><input name="label" type="text" maxlength="120" autocomplete="off" placeholder="For a friend"></label>
      <div class="invitation-fields"><label><span>Trial duration</span><select name="duration" value="${() => state.duration}" required @change="${event => { state.duration = event.target.value; rememberSettings(); }}"><option value="">Choose duration</option><option value="1440">1 day</option><option value="4320">3 days</option><option value="7200">5 days</option><option value="custom">Custom</option></select></label>
        <label hidden="${() => state.duration !== 'custom'}"><span>Custom duration, minutes</span><input name="customDuration" type="number" min="1" max="525600" step="1" value="${() => state.customDuration}" required="${() => state.duration === 'custom'}" disabled="${() => state.duration !== 'custom'}" @input="${event => { state.customDuration = event.target.value; rememberSettings(); }}"></label>
        <label><span>Viewing allowance</span><select name="streamMinutes" value="${() => state.streamMinutes}" required @change="${event => { state.streamMinutes = event.target.value; rememberSettings(); }}"><option value="">Choose allowance</option><option value="5">5 minutes</option><option value="15">15 minutes</option><option value="30">30 minutes</option></select></label></div>
      <p class="admin-muted">5 successful activations · 5 successful control codes</p><button class="primary" type="submit" disabled="${() => state.busy || !!state.sharing}">${() => state.busy ? 'Creating…' : 'Create invitation'}</button>
    </form>
    <section class="invitation-created" hidden="${() => !state.inviteUrl}" aria-label="Invitation sharing"><h3>Your invitation is ready</h3><p>You can reopen this code, link and QR from the invitation list. Previously shared links still work.</p><input id="createdInvitationCode" type="text" inputmode="numeric" readonly value="${() => state.inviteCode}" aria-label="Invitation code"><div class="invitation-link-actions"><button class="primary" type="button" @click="${async () => { try { await navigator.clipboard.writeText(state.inviteCode); state.codeCopied = true; } catch { const input = document.querySelector('#createdInvitationCode'); input.focus(); input.select(); state.error = 'Select and copy the code above.'; } }}">${() => state.codeCopied ? 'Code copied' : 'Copy code'}</button></div><input id="createdInvitationLink" type="url" readonly value="${() => state.inviteUrl}" aria-label="Invitation link"><div class="invitation-link-actions"><button class="primary" type="button" @click="${async () => { try { await navigator.clipboard.writeText(state.inviteUrl); state.copied = true; } catch { const input = document.querySelector('#createdInvitationLink'); input.focus(); input.select(); state.error = 'Select and copy the link above.'; } }}">${() => state.copied ? 'Copied' : 'Copy link'}</button><button type="button" @click="${() => { document.querySelector(`[data-share-invitation="${CSS.escape(state.inviteId)}"]`)?.focus(); clearInvitation(); }}">Close</button></div>${() => state.qrDataUrl ? html`<figure class="invitation-qr"><img id="createdInvitationQR" src="${state.qrDataUrl}" width="256" height="256" alt="QR code for the invitation link"><figcaption>Scan to open on your phone</figcaption></figure>` : ''}<p class="invitation-error" role="status">${() => state.qrError}</p></section>
    <div class="invitation-list-heading"><h2>Invitations</h2><button type="button" disabled="${() => state.loading}" @click="${load}">${() => state.loading ? 'Refreshing…' : 'Refresh'}</button></div>
    <p class="admin-muted" hidden="${() => !state.loaded || state.rows.length > 0}">No invitations yet. Create one above.</p>
    <div class="invitation-list">${() => state.rows.map(row => html`<article class="invitation-row" data-status="${row.status}"><div class="invitation-row-heading"><strong>${row.label || 'Invitation ' + row.id.slice(0, 8)}</strong><span class="admin-pill">${statuses[row.status] || 'Unavailable'}</span></div><p class="admin-muted">Trial deadline: ${date(row.trialExpiresAt)}</p><p>${time(Math.max(0, row.streamSecondsRemaining))} viewing · ${row.activationsRemaining} activations · ${row.controlCodesRemaining} codes remaining</p>${row.registeredEmail ? html`<p>Registered: ${row.registeredEmail}</p>` : ''}<details class="invitation-history"><summary>Creation history</summary><p class="admin-muted">Created ${date(row.createdAt)} by ${row.createdBy}</p></details>
      <div class="invitation-link-actions"><button type="button" class="invitation-share" data-share-invitation="${row.id}" hidden="${row.status === 'revoked' || row.status === 'registered'}" disabled="${() => state.busy || !!state.sharing || !!state.revoking}" @click="${() => shareInvitation(row)}">${() => state.sharing === row.id ? 'Opening…' : 'Show code, link and QR'}</button>
      <button type="button" class="invitation-revoke" aria-label="${'Revoke invitation for ' + (row.label || 'invitation ' + row.id.slice(0, 8)) + '. Trial and registration access will end.'}" hidden="${row.status === 'revoked' || row.status === 'registered'}" disabled="${() => !!state.revoking || !!state.sharing}" @click="${async () => { if (state.revoking || state.sharing) return; state.revoking = row.id; state.error = ''; try { await api({ id: row.id }, '/api/v1/admin/invitations/revoke'); if (state.inviteId === row.id) clearInvitation(); await load(); } catch (error) { state.error = error.message; } finally { state.revoking = ''; } }}">${() => state.revoking === row.id ? 'Revoking…' : 'Revoke invitation'}</button></div></article>`.key(row.id))}</div>
  </div><p class="invitation-error" role="status">${() => state.error}</p>`(mount);
select(state.view);
document.documentElement.dataset.ticketInvitationsUi = 'arrow';
void load();
