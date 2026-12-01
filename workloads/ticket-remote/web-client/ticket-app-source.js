import {prepareVideo,takeEarlyVideo,closeEarlyVideo} from './video-transport.mjs';
/* Ticket V2. Database owns admission; Pixel owns actions; this page owns intent and presentation. */
import { html, reactive } from '@arrow-js/core';
import { t, mountLanguage, translatePage } from './viewer-language.mjs';
import { mountTicketGuides } from './product-guide.mjs';
import { mountTrial, showRegistrationComplete } from './invitation-ui.mjs';
import { mountTrainCheckin } from './train-checkin.mjs';
import { MediaSession, MAX_PICTURE_AGE_MS } from './media-session.mjs';
import { Presentation } from './presentation.mjs';
import { exactResultMatches } from './exact-result.mjs';
import { ColdRestartPage } from './cold-restart.mjs';
import { ConnectionRecovery, FrameSilence } from './connection-recovery.mjs';
import { StartupMeasurement } from './startup-measurement.mjs';
import { phoneControlNow, phoneControlReady, phoneControlRecoveryPending, phoneRegistrationRegion,
  phoneRegistrationSnapshot, phoneRegistrationMatches } from './phone-control-core.mjs';
import { ticketActionV3ActivationTerminalMessage, ticketMemberLimitBlocks,
  ticketMemberLimitCountdown, ticketSliderRegionV3Layout } from './ticket-action-v3-core.mjs';

const cfg = window.TICKET_REMOTE_CONFIG || {};
function markControlStartup(name) {
  const data = document.body.dataset;
  data[name] ||= String(performance.timeOrigin + performance.now());
}
let trialState = cfg.trial || null;
let trialGuideOpen = false;
const trialActionsAllowed = () => !trialState || (trialState.status === 'trial_active' && !trialState.needsTakeover && !trialGuideOpen);
const trialMediaPaused = () => Boolean(trialState && (trialGuideOpen || trialState.needsTakeover || (trialState.status !== 'trial_active' && !trialState.resultDeliveryAllowed)));
const viviAttention = {
  login_required: 'ViVi tālrunī ir izrakstījies. Īpašniekam jāatjauno pierakstīšanās sadaļā Admin.',
  blocked: 'ViVi tālrunī pieprasa uzmanību. Īpašniekam jāpārbauda lietotnē redzamais paziņojums.',
  ticket_list: '', unactivated_detail: '', activated_detail: ''
};
const element = (id) => document.getElementById(id);
const privilegedElements = document.querySelectorAll('.admin-link, #presence');
mountLanguage(element('viewerLanguageMount'));
translatePage();
document.addEventListener('ticket:language', () => { translatePage(); render(); });
const trainCheckin = mountTrainCheckin(element('trainCheckinMount'), () => client);
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
const elements = {
  canvas: element('screen'), hdrCanvas: element('experimentalMediaCanvas'),
  resultArea: element('controlCodeResultArea'), resultImage: element('controlCodeResultImage')
};
const view = reactive({ connection: 'Savienojas', status: '', action: 'Gaida tālruņa stāvokli.',
  attention: '',
  openingUsage: '—', openingDetail: '', openingReason: '', openingCountdown: '', limitMode: 'Ielādē…', registrationUsage: '—', registrationDetail: '',
  codeUsage: '—', codeDetail: '', registrationReason: '', codeReason: '', registrationCountdown: '', codeCountdown: '', limitAlert: '', viewers: [], viewerCount: 0, hdr: false, hdrError: '', boost: 4, savingHDR: false });
for (const [id, field] of Object.entries({ connectionState: 'connection', statusLine: 'status',
  ticketResetDetail: 'action', ticketLimitMode: 'limitMode',
  ticketOpeningLimitUsage: 'openingUsage', ticketOpeningLimitDetail: 'openingDetail', ticketOpeningBlock: 'openingDetail',
  ticketRegistrationLimitUsage: 'registrationUsage', ticketRegistrationLimitDetail: 'registrationDetail',
  ticketControlCodeLimitUsage: 'codeUsage', ticketControlCodeLimitDetail: 'codeDetail',
  ticketRegistrationBlock: 'registrationDetail', ticketRegistrationSearchBlock: 'registrationDetail',
  ticketCodeBlock: 'codeDetail', ticketLimitAlert: 'limitAlert' })) {
  element(id).removeAttribute('data-i18n');
  element(id).replaceChildren();
  html`${() => t(view[field])}`(element(id));
}
const limitControls = [
  ['requestTicketReset', 'opening', 'ticketOpeningBlock'],
  ['activateTicket', 'registration', 'ticketRegistrationBlock'],
  ['requestTicketResetAndActivate', 'registration', 'ticketRegistrationSearchBlock'],
  ['requestControlCode', 'code', 'ticketCodeBlock'],
];
for (const [id, kind] of limitControls) {
  html`<span><span>${() => t(view[`${kind}Reason`])}</span>
    <span class="ticket-limit-size">${() => t('Īsa pauze')}</span>
    <span class="ticket-limit-size">${() => t('30 minūšu limits')}</span>
    <span class="ticket-limit-size">${() => t('Kodu limits')}</span></span>
    <span class="ticket-limit-time"><span>${() => view[`${kind}Countdown`]}</span>
    <span class="ticket-limit-size">${() => t('pēc {n} min {s} s', { n: 59, s: 59 })}</span>
    <span class="ticket-limit-size">${() => t('gaida SpaceTime atjauninājumu')}</span></span>`(element(id).querySelector('.ticket-action-limit'));
}
if (element('presence')) html`<div class="presence-summary"><span>${() => t('Skatītāji')}</span><strong>${() => t('{n} lapā', { n: view.viewerCount })}</strong></div>
  <div class="presence-list">${() => view.viewers.map((viewer) =>
    html`<span class="presence-viewer"><span>${viewer.email}</span> ${() => t('skatās')}</span>`)}</div>`(element('presence'));
const hdrMount = element('experimentalMediaMount');
hdrMount.hidden = false;
html`<section class="experimental-media-control" aria-label="${() => t('HDR skats')}">
  <label class="experimental-media-toggle"><input id="experimentalMediaToggle" type="checkbox"
    checked="${() => view.hdr}" disabled="${() => view.savingHDR}" @change="${(event) => saveHDR(event.target.checked)}">${() => t('HDR skats')}</label>
  <label class="experimental-media-engine">${() => t('Pārlūka spilgtums')}
    <select id="experimentalMediaHDRBoost" aria-label="${() => t('Pārlūka spilgtums')}" value="${() => String(view.boost)}"
      disabled="${() => view.savingHDR}" @change="${(event) => saveHDR(view.hdr, Number(event.target.value))}">
      ${[2, 3, 4, 5, 6].map((boost) => html`<option value="${boost}">${boost}×</option>`)}
    </select></label>
  <p>${() => t('HDR padara biļetes attēlu spilgtāku šajā ekrānā.')}</p>
  <p id="experimentalMediaError" hidden="${() => !view.hdrError}">${() => t(view.hdrError)}</p>
</section>`(hdrMount);

let state = null;
let client = null;
let stateReady = false;
let attemptAbort = null;
let mediaAttemptAbort = null;
let sessionRead = null;
let presentedPicture = null;
let presentedPictureFirstAt = null;
let authRequired = false;
const failureLogTimes = new Map();
const pendingFailures = new Map();
let layoutRevision = 0;
let layoutGeometry = '';
let gesture = null;
let sliderCover = null;
let request = restoreRequest();
let actionMeasurement = null;
let codeMeasurement = null;
let lastPresentedAt = null;
let codeCapture = null;
let codeArmPending = null;
let codeDialogScrollY = null;
let codeDialogViewport = null;
let lastFocusAt = 0;
let lastClockRefreshAt = 0;
const phoneViewChanged = 'Biļetes skats tālrunī mainījās. Pārbaudiet atvērto biļeti un mēģiniet vēlreiz.';
let notice = '';
let hdrChoice = null;
let stopped = false;
let pendingVersion = '';
let hdrReturnPending = document.hidden;
let lastPresentationTickAt = Date.now();
const closedCodes = new Set();
const recovery = new ConnectionRecovery({ start: (generation) => void connect(generation), stop: disconnect });
const videoRecovery = new ConnectionRecovery({ start: (generation) => void connectMedia(generation), stop: disconnectMedia });
const frameSilence = new FrameSilence();
document.documentElement.dataset.ticketUi = 'arrow';
const requestKey = `ticket.current-request.${cfg.ticketId}`;
const startup = new StartupMeasurement(detail => media.send({ type:'client_log', event:'ticket_opening', detail:JSON.stringify(detail) }));
document.body.dataset.streamNavigationStartedAtMillis = String(performance.timeOrigin);
document.body.dataset.streamLastSuspendReason = '';
document.body.dataset.streamVisibilitySuspendCount = '0';
const coldKey = `ticket.cold-restart.${cfg.ticketId}`;
const cold = new ColdRestartPage({
  openedAt: performance.timeOrigin, hidden: () => document.hidden,
  recall: () => { try { return sessionStorage.getItem(coldKey); } catch { return ''; } },
  remember: (id) => { try { sessionStorage.setItem(coldKey, id); } catch {} },
  restart: () => {
    presentation.recoverHDR();
    frameSilence.step(performance.now(), !document.hidden);
    videoRecovery.wake(performance.now());
    notice = '';
    tick();
  },
  pause: () => {
    frameSilence.step(performance.now(), false);
    videoRecovery.suspend(performance.now());
    presentation.clearForColdRestart();
    cancelGesture();
    notice = 'Tiešraide tiek apturēta. Savienojums atjaunosies automātiski.';
  }
});

function restoreRequest() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(`ticket.current-request.${cfg.ticketId}`));
    const valid = saved && typeof saved.id === 'string' && typeof saved.target === 'string' &&
      cfg.accountScopeId && cfg.sessionId && saved.accountScopeId === cfg.accountScopeId && saved.sessionId === cfg.sessionId &&
      Date.now() - saved.createdAt < 120000;
    // A code request whose witnessed offer deadline already passed can never be
    // captured again; restoring it would re-latch the controls for a dead wait.
    // A 90 s skew margin keeps a fast wall clock from dropping a server-valid
    // replacement offer; the render-time check remains the authority once connected.
    if (valid && saved.target === 'control_code' && Number.isFinite(Date.parse(String(saved.codeOfferExpiresAt ?? ''))) &&
      Date.parse(String(saved.codeOfferExpiresAt)) + 90000 <= Date.now()) return null;
    return valid ? saved : null;
  } catch { return null; }
}

function rememberRequest(next) {
  request = next ? { ...next, accountScopeId: cfg.accountScopeId, sessionId: cfg.sessionId } : null;
  try {
    if (request) sessionStorage.setItem(requestKey, JSON.stringify(request));
    else sessionStorage.removeItem(requestKey);
  } catch { /* Durable database outcomes remain authoritative without tab storage. */ }
}

