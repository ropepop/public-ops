import { html, reactive } from '@arrow-js/core';
import { locale, t } from './viewer-language.mjs';

const directions = [['towards_riga', 'Uz Rīgu'], ['away_from_riga', 'No Rīgas']];
const label = direction => t(directions.find(([value]) => value === direction)?.[1] || 'Virziens nav zināms');
const age = (at, now) => new Intl.RelativeTimeFormat(locale.language, { numeric: 'auto' })
  .format(-Math.max(0, Math.floor((now - Number(at)) / 60000)), 'minute');
const carriageLabel = carriage => carriage ? t('{n}. vagons', { n: carriage }) : t('Vagons nav zināms');
const exactTime = at => new Intl.DateTimeFormat(locale.language, { hour: '2-digit', minute: '2-digit' }).format(Number(at));

export function mountTrainCheckin(mount, getClient) {
  // Synthetic legacy page fixtures may omit the new island.
  if (!mount) return { update() {} };
  const view = reactive({ ready: false, busy: false, error: '', mode: 'summary', direction: '', carriage: 0,
    own: null, groups: [], now: Date.now(), revision: '', inactiveRevision: null, acknowledged: '', expanded: false, uncertain: false, conflict: false, operation: '' });
  let dialog, opener, lastGroups, lastOwn, operation = null, unreadCompletion = false;
  const active = () => view.own?.status === 'active' && view.own.revision !== view.inactiveRevision && Number(view.own.activeUntilMs) > view.now;
  // Server expiry owns individual membership; hide wholly stale groups even while reconnecting.
  const groups = () => view.groups.filter(row => row.status === 'active' && row.count > 0 && Number(row.latestAtMs) + 40 * 60000 > view.now);
  const activeCount = () => groups().reduce((n, row) => n + row.count, 0);
  const count = (direction, carriage) => groups().filter(row => row.direction === direction && (!carriage || row.carriage === carriage)).reduce((n, row) => n + row.count, 0);
  const compactCount = n => view.ready ? n > 99 ? '99+' : n : '—';
  const ownCarriage = (direction, carriage) => active() && view.own.direction === direction && view.own.carriage === carriage;
  const unknownSummary = () => groups().filter(row => !row.direction || !row.carriage).map(row => `${label(row.direction)} · ${carriageLabel(row.carriage)} · ${t('Aktīvas reģistrēšanās: {n}', { n: row.count })}`).join(' · ');
  const countLabel = (direction, carriage) => `${label(direction)}${carriage ? ` · ${t('{n}. vagons', { n: carriage })}` : ''} · ${view.ready ? t('Aktīvas reģistrēšanās: {n}', { n: count(direction, carriage) }) : t('Savienojums atjaunojas. Dati var būt novecojuši.')}${ownCarriage(direction, carriage) ? ` · ${t('Tu esi šajā vagonā')}` : ''}`;
  const ownSummary = () => active() ? `${label(view.own.direction)} · ${carriageLabel(view.own.carriage)} · ${t('Atlikušas {n} min.', { n: Math.max(0, Math.ceil((Number(view.own.activeUntilMs) - view.now) / 60000)) })}` : '';
  const edit = event => open('form', event);
  const close = () => dialog.close();
  const focusTitle = () => queueMicrotask(() => { if (dialog.open) dialog.querySelector('h2').focus({ preventScroll: true }); });
  function open(mode, event, direction) {
    if (!dialog.open) opener = event?.currentTarget || document.activeElement;
    if (!operation && !unreadCompletion) {
      view.mode = mode;
      view.error = '';
      view.acknowledged = '';
      view.conflict = false;
      if (mode === 'form') {
        view.direction = direction || (active() ? view.own.direction : '');
        view.carriage = active() && view.direction === view.own.direction ? view.own.carriage : 0;
        view.revision = view.own?.revision || '';
      }
    }
    unreadCompletion = false;
    if (!dialog.open) dialog.showModal();
    focusTitle();
  }
  function complete(attempt, message, mode) {
    if (operation !== attempt) return;
    operation = null;
    view.busy = view.uncertain = false;
    view.operation = '';
    view.error = '';
    view.acknowledged = message;
    view.mode = mode;
    unreadCompletion = !dialog.open;
    focusTitle();
  }
  function changed(attempt) {
    if (operation !== attempt) return;
    operation = null;
    view.busy = view.uncertain = false;
    view.operation = '';
    view.conflict = true;
    view.error = 'Reģistrēšanās mainīta citā ierīcē. Atver izvēli vēlreiz.';
  }
  function reconcile() {
    if (!view.ready || !operation) return;
    const attempt = operation, revision = view.own?.revision || '';
    if (revision === attempt.id) {
      complete(attempt, attempt.kind === 'checkout' ? view.own?.status === 'checked_out' ? 'Izrakstīšanās saglabāta.' : 'Reģistrēšanās vairs nav aktīva.' : active() ? attempt.action === 'update' ? 'Reģistrēšanās precizēta.' : 'Reģistrēšanās saglabāta uz 40 minūtēm.' : 'Reģistrēšanās vairs nav aktīva.', attempt.kind !== 'checkout' && active() ? 'success' : 'summary');
    } else if (revision !== attempt.revision) changed(attempt);

  }
  async function send(attempt) {
    view.busy = true;
    view.error = '';
    try {
      await getClient().checkinAction(attempt.id, attempt.revision, attempt.action, attempt.direction || '', attempt.carriage || 0);
      attempt.received = true;
      reconcile();
    } catch (error) {
      if (operation !== attempt) return;
      if (String(error).includes('checkin_changed')) changed(attempt);
      else if (String(error).includes('checkin_inactive')) {
        view.inactiveRevision = attempt.revision;
        complete(attempt, 'Reģistrēšanās vairs nav aktīva.', 'summary');
      } else if (/checkin_invalid_(selection|request|operation)|checkin_already_active|checkin_refresh_required/.test(String(error))) {
        operation = null;
        view.busy = view.uncertain = false;
        view.operation = '';
        view.error = 'Reģistrēšanās izvēle nav derīga. Atver izvēli vēlreiz.';
      }
      else {
        view.uncertain = true;
        view.error = attempt.kind !== 'checkout' ? 'Neizdevās apstiprināt saglabāšanu. Pārbaudi savienojumu un mēģini vēlreiz.' : 'Neizdevās apstiprināt izrakstīšanos. Pārbaudi savienojumu un mēģini vēlreiz.';
      }
    } finally { if (operation === attempt) view.busy = Boolean(attempt.received); }
  }
  async function submit(event) {
    event.preventDefault();
    if (!view.ready || view.busy || view.conflict || !view.direction || !view.carriage) return;
    if (!operation) operation = { kind: 'save', action: active() ? 'update' : 'check_in', id: `checkin-${crypto.randomUUID()}`, revision: view.revision, direction: view.direction, carriage: view.carriage };
    view.operation = 'save';
    await send(operation);
  }
  async function checkOut() {
    if (!view.ready || view.busy || (operation ? operation.kind !== 'checkout' : !active())) return;
    if (!operation) operation = { kind: 'checkout', action: 'check_out', id: `checkin-${crypto.randomUUID()}`, revision: view.own.revision };
    view.operation = 'checkout';
    await send(operation);
  }
  async function renew() {
    if (!view.ready || view.busy || (operation ? operation.kind !== 'renew' : !active())) return;
    if (!operation) operation = { kind: 'renew', action: 'renew', id: `checkin-${crypto.randomUUID()}`, revision: view.own.revision };
    view.direction = view.own.direction;
    view.carriage = view.own.carriage;
    view.operation = 'renew';
    await send(operation);
  }
  html`<div class="checkin-bar" data-ready="${() => String(view.ready)}" lang="${() => locale.language}">
    <button type="button" class="checkin-plus" hidden="${() => view.expanded}" aria-label="${() => `${t('Reģistrēties vilcienā')} · ${label('towards_riga')}`}" disabled="${() => !view.ready}" @click="${event => open('form', event, 'towards_riga')}">+</button>
    <button type="button" class="checkin-bar-info" aria-expanded="${() => String(view.expanded)}" aria-label="${() => `${t(view.expanded ? 'Rādīt virzienu kopsummas' : 'Rādīt visus vagonus')} · ${directions.flatMap(([direction]) => view.expanded ? [1, 2, 3, 4].map(carriage => countLabel(direction, carriage)) : [countLabel(direction)]).join(' · ')} · ${unknownSummary()}`}" @click="${() => { view.expanded = !view.expanded; }}">
      <span class="checkin-bar-totals" hidden="${() => view.expanded}"><span><strong>${() => compactCount(count('towards_riga'))}</strong> ${() => label('towards_riga')}</span><span>${() => label('away_from_riga')} <strong>${() => compactCount(count('away_from_riga'))}</strong></span></span>
      <span class="checkin-bar-connection" hidden="${() => view.ready || view.expanded}">${() => t('Savienojas')}</span>
      <span class="checkin-bar-grid" hidden="${() => !view.expanded}"><span class="checkin-bar-grid-heading">${() => view.ready ? '' : t('Savienojas')}</span>${[1, 2, 3, 4].map(carriage => html`<span class="checkin-bar-grid-heading">${carriage}</span>`)}
        ${directions.map(([direction]) => html`<span class="checkin-bar-direction">${() => label(direction)}</span>${[1, 2, 3, 4].map(carriage => html`<span class="${() => `checkin-bar-count${ownCarriage(direction, carriage) ? ' checkin-bar-own' : ''}`}" aria-label="${() => countLabel(direction, carriage)}"><span aria-hidden="true">${() => ownCarriage(direction, carriage) ? '✓' : ''}</span>${() => compactCount(count(direction, carriage))}</span>`)}`)}</span>
    </button>
    <button type="button" class="checkin-plus" hidden="${() => view.expanded}" aria-label="${() => `${t('Reģistrēties vilcienā')} · ${label('away_from_riga')}`}" disabled="${() => !view.ready}" @click="${event => open('form', event, 'away_from_riga')}">+</button>
    <button type="button" class="checkin-bar-action" hidden="${() => !view.expanded}" disabled="${() => !view.ready}" @click="${event => open(active() ? 'summary' : 'form', event)}">${() => t(active() ? 'Pārvaldīt' : 'Reģistrēties')}</button>
  </div>
  <button type="button" class="checkin-toggle" @click="${event => open('summary', event)}"><span>${() => t('Reģistrēšanās vilcienā')}</span>
    <small>${() => ownSummary() || t('Atsevišķi no ViVi biļetes reģistrācijas.')}</small><span class="checkin-chevron" aria-hidden="true">›</span></button>
  <dialog class="checkin-dialog" aria-labelledby="checkinTitle" lang="${() => locale.language}">
    <div class="checkin-heading"><div><h2 id="checkinTitle" tabindex="-1">${() => t('Reģistrēšanās vilcienā')}</h2></div>
      <button type="button" aria-label="${() => t('Aizvērt')}" @click="${close}">×</button></div>
    <p class="checkin-muted checkin-disclaimer">${() => t('Brīvprātīgas reģistrēšanās. Tas nav pasažieru skaits un nereģistrē ViVi biļeti.')}</p>
    <p class="checkin-muted" role="status" hidden="${() => view.ready}">${() => t('Savienojums atjaunojas. Dati var būt novecojuši.')}</p>
    <section hidden="${() => view.mode === 'form'}">
      <div class="checkin-success" role="status" hidden="${() => view.mode !== 'success'}"><span class="checkin-tick" aria-hidden="true">✓</span><div><strong>${() => t(view.acknowledged)}</strong><p>${() => `${label(view.direction)} · ${carriageLabel(view.carriage)}`}</p></div></div>
      <p class="checkin-muted" hidden="${() => activeCount() > 0}">${() => t('Vēl nav aktīvu reģistrēšanos.')}</p>
      <div class="checkin-groups">${() => [...directions, ['', 'Virziens nav zināms']].filter(([direction]) => groups().some(row => row.direction === direction)).map(([direction]) => html`
        <article class="checkin-group"><h3><span aria-hidden="true">↑</span> ${() => label(direction)}</h3><div class="checkin-counts">
          ${() => groups().filter(row => row.direction === direction).sort((a, b) => a.carriage - b.carriage).map(row => html`
            <div class="checkin-count"><div><strong>${() => carriageLabel(row.carriage)}</strong><small>${() => t('Pēdējā reģistrēšanās')}: <time datetime="${() => new Date(Number(row.latestAtMs)).toISOString()}" title="${() => exactTime(row.latestAtMs)}">${() => age(row.latestAtMs, view.now)}</time></small></div><span class="checkin-count-number" aria-label="${() => t('Aktīvas reģistrēšanās: {n}', { n: row.count })}">${row.count}</span></div>`)}</div></article>`)}</div>
      <p class="checkin-muted" hidden="${() => !unknownSummary()}">${unknownSummary}</p>
      <p class="checkin-own" hidden="${() => !active()}">${ownSummary}</p>
      <p role="status" hidden="${() => view.mode === 'success' || !view.acknowledged}">${() => t(view.acknowledged)}</p>
      <div class="checkin-actions"><button type="button" class="primary" disabled="${() => !view.ready || view.busy || view.uncertain}" @click="${edit}">${() => t(active() ? 'Mainīt reģistrēšanos' : 'Reģistrēties vilcienā')}</button>
        <button type="button" @click="${close}">${() => t('Skatīt biļeti')}</button></div>
      <button class="checkin-renew" type="button" hidden="${() => !active() && view.operation !== 'renew'}" disabled="${() => !view.ready || view.busy || (view.uncertain && view.operation !== 'renew')}" @click="${renew}">${() => t(view.busy && view.operation === 'renew' ? 'Saglabā…' : view.uncertain && view.operation === 'renew' ? 'Mēģināt vēlreiz' : 'Atjaunot uz 40 minūtēm')}</button>
      <button class="checkin-checkout" type="button" hidden="${() => !active() && view.operation !== 'checkout'}" disabled="${() => !view.ready || view.busy}" @click="${checkOut}">${() => t(view.busy && view.operation === 'checkout' ? 'Saglabā…' : view.uncertain && view.operation === 'checkout' ? 'Mēģināt vēlreiz' : 'Izrakstīties')}</button>
    </section>
    <form hidden="${() => view.mode !== 'form'}" @submit="${submit}">
      <fieldset disabled="${() => view.busy || view.uncertain || view.conflict}"><legend>${() => t('Izvēlies vagonu no braukšanas priekšgala')}</legend>
        <div class="checkin-train"><strong class="checkin-destination" hidden="${() => !view.direction}">${() => t(view.direction === 'towards_riga' ? 'Rīga' : 'Prom no Rīgas')}</strong>
          <div class="checkin-carriages"><span class="checkin-arrow" aria-hidden="true">↑</span>
            ${[1, 2, 3, 4].map(position => html`<label class="${() => `checkin-carriage${view.carriage === position ? ' selected' : ''}`}"><input type="radio" name="checkinCarriage" value="${position}" checked="${() => view.carriage === position}" @change="${() => { view.carriage = position; }}" required><span>${() => t('{n}. vagons', { n: position })}</span><small>${() => t(position === 1 ? 'Priekšgals' : position === 4 ? 'Aizmugure' : '{n}. no priekšgala', { n: position })}</small></label>`)}</div>
          <span class="checkin-destination" hidden="${() => !view.direction}">${() => t(view.direction === 'towards_riga' ? 'Sākuma punkts' : 'Rīga')}</span></div>
      </fieldset>
      <fieldset disabled="${() => view.busy || view.uncertain || view.conflict}"><legend>${() => t('Braukšanas virziens')}</legend>
        <div class="checkin-directions">${directions.map(([value, text]) => html`<label><input type="radio" name="checkinDirection" value="${value}" checked="${() => view.direction === value}" @change="${() => { if (view.direction && view.direction !== value) view.carriage = 0; view.direction = value; }}" required>${() => t(text)}</label>`)}</div>
      </fieldset>
      <button type="submit" class="primary" disabled="${() => !view.ready || view.busy || view.conflict || !view.direction || !view.carriage}">${() => t(view.busy ? 'Saglabā…' : view.uncertain ? 'Mēģināt vēlreiz' : 'Apstiprināt reģistrēšanos')}</button>
      <button type="button" class="checkin-back" disabled="${() => view.busy || view.uncertain}" @click="${() => open('summary')}">${() => t('Atpakaļ')}</button>
    </form>
    <p role="alert" hidden="${() => !view.error}">${() => t(view.error)}</p>
  </dialog>`(mount);
  dialog = mount.querySelector('dialog');
  let outsidePointer = null;
  const outside = event => {
    const bounds = dialog.getBoundingClientRect();
    return event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom;
  };
  dialog.addEventListener('pointerdown', event => { outsidePointer = event.button === 0 && outside(event) ? event.pointerId : null; });
  dialog.addEventListener('pointerup', event => {
    if (outsidePointer === event.pointerId && outside(event)) close();
    outsidePointer = null;
  });
  dialog.addEventListener('pointercancel', () => { outsidePointer = null; });
  dialog.addEventListener('close', () => { if (opener?.isConnected) opener.focus({ preventScroll: true }); });
  document.documentElement.dataset.ticketCheckinUi = 'arrow';
  return {
    update(state, ready, clock) {
      view.ready = Boolean(ready && state?.checkin);
      if (Number.isFinite(clock)) view.now = clock;
      if (state?.checkin !== lastOwn) { lastOwn = state?.checkin; view.own = lastOwn || null; }
      if (state?.checkinGroups !== lastGroups) { lastGroups = state?.checkinGroups; view.groups = lastGroups || []; }
      reconcile();
    }
  };
}
