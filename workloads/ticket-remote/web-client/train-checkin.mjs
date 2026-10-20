import { html, reactive } from '@arrow-js/core';
import { locale, t } from './viewer-language.mjs';

const directions = [['towards_riga', 'Uz Rīgu'], ['away_from_riga', 'No Rīgas']];
const label = direction => t(directions.find(([value]) => value === direction)?.[1] || 'Virziens nav zināms');
const carriageLabel = carriage => carriage ? t('{n}. vagons', { n: carriage }) : t('Vagons nav zināms');

export function mountTrainCheckin(mount, getClient) {
  // Synthetic legacy page fixtures may omit the new island.
  if (!mount) return { update() {} };
  const view = reactive({ ready: false, busy: false, error: '', direction: '', carriage: 0, own: null, groups: [],
    now: Date.now(), inactiveRevision: null, acknowledged: '', expanded: false, open: false, uncertain: false, conflict: false });
  let panel, bar, opener, lastGroups, lastOwn, operation = null, toastTimer;
  const active = () => view.own?.status === 'active' && view.own.revision !== view.inactiveRevision && Number(view.own.activeUntilMs) > view.now;
  // Server expiry owns individual membership; hide wholly stale groups even while reconnecting.
  const groups = () => view.groups.filter(row => row.status === 'active' && row.count > 0 && Number(row.latestAtMs) + 40 * 60000 > view.now);
  const count = (direction, carriage) => groups().filter(row => row.direction === direction && (carriage === undefined || row.carriage === carriage)).reduce((n, row) => n + row.count, 0);
  const compactCount = n => view.ready ? n > 99 ? '99+' : n : '—';
  const ownCarriage = (direction, carriage) => active() && view.own.direction === direction && view.own.carriage === carriage;
  const countLabel = (direction, carriage) => `${label(direction)}${carriage === undefined ? '' : ` · ${carriageLabel(carriage)}`} · ${view.ready ? t('Aktīvas reģistrēšanās: {n}', { n: count(direction, carriage) }) : t('Savienojums atjaunojas. Dati var būt novecojuši.')}${ownCarriage(direction, carriage) ? ` · ${t('Tu esi šajā vagonā')}` : ''}`;
  const ownSummary = () => active() ? `${label(view.own.direction)} · ${carriageLabel(view.own.carriage)} · ${t('Atlikušas {n} min.', { n: Math.max(0, Math.ceil((Number(view.own.activeUntilMs) - view.now) / 60000)) })}` : '';
  const locked = () => !view.ready || view.busy || view.uncertain || view.conflict;
  const syncDetails = () => { view.direction = active() ? view.own.direction : ''; view.carriage = active() ? view.own.carriage : 0; };
  function placePanel(reveal = false) {
    if (!view.open) return;
    const viewport = window.visualViewport, top = viewport?.offsetTop || 0, height = viewport?.height || innerHeight;
    const desired = Math.min(250, Math.max(0, height - 64));
    let bounds = bar.getBoundingClientRect();
    if (reveal && (bounds.top < top + desired + 8 || bounds.bottom > top + height - 8)) {
      // Scroll only on explicit opening; absolute overlays never move the menu.
      window.scrollBy({ top: bounds.top - top - desired - 8, behavior: 'instant' });
      bounds = bar.getBoundingClientRect();
    }
    panel.style.maxHeight = `${Math.max(0, Math.min(250, bounds.top - top - 8))}px`;
  }
  function open(event) {
    if (!view.open) opener = event?.currentTarget || document.activeElement;
    if (!operation) { view.error = ''; view.conflict = false; syncDetails(); }
    const wasOpen = view.open;
    view.open = true;
    queueMicrotask(() => {
      if (!view.open) return;
      placePanel(!wasOpen);
      if (!wasOpen) panel.querySelector('h2').focus({ preventScroll: true });
    });
  }
  function close(restoreFocus = true) {
    if (!view.open) return;
    view.open = false;
    if (restoreFocus) (opener?.isConnected && opener.checkVisibility() ? opener : bar.querySelector('.checkin-disclosure')).focus({ preventScroll: true });
  }
  function complete(attempt, message) {
    if (operation !== attempt) return;
    operation = null;
    view.busy = view.uncertain = false;
    view.error = '';
    view.acknowledged = message;
    syncDetails();
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { view.acknowledged = ''; }, 4500);
  }
  function changed(attempt) {
    if (operation !== attempt) return;
    operation = null;
    view.busy = view.uncertain = false;
    view.conflict = true;
    view.error = 'Reģistrēšanās mainīta citā ierīcē. Atver izvēli vēlreiz.';
    syncDetails();
  }
  function reconcile() {
    if (!view.ready || !operation) return;
    const attempt = operation, revision = view.own?.revision || '';
    if (revision === attempt.id) {
      complete(attempt, attempt.action === 'check_out' ? view.own?.status === 'checked_out' ? 'Izrakstīšanās saglabāta.' : 'Reģistrēšanās vairs nav aktīva.' : active() ? attempt.action === 'update' ? 'Reģistrēšanās precizēta.' : 'Reģistrēšanās saglabāta uz 40 minūtēm.' : 'Reģistrēšanās vairs nav aktīva.');
    } else if (revision !== attempt.revision) changed(attempt);
  }
  async function send(attempt) {
    view.busy = true;
    view.error = '';
    try {
      await getClient().checkinAction(attempt.id, attempt.revision, attempt.action, attempt.direction, attempt.carriage);
      attempt.received = true;
      reconcile();
    } catch (error) {
      if (operation !== attempt) return;
      if (String(error).includes('checkin_changed')) changed(attempt);
      else if (String(error).includes('checkin_inactive')) {
        view.inactiveRevision = attempt.revision;
        complete(attempt, 'Reģistrēšanās vairs nav aktīva.');
      } else if (/checkin_invalid_(selection|request|operation)|checkin_already_active|checkin_refresh_required/.test(String(error))) {
        operation = null;
        view.busy = view.uncertain = false;
        view.conflict = true;
        view.error = 'Reģistrēšanās izvēle nav derīga. Atver izvēli vēlreiz.';
        syncDetails();
      } else {
        view.uncertain = true;
        view.error = attempt.action === 'check_out' ? 'Neizdevās apstiprināt izrakstīšanos. Pārbaudi savienojumu un mēģini vēlreiz.' : 'Neizdevās apstiprināt saglabāšanu. Pārbaudi savienojumu un mēģini vēlreiz.';
      }
    } finally { if (operation === attempt) view.busy = Boolean(attempt.received); }
  }
  function act(action, direction = '', carriage = 0) {
    if (locked() || operation || (action === 'check_in' ? active() : !active())) return;
    operation = { action, id: `checkin-${crypto.randomUUID()}`, revision: view.own?.revision || '', direction, carriage };
    if (action === 'check_in' || action === 'update') { view.direction = direction; view.carriage = carriage; }
    view.acknowledged = '';
    void send(operation);
  }
  function main(event, direction = '') {
    if (active() || operation || view.conflict) open(event);
    else act('check_in', direction);
  }
  function changeDirection(direction) {
    if (!active() || locked() || direction === view.direction) return;
    act('update', direction, 0);
  }
  function changeCarriage(carriage) {
    if (!active() || !view.direction || locked() || carriage === view.carriage) return;
    act('update', view.direction, carriage);
  }
  html`<div class="checkin-bar" data-ready="${() => String(view.ready)}" lang="${() => locale.language}">
    <button type="button" class="checkin-side checkin-side-towards" hidden="${() => view.expanded}" aria-label="${() => `${t(active() ? 'Pārvaldīt' : 'Reģistrēties vilcienā')} · ${countLabel('towards_riga')}`}" disabled="${() => !view.ready && !active()}" @click="${event => main(event, 'towards_riga')}"><span class="checkin-plus" aria-hidden="true">+</span><strong>${() => compactCount(count('towards_riga'))}</strong><span>${() => label('towards_riga')}</span></button>
    <button type="button" class="checkin-grid-target" hidden="${() => !view.expanded}" aria-label="${() => `${t(active() ? 'Pārvaldīt' : 'Reģistrēties vilcienā')} · ${directions.flatMap(([direction]) => [0, 1, 2, 3, 4].map(carriage => countLabel(direction, carriage))).join(' · ')} · ${countLabel('')}`}" disabled="${() => !view.ready && !active()}" @click="${event => main(event)}">
      <span class="checkin-bar-grid"><span class="checkin-bar-grid-heading" aria-label="${() => countLabel('')}">? ${() => compactCount(count(''))}</span>${[0, 1, 2, 3, 4].map(carriage => html`<span class="checkin-bar-grid-heading">${carriage || '—'}</span>`)}
        ${directions.map(([direction]) => html`<span class="checkin-bar-direction">${() => label(direction)}</span>${[0, 1, 2, 3, 4].map(carriage => html`<span class="${() => `checkin-bar-count${ownCarriage(direction, carriage) ? ' checkin-bar-own' : ''}`}" aria-label="${() => countLabel(direction, carriage)}"><span aria-hidden="true">${() => ownCarriage(direction, carriage) ? '✓' : ''}</span>${() => compactCount(count(direction, carriage))}</span>`)}`)}</span>
    </button>
    <button type="button" class="checkin-disclosure" aria-label="${() => `${t('Pārvaldīt reģistrēšanos')} · ${countLabel('')}`}" aria-controls="checkinPanel" aria-expanded="${() => String(view.open)}" @click="${open}"><span aria-hidden="true">⌃</span><small hidden="${() => view.expanded || !count('')}">? ${() => compactCount(count(''))}</small></button>
    <button type="button" class="checkin-side checkin-side-away" hidden="${() => view.expanded}" aria-label="${() => `${t(active() ? 'Pārvaldīt' : 'Reģistrēties vilcienā')} · ${countLabel('away_from_riga')}`}" disabled="${() => !view.ready && !active()}" @click="${event => main(event, 'away_from_riga')}"><span class="checkin-plus" aria-hidden="true">+</span><strong>${() => compactCount(count('away_from_riga'))}</strong><span>${() => label('away_from_riga')}</span></button>
    <div class="checkin-toast" role="status" hidden="${() => view.open || (!view.busy && !view.error && !view.acknowledged)}">${() => t(view.busy ? 'Saglabā…' : view.error || view.acknowledged)}</div>
    <section id="checkinPanel" class="checkin-panel" aria-labelledby="checkinTitle" hidden="${() => !view.open}" lang="${() => locale.language}">
      <div class="checkin-heading"><h2 id="checkinTitle" tabindex="-1">${() => t('Reģistrēšanās vilcienā')}</h2><button type="button" class="checkin-view" aria-label="${() => t('Kopsavilkuma skats')}" aria-pressed="${() => String(view.expanded)}" @click="${() => { view.expanded = !view.expanded; }}">${() => t(view.expanded ? 'Vagoni' : 'Virzieni')}</button><button type="button" class="checkin-close" aria-label="${() => t('Aizvērt')}" @click="${close}">×</button></div>
      <div class="checkin-content">
        <p class="checkin-own">${() => ownSummary() || t('Vēl nav aktīvu reģistrēšanos.')}</p>
        <fieldset disabled="${() => !active() || locked()}"><legend>${() => t('Braukšanas virziens')}</legend><div class="checkin-directions">${[['', 'Nav norādīts'], ...directions].map(([direction, text]) => html`<label><input type="radio" name="checkinDirection" value="${direction}" checked="${() => view.direction === direction}" @change="${() => changeDirection(direction)}"><span>${() => t(text)}</span></label>`)}</div></fieldset>
        <fieldset disabled="${() => !active() || !view.direction || locked()}"><legend>${() => t('Izvēlies vagonu no braukšanas priekšgala')}</legend><div class="checkin-carriages">${[0, 1, 2, 3, 4].map(carriage => html`<label><input type="radio" name="checkinCarriage" value="${carriage}" checked="${() => view.carriage === carriage}" @change="${() => changeCarriage(carriage)}"><span aria-label="${() => carriageLabel(carriage)}">${carriage || '—'}</span></label>`)}</div></fieldset>
        <p class="checkin-muted checkin-disclaimer">${() => t('Brīvprātīgas reģistrēšanās. Tas nav pasažieru skaits un nereģistrē ViVi biļeti.')}</p>
        <p class="checkin-muted" role="status" hidden="${() => view.ready}">${() => t('Savienojums atjaunojas. Dati var būt novecojuši.')}</p>
        <p role="status" hidden="${() => !view.busy && !view.acknowledged}">${() => t(view.busy ? 'Saglabā…' : view.acknowledged)}</p>
        <p role="alert" hidden="${() => !view.error}">${() => t(view.error)}</p>
        <button type="button" class="checkin-retry" hidden="${() => !view.uncertain}" disabled="${() => !view.ready || view.busy}" @click="${() => { if (operation && view.uncertain && !view.busy && view.ready) void send(operation); }}">${() => t('Mēģināt vēlreiz')}</button>
      </div>
      <div class="checkin-actions"><button type="button" class="primary checkin-start" hidden="${active}" disabled="${locked}" @click="${() => act('check_in')}">${() => t('Reģistrēties vilcienā')}</button><button type="button" class="primary checkin-renew" hidden="${() => !active()}" disabled="${locked}" @click="${() => act('renew')}">${() => t('Atjaunot uz 40 minūtēm')}</button><button type="button" class="checkin-checkout" hidden="${() => !active()}" disabled="${locked}" @click="${() => act('check_out')}">${() => t('Izrakstīties')}</button></div>
    </section>
  </div>
  <button type="button" class="checkin-toggle" aria-controls="checkinPanel" aria-expanded="${() => String(view.open)}" @click="${open}"><span>${() => t('Reģistrēšanās vilcienā')}</span><small>${() => t('Atsevišķi no ViVi biļetes reģistrācijas.')}</small><span class="checkin-chevron" aria-hidden="true">›</span></button>`(mount);
  panel = mount.querySelector('.checkin-panel');
  bar = mount.querySelector('.checkin-bar');
  let outsidePointer = null;
  document.addEventListener('pointerdown', event => { outsidePointer = view.open && event.button === 0 && !mount.contains(event.target) ? event.pointerId : null; });
  document.addEventListener('pointerup', event => {
    if (outsidePointer === event.pointerId && !mount.contains(event.target)) close(false);
    outsidePointer = null;
  });
  document.addEventListener('pointercancel', () => { outsidePointer = null; });
  document.addEventListener('keydown', event => { if (view.open && event.key === 'Escape') close(); });
  window.addEventListener('scroll', () => placePanel(), { passive: true });
  window.addEventListener('resize', () => placePanel());
  window.visualViewport?.addEventListener('resize', () => placePanel());
  window.visualViewport?.addEventListener('scroll', () => placePanel());
  document.documentElement.dataset.ticketCheckinUi = 'arrow';
  return {
    update(state, ready, clock) {
      view.ready = Boolean(ready && state?.checkin);
      if (Number.isFinite(clock)) view.now = clock;
      if (state?.checkin !== lastOwn) { lastOwn = state?.checkin; view.own = lastOwn || null; if (!operation) syncDetails(); }
      if (state?.checkinGroups !== lastGroups) { lastGroups = state?.checkinGroups; view.groups = lastGroups || []; }
      reconcile();
    }
  };
}