function logFailure(reason, error, context = {}) {
  const now = performance.now();
  if (now - (failureLogTimes.get(reason) ?? -Infinity) < 30000) return;
  // Only fixed categories leave the browser; SDK errors may contain private data.
  const message = String(error?.message || error || '').toLowerCase();
  const errorKind = /unauthor|forbidden|permission|not linked|authentication/.test(message) ? 'authorization_failed' :
    /timeout|timed out/.test(message) ? 'timeout' : /subscription|query|sql/.test(message) ? 'subscription_error' :
    /network|socket|connection|fetch/.test(message) ? 'connection_error' :
    /rate.limit|too many/.test(message) ? 'rate_limited' : message ? 'operation_failed' : 'unspecified';
  if (pendingFailures.size < 16 || pendingFailures.has(reason)) {
    pendingFailures.set(reason, { reason, errorKind, pageVersion: cfg.pageVersion, ...browserContext(), ...context });
  }
  flushFailures();
}

function flushFailures() {
  for (const [reason, detail] of pendingFailures) {
    if (!media.send({ type: 'client_log', event: 'ticket_v2_failure', detail: JSON.stringify(detail) })) return;
    failureLogTimes.set(reason, performance.now());
    pendingFailures.delete(reason);
  }
}

function browserContext() {
  const ua = navigator.userAgent;
  const browserFamily = /Firefox|FxiOS/.test(ua) ? 'firefox' : /Chrome|Chromium|CriOS|Edg/.test(ua) ? 'chromium' :
    /Safari/.test(ua) ? 'safari' : 'other';
  return { browserFamily, visibility: document.hidden ? 'hidden' : 'visible' };
}

function hdrFailureContext(reason) {
  const value = String(reason);
  const [hdrStage, hdrReason] = value === 'hdr_unsupported' ? ['capability', 'unsupported'] :
    value === 'device_lost' ? ['device', 'device_lost'] :
    /init/.test(value) ? ['initialize', /timeout/.test(value) ? 'initialization_timeout' : 'initialization_failed'] :
    /display_refresh/.test(value) ? ['present', 'display_timeout'] :
    /present/.test(value) ? ['present', 'present_failed'] :
    /render/.test(value) ? ['render', 'render_failed'] :
    /gpu/.test(value) ? ['device', 'gpu_error'] : ['unknown', 'unknown'];
  const age = media.age(presentation.latest?.metadata);
  return { hdrStage, hdrReason, hdrBoost: view.boost, hdrRecovering: presentation.recovering,
    ...(Number.isFinite(age) ? { mediaAgeMillis: Math.min(120000, Math.max(0, Math.round(age))) } : {}) };
}

function fail(domain, reason, generation = recovery.generation, error) {
  if (stopped) return;
  if (domain === 'hdr') {
    logFailure('hdr_failed', reason, hdrFailureContext(reason));
    render();
    return;
  }
  const owner = domain === 'media' ? videoRecovery : recovery;
  if (!owner.accepts(generation)) return;
  if (cold.blocked && domain === 'media') return;
  logFailure(reason, error);
  if (domain !== 'media') cancelGesture(true);
  const now = performance.now();
  owner.fail(generation, now);
  if (error?.authRequired) handleAuthFailure(error);
  if (!stopped && reason !== 'network_offline' && navigator.onLine && !document.hidden && !authRequired &&
      (domain !== 'media' || !trialMediaPaused())) {
    owner.step(now, false);
  }
  render();
}

function handleAuthFailure(error) {
  authRequired = true;
  discardResult();
  presentation.clearForColdRestart();
  recovery.fail(recovery.generation, performance.now());
  videoRecovery.suspend(performance.now());
  if (error.accessPaused || error.accessRecheck) showPaused(Boolean(error.accessRecheck));
  if (error.sessionChanged) {
    rememberRequest(null);
    stopped = true;
    location.reload();
  }
}

function viewerPictureState() {
  if (presentation.frozen) return 'RESULT';
  if (cold.blocked || trialMediaPaused() || document.hidden) return 'WAITING';
  const age = media.age(presentation.visiblePicture());
  if (!Number.isFinite(age)) return 'WAITING';
  return age <= MAX_PICTURE_AGE_MS ? 'LIVE_FRESH' : 'STALE';
}

const media = new MediaSession(cfg, {
  onOpening: kind => { startup.opening(kind); document.body.dataset.streamOpeningClass = startup.kind; },
  onFrame: (frame, metadata) => presentation.receive(frame, metadata),
  onCandidate: (frame, metadata, offer) => {
    if (stateReady && request?.target === 'control_code' && request.id === offer.requestId && !closedCodes.has(offer.requestId)) {
      presentation.retainResultCandidate(frame, metadata, offer);
    }
  },
  onResultReset: () => {
    presentation.clearResultCandidate();
    if (presentation.frozen?.presenting) presentation.closeResult();
  },
  onReceived: (picture, receivedAt, generation) => {
    if (!videoRecovery.accepts(generation)) return;
    startup.received(receivedAt);
    document.body.dataset.streamFirstReceivedMillis = String(startup.snapshot().firstReceivedMillis ?? '');
    if (!document.hidden && !cold.blocked && frameSilence.receive(picture, receivedAt)) render();
  },
  onDecoded: (_picture, decodedAt, duration, generation) => {
    if (!videoRecovery.accepts(generation)) return;
    startup.decoded(decodedAt, duration);
    const measured = startup.snapshot();
    document.body.dataset.streamFirstDecodedMillis = String(measured.firstDecodedMillis ?? '');
    document.body.dataset.streamFirstDecodeDurationMillis = String(measured.firstDecodeDurationMillis ?? '');
  },
  onConfig: ({ width, height }, generation) => {
    videoRecovery.reconfigure(generation, performance.now());
    presentation.size(width, height); rearmResult(); render();
  },
  onFailure: (reason, generation, error) => fail('media', reason, generation, error),
  onVersion: reloadForVersion
});
const presentation = new Presentation(elements, {
  age: (metadata) => media.age(metadata),
  sliderMatches: sliderMatchesPicture,
  now: () => currentTime(),
  serverNow: () => media.serverNow(),
  onResultExpired: () => expireResult(),
  onLayout: () => layout(),
  onFailure: (reason) => fail('hdr', reason),
  onHDRHealthy: () => render(),
  onRendered: (metadata, presented = false) => {
    media.noteRendered(metadata, presented);
    if (presented) {
      lastPresentedAt = performance.now();
      if (pictureKey(presentedPicture) !== pictureKey(metadata)) presentedPictureFirstAt = lastPresentedAt;
      presentedPicture = metadata;
      const data = document.body.dataset;
      if (!data.streamFirstPresentedMillis) {
        const age = media.age(metadata, lastPresentedAt);
        if (Number.isFinite(age)) data.streamFirstPresentedAgeUpperMillis = String(Math.ceil(age));
      }
      if (data.streamLastPresentedEpoch !== String(metadata.epoch) || data.streamLastPresentedSequence !== String(metadata.sequence)) {
        data.streamLastPresentedEpoch = String(metadata.epoch);
        data.streamLastPresentedSequence = String(metadata.sequence);
        data.streamLastPresentedAtMillis = String(performance.timeOrigin + lastPresentedAt);
      }
      for (const [key, start, end] of [
        ['streamCaptureDurationMillis', metadata.captureStart, metadata.captureComplete],
        ['streamCaptureToCodecInputMillis', metadata.captureComplete, metadata.codecInput],
        ['streamCodecDurationMillis', metadata.codecInput, metadata.codecOutput],
        ['streamCodecToEmissionMillis', metadata.codecOutput, metadata.emission]
      ]) {
        if (Number.isSafeInteger(start) && start > 0 && Number.isSafeInteger(end) && end >= start) data[key] = String((end - start) / 1000);
        else delete data[key];
      }
      startup.presented(metadata, lastPresentedAt);
      const measured = startup.snapshot();
      document.body.dataset.streamFirstPresentedMillis = String(measured.firstPresentedMillis ?? '');
      document.body.dataset.streamTenPresentedMillis = String(measured.tenPresentedMillis ?? '');
      document.body.dataset.streamPresentedFrames = String(measured.presentedFrames);
      document.body.dataset.streamOpeningReconnects = String(measured.reconnects);
    }
    render();
    if (presented && !presentation.frozen) {
      const enabled = !element('ticketLocalRegisterSlider').disabled;
      document.body.dataset.controlLastPictureSliderState = enabled ? 'ready' : 'none';
      if (!document.body.dataset.controlFirstPictureAtMillis) {
        document.body.dataset.controlFirstPictureWithSlider = String(enabled);
        document.body.dataset.controlFirstPictureSliderState = enabled ? 'ready' : 'none';
        markControlStartup('controlFirstPictureAtMillis');
      }
    }
    void captureResult();
  }
});

function currentTime() {
  return phoneControlNow(state?.controlClock, performance.now(), Date.now());
}

function currentCode() {
  if (request?.target !== 'control_code') return null;
  return state?.controlCodeRequests?.find((row) => row.requestId === request.id) || null;
}

function currentAction() {
  if (!request || request.target === 'control_code') return null;
  return state?.ticketActions?.find((row) => row.actionId === request.id) || null;
}

function isTerminal(status) {
  return ['succeeded', 'failed', 'closed', 'expired', 'cancelled', 'rejected', 'needs_attention', 'superseded'].includes(status);
}

function clearActionTimingFields() {
  for (const key of ['ticketActionTerminalEpochMillis', 'ticketActionReadyEpochMillis', 'ticketActionReadyElapsedMillis',
    'ticketActionSliderDbReadyEpochMillis', 'ticketActionSliderPictureAtDbReady', 'ticketActionSliderPictureAtDbReadyKey',
    'ticketActionSliderMatchingPictureEpochMillis', 'ticketActionSliderMatchingPictureKey',
    'ticketActionSliderPresentedEpochMillis', 'ticketActionSliderPresentedElapsedMillis', 'ticketActionSliderPresentedPictureKey']) {
    delete document.body.dataset[key];
  }
}

function pictureKey(picture) {
  return picture && [picture.sessionGeneration, picture.epoch, picture.configGeneration, picture.sequence].join(':');
}

function phoneObservationKey(phone) {
  return phone && `${phone.sessionId}:${phone.observationSequence ?? phone.observedAt}`;
}

// This is a conservative browser endpoint: exact terminal, independent phone readiness,
// and a distinct picture actually presented after the terminal arrived. It is not a proof watermark.
function measureActionReadiness(gate) {
  if (!actionMeasurement || actionMeasurement.terminalAt != null) {
    const running = state?.ticketActions?.find(row => row.target === 'redetect_latest' && row.status === 'running');
    if (running && running.actionId !== actionMeasurement?.id) {
      actionMeasurement = { id: running.actionId, runningAt: performance.now() };
      clearActionTimingFields();
    }
  }
  const measured = actionMeasurement;
  if (!measured) return;
  const action = state?.ticketActions?.find(row => row.actionId === measured.id);
  if (!action) return;
  const data = document.body.dataset;
  data.ticketMeasuredActionId = measured.id;
  data.ticketMeasuredActionTarget = action.target;
  data.ticketActionStatus = action.status;
  data.ticketActionIntentEpochMillis = measured.intentAt == null ? '' : String(performance.timeOrigin + measured.intentAt);
  data.ticketActionRunningEpochMillis = measured.runningAt == null ? '' : String(performance.timeOrigin + measured.runningAt);
  if (!isTerminal(action.status)) return;
  if (measured.terminalAt == null) {
    measured.terminalAt = performance.now();
    measured.terminalPictureKey = presentedPicture ? `${presentedPicture.epoch}:${presentedPicture.sequence}` : null;
    data.ticketActionTerminalEpochMillis = String(performance.timeOrigin + measured.terminalAt);
  }
  const expectedView = ['register_current', 'open_latest_and_register'].includes(action.target) ? 'activated_detail' : 'unactivated_detail';
  if (measured.readyAt != null || action.status !== 'succeeded' || !gate.connected || gate.busy || gate.attention ||
      gate.phone?.view !== expectedView || !phoneControlReady(gate.phone, gate.now) || !gate.freshPicture ||
      element('requestTicketReset').disabled || !presentedPicture || `${presentedPicture.epoch}:${presentedPicture.sequence}` === measured.terminalPictureKey ||
      lastPresentedAt == null || lastPresentedAt <= measured.terminalAt) return;
  measured.readyAt = performance.now();
  data.ticketActionReadyEpochMillis = String(performance.timeOrigin + measured.readyAt);
  data.ticketActionReadyElapsedMillis = measured.intentAt == null ? '' : String(Math.round(measured.readyAt - measured.intentAt));
}

function gates() {
  const now = currentTime();
  const phone = state?.phoneControlState;
  const attention = view.attention;
  const pictureState = viewerPictureState();
  // The retained HDR canvas can still be fresh while the replacement proves its input surface.
  const freshPicture = pictureState === 'LIVE_FRESH' && !presentation.holdover;
  const action = currentAction(), code = currentCode();
  const pending = request && !(action && isTerminal(action.status)) &&
    !(code && (isTerminal(code.status) && !code.cleanupPending && !code.captureRequired));
  const busy = Boolean(pending || codeArmPending || phone?.busy || state?.ticketActions?.some((row) =>
    ['queued', 'pending', 'running'].includes(row.status)));
  const connected = stateReady && !authRequired && !cold.blocked && !document.hidden && Number.isFinite(now);
  const limits = connected ? state?.memberLimits : null;
  const ready = connected && !busy && phoneControlReady(phone, now);
  const recoveryPending = phoneControlRecoveryPending(phone);
  for (const [name, passed] of Object.entries({ Snapshot: stateReady, Clock: Number.isFinite(now),
    Connected: connected, Idle: !busy, PhoneReady: phoneControlReady(phone, now),
    RegistrationRegion: Boolean(phoneRegistrationRegion(phone, now)), Trial: trialActionsAllowed(),
    RegistrationLimit: connected && !ticketMemberLimitBlocks(limits, 'registration') })) {
    if (passed) markControlStartup(`controlGate${name}AtMillis`);
  }
  return { now, busy, connected, pictureState, freshPicture, phone, limits, attention,
    canOpen: trialActionsAllowed() && connected && !busy && !attention && !recoveryPending,
    canOpenLatest: trialActionsAllowed() && connected && !busy && !attention && !recoveryPending && !ticketMemberLimitBlocks(limits, 'opening'),
    canRegister: trialActionsAllowed() && ready && Boolean(phoneRegistrationRegion(phone, now)) && !ticketMemberLimitBlocks(limits, 'registration'),
    canCode: trialActionsAllowed() && ready && media.resultCapable() && !presentation.frozen && !ticketMemberLimitBlocks(limits, 'control_code') };
}

function gateButton(id, allowed, reason = 'Darbība pašlaik nav pieejama.') {
  const button = element(id);
  button.disabled = !allowed;
  button.title = allowed ? '' : t(reason);
}

function renderLimits(gate) {
  const limits = gate.limits;
  for (const [id, kind, block] of limitControls) {
    const blocked = Boolean(limits && !trialState && ticketMemberLimitBlocks(limits, kind === 'code' ? 'control_code' : kind));
    element(id).dataset.limitBlocked = String(blocked);
    element(block).hidden = !blocked;
  }
  if (!limits) {
    view.limitMode = 'Gaida stāvokli';
    view.openingUsage = view.registrationUsage = view.codeUsage = '—';
    view.openingDetail = view.registrationDetail = view.codeDetail = 'Gaida savienojumu.';
    view.limitAlert = '';
    element('ticketLimitAlert').hidden = true;
    return;
  }
  const openingsLeft = Number(limits.openingLimit) - Number(limits.openingCount);
  const registrationsLeft = Number(limits.registrationLimit) - Number(limits.registrationCount);
  const codesLeft = Number(limits.controlCodeLimit) - Number(limits.controlCodeCount);
  view.limitMode = limits.effectiveLimited === false ? 'Neierobežots režīms' : 'Parastie limiti';
  // An unlimited account never shows a limit reason or countdown: the fallback text
  // ("Code limit", full-window 59:59) misdescribed a plain result-retention pause.
  const limited = limits.effectiveLimited !== false;
  view.openingUsage = t('{count} / {limit} pēdējās {minutes} minūtēs', { count: limits.openingCount ?? '—', limit: limits.openingLimit ?? '—', minutes: Number(limits.openingWindowSeconds) / 60 || 30 });
  view.openingDetail = limits.effectiveLimited === false ? 'Admina darbības tiek auditētas, bet kvotu nepatērē.' : limits.openingAllowed ? 'Pieejams tagad.' : t('Biļešu atvēršanas limits sasniegts. Pieejams {time}.', { time: ticketMemberLimitCountdown(limits.openingRetryAt, gate.now, t) });
  view.openingReason = limited ? '30 minūšu limits' : '';
  view.openingCountdown = limited ? ticketMemberLimitCountdown(limits.openingRetryAt, gate.now, t) : '';
  view.registrationUsage = t('{count} / {limit} pēdējās {minutes} minūtēs', { count: limits.registrationCount, limit: limits.registrationLimit, minutes: 30 });
  view.codeUsage = t('{count} / {limit} pēdējās {minutes} minūtēs', { count: limits.controlCodeCount, limit: limits.controlCodeLimit, minutes: Number(limits.controlCodeWindowSeconds) / 60 });
  view.registrationDetail = limits.effectiveLimited === false ? 'Admina darbības tiek auditētas, bet kvotu nepatērē.' :
    limits.registrationAllowed ? t('Pieejams tagad; starp reģistrācijām jābūt vismaz {seconds} sekundēm.', { seconds: limits.registrationIntervalSeconds }) :
      t(registrationsLeft > 0 ? 'Starp reģistrācijām jāgaida {seconds} sekundes. Pieejams {time}.' : '30 minūšu reģistrāciju limits sasniegts. Pieejams {time}.', { seconds: limits.registrationIntervalSeconds, time: ticketMemberLimitCountdown(limits.registrationRetryAt, gate.now, t) });
  view.codeDetail = limits.effectiveLimited === false ? 'Kontroles kodu kvota šim admina kontam netiek piemērota.' :
    limits.controlCodeAllowed ? 'Pieejams tagad.' : t('Kontroles kodu limits sasniegts. Pieejams {time}.', { time: ticketMemberLimitCountdown(limits.controlCodeRetryAt, gate.now, t) });
  view.registrationReason = !limited ? '' : registrationsLeft > 0 ? 'Īsa pauze' : '30 minūšu limits';
  view.codeReason = limited ? 'Kodu limits' : '';
  view.registrationCountdown = limited ? ticketMemberLimitCountdown(limits.registrationRetryAt, gate.now, t) : '';
  view.codeCountdown = limited ? ticketMemberLimitCountdown(limits.controlCodeRetryAt, gate.now, t) : '';
  const nearLimit = !trialState && limits.effectiveLimited !== false &&
    ((Number.isFinite(openingsLeft) && openingsLeft <= 1) ||
      (Number.isFinite(registrationsLeft) && registrationsLeft <= 1) ||
      (Number.isFinite(codesLeft) && codesLeft <= 1));
  view.limitAlert = nearLimit ? t('Atlikušas atvēršanas: {openings}; reģistrācijas: {registrations}; kodi: {codes}.', {
    openings: Number.isFinite(openingsLeft) ? Math.max(0, openingsLeft) : '—',
    registrations: Number.isFinite(registrationsLeft) ? Math.max(0, registrationsLeft) : '—',
    codes: Number.isFinite(codesLeft) ? Math.max(0, codesLeft) : '—' }) : '';
  element('ticketLimitAlert').hidden = !nearLimit;
}

function render() {
  retireExpiredCodeWait();
  const code = currentCode();
  if (code && presentation.frozen?.requestId === code.requestId && code.status === 'closed' &&
    code.captureAcknowledged === false && !code.resultExpiresAt &&
    ['browser_closed', 'browser_capture_closed'].includes(code.reason)) discardResult();
  if (code && isTerminal(code.status) && code.cleanupPending === false &&
      code.captureRequired === false && !presentation.frozen && !codeCapture) {
    // Retiring this row must not turn a proved completed request back into pending.
    if (['failed', 'expired'].includes(code.status)) notice = 'Kontroles kodu neizdevās parādīt. Pieprasījums nav atkārtots.';
    rememberRequest(null);
  }
  const gate = gates();
  const codeDialogOpen = !element('controlCodeDialog').hidden;
  if (codeDialogOpen && gate.canCode) {
    // A transient busy/context message in the open code dialog is stale once the gate
    // is ready again; clear it so the retry needs exactly one click on the kept digits.
    if (element('controlCodeError').textContent) element('controlCodeError').textContent = '';
  } else if (codeDialogOpen && !gate.canCode && gate.busy && !element('controlCodeError').textContent &&
    /^\d{2,8}$/.test(element('controlCodeDigits').value)) {
    // A lane borrow while the dialog is open explains itself even without a submit.
    element('controlCodeError').textContent = t('Tālrunis pabeidz iepriekšējo darbību. Mēģiniet vēlreiz, kad vadības atkal būs pieejamas.');
  }
  trainCheckin.update(state, stateReady, gate.now);
  view.hdrError = !view.hdr || !presentation.failure ? '' : presentation.failure === 'hdr_unsupported'
    ? 'HDR šajā pārlūkā vai ekrānā nav pieejams. Attēls tiek rādīts SDR režīmā.'
    : 'HDR neizdevās. Attēls tiek rādīts SDR režīmā. Lai mēģinātu vēlreiz, izslēdziet un ieslēdziet HDR.';
  const action = currentAction();
  const showError = authRequired || frameSilence.showError || Boolean(gate.attention);
  view.connection = gate.connected ? 'Savienots' : 'Savienojas';
  gateButton('requestTicketReset', gate.canOpenLatest);
  gateButton('requestTicketResetAndActivate', gate.canOpen && !ticketMemberLimitBlocks(gate.limits, 'registration'));
  gateButton('activateTicket', gate.canRegister);
  gateButton('requestControlCode', gate.canCode && element('controlCodeDialog').hidden);
  gateButton('controlCodeHotspot', gate.canCode && element('controlCodeDialog').hidden);
  measureActionReadiness(gate);
  const waitingForReceipt = request?.deliveryUncertain && !isTerminal((action || code)?.status);
  if (gate.attention || notice) {
    view.action = gate.attention || notice;
  } else if (waitingForReceipt) {
    view.action = 'Savienojums pārtrūka. Gaida esošā pieprasījuma rezultātu; tas netiek atkārtots.';
  } else if (code && ['failed', 'expired'].includes(code.status)) {
    view.action = 'Kontroles kodu neizdevās parādīt. Pieprasījums nav atkārtots.';
  } else if (code && (!isTerminal(code.status) || (code.status === 'succeeded' && code.captureRequired && !presentation.frozen?.displayed))) {
    view.action = 'Tālrunis sagatavo kontroles kodu…';
  } else if (action) {
    view.action = isTerminal(action.status) ? ticketActionV3ActivationTerminalMessage(action) ||
      (action.status === 'succeeded' ? 'Biļete ir atvērta un vizuāli apstiprināta.' : 'Darbība netika pabeigta. Pārbaudiet tālruni.') : 'Tālrunis izpilda darbību…';
  } else if (request && !code) {
    view.action = 'Gaida pieprasījuma rezultātu…';
  } else if (gate.busy) {
    view.action = 'Tālrunis izpilda iepriekšējo darbību.';
  } else if (!gate.connected) {
    view.action = 'Darbību savienojums atjaunojas…';
  } else if (gate.phone?.view === 'unactivated_detail') {
    view.action = 'Atvērtā nereģistrētā biļete ir vizuāli apstiprināta.';
  } else if (gate.phone?.view === 'activated_detail') {
    view.action = 'Atvērtā biļete ir reģistrēta un vizuāli apstiprināta.';
  } else view.action = 'Gaida tālruņa apstiprinājumu.';
  view.status = authRequired ? 'Lai turpinātu, pieraksties.' :
    gate.pictureState === 'RESULT' ? (presentation.frozen.displayed ? 'Kontroles kods ir gatavs.' : 'Tālrunis sagatavo kontroles kodu…') :
    frameSilence.showError ? 'Attēls nav saņemts 30 sekundes. Mēģina vēlreiz…' :
    gate.pictureState === 'LIVE_FRESH' ? 'Tiešraide rāda biļeti.' :
    gate.pictureState === 'STALE' ? 'Attēls nav svaigs. Gaida tiešraidi…' : 'Gaida tiešraidi…';
  const privileged = stateReady && state?.memberLimits?.canBypass === true;
  for (const node of privilegedElements) node.hidden = !privileged;
  view.viewers = privileged ? state?.viewerPresence || [] : [];
  view.viewerCount = privileged ? state?.viewerCount || 0 : 0;
  renderLimits(gate);
  renderSlider(gate);
  element('startStream').textContent = t('Savienot vēlreiz');
  element('startStream').hidden = !showError || Boolean(gate.attention);
  element('emptyState').hidden = !showError;
  element('emptyMessage').textContent = t(authRequired ? 'Lai turpinātu, pieraksties.' : gate.attention || (showError ? 'Attēls nav saņemts 30 sekundes. Mēģina vēlreiz…' : ''));
  element('recoverySignIn').hidden = !showError || !authRequired;
  const visiblePicture = presentation.visiblePicture();
  const stillShowingRecentPicture = presentedPicture && pictureKey(visiblePicture) === pictureKey(presentedPicture) &&
    presentedPicture.visualAgeMillis + performance.now() - presentedPicture.renderedAt <= MAX_PICTURE_AGE_MS;
  element('streamResumeSpinner').hidden = ['LIVE_FRESH', 'RESULT'].includes(gate.pictureState) ||
    stillShowingRecentPicture || authRequired || cold.blocked || trialMediaPaused() || Boolean(gate.attention);
  const dataset = document.body.dataset;
  dataset.recoveryPhase = videoRecovery.phase;
  dataset.commandRecoveryPhase = recovery.phase;
  dataset.recoveryDowntimeMillis = String(Math.floor(frameSilence.elapsed));
  dataset.spacetimeConnection = stateReady ? 'live' : 'offline';
  dataset.ticketStateFresh = String(stateReady);
  dataset.streamReady = String(Boolean(presentation.rendered));
  dataset.streamFreshness = gate.pictureState;
  dataset.streamActionFresh = String(gate.freshPicture);
  dataset.streamLive = String(gate.pictureState === 'LIVE_FRESH');
  dataset.streamLastRenderedSequence = String(presentation.rendered?.sequence || 0);
  dataset.streamRenderedVisualAge = String(Math.round(media.age(presentation.rendered)));
  dataset.controlCodeCaptureStage = presentation.frozen?.displayed ? 'exact_result_presented' : code?.status || 'idle';
  dataset.coldRestartPhase = cold.phase;
  if (cold.blocked) view.status = cold.phase === 'failed'
    ? 'Apturēšanu neizdevās apstiprināt. Īpašniekam jāpārbauda aukstais režīms.'
    : 'Tiešraide tiek pilnībā apturēta. Savienojums atjaunosies automātiski.';
  updateCodeSubmit();
}

function sliderPictureMatch(picture, region) {
  if (!region) return 'region_unavailable';
  if (!(media.age(picture) <= MAX_PICTURE_AGE_MS)) return 'picture_stale';
  if (media.config.ticketSliderFrameVersion !== 1) return 'missing_picture_mark';
  if (media.config.ticketPictureContextVersion === 1) {
    if (!picture.pictureContext) return 'missing_picture_mark';
    if (!region.pictureContext) return 'missing_member_alias';
    return picture.pictureContext === region.pictureContext ? 'match' : 'mark_mismatch';
  }
  if (picture.sliderContext !== region.contextRevision) return picture.sliderContext ? 'mark_mismatch' : 'missing_picture_mark';
  return !picture.sliderRegion || ['leftBasisPoints', 'topBasisPoints', 'rightBasisPoints', 'bottomBasisPoints']
    .every(key => picture.sliderRegion[key] === region[key]) ? 'match' : 'mark_mismatch';
}

function sliderMatchesPicture(picture, region) {
  return sliderPictureMatch(picture, region) === 'match';
}

function sliderIsAvailable() {
  return !presentation.frozen && element('controlCodeDialog').hidden && !document.body.classList.contains('details-visible');
}

function measureOpenLatestSlider(gate, picture, visible, enabled) {
  const measured = actionMeasurement;
  if (request?.target !== 'open_latest_unactivated' || measured?.id !== request.id ||
      measured.terminalAt == null || currentAction()?.status !== 'succeeded') return;
  if (!gate.canRegister || phoneObservationKey(gate.phone) === measured.priorPhoneObservation) return;

  const data = document.body.dataset;
  const key = pictureKey(picture);
  if (enabled && measured.sliderAt == null) {
    measured.sliderAt = performance.now();
    data.ticketActionSliderPresentedEpochMillis = String(performance.timeOrigin + measured.sliderAt);
    data.ticketActionSliderPresentedElapsedMillis = String(Math.round(measured.sliderAt - measured.intentAt));
    data.ticketActionSliderPresentedPictureKey = key;
  }

  // A decoded picture can be current on the canvas before the compositor acknowledges it.
  const confirmed = visible && gate.freshPicture && key === pictureKey(presentedPicture) && presentedPictureFirstAt != null;
  const matches = confirmed && picture.pictureContext && gate.phone.pictureContext
    ? picture.pictureContext === gate.phone.pictureContext : null;
  if (!data.ticketActionSliderDbReadyEpochMillis) {
    data.ticketActionSliderDbReadyEpochMillis = String(performance.timeOrigin + performance.now());
    data.ticketActionSliderPictureAtDbReady = matches == null ? 'unknown' : String(matches);
    if (confirmed) data.ticketActionSliderPictureAtDbReadyKey = key;
  }
  if (matches && !data.ticketActionSliderMatchingPictureEpochMillis) {
    data.ticketActionSliderMatchingPictureEpochMillis = String(performance.timeOrigin + presentedPictureFirstAt);
    data.ticketActionSliderMatchingPictureKey = key;
  }
}

function renderSlider(gate) {
  const overlay = element('ticketRegisterOverlay'), slider = element('ticketLocalRegisterSlider');
  if (sliderCover && (performance.now() >= sliderCover.expiresAt || request?.id !== sliderCover.actionId)) {
    clearTimeout(sliderCover.timer);
    sliderCover = null;
  }
  const visible = sliderIsAvailable();
  if (visible) markControlStartup('controlGateVisibleAtMillis');
  if (gate.canRegister) markControlStartup('controlGateCanRegisterAtMillis');
  const cover = visible && sliderCover;
  const region = visible && !cover && gate.canRegister ? phoneRegistrationRegion(gate.phone, gate.now) : null;
  const picture = presentation.visiblePicture();
  const match = sliderPictureMatch(picture, region);
  // While a new frame is being painted, both possible visible pictures must match.
  const enabledForPicture = gate.freshPicture && match === 'match' && sliderMatchesPicture(presentedPicture, region);
  if (gesture && !phoneRegistrationMatches(gesture.snapshot, gate.phone, layoutRevision, gate.now)) {
    cancelGesture(true, 'slider_context_changed');
  } else if (gesture && !enabledForPicture) {
    cancelGesture(true, 'slider_picture_changed');
  }
  const canvasRect = elements.canvas.getBoundingClientRect(), stageRect = document.querySelector('.stage-page').getBoundingClientRect();
  const bounds = region && ticketSliderRegionV3Layout(region, canvasRect, stageRect);
  const enabled = Boolean(bounds && enabledForPicture);
  if (enabled) {
    markControlStartup('controlGateBoundsAtMillis');
    markControlStartup('controlSliderFirstVisibleAtMillis');
  }
  measureOpenLatestSlider(gate, picture, visible, enabled);
  overlay.hidden = !enabled;
  slider.disabled = !enabled;
  const data = document.body.dataset;
  const pictureState = !bounds ? 'region_unavailable' : match !== 'match' ? match : enabled ? 'ready' : 'paint_pending';
  const sequence = String(picture?.sequence ?? '');
  if (data.controlSliderPictureState !== pictureState) data.controlSliderPictureState = pictureState;
  if (data.controlSliderVisiblePictureSequence !== sequence) data.controlSliderVisiblePictureSequence = sequence;
  if (enabled) {
    for (const [key, value] of Object.entries(bounds)) overlay.style[key] = `${value}px`;
    overlay.dataset.registrationState = gesture ? 'dragging' : 'ready';
  }
  let decoration = null;
  if (cover) decoration = { region: cover.region, state: 'cover' };
  else if (enabled && gesture?.horizontal) decoration = { region, state: 'dragging', offset: gesture.offset };
  else if (enabled && !gesture && !reducedMotion.matches) decoration = { region, state: 'wave' };
  presentation.setSlider(decoration);
}

function cancelGesture(explain = false, rejection = '') {
  if (gesture && rejection) logFailure(rejection);
  if (explain && gesture?.horizontal) {
    notice = 'To pašu atvērto biļeti neizdevās apstiprināt; nekas netika pavilkts.';
    view.action = view.attention || notice;
  }
  const pointerId = gesture?.pointerId;
  gesture = null;
  const slider = element('ticketLocalRegisterSlider');
  if (pointerId !== undefined && slider.hasPointerCapture(pointerId)) slider.releasePointerCapture(pointerId);
}

function layout() {
  const viewport = window.visualViewport;
  const viewportHeight = Math.max(1, document.scrollingElement.clientHeight);
  const viewportWidth = document.scrollingElement.clientWidth;
  // Android WebViews can shrink both viewports. Hold the picture until the
  // keyboard finishes closing; a width change releases the old orientation.
  if (codeDialogViewport && (viewportWidth !== codeDialogViewport.width ||
      (codeDialogScrollY === null && viewportHeight >= codeDialogViewport.height &&
        (!viewport || viewport.height >= codeDialogViewport.height)))) codeDialogViewport = null;
  const rootStyle = document.documentElement.style;
  if (codeDialogViewport) rootStyle.setProperty('--ticket-keyboard-stage-height', `${codeDialogViewport.height}px`);
  else rootStyle.removeProperty('--ticket-keyboard-stage-height');
  const dialogWidth = Math.max(1, viewport?.width || viewportWidth);
  const dialogHeight = Math.max(1, viewport?.height || viewportHeight);
  const viewportTop = viewport?.offsetTop || 0;
  const viewportLeft = viewport?.offsetLeft || 0;
  for (const [key, value] of Object.entries({ width: dialogWidth, height: dialogHeight, top: viewportTop, left: viewportLeft })) {
    rootStyle.setProperty(`--ticket-dialog-${key}`, `${value}px`);
  }
  if (codeDialogScrollY !== null) {
    document.body.style.setProperty('--ticket-dialog-page-top', `${viewportTop - codeDialogScrollY}px`);
  }
  const stage = document.querySelector('.stage'), page = document.querySelector('.stage-page');
  const bounds = stage.getBoundingClientRect();
  const style = getComputedStyle(stage);
  const top = parseFloat(style.paddingTop) || 0, bottom = parseFloat(style.paddingBottom) || 0;
  const left = parseFloat(style.paddingLeft) || 0, right = parseFloat(style.paddingRight) || 0;
  for (const [edge, inset] of Object.entries({ top, right, bottom, left })) rootStyle.setProperty(`--ticket-safe-${edge}`, `${inset}px`);
  for (const [edge, inset] of Object.entries({
    top: Math.max(0, top - viewportTop), left: Math.max(0, left - viewportLeft),
    bottom: Math.max(0, bottom - Math.max(0, bounds.height - viewportTop - dialogHeight)),
    right: Math.max(0, viewportLeft + dialogWidth - (bounds.width - right))
  })) rootStyle.setProperty(`--ticket-dialog-safe-${edge}`, `${inset}px`);
  const availableWidth = Math.max(1, bounds.width - left - right);
  const availableHeight = Math.max(1, bounds.height - top - bottom);
  const ratio = Math.min(availableWidth / elements.canvas.width, availableHeight / elements.canvas.height);
  const width = Math.floor(elements.canvas.width * ratio), renderedHeight = Math.floor(elements.canvas.height * ratio);
  const next = { stageWidth: bounds.width, stageHeight: bounds.height,
    left: left + Math.max(0, (availableWidth - width) / 2),
    top: top + Math.max(0, (availableHeight - renderedHeight) / 2),
    width, height: renderedHeight };
  const geometry = JSON.stringify({ ...next, sourceWidth: elements.canvas.width, sourceHeight: elements.canvas.height });
  if (geometry !== layoutGeometry) {
    layoutGeometry = geometry;
    layoutRevision++;
    cancelGesture(true, 'slider_layout_changed');
    for (const key of ['left', 'top', 'width', 'height']) page.style.setProperty(`--stream-${key}`, `${next[key]}px`);
    presentation.setLayout(next);
  }
  render();
  syncCodeDialogPaint();
}

async function submitAction(target, snapshot = null) {
  const gate = gates();
  if (target !== 'register_current' && !gate.canOpen) return;
  if (target === 'open_latest_unactivated' && ticketMemberLimitBlocks(gate.limits, 'opening')) return;
  if (target === 'open_latest_and_register' && ticketMemberLimitBlocks(gate.limits, 'registration')) return;
  const context = snapshot || phoneRegistrationSnapshot(gate.phone, layoutRevision, gate.now);
  if (target === 'register_current' && (!gate.canRegister || !phoneRegistrationMatches(context, gate.phone, layoutRevision, gate.now) ||
      (snapshot && (!gate.freshPicture || !sliderIsAvailable() || !sliderMatchesPicture(presentation.visiblePicture(), context) ||
        !sliderMatchesPicture(presentedPicture, context))))) {
    if (snapshot) logFailure('slider_submit_changed');
    notice = 'To pašu atvērto biļeti neizdevās apstiprināt; nekas netika pavilkts.';
    render();
    return;
  }
  const intent = { source: snapshot ? 'browser_slider' : 'browser_button', id: `ticket_${crypto.randomUUID()}`, target, createdAt: Date.now() };
  actionMeasurement = { id: intent.id, intentAt: performance.now(), priorPhoneObservation: phoneObservationKey(gate.phone) };
  clearActionTimingFields();
  if (target === 'register_current' && !snapshot) {
    clearTimeout(sliderCover?.timer);
    const duration = 3000;
    sliderCover = { region: context, actionId: intent.id, expiresAt: performance.now() + duration };
    sliderCover.timer = setTimeout(render, duration);
  }
  notice = '';
  // Block a second click in this page. A reload should recover only a request that could have been sent.
  request = intent;
  cancelGesture();
  render();
  const generation = recovery.generation, targetClient = client;
  let submitted = false;
  try {
    await targetClient.requestTicketActionV3({ actionId: intent.id, target, source: intent.source, reason: 'user_request',
      expectedInteractionRevision: target === 'register_current' ? context.contextRevision : '' }, () => {
      if (request?.id !== intent.id || targetClient !== client || !recovery.accepts(generation) ||
          !stateReady || document.hidden || stopped || cold.blocked || authRequired) throw new Error('action_submission_cancelled');
      rememberRequest(intent);
      submitted = true;
    });
  } catch (error) { requestFailed(intent, error, generation, submitted); }
}

function requestFailed(intent, error, generation, submitted = true) {
  if (request?.id !== intent.id) return;
  const receipt = currentAction() || currentCode();
  if (receipt) return;
  const message = String(error?.message || error);
  if (!submitted) {
    rememberRequest(null);
    if (/phone_control_context_changed/.test(message)) {
      notice = phoneViewChanged;
    } else if (/ticket_control_code_limit_blocked/.test(message)) {
      notice = 'Pieprasījums netika pieņemts. Pārbaudiet biļetes ierobežojumus.';
    } else {
      notice = 'Pieprasījums netika nosūtīts.';
    }
  } else if (!recovery.accepts(generation) || /connection|disconnect|timeout|timed out|network|socket|stopped/i.test(message)) {
    rememberRequest({ ...request, deliveryUncertain: true });
    fail('connection', 'command_delivery_uncertain', generation);
  } else {
    rememberRequest(null);
    // Refusals carry their allowlisted database reason; map it instead of blaming limits.
    if (/ticket_action_recovery_pending|phone_lane_busy|request_in_progress|(?:control_code|ticket_action|vivi_reauth)_in_progress/.test(message)) {
      notice = 'Tālrunis pabeidz iepriekšējo darbību. Mēģiniet vēlreiz, kad vadības atkal būs pieejamas.';
    } else if (/phone_control_context_changed/.test(message)) {
      notice = phoneViewChanged;
    } else if (/limit/.test(message)) {
      notice = 'Pieprasījums netika pieņemts. Pārbaudiet biļetes ierobežojumus.';
    } else {
      notice = 'Pieprasījums netika pieņemts. Pārbaudiet biļetes stāvokli un ierobežojumus.';
    }
    logFailure('command_rejected', error);
  }
  render();
}

/**
 * A generated code that this page never managed to present keeps the remembered
 * request pending even though its offer deadline has passed and the presentation
 * opportunity is gone forever. Retire exactly that witnessed request once its
 * witnessed offer deadline passes, disarm it locally and say so; the phone-side
 * cleanup and the database busy state keep their own owners. No acknowledgement,
 * close command or repeat submission here, and a missing row never retires
 * anything — the durable row alone proves the offer deadline.
 */
function retireExpiredCodeWait() {
  if (request?.target !== 'control_code' || presentation.frozen || codeCapture) return;
  const code = currentCode();
  // Carry the row's CURRENT offer deadline (a replacement offer must survive reload)
  // and mark that THIS session has actually seen the row. A deadline carried from a
  // previous session never retires anything during a row-less window: a replacement
  // offer may already be in flight, and the durable row alone proves which offer is live.
  if (code && code.requestId === request.id && code.resultExpiresAt &&
    (request.codeOfferExpiresAt !== code.resultExpiresAt || !request.codeOfferWitnessed)) {
    rememberRequest({ ...request, codeOfferExpiresAt: code.resultExpiresAt, codeOfferWitnessed: true });
  }
  const witnessed = code && code.requestId === request.id ? String(code.resultExpiresAt || '') :
    request.codeOfferWitnessed ? String(request.codeOfferExpiresAt ?? '') : '';
  const deadline = Date.parse(witnessed);
  // With neither a row nor an in-session witnessed deadline the durable row may simply
  // lag; only a witnessed deadline proves this presentation wait dead.
  if (!Number.isFinite(deadline) || deadline <= 0) return;
  // The control clock is a server-derived upper bound of the offer's own time base;
  // using it keeps a skewed device wall clock from retiring a still-valid offer
  // early. Without a usable clock, fall back to the wall clock.
  const now = Number.isFinite(currentTime()) ? currentTime() : Date.now();
  if (deadline > now) return;
  if (media.resultArm?.requestId === request.id) media.disarmResult();
  notice = 'Tālrunis izveidoja kodu, bet tas beidzās, pirms šī lapa to parādīja. Jaunu kodu varat pieprasīt, kad vadības atkal būs pieejamas.';
  rememberRequest(null);
}

// The scrim, panel and OK face are painted into the picture (SDR and HDR alike);
// this reports where the HTML dialog currently sits, as fractions of the picture.
function syncCodeDialogPaint() {
  const dialog = element('controlCodeDialog');
  if (dialog.hidden) return presentation.setDialog(null);
  const picture = elements.canvas.getBoundingClientRect();
  const fraction = (node) => {
    const r = node.getBoundingClientRect(), round = (n) => Math.round(n * 1e4) / 1e4;
    return { left: round((r.left - picture.left) / picture.width), top: round((r.top - picture.top) / picture.height),
      width: round(r.width / picture.width), height: round(r.height / picture.height) };
  };
  const panel = element('controlCodeForm');
  if (!(picture.width > 0 && picture.height > 0 && panel.offsetWidth)) return presentation.setDialog(null);
  presentation.setDialog({ panel: { ...fraction(panel), radius: Math.round(9 / picture.width * 1e4) / 1e4 },
    ok: { ...fraction(element('controlCodeSubmit')), enabled: !element('controlCodeSubmit').disabled } });
}

function closeCodeDialog() {
  if (codeArmPending && request?.id !== codeArmPending.id) { codeArmPending = null; media.disarmResult(); }
  element('controlCodeDigits').blur();
  element('controlCodeDialog').hidden = true;
  document.body.classList.remove('code-dialog-open');
  if (codeDialogScrollY !== null) {
    const scrollY = codeDialogScrollY;
    codeDialogScrollY = null;
    document.body.style.removeProperty('--ticket-dialog-page-top');
    window.scrollTo({ top: scrollY, behavior: 'instant' });
  }
  element('controlCodeDigits').value = '';
  layout();
  syncCodeDialogPaint();
}

function openCodeDialog() {
  if (!gates().canCode || codeDialogScrollY !== null) return;
  cancelGesture();
  codeDialogViewport = { width: document.scrollingElement.clientWidth,
    height: document.querySelector('.stage').getBoundingClientRect().height };
  codeDialogScrollY = window.scrollY;
  document.body.style.setProperty('--ticket-dialog-scrollbar-width', `${Math.max(0, window.innerWidth - document.scrollingElement.clientWidth)}px`);
  element('controlCodeError').textContent = '';
  element('controlCodeDialog').hidden = false;
  document.body.classList.add('code-dialog-open');
  layout();
  element('controlCodeDigits').focus({ preventScroll: true });
  render();
  syncCodeDialogPaint();
}

function updateCodeSubmit() {
  element('controlCodeSubmit').disabled = !gates().canCode || !/^\d{2,8}$/.test(element('controlCodeDigits').value);
  syncCodeDialogPaint();
}

async function submitCode(event) {
  event.preventDefault();
  const gate = gates(), digits = element('controlCodeDigits').value;
  if (!/^\d{2,8}$/.test(digits)) return;
  if (!gate.canCode) {
    // The OK button was enabled at click time and the gate flipped before this
    // handler ran (typically a background recovery borrowing the phone lane).
    // Never leave a valid entry silently dead in the open dialog.
    element('controlCodeError').textContent = t(
      gate.busy || phoneControlRecoveryPending(gate.phone)
        ? 'Tālrunis pabeidz iepriekšējo darbību. Mēģiniet vēlreiz, kad vadības atkal būs pieejamas.'
        : !phoneControlReady(gate.phone, gate.now)
          ? phoneViewChanged
          : 'Pieprasījums netika nosūtīts. Mēģiniet vēlreiz.');
    render();
    return;
  }
  const context = gate.phone.contextRevision;
  const intent = { id: `control_code_${crypto.randomUUID()}`, target: 'control_code', createdAt: Date.now() };
  codeMeasurement = { id: intent.id, intentAt: performance.now() };
  document.body.dataset.ticketMeasuredCodeRequestId = intent.id;
  document.body.dataset.ticketCodeIntentEpochMillis = String(performance.timeOrigin + codeMeasurement.intentAt);
  for (const key of ['ticketCodePresentedEpochMillis', 'ticketCodePresentedElapsedMillis']) delete document.body.dataset[key];
  const generation = recovery.generation, targetClient = client;
  const pending = { id: intent.id };
  codeArmPending = pending;
  notice = '';
  render();
  let submitted = false;
  try {
    const arm = await media.armResult(intent.id);
    await targetClient.requestControlCode(digits, context, () => {
      media.requireResultArm(arm);
      if (codeArmPending !== pending || !recovery.accepts(generation) || targetClient !== client ||
        document.hidden || !stateReady || cold.blocked || !trialActionsAllowed()) {
        throw new Error('result_submission_cancelled');
      }
      if (phoneControlRecoveryPending(state?.phoneControlState)) {
        throw new Error('ticket_action_recovery_pending');
      }
      if (!phoneControlReady(state?.phoneControlState, currentTime()) ||
        state.phoneControlState.contextRevision !== context) {
        throw new Error('phone_control_context_changed');
      }
      if (ticketMemberLimitBlocks(state?.memberLimits, 'control_code')) {
        throw new Error('ticket_control_code_limit_blocked');
      }
      rememberRequest(intent);
      submitted = true;
      closeCodeDialog();
      window.scrollTo({ top: 0, behavior: 'instant' });
    }, intent.id);
  } catch (error) {
    if (submitted) requestFailed(intent, error, generation);
    else {
      if (media.resultArm?.requestId === intent.id) media.disarmResult();
      const message = String(error?.message || error);
      if (/ticket_action_recovery_pending/.test(message)) {
        notice = 'Tālrunis pabeidz iepriekšējo darbību. Mēģiniet vēlreiz, kad vadības atkal būs pieejamas.';
      } else if (/phone_control_context_changed/.test(message)) {
        notice = phoneViewChanged;
      } else if (/ticket_control_code_limit_blocked/.test(message)) {
        notice = 'Pieprasījums netika pieņemts. Pārbaudiet biļetes ierobežojumus.';
      } else {
        notice = 'Pieprasījums netika nosūtīts. Mēģiniet vēlreiz.';
      }
    }
  } finally {
    if (codeArmPending === pending) codeArmPending = null;
    render();
  }
}

function rearmResult() {
  if (request?.target !== 'control_code' || presentation.frozen?.displayed || !media.resultCapable()) return;
  const code = currentCode();
  if (code && isTerminal(code.status) && !code.captureRequired) return;
  void media.armResult(request.id).catch(() => {});
}

function resultIsCurrent(candidate) {
  const current = currentCode();
  if (!stateReady || document.hidden || !current || closedCodes.has(candidate.requestId) ||
    current.requestId !== candidate.requestId || current.status !== 'succeeded' || !current.captureRequired) return false;
  const held = presentation.frozen;
  if (held?.displayed && held.requestId === candidate.requestId && held.revision === candidate.resultMarkerRevision) {
    return !presentation.resultExpired() && media.serverNow() < held.ackDeadline;
  }
  return current.resultMarkerRevision === candidate.resultMarkerRevision &&
    exactResultMatches(current, candidate.resultFrameEpoch, candidate.resultMinFrameSequence);
}

async function captureResult() {
  const shown = presentation.frozen;
  const code = shown?.displayed ? shown.request : currentCode();
  if (codeCapture || !code || !resultIsCurrent(code)) return;
  if (shown && (!shown.displayed || shown.requestId !== code.requestId || shown.revision !== code.resultMarkerRevision)) return;
  const generation = recovery.generation;
  const capture = { requestId: code.requestId, generation };
  codeCapture = capture;
  try {
    if (!shown && !await presentation.presentResult(code, resultIsCurrent)) return;
    if (!recovery.accepts(generation)) return;
    if (!resultIsCurrent(code)) { presentation.closeResult(); return; }
    const held = presentation.frozen;
    if (!held.ackAttempted && media.age(held.metadata) > MAX_PICTURE_AGE_MS) { presentation.closeResult(); return; }
    if (held.displayed && codeMeasurement?.id === code.requestId && codeMeasurement.presentedAt == null) {
      codeMeasurement.presentedAt = performance.now();
      document.body.dataset.ticketCodePresentedEpochMillis = String(performance.timeOrigin + codeMeasurement.presentedAt);
      document.body.dataset.ticketCodePresentedElapsedMillis = String(Math.round(codeMeasurement.presentedAt - codeMeasurement.intentAt));
    }
    held.ackAttempted = true;
    await client.confirmControlCodeBrowserCapture(code.requestId, code.resultFrameEpoch,
      code.resultMinFrameSequence, code.resultMarkerRevision, 'exact_phone_result_picture_presented');
    if (media.resultArm?.requestId === code.requestId) media.disarmResult();
  } catch (error) {
    if (!recovery.accepts(generation)) return;
    // An acknowledgement can race a refreshed marker. Never acknowledge a
    // replacement using the old picture, and never repeat the physical request.
    const message = String(error?.message || error);
    if (/result_marker_mismatch|result_expired|result_session_mismatch/.test(message)) presentation.closeResult();
    else fail('connection', 'result_acknowledgement_uncertain', generation);
  } finally { if (codeCapture === capture) codeCapture = null; render(); }
}

function dismissCode() {
  const id = presentation.frozen?.requestId || currentCode()?.requestId;
  if (id) {
    const generation = recovery.generation;
    closedCodes.add(id);
    void client?.closeControlCode(id, 'browser_closed').catch(() => fail('connection', 'result_close_delivery_failed', generation));
  }
  presentation.closeResult();
  media.disarmResult();
  if (request?.id === id) rememberRequest(null);
  render();
}

function discardResult() {
  const id = presentation.frozen?.requestId || request?.target === 'control_code' && request.id;
  if (id) closedCodes.add(id);
  presentation.closeResult();
  media.disarmResult();
  if (request?.id === id) rememberRequest(null);
}

function expireResult() {
  if (presentation.resultExpired()) dismissCode();
}

async function saveHDR(enabled, boost = view.boost) {
  if (!client || !stateReady || view.savingHDR) return;
  const generation = recovery.generation;
  const targetClient = client;
  view.savingHDR = true;
  hdrChoice = { enabled, boost };
  notice = '';
  try {
    if (enabled !== view.hdr) await targetClient.setHDRPreference(enabled);
    if (!recovery.accepts(generation)) return;
    if (boost !== view.boost) await targetClient.setHDRDisplayBoost(boost);
    if (!recovery.accepts(generation)) return;
    view.hdr = enabled;
    view.boost = boost;
    presentation.setPreference(enabled, boost);
  } catch { if (recovery.accepts(generation)) { hdrChoice = null; notice = 'Iestatījumu neizdevās saglabāt.'; } }
  finally { if (recovery.accepts(generation)) view.savingHDR = false; render(); }
}

function loadSDK(signal) {
  if (window.TicketSpacetime) return Promise.resolve(window.TicketSpacetime);
  return new Promise((resolve, reject) => {
    const script = document.createElement('script');
    const finish = (error) => {
      script.onload = script.onerror = null;
      signal.removeEventListener('abort', abort);
      if (error) { script.remove(); reject(error); }
      else resolve(window.TicketSpacetime);
    };
    const abort = () => finish(new Error('SDK loading cancelled'));
    script.src = `/static/spacetime-client.js?v=${encodeURIComponent(cfg.assetVersion)}`;
    script.onload = () => finish(window.TicketSpacetime ? null : new Error('SDK unavailable'));
    script.onerror = () => finish(new Error('SDK unavailable'));
    signal.addEventListener('abort', abort, { once: true });
    if (signal.aborted) abort();
    else document.head.appendChild(script);
  });
}

function readSession(signal) {
  if (signal.aborted) return Promise.reject(new Error('Session loading cancelled'));
  if (!sessionRead) {
    let early = window.TICKET_EARLY_SESSION;
    delete window.TICKET_EARLY_SESSION;
    if (early) {
      window.removeEventListener('pagehide', early.cancel);
      document.removeEventListener('visibilitychange', early.onVisibility);
      if (early.controller.signal.aborted || performance.now() - early.startedAt >= 3000) {
        early.cancel();
        early = null;
      }
    }
    const current = { controller: new AbortController(), consumers: 0 };
    current.promise = fetchSession(current.controller.signal, early).finally(() => {
      if (sessionRead === current) sessionRead = null;
    });
    sessionRead = current;
  }
  const current = sessionRead;
  current.consumers++;
  return new Promise((resolve, reject) => {
    let settled = false;
    const finish = (callback, value) => {
      if (settled) return;
      settled = true;
      signal.removeEventListener('abort', abort);
      current.consumers--;
      callback(value);
    };
    const abort = () => {
      if (sessionRead === current) sessionRead = null;
      finish(reject, new Error('Session loading cancelled'));
      if (current.consumers === 0) current.controller.abort();
    };
    signal.addEventListener('abort', abort, { once: true });
    current.promise.then(value => finish(resolve, value), error => finish(reject, error));
  });
}

function reloadForVersion(version) {
  if (typeof version === 'string' && version && version !== cfg.pageVersion) pendingVersion = version;
  if (!pendingVersion || document.hidden || navigator.onLine === false) return false;
  pendingVersion = '';
  stopped = true;
  location.reload();
  return true;
}

async function fetchSession(signal, early, accessOnly = false) {
  if (early) signal.addEventListener('abort', early.cancel, { once: true });
  const projection = accessOnly ? 'access' : 'viewer';
  const response = await (early?.response ?? fetch(`/api/v1/auth/session?projection=${projection}`, { cache: 'no-store', signal }));
  if (response.status === 401 || response.status === 403) {
    const body = await response.json().catch(() => ({}));
    const error = new Error('session_unavailable');
    error.authRequired = true;
    error.sessionExpired = response.status === 401;
    error.accessPaused = body.error === 'access_paused';
    if (error.accessPaused) cfg.pauseMessage = body.pauseMessage || '';
    error.accessRemoved = body.error === 'not_member';
    throw error;
  }
  const auth = await response.json();
  if (!response.ok || !auth.ok || (!accessOnly && !auth.spacetime?.token)) {
    const error = new Error('session_unavailable');
    error.authRequired = Boolean(auth.spacetime?.authRequired);
    throw error;
  }
  const normalize = value => String(value || '').trim().toLowerCase();
  const actor = auth.actorId || auth.email, originalActor = cfg.actorId || cfg.email;
  if ((actor && originalActor && normalize(actor) !== normalize(originalActor)) ||
    (auth.accountScopeId && cfg.accountScopeId && auth.accountScopeId !== cfg.accountScopeId) ||
    (auth.sessionId && cfg.sessionId && auth.sessionId !== cfg.sessionId)) {
    const error = new Error('session_changed');
    error.authRequired = error.sessionChanged = true;
    throw error;
  }
  reloadForVersion(auth.serverVersion);
  return auth;
}

let accessCheckPending = false, accessCheckController = null, nextAccessCheck = Date.now() + 30000;
async function checkAccess() {
  if (stopped || document.hidden || accessCheckPending) return;
  accessCheckPending = true;
  accessCheckController = new AbortController();
  nextAccessCheck = Date.now() + 30000;
  try {
    const signal = AbortSignal.any([accessCheckController.signal, AbortSignal.timeout(10000)]);
    await (sessionRead ? readSession(signal) : fetchSession(signal, null, true));
  } catch (error) {
    if (error.sessionChanged || error.sessionExpired) {
      handleAuthFailure(error);
      render();
    } else if (error.accessPaused || error.accessRemoved) showPaused(!error.accessPaused);
  } finally { accessCheckPending = false; accessCheckController = null; }
}

function showPaused(recheck = false) {
  if (document.getElementById('accessPausedPage')) return;
  stopped = true;
  authRequired = true;
  recovery.suspend(performance.now());
  videoRecovery.suspend(performance.now());
  discardResult();
  presentation.clearForColdRestart();
  document.documentElement.dataset.accessPaused = 'true';
  const page = document.createElement('main');
  page.id = 'accessPausedPage';
  page.innerHTML = '<div id="pausedLanguage"></div><p id="pausedMessage" role="status"></p><p id="pausedCustom"></p><p id="pausedDetail"></p><a id="pausedSignIn" hidden></a>';
  document.body.append(page);
  mountLanguage(page.querySelector('#pausedLanguage'));
  const message = page.querySelector('#pausedMessage'), detail = page.querySelector('#pausedDetail'), signIn = page.querySelector('#pausedSignIn');
  let status = cfg.accessRemoved ? 'removed' : cfg.accessUnavailable || recheck ? 'unavailable' : 'paused', checking = false;
  const renderPaused = () => {
    message.textContent = t(status === 'removed' ? 'Tava piekļuve ir noņemta.' : status === 'expired' ? 'Tava sesija ir beigusies.' : status === 'unavailable' ? 'Piekļuvi pašlaik nevar pārbaudīt. Mēģināsim vēlreiz.' : 'Tava Ticket piekļuve ir apturēta. Lūdz biļetes īpašniekam vai administratoram atjaunot piekļuvi. Tu joprojām esi pierakstījies.');
    page.querySelector('#pausedCustom').textContent = status === 'paused' ? cfg.pauseMessage || '' : '';
    detail.textContent = status === 'offline' ? t('Neizdevās pārbaudīt piekļuvi. Mēģināsim vēlreiz.') : '';
    signIn.hidden = status !== 'expired';
    signIn.textContent = t('Pierakstīties');
  };
  signIn.href = `/api/v1/auth/start?returnTo=${encodeURIComponent(location.pathname + location.search)}`;
  document.addEventListener('ticket:language', renderPaused);
  const check = async () => {
    if (document.hidden || checking || status === 'expired' || status === 'removed') return;
    checking = true;
    try {
      const response = await fetch('/api/v1/auth/session?projection=access', { cache: 'no-store', signal: AbortSignal.timeout(10000) });
      if (response.ok) { location.reload(); return; }
      const body = await response.json().catch(() => ({}));
      if (body.error === 'access_paused') cfg.pauseMessage = body.pauseMessage || '';
      status = response.status === 401 ? 'expired' : response.status === 403 && body.error === 'not_member' ? 'removed' : response.status === 403 && body.error === 'access_paused' ? 'paused' : status === 'unavailable' ? 'unavailable' : 'offline';
    } catch { if (status !== 'unavailable') status = 'offline'; }
    finally { checking = false; renderPaused(); }
  };
  document.addEventListener('visibilitychange', () => { if (!document.hidden) void check(); });
  setInterval(() => void check(), 30000);
  renderPaused();
  if (recheck) void check();
}

async function connectMedia(generation) {
  const controller = new AbortController();
  mediaAttemptAbort = controller;
  let opening = takeEarlyVideo();
  try {
    if (!opening || opening.socket.readyState >= 2) opening = prepareVideo(cfg);
    controller.signal.addEventListener('abort', () => opening?.socket.close(), { once: true });
    await readSession(controller.signal);
    if (!videoRecovery.accepts(generation) || stopped || authRequired || cold.blocked || trialMediaPaused()) return;
    startup.connect();
    media.open(opening, generation);
    opening = null;
  } catch (error) { fail('media', 'video_setup_failed', generation, error); }
  finally { opening?.socket.close(); }
}

function disconnectMedia() {
  mediaAttemptAbort?.abort();
  mediaAttemptAbort = null;
  media.close();
  closeEarlyVideo();
}

async function connect(generation) {
  markControlStartup('controlConnectStartedAtMillis');
  const controller = new AbortController();
  attemptAbort = controller;
  try {
    const [sdk, auth] = await Promise.all([
      loadSDK(controller.signal).then(value => { markControlStartup('controlScriptReadyAtMillis'); return value; }),
      readSession(controller.signal).then(value => { markControlStartup('controlSessionReadyAtMillis'); return value; })
    ]);
    if (!recovery.accepts(generation) || stopped) return;
    authRequired = false;
    client = sdk.create({ ...cfg.spacetime, token: (auth.spacetime.token), ticketId: cfg.ticketId,
      backendId: cfg.backendId, sessionId: cfg.sessionId, email: cfg.email, actorId: cfg.actorId, accountScopeId: cfg.accountScopeId,
      automaticReconnect: false, viewerStartup: true }, {
      onState: (next) => {
        if (!recovery.accepts(generation)) return;
        const previousAction = currentAction();
        state = next;
        // Only a terminal outcome witnessed for this request can retire its local wait.
        if (previousAction && isTerminal(previousAction.status) && !currentAction()) rememberRequest(null);
        const phone = next.phoneControlState;
        if (phone && !document.body.dataset.controlFirstPhoneRowAtMillis) {
          markControlStartup('controlFirstPhoneRowAtMillis');
          Object.assign(document.body.dataset, { controlFirstPhoneUpdatedAt: String(phone.updatedAt || ''),
            controlFirstPhoneBusy: String(phone.busy), controlFirstPhoneReason: String(phone.reason || '') });
        }
        if (phone?.ready && !phone.busy && !document.body.dataset.controlFirstReadyPhoneRowAtMillis) {
          markControlStartup('controlFirstReadyPhoneRowAtMillis');
          document.body.dataset.controlFirstReadyPhoneUpdatedAt = String(phone.updatedAt || '');
        }
        // Unknown/busy observations do not prove that ViVi has recovered.
        if (!next.phoneControlState?.busy) {
          view.attention = viviAttention[next.phoneControlState?.view] ?? view.attention;
        }
        cold.update(next.streamDesired);
        if (!recovery.accepts(generation)) return;
        if (hdrChoice && next.memberHDR?.enabled === hdrChoice.enabled &&
          next.memberHDRBoost?.selectedDisplayBoost === hdrChoice.boost) hdrChoice = null;
        if (stateReady && !view.savingHDR && !hdrChoice) {
          if (next.memberHDR) view.hdr = next.memberHDR.enabled;
          if (next.memberHDRBoost?.accountProjectionAvailable) view.boost = next.memberHDRBoost.selectedDisplayBoost;
          presentation.setPreference(view.hdr, view.boost);
        }
        render();
        void captureResult();
      },
      onSnapshotApplied: () => {
        if (!recovery.accepts(generation)) return;
        stateReady = true;
        lastFocusAt = -Infinity;
        lastClockRefreshAt = 0;
        render();
      },
      onStatus: (status, error) => {
        if (!recovery.accepts(generation)) return;
        // Socket-level loss tears down immediately. A single failed reducer call
        // (heartbeat, limit refresh) leaves the socket healthy and the tick already
        // retries it on its own cadence; tearing down here turned one slow reducer
        // into a full control outage.
        if (['offline', 'reconnecting', 'subscription_failed'].includes(status)) fail('connection', `database_${status}`, generation, error);
      }
    });
    client.connect();
  } catch (error) { fail('connection', 'connection_setup_failed', generation, error); }
}

function reconnect() {
  recovery.wake(performance.now());
  videoRecovery.wake(performance.now());
  tick();
}

function disconnect() {
  attemptAbort?.abort();
  attemptAbort = null;
  client?.close();
  client = null;
  stateReady = false;
  codeCapture = null;
  presentation.clearResultCandidate();
  if (presentation.frozen?.presenting) presentation.closeResult();
  if (codeArmPending && request?.id !== codeArmPending.id) media.disarmResult();
  codeArmPending = null;
  view.savingHDR = false;
  hdrChoice = null;
  cancelGesture();
}

function tick() {
  expireResult();
  if (stopped || document.hidden) { lastPresentationTickAt = 0; return; }
  const wallNow = Date.now();
  if (!hdrReturnPending && lastPresentationTickAt && wallNow - lastPresentationTickAt > 1000) {
    rememberForegroundDeparture();
    resumePresentation();
  }
  lastPresentationTickAt = wallNow;
  const now = performance.now();
  trial?.tick();
  flushFailures();
  frameSilence.step(now, !cold.blocked && !trialMediaPaused());
  if (!cold.blocked && !trialMediaPaused()) media.tick();
  recovery.step(now, stateReady && !authRequired);
  if (!cold.blocked && !authRequired && !trialMediaPaused()) {
    const picture = presentation.latest?.metadata;
    const age = media.age(picture, now);
    const healthy = !media.failed && age <= MAX_PICTURE_AGE_MS;
    if (videoRecovery.phase === 'live' && !healthy) {
      logFailure('video_freshness_lost', undefined, { mediaFailed: media.failed, hasPicture: Boolean(picture), hasClock: Boolean(media.clock),
        presentationState: viewerPictureState(), receiptSilenceMillis: Math.min(120000, Math.round(frameSilence.elapsed)),
        ...(Number.isFinite(age) ? { mediaAgeMillis: Math.min(120000, Math.max(0, Math.round(age))) } : {}) });
    }
    videoRecovery.step(now, healthy);
  }
  if (stateReady && !cold.blocked && now - lastFocusAt > 15000) {
    lastFocusAt = now;
    client.heartbeat(Boolean(media.socket), 'browser_stream_heartbeat');
  }
  if (stateReady && now - lastClockRefreshAt > 20000) {
    lastClockRefreshAt = now;
    // A single failed periodic refresh only degrades the freshness gates; the next
    // tick retries it. Tearing the connection down here recycled healthy sockets on
    // one slow reducer call. Only the fixed error category leaves the browser.
    const generation = recovery.generation;
    void client.refreshLimitState().catch(error => {
      if (recovery.generation !== generation) return;
      logFailure('database_clock_refresh_failed', error);
    });
  }
  render();
  void captureResult();
}

element('activateTicket').addEventListener('click', () => void submitAction('register_current'));
element('requestTicketReset').addEventListener('click', () => void submitAction('open_latest_unactivated'));
element('requestTicketResetAndActivate').addEventListener('click', () => void submitAction('open_latest_and_register'));
const slider = element('ticketLocalRegisterSlider');
slider.style.touchAction = 'pan-y';
slider.addEventListener('pointerdown', (event) => {
  if (gesture || !event.isPrimary) return;
  const gate = gates();
  if (!gate.canRegister || slider.disabled || event.button !== 0) return;
  const bounds = slider.getBoundingClientRect();
  gesture = { pointerId: event.pointerId, x: event.clientX, y: event.clientY, horizontal: false,
    travel: Math.max(0, bounds.width - bounds.height),
    snapshot: phoneRegistrationSnapshot(gate.phone, layoutRevision, gate.now) };
  slider.setPointerCapture(event.pointerId);
  renderSlider(gate);
});
slider.addEventListener('pointermove', (event) => {
  if (!gesture || gesture.pointerId !== event.pointerId) return;
  const dx = event.clientX - gesture.x, dy = event.clientY - gesture.y;
  // Returning toward the start must not reclassify an established drag as scrolling.
  gesture.horizontal ||= dx >= 8 && dx > Math.abs(dy);
  if (!gesture.horizontal && Math.abs(dy) >= 8 && Math.abs(dy) >= Math.abs(dx)) { cancelGesture(); renderSlider(gates()); return; }
  const offset = Math.min(gesture.travel, Math.max(0, dx));
  gesture.offset = gesture.travel ? offset / gesture.travel : 0;
  renderSlider(gates());
});
slider.addEventListener('pointerup', (event) => {
  const current = gesture;
  if (!current || current.pointerId !== event.pointerId) return;
  // A layout change can reach pointerup before the resize observer runs.
  layout();
  if (gesture !== current) return;
  cancelGesture();
  renderSlider(gates());
  const dx = event.clientX - current.x, dy = event.clientY - current.y;
  if (dx >= 8 && Math.abs(dy) < dx) void submitAction('register_current', current.snapshot);
});
function cancelSliderPointer(event) {
  if (gesture?.pointerId !== event.pointerId) return;
  cancelGesture(true, 'slider_pointer_cancelled');
  renderSlider(gates());
}
slider.addEventListener('pointercancel', cancelSliderPointer);
slider.addEventListener('lostpointercapture', cancelSliderPointer);
const activateSlider = () => {
  const snapshot = phoneRegistrationSnapshot(state?.phoneControlState, layoutRevision, currentTime());
  if (!slider.disabled && snapshot) return submitAction('register_current', snapshot);
};
slider.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault();
    if (!event.repeat) void activateSlider();
  }
});
slider.addEventListener('click', (event) => {
  if (event.detail === 0) void activateSlider();
});
for (const id of ['requestControlCode', 'controlCodeHotspot']) element(id).addEventListener('click', openCodeDialog);
element('controlCodeDialogClose').addEventListener('click', closeCodeDialog);
element('controlCodeDigits').addEventListener('input', updateCodeSubmit);
element('controlCodeForm').addEventListener('submit', (event) => void submitCode(event));
element('closeControlCodeResult').addEventListener('click', dismissCode);
element('startStream').addEventListener('click', reconnect);
element('recoverySignIn').href = trialState?.authUrl || `/api/v1/auth/start?returnTo=${encodeURIComponent(location.pathname + location.search)}`;
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && !element('controlCodeDialog').hidden) closeCodeDialog();
});
window.addEventListener('resize', layout);
window.addEventListener('orientationchange', () => { codeDialogViewport = null; layout(); });
const stageResize = new ResizeObserver(layout);
stageResize.observe(document.querySelector('.stage'));
stageResize.observe(document.querySelector('.stage-page'));
window.visualViewport?.addEventListener('resize', layout);
window.visualViewport?.addEventListener('scroll', () => {
  if (codeDialogScrollY !== null) layout();
});
window.addEventListener('scroll', () => {
  cancelGesture();
  document.body.classList.toggle('details-visible', (codeDialogScrollY ?? window.scrollY) > 80);
  renderSlider(gates());
}, { passive: true });
void Promise.all([
  document.fonts.load('600 42px TicketSlider', 'Reģistrēt biļeti'),
  document.fonts.load('320 35px TicketSlider', 'Pavelc, lai apstiprinātu')
]).then(() => {
  markControlStartup('controlFontsReadyAtMillis');
  if (gesture?.horizontal) presentation.repaintSlider();
})
  .catch(() => { /* The canvas font stack already supplies a fallback. */ });
function rememberForegroundDeparture() {
  hdrReturnPending = true;
  presentation.cancelHDRRecovery();
  cancelGesture();
}
function resumePresentation() {
  expireResult();
  if (!document.hidden) layout();
  const wallNow = Date.now();
  const missedTick = lastPresentationTickAt && wallNow - lastPresentationTickAt > 1000;
  const foregroundReturn = !document.hidden && (hdrReturnPending || missedTick);
  // The device can sleep while performance.now() stands still. Recalibrate on this socket.
  if (!document.hidden && missedTick) media.resetClock();
  if (foregroundReturn) hdrReturnPending = false;
  lastPresentationTickAt = document.hidden ? 0 : wallNow;
  presentation.setVisible(!document.hidden && !trialMediaPaused(), { foregroundReturn });
}
window.addEventListener('blur', rememberForegroundDeparture);
window.addEventListener('focus', () => {
  if (stopped || document.hidden) return;
  resumePresentation();
  render();
});
document.addEventListener('visibilitychange', () => {
  cancelGesture();
  renderSlider(gates());
  if (document.hidden) rememberForegroundDeparture();
  resumePresentation();
  if (document.hidden) { accessCheckController?.abort(); suspendPage('visibility_hidden'); }
  else { resumeVisible(); void checkAccess(); }
});
function resumeVisible() {
  if (stopped || document.hidden || reloadForVersion()) return;
  cold.resume();
  recovery.wake(performance.now());
  videoRecovery.wake(performance.now());
  lastClockRefreshAt = 0;
  tick();
}
window.addEventListener('online', resumeVisible);
window.addEventListener('offline', () => {
  fail('connection', 'network_offline');
  fail('media', 'network_offline', videoRecovery.generation);
});
window.addEventListener('error', (event) => logFailure('browser_error', event.error || event.message));
window.addEventListener('unhandledrejection', (event) => logFailure('unhandled_rejection', event.reason));
function suspendPage(reason) {
  const data = document.body.dataset;
  data.streamLastSuspendReason = reason;
  if (reason === 'visibility_hidden') data.streamVisibilitySuspendCount = String(Number(data.streamVisibilitySuspendCount || 0) + 1);
  const now = performance.now();
  frameSilence.step(now, false);
  recovery.suspend(now);
  videoRecovery.suspend(now);
}
window.addEventListener('pagehide', (event) => {
  rememberForegroundDeparture();
  presentation.setVisible(false);
  startup.flush();
  suspendPage(event.persisted ? 'pagehide_cached' : 'pagehide_departure');
  if (!event.persisted) { stopped = true; clearInterval(ticker); clearTimeout(sliderCover?.timer); stageResize.disconnect(); presentation.dispose(); }
});
window.addEventListener('pageshow', (event) => {
  layout();
  if (event.persisted) {
    stopped = false;
    renderSlider(gates());
    resumePresentation();
    resumeVisible();
  }
});
reducedMotion.addEventListener('change', () => renderSlider(gates()));
window.matchMedia('(dynamic-range: high)').addEventListener('change', () => {
  if (view.hdr) presentation.recoverHDR();
});

const bootstrap = cfg.experimentalMediaBootstrap;
function updateTrialPresentation() {
  if (!trialActionsAllowed()) cancelGesture();
  if (trialMediaPaused()) {
    frameSilence.step(performance.now(), false);
    videoRecovery.suspend(performance.now());
    presentation.setVisible(false);
  } else if (!document.hidden) {
    presentation.setVisible(true);
    videoRecovery.wake(performance.now());
  }
  render();
}
const trial = mountTrial(element('ticketTrialMount'), trialState, next => { trialState = next; updateTrialPresentation(); });
mountTicketGuides(element(trialState ? 'trialGuidesMount' : 'installTicketMount'), {
  ticketURL: trialState?.inviteUrl || '', continueURL: trialState?.authUrl || '',
  invitation: Boolean(trialState),
  onOpen: () => { if (trialState) { trialGuideOpen = true; updateTrialPresentation(); } },
  onClose: () => { if (trialState) { trialGuideOpen = false; updateTrialPresentation(); } }
});
if (cfg.registrationComplete && !trialState) showRegistrationComplete(element('ticketTrialMount'));
view.hdr = Boolean(bootstrap?.preferenceKnown && bootstrap.enabled);
view.boost = Number(bootstrap?.capability?.selectedDisplayBoost || 4);
layout();
presentation.setPreference(view.hdr, view.boost);
const ticker = setInterval(tick, 250);
setInterval(() => { if (Date.now() >= nextAccessCheck) void checkAccess(); }, 30000);
if (cfg.accessPaused || cfg.accessUnavailable || cfg.accessRemoved) showPaused();
else if (cfg.authenticated) tick();
else location.assign(`/api/v1/auth/start?returnTo=${encodeURIComponent(location.pathname + location.search)}`);
