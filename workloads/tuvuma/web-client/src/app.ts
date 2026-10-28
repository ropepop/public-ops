import { html, reactive } from '@arrow-js/core';
import L from 'leaflet';
import {caseInterface} from './cases';
import {genders,orientations,choices,labelFields,labelSummary,labelMatch,type Labels} from './labels';
import 'leaflet/dist/leaflet.css';
import './style.css';
import { translate, type Language, type TranslationKey } from './i18n';
import { localFields, nextMeeting, meetingDay, meetingTimestamp } from './meeting-time';

type Profile = Labels & { id: string; name: string; age: number; bio: string; interests: string[]; language: Language; lat: number; lng: number; locationSet: boolean; locationSource?: '' | 'device' | 'city' | 'map'; locationUpdatedAt?: number; lastSeen: number; photos: string[]; account: boolean };
type Conversation = { id: string; profile: Profile; unread: number; lastMessage: string; lastAt: number; photoConsent: boolean; myPhotoConsent: boolean };
type Message = { id: string; sender: string; recipient: string; text: string; mediaId?: string; lat?: number; lng?: number; createdAt: number;removed?:boolean };
type Place = { id: string; owner: string; title: string; description: string; lat: number; lng: number };
type Gathering = Place & { startsAt: number; joined: boolean; memberCount: number };
type Report = { id: string; target: string; reason: string; createdAt: number; resolved?: boolean };
type OwnMedia = { id: string; private: boolean; pending: boolean; approved: boolean };
type Snapshot = { me: Profile | null; profiles: Profile[]; conversations: Conversation[]; messages: Message[]; conversationProfile: Profile | null; photoConsent: boolean; myPhotoConsent: boolean; places: Place[]; gatherings: Gathering[]; favorites: string[]; blocked: (Profile | string)[]; reports: Report[]; suspendedProfiles: { id: string; name: string }[]; ownMedia: OwnMedia[]; pendingMedia: { id: string; owner: string; createdAt: number }[]; admin: boolean };
type Pane = '' | 'profile' | 'edit' | 'chats' | 'chat' | 'filters' | 'location' | 'places' | 'gatherings' | 'newPlace' | 'newGathering' | 'settings' | 'more' | 'report' | 'moderation' | 'activity';
const empty: Snapshot = { me: null, profiles: [], conversations: [], messages: [], conversationProfile: null, photoConsent: false, myPhotoConsent: false, places: [], gatherings: [], favorites: [], blocked: [], reports: [], suspendedProfiles: [], ownMedia: [], pendingMedia: [], admin: false };
const savedLanguage = localStorage.getItem('tuvuma-language');
const s = reactive({ lang: (['lv', 'en', 'ru'].includes(savedLanguage || '') ? savedLanguage : 'lv') as Language, ready: false, authenticated: false, authEnabled: false, busy: false, locating: false, connected: true, error: '' as '' | TranslationKey, notice: '', pane: '' as Pane, selected: '', snap: empty, filter: 'everyone', photosOnly: false, minAge: 18, maxAge: 99, interests: '', compact: false, mapError: false, uploading: false, historyExhausted: false, restricted:false, genderFilters:[] as string[],orientationFilters:[] as string[],genderUndisclosed:false,orientationUndisclosed:false });
const t = (key: TranslationKey) => translate(key, s.lang);
const cases=caseInterface({language:()=>s.lang,api,error,changed:refresh,restricted:()=>s.restricted,deleteAccount:deleteOwnAccount,restores:()=>s.snap.suspendedProfiles});
async function deleteOwnAccount(){if(confirm(t('deleteConfirm'))&&await action('deleteAccount')){s.snap=empty;s.authenticated=false;s.restricted=false;cases.reset();close();}}
let requestSequence = 0;
let locationSequence = 0;
let entryLocation: Promise<{lat:number;lng:number}|undefined> | undefined;
let lastVisibleRefresh=Date.now(),refreshingLocation=false;
let refreshTimer: ReturnType<typeof setTimeout> | undefined;
let noticeTimer: ReturnType<typeof setTimeout> | undefined;
let reportContext={kind:'profile',resourceId:'',target:''},reportMessages:Message[]=[],reportPhotos:string[]=[];
function startReport(kind:string,target:string,resourceId=target){reportContext={kind,target,resourceId};reportMessages=s.snap.messages.filter(message=>message.sender===target&&message.recipient===own()?.id);reportPhotos=currentProfile()?.id===target?[...(currentProfile()?.photos||[])]:[];open('report',target);}
let messageAttempt: { target: string; text: string; nonce: string } | undefined;
let sheetOpener: HTMLElement | null = null;
let pendingCenter = { lat: 56.9496, lng: 24.1052 };
let creationMap: L.Map | undefined;
let latestMessage = '';
let latestSnapshot: Snapshot = empty;
let socket: WebSocket | undefined;
let reconnectTimer: ReturnType<typeof setTimeout> | undefined;
let reconnectDelay = 1000;
let history: Message[] = [];
let paging = false;
let lastSelection = 0;
const cities = [['Rīga', 56.9496, 24.1052], ['Daugavpils', 55.8747, 26.5362], ['Liepāja', 56.5047, 21.0108], ['Jelgava', 56.6511, 23.7214], ['Jūrmala', 56.968, 23.77], ['Ventspils', 57.3949, 21.5647], ['Rēzekne', 56.5103, 27.3331], ['Valmiera', 57.5385, 25.4264], ['Cēsis', 57.312, 25.274]] as const;
const map = L.map('map', { zoomControl: false, minZoom: 6, maxZoom: 18, maxBounds: [[53, 18], [61, 32]], attributionControl: true }).setView([56.9496, 24.1052], 13);
L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', { attribution: '© <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">OpenStreetMap</a>', maxZoom: 19 }).on('tileerror', () => { s.mapError = true; }).on('tileload', () => { s.mapError = false; }).addTo(map);
const markers = L.layerGroup().addTo(map);
map.on('moveend', () => { clearTimeout(refreshTimer); refreshTimer = setTimeout(() => { if (s.authenticated) void refresh(); }, 450); });

function icon(name: string, size = 22) {
  const paths: Record<string, string> = {
    map: 'm3 6 6-3 6 3 6-3v15l-6 3-6-3-6 3V6m6-3v15m6-12v15',
    chat: 'M21 11.5a8.4 8.4 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.4 8.4 0 0 1-3.8-.9L3 21l1.9-5.7a8.4 8.4 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.4 8.4 0 0 1 3.8-.9h.5a8.5 8.5 0 0 1 8 8v.5',
    pin: 'M20 10c0 6-8 12-8 12S4 16 4 10a8 8 0 1 1 16 0ZM12 7a3 3 0 1 0 0 6 3 3 0 0 0 0-6',
    people: 'M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2m20 0v-2a4 4 0 0 0-3-3.87M13 3.13a4 4 0 0 1 0 7.75M9 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8',
    user: 'M20 21v-2a7 7 0 0 0-14 0v2M13 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8',
    chevron: 'm6 9 6 6 6-6', filter: 'M4 7h16M4 17h16M8 4v6m8 4v6', star: 'm12 3 2.8 5.8 6.4.9-4.6 4.5 1.1 6.3L12 17.5l-5.7 3 1.1-6.3-4.6-4.5 6.4-.9L12 3',
    close: 'm6 6 12 12M6 18 18 6', plus: 'M12 5v14M5 12h14', minus: 'M5 12h14', arrow: 'm5 12 14 0m-6-6 6 6-6 6', back: 'm19 12-14 0m6-6-6 6 6 6',
    target: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8M12 2v3m0 14v3M2 12h3m14 0h3M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16',
    photo: 'M4 3h16a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM3 17l6-6 4 4 3-3 5 5M15 7h.01',
    shield: 'm12 3 8 3v6c0 5-8 9-8 9s-8-4-8-9V6l8-3m-4 9 3 3 5-6', more: 'M5 12h.01M12 12h.01M19 12h.01', logout: 'M9 4H4v16h5M10 12h11m-5-5 5 5-5 5',
    check: 'm5 12 4 4L19 6', refresh: 'M20 7V2l-3 3a9 9 0 1 0 3 10M20 7h-5', lock: 'M6 10h12v11H6V10m2 0V6a4 4 0 0 1 8 0v4', clock: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 7v5l3 2',
  };
  return html`<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[name] || paths.user}"></path></svg>`;
}
const mediaUrl = (id: string, thumb = false) => `/api/media/${encodeURIComponent(id)}${thumb ? '?thumb=1' : ''}`;
const own = () => s.snap.me;
const currentProfile = () => s.selected === own()?.id ? own() : s.snap.profiles.find(p => p.id === s.selected) || s.snap.conversations.find(c => c.id === s.selected)?.profile || (s.snap.conversationProfile?.id === s.selected ? s.snap.conversationProfile : null);
const currentConversation = () => s.snap.conversationProfile?.id === s.selected ? { photoConsent: s.snap.photoConsent, myPhotoConsent: s.snap.myPhotoConsent } : s.snap.conversations.find(c => c.id === s.selected);
const displayName = (p?: Profile | null) => p?.name || t('guest');
const time = (at: number) => new Intl.DateTimeFormat(s.lang, { hour: '2-digit', minute: '2-digit' }).format(new Date(at));
const date = (at: number) => new Intl.DateTimeFormat(s.lang, { weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(new Date(at));
const isActive = (p: Profile) => Date.now() - Number(p.lastSeen) < 5 * 60_000;
const status = (p: Profile) => isActive(p) ? t('online') : Date.now() - Number(p.lastSeen) < 86400_000 ? t('recent') : t('offline');
const unread = () => { let count = 0; for (const conversation of s.snap.conversations) count += conversation.unread; return count; };
function filteredProfiles() { return s.snap.profiles.filter(p => p.id !== own()?.id && labelMatch(p.genders,s.genderFilters,s.genderUndisclosed) && labelMatch(p.orientations,s.orientationFilters,s.orientationUndisclosed) && (p.age === 0 ? s.minAge === 18 && s.maxAge === 99 : p.age >= s.minAge && p.age <= s.maxAge) && (!s.photosOnly || p.photos.length) && (s.filter !== 'online' || isActive(p)) && (s.filter !== 'favorites' || s.snap.favorites.includes(p.id)) && (!s.interests || `${p.name} ${p.bio} ${p.interests.join(' ')}`.toLocaleLowerCase(s.lang).includes(s.interests.toLocaleLowerCase(s.lang)))); }

async function api<T>(path: string, body?: unknown, raw = false): Promise<T> {
  const response = await fetch(path, { method: body === undefined ? 'GET' : 'POST', credentials: 'same-origin', headers: body === undefined ? undefined : raw ? { 'Content-Type': (body as Blob).type } : { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : raw ? body as Blob : JSON.stringify(body), cache: 'no-store' });
  if (response.status === 401) {
    if(path!=='/api/session'){
      const status=await fetch('/api/session',{credentials:'same-origin',cache:'no-store'}).then(reply=>{if(!reply.ok)throw Error('database_unavailable');return reply.json();}).catch(()=>{throw Error('database_unavailable');});
      if(status?.authenticated&&status.restricted){s.restricted=true;s.snap={...empty,me:s.snap.me};markers.clearLayers();open('activity');throw new Error('account_suspended');}
      if(status?.authenticated)throw Error('database_unavailable');
    }
    cancelLocation(); s.authenticated = false; s.pane = ''; cases.reset();reportMessages=[];reportPhotos=[]; disconnectEvents(); syncFocus(); throw new Error('sessionLost');
  }
  if (!response.ok) { const result = await response.json().catch(() => ({})); throw new Error(result.error || 'error'); }
  return response.json();
}
function notify(key: TranslationKey) { s.notice = t(key); clearTimeout(noticeTimer); noticeTimer = setTimeout(() => { s.notice = ''; }, 5000); }
function error(error: unknown, privateUpload = false) { const errors: Record<string, TranslationKey> = { sessionLost: 'sessionLost', reason_required:'reasonRequired',invalid_evidence:'invalidEvidence',evidence_unavailable:'evidenceUnavailable',case_not_found:'caseUnavailable',case_closed:'caseUnavailable',appeal_already_submitted:'appealSubmitted',already_suspended:'suspended', uploadFailed: 'uploadFailed', imageTooLarge: 'imageTooLarge', photo_consent_required: 'needsConsent', photo_pending_review: 'pending', rate_limited: 'rateLimited', daily_upload_limit: 'dailyUploadLimit', location_outside_latvia: 'outsideLatvia', invalid_location: 'outsideLatvia', database_unavailable: 'databaseUnavailable', photo_limit: privateUpload ? 'privatePhotosLimit' : 'photosLimit', image_too_large: 'imageTooLarge', account_suspended: 'suspended', conversation_unavailable: 'conversationUnavailable', invalid_age: 'invalidAge', invalid_age_disclosure: 'reloadProfile', invalid_event_time: 'invalidEventTime', listing_limit: 'listingLimit', listing_unavailable: 'listingUnavailable', listing_not_found: 'listingUnavailable' }; s.error = error instanceof Error ? errors[error.message] || 'error' : 'error'; }
async function action(type: string, payload: object = {}, success?: TranslationKey) {
  if (s.busy || !s.connected) return false;
  s.busy = true; s.error = '';
  try { await api('/api/action', { type, ...payload }); if (success) notify(success); await refresh(); return true; }
  catch (e) { error(e); return false; }
  finally { s.busy = false; }
}
async function refresh(before?: number) {
  if (!s.authenticated || document.hidden) return;
  const sequence = ++requestSequence;
  try {
  const identity=await api<{authenticated:boolean,restricted:boolean}>('/api/session');
  if(sequence!==requestSequence)return;
  if(!identity.authenticated){cancelLocation();s.authenticated=false;s.restricted=false;s.snap=empty;s.pane='';cases.reset();reportMessages=[];reportPhotos=[];disconnectEvents();syncFocus();error(Error('sessionLost'));return;}
  s.restricted=identity.restricted;
  if(s.restricted){cancelLocation();s.snap={...empty,me:s.snap.me};markers.clearLayers();if(s.pane!=='activity')open('activity');s.connected=true;return;}
  syncFocus();
  const bounds = map.getBounds();
  const params = new URLSearchParams({ west: `${bounds.getWest()}`, south: `${bounds.getSouth()}`, east: `${bounds.getEast()}`, north: `${bounds.getNorth()}` });
  const conversation = s.pane === 'chat' ? s.selected : '';
  if (conversation) params.set('conversation', conversation);
  if (before) params.set('before', `${before}`);
  if (before) paging = true;
    const snap = await api<Snapshot>(`/api/snapshot?${params}`);
    if (sequence !== requestSequence) return;
    lastSelection = Date.now();
    if (before) {
      s.historyExhausted = snap.messages.length < 50;
      history = Array.from(new Map([...history, ...snap.messages].map(message => [message.id, message])).values()).sort((a, b) => a.createdAt - b.createdAt);
      paging = false;
      await refresh();
    } else receiveSnapshot(snap);
  } catch (e) { if (sequence === requestSequence) { s.connected = false; error(e); } }
  finally { if (before) paging = false; }
}
function receiveSnapshot(snap: Snapshot, earlier = false) {
  if (s.pane === 'chat' && snap.conversationProfile?.id !== s.selected) snap = { ...snap, messages: [], conversationProfile: null, photoConsent: false, myPhotoConsent: false };
  else if (s.pane === 'chat') {
    history = Array.from(new Map([...history, ...snap.messages].map(message => [message.id, message])).values()).sort((a, b) => a.createdAt - b.createdAt).map(message => message.recipient === snap.me?.id && !snap.myPhotoConsent ? { ...message, mediaId: '' } : message);
    snap = { ...snap, messages: history };
  }
  latestSnapshot = { ...empty, ...snap }; s.snap = latestSnapshot; s.connected = true; drawMap();
  const last = snap.messages.at(-1)?.id || '';
  if (!earlier && last !== latestMessage) { latestMessage = last; queueMicrotask(() => { const list = document.querySelector('.message-list'); if (list) list.scrollTop = list.scrollHeight; }); }
  if (s.pane === 'chat' && snap.conversations.find(c => c.id === s.selected)?.unread) void api('/api/action', { type: 'read', target: s.selected }).catch(() => {});
}
function disconnectEvents() { clearTimeout(reconnectTimer); if (socket) { socket.onclose = null; socket.close(); socket = undefined; } }
function connectEvents() {
  if (!s.authenticated || document.hidden || socket) return;
  socket = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/events`);
  socket.onopen = () => { reconnectDelay = 1000; void refresh(); };
  socket.onmessage = event => { try { const message = JSON.parse(event.data); if (message.type === 'changed') { clearTimeout(refreshTimer); refreshTimer = setTimeout(() => { if (!paging) void refresh(); }, 100); } else if (message.type === 'sessionEnded') { cancelLocation(); s.authenticated = false; s.pane = ''; cases.reset();reportMessages=[];reportPhotos=[]; disconnectEvents(); syncFocus(); } } catch { s.connected = false; } };
  socket.onclose = () => { socket = undefined; if (s.authenticated && !document.hidden) { reconnectTimer = setTimeout(connectEvents, reconnectDelay); reconnectDelay = Math.min(reconnectDelay * 2, 30000); } };
  socket.onerror = () => { socket?.close(); };
}
function syncFocus() { if (!['newPlace', 'newGathering'].includes(s.pane)) { creationMap?.remove(); creationMap = undefined; } for (const id of ['navigation', 'nearby', 'map-controls', 'topbar', 'map']) { const element = document.getElementById(id); if (element) element.inert = !s.authenticated || s.restricted || !!s.pane; } }
async function boot() {
  try {
    const session = await api<{ authenticated: boolean; profile: Profile | null; authEnabled: boolean; admin: boolean;restricted:boolean }>('/api/session');
    s.authenticated = session.authenticated; s.restricted=session.restricted; s.authEnabled = session.authEnabled;
    if (session.profile) { s.snap = { ...empty, me: session.profile, admin: session.admin }; if(session.profile.language)setLanguage(session.profile.language, false); if (session.profile.locationSet) map.setView([session.profile.lat, session.profile.lng], 13); }
    s.connected = true; if(!s.restricted&&!document.hidden){if(session.authenticated)void refreshLocation();else entryLocation??=locate();} await refresh(); connectEvents(); syncFocus();
  } catch (e) { s.connected = false; error(e); }
  finally { s.ready = true; signInReturn(); }
}
function signInReturn() {
  const params = new URLSearchParams(location.search), status = params.get('signin');
  if (status === null) return;
  const errors: Record<string, TranslationKey> = { cancelled: 'signInCancelled', failed: 'signInFailed', 'adult-required': 'signInAdultRequired' };
  if (Object.hasOwn(errors, status)) s.error = errors[status];
  params.delete('signin'); const query = params.toString();
  window.history.replaceState(null, '', `${location.pathname}${query ? '?' + query : ''}${location.hash}`);
}
async function enter(event: Event) {
  event.preventDefault(); if (s.busy) return;
  s.busy = true; s.error = '';
  try { await api('/api/session', { adult: true, language: s.lang }); s.authenticated = true; s.connected = true; await refresh();
    connectEvents(); syncFocus(); }
  catch (e) { error(e); } finally { s.busy = false; }
  if(s.authenticated&&!s.restricted)void publishEntryLocation();
}
async function publishEntryLocation() {
  const pending=entryLocation,profileId=own()?.id;entryLocation=undefined;
  if(!pending||!profileId)return;
  let timer:ReturnType<typeof setTimeout>|undefined;
  const position=await Promise.race([pending,new Promise<undefined>(resolve=>{timer=setTimeout(resolve,15000);})]);clearTimeout(timer);
  if(position&&s.authenticated&&!s.restricted&&own()?.id===profileId&&!own()?.locationSet)await saveLocation(position.lat,position.lng,'device');
}
async function refreshVisible() {
  if(document.hidden)return;
  lastVisibleRefresh=Date.now();void refresh();connectEvents();
  if(!s.authenticated){if(s.connected)entryLocation??=locate();return;}
  void refreshLocation();
}
async function refreshLocation() {
  if(document.hidden||!s.authenticated||s.restricted||s.busy||s.locating||refreshingLocation||!navigator.permissions||own()?.locationSet&&own()?.locationSource!=='device')return;
  const profileId=own()?.id,sequence=locationSequence;refreshingLocation=true;
  try {
    const permission=await navigator.permissions.query({name:'geolocation'});
    if(permission.state==='granted'&&!document.hidden&&s.authenticated&&!s.restricted&&own()?.id===profileId&&sequence===locationSequence)await locate(false,true);
  } catch {} finally {refreshingLocation=false;}
}
function setLanguage(language: Language, persist = true) { s.lang = language; localStorage.setItem('tuvuma-language', language); document.documentElement.lang = language; if (persist && s.authenticated && !s.restricted && own()) void action('profile', { ...own(), language }); }
function open(pane: Pane, target = '') { if(s.restricted&&pane!=='activity')pane='activity'; cancelLocation(); const wasChat = s.pane === 'chat'; if (!s.pane) sheetOpener = document.activeElement as HTMLElement; s.error = ''; if (s.selected !== target) { history = []; s.historyExhausted = false; latestMessage = ''; s.snap = { ...s.snap, messages: [], conversationProfile: null, photoConsent: false, myPhotoConsent: false }; } s.selected = target; s.pane = pane; s.compact = false; syncFocus(); if (pane === 'newPlace' || pane === 'newGathering') { const center = map.getCenter(); pendingCenter = { lat: center.lat, lng: center.lng }; } if (pane === 'chat' || wasChat) void refresh(); if(pane==='activity'||pane==='moderation')void cases.load(pane==='activity'?'activity':'photos'); queueMicrotask(() => document.querySelector<HTMLElement>('.sheet h2')?.focus({ preventScroll: true })); }
function close() {
  reportMessages=[];reportPhotos=[];
  if(s.restricted){s.pane='activity';syncFocus();return;}
  const restoreFocus = document.activeElement === document.body || document.activeElement?.closest('.sheet');
  cancelLocation(); const wasChat = s.pane === 'chat'; s.pane = ''; s.selected = ''; s.error = ''; syncFocus();
  if (restoreFocus) {
    const target = sheetOpener?.isConnected && sheetOpener !== document.body && !sheetOpener.closest('.sheet') ? sheetOpener : s.authenticated ? document.querySelector<HTMLElement>('#navigation button') : null;
    target?.focus({ preventScroll: true });
  }
  if (wasChat) void refresh();
}
function languages() { return html`<div class="language-switch" aria-label="${() => t('language')}">${() => ((['lv', 'en', 'ru'] as Language[]).map(lang => html`<button type="button" class="${() => s.lang === lang ? 'selected' : ''}" aria-pressed="${() => s.lang === lang}" @click="${() => setLanguage(lang)}">${lang.toUpperCase()}</button>`))}</div>`; }
function avatar(profile?: Profile | null, large = false) { return html`<span class="${large ? 'avatar large' : 'avatar'}">${() => profile?.photos?.[0] ? html`<img src="${mediaUrl(profile.photos[0], !large)}" alt="${displayName(profile)}" loading="lazy">` : html`<span class="avatar-initial">${() => (profile?.name?.slice(0, 1).toUpperCase() || icon('user', large ? 48 : 24))}</span>`}</span>`; }
function emptyState(symbol: string, title: TranslationKey, detail?: TranslationKey) { return html`<div class="empty-state"><div class="empty-symbol">${icon(symbol, 34)}</div><h3>${() => t(title)}</h3>${() => (detail ? html`<p>${() => t(detail)}</p>` : '')}</div>`; }
function field(name: string, label: TranslationKey, value: string | number, type = 'text', max = 80) { return html`<label class="field"><span>${() => t(label)}</span><input name="${name}" type="${type}" value="${value}" maxlength="${max}" required></label>`; }
function row(profile: Profile) { return html`<button class="person-row" @click="${() => open('profile', profile.id)}">${() => (avatar(profile))}<span class="person-copy"><strong>${displayName(profile)} <span class="age">${profile.age || ''}</span></strong><small><span class="${isActive(profile) ? 'presence active' : 'presence'}"></span>${status(profile)}</small></span>${s.snap.favorites.includes(profile.id) ? icon('star', 17) : icon('arrow', 18)}</button>`; }
function drawMap() {
  markers.clearLayers();
  for (const profile of filteredProfiles()) {
    const markerElement = document.createElement('div'); markerElement.className = `profile-pin ${isActive(profile) ? 'active' : ''}`;
    if (profile.photos[0]) { const img = document.createElement('img'); img.src = mediaUrl(profile.photos[0], true); img.alt = ''; markerElement.append(img); }
    else { const initial = document.createElement('span'); initial.textContent = profile.name?.slice(0, 1).toUpperCase() || '·'; markerElement.append(initial); }
    L.marker([profile.lat, profile.lng], { icon: L.divIcon({ html: markerElement, className: 'map-profile', iconSize: [48, 56], iconAnchor: [24, 56] }), title: `${displayName(profile)}${profile.age ? ', ' + profile.age : ''}`, keyboard: true }).on('click', () => open('profile', profile.id)).addTo(markers);
  }
  if (own()?.locationSet) L.circleMarker([own()!.lat, own()!.lng], { radius: 8, color: '#fff', weight: 3, fillColor: '#ed623c', fillOpacity: 1 }).addTo(markers).bindTooltip(t('savedLocation'));
}
function cancelLocation() { locationSequence++; s.locating = false; }
async function locate(exact = false, automatic = false) {
  if (s.locating || s.busy || !s.connected) return;
  if (!navigator.geolocation) { s.error = 'locationUnavailable'; return; }
  const sequence = ++locationSequence, profileId = own()?.id, target = s.selected, pane = s.pane, beforeEntry = !s.authenticated;
  if (exact && (!s.authenticated || pane !== 'chat' || !target)) return;
  s.locating = true; s.error = '';
  const current = () => sequence === locationSequence && own()?.id === profileId && s.pane === pane && s.selected === target && (!automatic || !document.hidden && s.authenticated && !s.restricted);
  try {
    const position = await new Promise<GeolocationPosition>((resolve, reject) => navigator.geolocation.getCurrentPosition(resolve, reject, { enableHighAccuracy: true, timeout: 15000, maximumAge: 0 }));
    const lat = position.coords.latitude, lng = position.coords.longitude;
    if(beforeEntry&&!exact){
      const rounded={lat:Math.round(lat*100)/100,lng:Math.round(lng*100)/100};
      if(current())map.setView([rounded.lat,rounded.lng],13);
      return rounded;
    }
    if (!current()) return;
    if (exact) await action('message', { target, text: '', lat, lng, nonce: crypto.randomUUID() });
    else await saveLocation(lat, lng, 'device', automatic);
  } catch (cause) {
    if (current()) { const code = (cause as GeolocationPositionError)?.code; s.error = code === 1 ? 'locationDenied' : code === 3 ? 'locationTimeout' : 'locationUnavailable'; }
  } finally { if (sequence === locationSequence) s.locating = false; }
}
async function saveLocation(lat: number, lng: number, source: 'device' | 'city' | 'map', automatic = false) {
  cancelLocation();
  if (await action('location', { lat: Math.round(lat * 100) / 100, lng: Math.round(lng * 100) / 100, source }, automatic ? undefined : 'locationSaved')) {
    const profile = own();
    if (!automatic && profile?.locationSet) map.setView([profile.lat, profile.lng], 13);
    if (!automatic && s.pane === 'location') close();
  }
}
async function photoBlob(file: File) {
  if (!file.type.startsWith('image/') || file.size > 15 * 1024 * 1024) throw new Error('imageTooLarge');
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, 1400 / Math.max(bitmap.width, bitmap.height));
  const canvas = document.createElement('canvas'); canvas.width = Math.round(bitmap.width * scale); canvas.height = Math.round(bitmap.height * scale);
  const context = canvas.getContext('2d'); if (!context) throw new Error('uploadFailed');
  context.fillStyle = '#fff'; context.fillRect(0, 0, canvas.width, canvas.height); context.drawImage(bitmap, 0, 0, canvas.width, canvas.height); bitmap.close();
  // Re-encoding strips metadata before any image leaves the browser. The server repeats validation.
  let quality = .86;
  let blob: Blob | null = null;
  do { blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/jpeg', quality)); quality -= .14; } while (blob && blob.size > 1024 * 1024 && quality > .2);
  if (!blob || blob.size > 1024 * 1024) throw new Error('imageTooLarge');
  return blob;
}
async function upload(event: Event, isPrivate = false) {
  const input = event.target as HTMLInputElement; const file = input.files?.[0]; if (!file || s.uploading) return;
  const sequence = locationSequence, profileId = own()?.id, target = s.selected, pane = s.pane;
  const current = () => sequence === locationSequence && s.authenticated && own()?.id === profileId && s.pane === pane && s.selected === target;
  if (!profileId || !current() || (isPrivate && (pane !== 'chat' || !target))) return;
  if (!isPrivate && s.snap.ownMedia.filter(media => !media.private).length >= 10) { notify('photosLimit'); return; }
  s.uploading = true; s.error = '';
  try {
    const blob = await photoBlob(file); if (!current()) return;
    const result = await api<{ id: string }>(`/api/media${isPrivate ? '?private=1' : ''}`, blob, true);
    if (!current()) {
      if (isPrivate && s.authenticated && own()?.id === profileId) {
        try { await api('/api/action', { type: 'deleteMedia', id: result.id }); notify('photoNotSent'); }
        catch { notify('photoNotSentRetained'); }
      }
      return;
    }
    if (isPrivate) await action('message', { target, text: '', mediaId: result.id, nonce: crypto.randomUUID() }); else await refresh();
  }
  catch (e) { if (current()) error(e, isPrivate); }
  finally { s.uploading = false; input.value = ''; }
}
async function saveProfile(event: Event) {
  event.preventDefault(); const form = event.target as HTMLFormElement, data = new FormData(form);
  const sequence = locationSequence, profileId = own()?.id, age = Number(data.get('age'));
  if (await action('profile', { ...own(), name: `${data.get('name') || ''}`.trim(), age, ...(own()?.age === 0 && age > 0 ? { ageDisclosed: true } : {}), bio: `${data.get('bio')}`.trim(), genders:data.getAll('genders'),orientations:data.getAll('orientations'),lookingFor:data.getAll('lookingFor'),genderText:`${data.get('genderText')||''}`.trim(),orientationText:`${data.get('orientationText')||''}`.trim(),interests: `${data.get('interests')}`.split(',').map(x => x.trim()).filter(Boolean).slice(0, 10), language: s.lang }, 'saved') && form.isConnected && sequence === locationSequence && s.authenticated && own()?.id === profileId && s.pane === 'edit') open('profile', profileId);
}
async function sendMessage(event: Event) {
  event.preventDefault(); const form = event.target as HTMLFormElement; const input = form.elements.namedItem('message') as HTMLInputElement; const value = input.value, text = value.trim(); if (!text) return;
  const sequence = locationSequence, profileId = own()?.id, target = s.selected, pane = s.pane;
  if (!s.authenticated || !profileId || pane !== 'chat' || !target) return;
  if (!messageAttempt || messageAttempt.target !== target || messageAttempt.text !== text) messageAttempt = { target, text, nonce: crypto.randomUUID() };
  const attempt = messageAttempt;
  if (await action('message', attempt)) {
    if (messageAttempt === attempt) messageAttempt = undefined;
    if (sequence === locationSequence && s.authenticated && own()?.id === profileId && s.pane === pane && s.selected === target && input.isConnected && input.value === value) {
      input.value = ''; if (form.contains(document.activeElement)) input.focus();
    }
  }
}
function chatList() { return html`<div class="conversation-list">${() => s.snap.conversations.length ? s.snap.conversations.map(c => html`<button class="person-row conversation-row" @click="${() => open('chat', c.id)}">${() => (avatar(c.profile))}<span class="person-copy"><strong><span class="conversation-name">${displayName(c.profile)}</span><time>${c.lastAt ? time(c.lastAt) : ''}</time></strong><small>${c.lastMessage || t('photoMessage')}</small></span>${() => (c.unread ? html`<span class="unread-badge">${c.unread}</span>` : '')}</button>`) : emptyState('chat', 'noChats', 'noChatsText')}</div>`; }
function profilePane() {
  return html`<div class="profile-pane">${() => {
    const p = currentProfile(); if (!p) return emptyState('user', 'noPeople'); const me = p.id === own()?.id;
    return html`<div class="${p.photos.length ? 'profile-cover' : 'profile-cover empty'}">${() => (p.photos.length ? html`<div class="photo-carousel">${() => (p.photos.map(id => html`<div><img src="${mediaUrl(id)}" alt="${t('imageDescription')}" loading="lazy">${()=>p.id!==own()?.id?html`<button class="text-button" @click="${()=>startReport('photo',p.id,id)}">${t('report')}</button>`:''}</div>`))}</div>` : html`<div class="profile-placeholder">${() => (avatar(p, true))}</div>`)}</div><div class="profile-body"><div class="profile-title"><div><h3>${displayName(p)} <span>${p.age || ''}</span></h3><small><span class="${isActive(p) ? 'presence active' : 'presence'}"></span>${status(p)}</small></div>${() => (me ? '' : html`<button class="${s.snap.favorites.includes(p.id) ? 'icon-button favorite-active' : 'icon-button'}" aria-label="${t(s.snap.favorites.includes(p.id) ? 'unfavorite' : 'favorite')}" @click="${() => action('favorite', { target: p.id, enabled: !s.snap.favorites.includes(p.id) })}">${icon('star')}</button>`)}</div>${labelSummary(t,p)}<p class="bio">${p.bio || t('noBio')}</p><div class="interest-list">${() => (p.interests.map(interest => html`<span>${interest}</span>`))}</div><p class="muted location-note">${icon('shield', 16)}${t('approximate')}</p>${() => (me ? html`<button class="primary wide" @click="${() => open('edit')}">${t('edit')}${icon('arrow', 18)}</button><button class="text-button wide" @click="${() => open('settings')}">${t('settings')}</button>` : html`<button class="primary wide" @click="${() => open('chat', p.id)}">${icon('chat', 18)}${t('chat')}</button><div class="split-actions"><button class="text-button" @click="${() => startReport('profile',p.id)}">${t('report')}</button><button class="text-button danger" @click="${async () => { if (confirm(t('blockConfirm')) && await action('block', { target: p.id, enabled: true })) close(); }}">${t('block')}</button></div>`)}</div>`;
  }}</div>`;
}
function editPane() { const p = latestSnapshot.me; return html`<form class="form-stack" @submit="${saveProfile}"><fieldset disabled="${() => s.busy}"><p class="inline-note">${()=>t('firstUse')}</p><div class="profile-fields"><label class="field"><span>${() => t('name')}</span><input name="name" value="${p?.name || ''}" maxlength="60"></label><label class="field"><span>${() => t('age')}</span><input type="number" name="age" min="18" max="99" value="${p?.age || ''}"></label></div><details class="settings-disclosure"><summary>${() => t('profileDetails')}</summary><label class="field"><span>${() => t('about')}</span><textarea name="bio" maxlength="800" rows="3" placeholder="${() => t('aboutPlaceholder')}">${p?.bio || ''}</textarea></label><label class="field"><span>${() => t('interests')}</span><input name="interests" value="${p?.interests.join(', ') || ''}" maxlength="200" placeholder="${() => t('interestsHint')}"></label>${labelFields(t,p||{})}</details><button class="primary wide" type="submit">${() => t('save')}${icon('check', 18)}</button></fieldset></form><section class="photo-section"><div class="section-label"><h3>${() => t('photos')}</h3><span>${() => `${s.snap.ownMedia.filter(media => !media.private).length}/10`}</span></div><p class="muted">${() => t('publicPhotos')}</p><div class="photo-grid">${() => s.snap.ownMedia.filter(media => !media.private).map(media => html`<div class="photo-tile"><img src="${mediaUrl(media.id, true)}" alt="${t('imageDescription')}">${() => (!media.approved ? html`<span class="pending-photo">${t(media.pending ? 'pending' : 'rejected')}</span>` : '')}<button class="photo-delete" aria-label="${t('delete')}" @click="${() => action('deleteMedia', { id: media.id })}">${icon('close', 15)}</button></div>`)}<label class="photo-add" hidden="${() => s.snap.ownMedia.filter(media => !media.private).length >= 10}">${icon('plus', 24)}<span>${() => t(s.uploading ? 'uploading' : 'addPhoto')}</span><input class="visually-hidden" type="file" accept="image/jpeg,image/png,image/webp" disabled="${() => s.uploading}" @change="${(event: Event) => upload(event)}"></label></div></section><details class="settings-disclosure"><summary>${() => t('privatePhotoLibrary')} · ${() => `${s.snap.ownMedia.filter(media => media.private).length}/30`}</summary><p class="muted">${() => t('privatePhotoLibraryHint')}</p><div class="photo-grid">${() => s.snap.ownMedia.filter(media => media.private).map(media => html`<div class="photo-tile"><img src="${mediaUrl(media.id, true)}" alt="${t('imageDescription')}" loading="lazy"><button class="photo-delete" aria-label="${t('delete')}" disabled="${() => s.busy || !s.connected}" @click="${() => { if (confirm(t('deletePrivatePhotoConfirm'))) void action('deleteMedia', { id: media.id }); }}">${icon('close', 15)}</button></div>`)}</div></details>`; }
function chatPane() { return html`<div class="chat-subhead"><button class="person-row" @click="${() => open('profile', s.selected)}">${() => avatar(currentProfile())}<span class="person-copy"><strong>${() => displayName(currentProfile())}</strong><small>${() => currentProfile() ? status(currentProfile()!) : ''}</small></span>${icon('arrow', 18)}</button></div><details class="consent"><summary>${icon('lock', 16)}${() => t('privatePhotos')}</summary><label class="check-row"><input type="checkbox" checked="${() => !!currentConversation()?.myPhotoConsent}" @change="${(event: Event) => action('consent', { target: s.selected, enabled: (event.target as HTMLInputElement).checked }, 'consentUpdated')}"><span>${() => t('consentLabel')}</span></label><p class="muted">${() => t('consentHint')}</p></details><div class="message-list" role="log" aria-label="${() => t('messages')}">${() => s.snap.messages.length >= 50 && !s.historyExhausted ? html`<button class="text-button wide" @click="${() => refresh(Number(s.snap.messages[0]?.createdAt))}">${t('loadEarlier')}</button>` : ''}${() => s.snap.messages.length ? s.snap.messages.map(message => html`<article class="${message.sender === own()?.id ? 'message mine' : 'message'}"><div class="message-bubble">${() => (message.mediaId ? html`<img class="message-photo" src="${mediaUrl(message.mediaId)}" alt="${t('photoMessage')}" loading="lazy">` : '')}${() => (message.text ? html`<p>${message.text}</p>` : '')}${() => (message.lat != null && message.lng != null ? html`<a class="meeting-link" href="${`https://www.openstreetmap.org/?mlat=${message.lat}&mlon=${message.lng}#map=17/${message.lat}/${message.lng}`}" target="_blank" rel="noopener noreferrer">${icon('pin', 22)}${t('meetupMessage')}${icon('arrow', 16)}</a>` : '')}<p hidden="${!message.removed}">${()=>t('removedMessage')}</p><time>${time(message.createdAt)}</time>${()=>message.sender!==own()?.id&&(message.text||message.mediaId||message.lat!=null)?html`<button class="text-button" @click="${()=>startReport('message',message.sender,message.id)}">${t('report')} · ${t('case_message')}</button>${()=>message.mediaId?html`<button class="text-button" @click="${()=>startReport('photo',message.sender,message.mediaId!)}">${t('report')} · ${t('case_photo')}</button>`:''}`:''}</div></article>`) : emptyState('chat', 'noMessages')}</div><div class="composer"><div class="composer-tools"><label class="${() => currentConversation()?.photoConsent ? 'icon-button upload-button' : 'icon-button upload-button disabled'}" title="${() => t(currentConversation()?.photoConsent ? 'sendPhoto' : 'needsConsent')}">${icon('photo', 20)}<span class="visually-hidden">${() => t('sendPhoto')}</span><input class="visually-hidden" type="file" accept="image/jpeg,image/png,image/webp" disabled="${() => !currentConversation()?.photoConsent || s.uploading || !s.connected}" @change="${(event: Event) => upload(event, true)}"></label><button class="icon-button" aria-label="${() => t('shareLocation')}" disabled="${() => s.busy || s.locating || !s.connected}" @click="${() => { if (confirm(t('exactLocationConfirm'))) void locate(true); }}">${icon('pin', 20)}</button><span>${() => s.locating ? t('locating') : s.uploading ? t('uploading') : ''}</span></div><form class="message-form" @submit="${sendMessage}"><input name="message" maxlength="4000" autocomplete="off" placeholder="${() => t('messagePlaceholder')}" aria-label="${() => t('messagePlaceholder')}" required><button class="send-button" aria-label="${() => t('send')}" disabled="${() => s.busy || !s.connected}">${icon('arrow', 22)}</button></form></div>`; }
function filterPane() { return html`<form class="form-stack" @submit="${(event: Event) => { event.preventDefault(); const data = new FormData(event.target as HTMLFormElement); s.filter = `${data.get('filter') || 'everyone'}`; s.minAge = Number(data.get('minAge')); s.maxAge = Number(data.get('maxAge')); s.photosOnly = data.has('photosOnly'); s.interests = `${data.get('interests')}`.trim();s.genderFilters=data.getAll('genderFilter').map(String);s.orientationFilters=data.getAll('orientationFilter').map(String);s.genderUndisclosed=data.has('genderUndisclosed');s.orientationUndisclosed=data.has('orientationUndisclosed'); drawMap(); close(); }}"><p class="muted">${()=>t('discoveryFiltersHint')}</p><label class="field"><span>${() => t('showProfiles')}</span><select name="filter">${(['everyone', 'online', 'favorites'] as const).map(filter => html`<option value="${filter}" selected="${s.filter === filter}">${t(filter === 'online' ? 'activeOnly' : filter)}</option>`)}</select></label><div class="age-range"><label class="field"><span>${() => `${t('age')} · ${t('minAge')}`}</span><input name="minAge" type="number" min="18" max="99" value="${s.minAge}" required></label><label class="field"><span>${() => t('maxAge')}</span><input name="maxAge" type="number" min="18" max="99" value="${s.maxAge}" required></label></div><label class="field"><span>${() => t('interests')}</span><input name="interests" value="${s.interests}" maxlength="80"></label><label class="check-row"><input type="checkbox" name="photosOnly" checked="${s.photosOnly}"><span>${() => t('photosOnly')}</span></label><fieldset><legend>${()=>t('gender')}</legend>${choices(t,'genderFilter',genders,s.genderFilters)}<label class="check-row"><input type="checkbox" name="genderUndisclosed" checked="${s.genderUndisclosed}"><span>${()=>t('undisclosed')}</span></label></fieldset><fieldset><legend>${()=>t('orientation')}</legend>${choices(t,'orientationFilter',orientations,s.orientationFilters)}<label class="check-row"><input type="checkbox" name="orientationUndisclosed" checked="${s.orientationUndisclosed}"><span>${()=>t('undisclosed')}</span></label></fieldset><button class="primary wide" type="submit">${() => t('apply')}${icon('arrow', 18)}</button><button class="text-button" type="button" @click="${() => { s.minAge = 18; s.maxAge = 99; s.photosOnly = false; s.interests = ''; s.filter = 'everyone';s.genderFilters=[];s.orientationFilters=[];s.genderUndisclosed=false;s.orientationUndisclosed=false; drawMap(); close(); }}">${() => t('resetFilters')}</button></form>`; }
function locationPane() { return html`<div class="form-stack"><p class="location-status" role="status">${() => own()?.locationSet ? `${t('savedLocation')} · ${t(own()?.locationSource === 'device' ? 'locationFromDevice' : own()?.locationSource === 'city' ? 'locationFromCity' : 'locationFromMap')} · ${date(own()?.locationUpdatedAt || 0)}` : t('locationUnsetShort')}</p><button class="primary wide" disabled="${() => s.locating || s.busy || !s.connected}" @click="${() => locate()}">${icon('target', 20)}${() => t(s.locating ? 'locating' : 'locate')}</button><h3 class="subheading">${() => t('chooseCity')}</h3><div class="city-list">${() => (cities.map(([city, lat, lng]) => html`<button disabled="${() => s.busy || !s.connected}" @click="${() => saveLocation(lat, lng, 'city')}"><span>${city}</span>${icon('arrow', 16)}</button>`))}</div><button class="secondary wide" disabled="${() => s.busy || !s.connected}" @click="${() => { const center = map.getCenter(); void saveLocation(center.lat, center.lng, 'map'); }}">${icon('map', 18)}${() => t('mapCenter')}</button><details class="location-details"><summary>${() => t('locationPrivacy')}</summary><p class="muted">${() => t('approximate')} ${() => t('locationRefreshHint')}</p>${() => own()?.locationSet ? '' : html`<p class="muted">${t('locationUnset')}</p>`}</details></div>`; }
function placesPane(gatherings = false) { return html`<div class="collection-intro"><p>${() => t(gatherings ? 'noGatheringsText' : 'noPlacesText')}</p><button class="primary wide" @click="${() => open(gatherings ? 'newGathering' : 'newPlace')}">${icon('plus', 18)}${() => t(gatherings ? 'addGathering' : 'addPlace')}</button></div><div class="collection-list">${() => {
  const records = gatherings ? s.snap.gatherings : s.snap.places;
  return records.length ? records.map(item => { const g = item as Gathering; return html`<article class="place-row"><div class="place-symbol">${icon(gatherings ? 'people' : 'pin', 24)}</div><div><h3>${item.title}</h3>${() => (gatherings ? html`<time>${date(g.startsAt)}</time>` : '')}<p>${item.description}</p>${() => (gatherings ? html`<small>${g.memberCount || 0} ${t('attending')}</small>` : '')}<div class="place-actions">${()=>item.owner!==own()?.id?html`<button class="text-button" @click="${()=>startReport(gatherings?'gathering':'place',item.owner,item.id)}">${t('report')}</button>`:''}<button class="text-button" @click="${() => { map.setView([item.lat, item.lng], 16); close(); L.popup().setLatLng([item.lat, item.lng]).setContent(Object.assign(document.createElement('span'), { textContent: item.title })).openOn(map); }}">${t('showMap')}${icon('arrow', 15)}</button>${() => (gatherings ? html`<button class="secondary small" @click="${() => action('join', { id: item.id, enabled: !g.joined })}">${t(g.joined ? 'leave' : 'join')}</button>` : '')}${() => (item.owner === own()?.id ? html`<button class="text-button danger" @click="${async () => { if (confirm(t('deleteListingConfirm'))) await action('deleteListing', { id: item.id }); }}">${t('delete')}</button>` : '')}</div></div></article>`; }) : emptyState(gatherings ? 'people' : 'pin', gatherings ? 'noGatherings' : 'noPlaces');
  }}</div>`; }
async function submitPlace(event: Event, gathering: boolean, point: { lat: number; lng: number }) {
  event.preventDefault(); const form = event.target as HTMLFormElement, data = new FormData(form);
  const position = { lat: point.lat, lng: point.lng }, sequence = locationSequence, profileId = own()?.id, pane = s.pane;
  try {
    const startsAt = gathering ? meetingTimestamp(`${data.get('day')}`, `${data.get('time')}`, Date.now()) : undefined;
    const saved = await action(gathering ? 'gathering' : 'place', { title: `${data.get('title')}`.trim(), description: `${data.get('description')}`.trim(), ...position, ...(gathering ? { startsAt } : {}) }, 'saved');
    if (saved && form.isConnected && sequence === locationSequence && own()?.id === profileId && s.pane === pane) {
      map.setView([position.lat, position.lng], 13); open(gathering ? 'gatherings' : 'places');
    }
  } catch (cause) { error(cause); }
}
function createPlacePane(gathering: boolean) {
  const point = reactive({ lat: Math.round(pendingCenter.lat * 100) / 100, lng: Math.round(pendingCenter.lng * 100) / 100 });
  const initial = nextMeeting(Date.now());
  const options = [...cities.map(([title, lat, lng]) => ({ title, lat, lng })), ...latestSnapshot.places];
  let pin: L.CircleMarker | undefined;
  const selectPoint = (lat: number, lng: number) => {
    if (s.busy) return;
    point.lat = Math.round(lat * 100) / 100; point.lng = Math.round(lng * 100) / 100;
    pin?.setLatLng([point.lat, point.lng]);
  };
  const chooseDay = (event: Event, offset: number) => {
    const form = (event.currentTarget as HTMLButtonElement).form!;
    const day = form.elements.namedItem('day') as HTMLInputElement;
    const time = form.elements.namedItem('time') as HTMLInputElement;
    const chosen = meetingDay(offset, time.value, Date.now()); day.value = chosen.day; time.value = chosen.time;
  };
  return html`<form class="form-stack" @submit="${(event: Event) => submitPlace(event, gathering, point)}"><fieldset disabled="${() => s.busy}">
    ${field('title', 'title', '', 'text', 100)}
    <label class="field"><span>${() => t('description')}</span><textarea name="description" rows="3" maxlength="1000"></textarea></label>
    ${gathering ? html`<div class="day-shortcuts"><button class="secondary small" type="button" @click="${(event: Event) => chooseDay(event, 0)}">${t('today')}</button><button class="secondary small" type="button" @click="${(event: Event) => chooseDay(event, 1)}">${t('tomorrow')}</button></div><div class="meeting-time"><label class="field"><span>${t('day')}</span><input name="day" type="date" value="${initial.day}" min="${localFields(new Date()).day}" max="${localFields(new Date(Date.now() + 90 * 86400_000)).day}" required></label><label class="field"><span>${t('time')}</span><input name="time" type="time" value="${initial.time}" required></label></div><p class="muted timezone-note">${t('timeZone')}: ${Intl.DateTimeFormat().resolvedOptions().timeZone}</p>` : ''}
    <label class="field"><span>${t('selectedLocation')}</span><select name="locationPreset" @change="${(event: Event) => { const value = (event.target as HTMLSelectElement).value; const option = value === '' ? undefined : options[Number(value)]; if (option) { selectPoint(option.lat, option.lng); creationMap?.setView([point.lat, point.lng], 13); } }}"><option value="" selected>${t('customLocation')}</option>${options.map((option, i) => html`<option value="${i}">${option.title}</option>`)}</select></label>
    <details class="meeting-location" @toggle="${(event: Event) => {
      const details = event.currentTarget as HTMLDetailsElement;
      if (!details.open) return;
      if (!creationMap) {
        creationMap = L.map(details.querySelector<HTMLElement>('.location-picker-map')!, { zoomControl: false, minZoom: 6, maxZoom: 18, maxBounds: [[55.5, 20.5], [58.2, 28.5]], scrollWheelZoom: false }).setView([point.lat, point.lng], 13);
        L.control.zoom({ zoomInTitle: t('zoomIn'), zoomOutTitle: t('zoomOut') }).addTo(creationMap);
        L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', { attribution: '© <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">OpenStreetMap</a>' }).addTo(creationMap);
        pin = L.circleMarker([point.lat, point.lng], { radius: 9, color: '#fff', weight: 2, fillColor: '#f46b53', fillOpacity: 1 }).addTo(creationMap);
        creationMap.on('click', (e: L.LeafletMouseEvent) => { selectPoint(e.latlng.lat, e.latlng.lng); const select = details.closest('form')!.elements.namedItem('locationPreset') as HTMLSelectElement; select.value = ''; });
      }
      creationMap.invalidateSize();
    }}"><summary>${icon('map', 18)}${t('chooseOnMap')}</summary><p class="muted">${t('locationInstructions')}</p><div class="location-picker-map" aria-label="${t('chooseOnMap')}"></div><button class="secondary wide" type="button" @click="${() => { const center = creationMap?.getCenter(); if (center) { selectPoint(center.lat, center.lng); const select = document.querySelector<HTMLSelectElement>('select[name=locationPreset]'); if (select) select.value = ''; } }}">${t('mapCenter')}</button></details>
    <p class="muted selected-point" role="status">${() => `${point.lat.toFixed(2)}, ${point.lng.toFixed(2)}`} · ${t('publicLocation')}</p>
    <button class="primary wide" type="submit">${() => t('create')}${icon('arrow', 18)}</button>
  </fieldset></form>`;
}
function morePane() { return html`<div class="settings-content"><section><button class="secondary wide" @click="${() => open('places')}">${icon('pin', 20)}${() => t('places')}</button><button class="secondary wide" @click="${() => open('gatherings')}">${icon('people', 20)}${() => t('gatherings')}</button><button class="secondary wide" @click="${() => open('settings')}">${icon('more', 20)}${() => t('settings')}</button></section></div>`; }
function settingsPane() { return html`<div class="settings-content"><section><h3>${() => t('language')}</h3>${languages()}</section><section><span class="eyebrow">${() => t(own()?.account ? 'account' : 'anonymous')}</span><h3>${() => t(own()?.account ? 'accountLinked' : 'recoverTitle')}</h3><p class="muted">${() => t(own()?.account ? 'accountLinkedText' : 'recoverText')}</p>${() => own()?.account ? '' : s.authEnabled ? html`<a class="primary wide" href="/auth/login">${t('signIn')}${icon('arrow', 18)}</a>` : html`<p class="inline-note">${t('authUnavailable')}</p>`}</section><details class="settings-disclosure"><summary>${() => t('blocked')}</summary>${() => s.snap.blocked.length ? s.snap.blocked.map(profile => { const id = typeof profile === 'string' ? profile : profile.id; return html`<div class="blocked-row"><span>${typeof profile === 'string' ? t('guest') : displayName(profile)}</span><button class="text-button" @click="${() => action('block', { target: id, enabled: false })}">${t('unblock')}</button></div>`; }) : html`<p class="muted">${t('noBlocked')}</p>`}</details><details class="settings-disclosure"><summary>${() => t('rules')}</summary><p class="muted">${() => t('rulesText')}</p></details><details class="settings-disclosure"><summary>${() => t('privacy')}</summary><p class="muted">${() => t('privacyText')}</p><p class="muted">${() => t('previewPrivacy')}</p></details>${() => s.snap.admin ? html`<button class="secondary wide" @click="${() => open('moderation')}">${icon('shield', 18)}${t('moderation')}</button>` : ''}<button class="secondary wide" @click="${()=>open('activity')}">${()=>t('activity')}</button><section class="account-actions">${() => own()?.account ? html`<button class="secondary wide" @click="${async () => { try { await api('/auth/logout', {}); s.authenticated = false; s.snap = empty;cases.reset();reportMessages=[];reportPhotos=[]; close(); } catch (e) { error(e); } }}">${icon('logout', 18)}${t('signOut')}</button>` : ''}<button class="text-button danger wide" @click="${deleteOwnAccount}">${() => t('deleteAccount')}</button></section></div>`; }
function reportPane() {
  const context={...reportContext},received=reportMessages;
  const candidates=[...received.flatMap(message=>[...(message.text?[{ref:{kind:'message',id:message.id,message:''},text:message.text,photo:''}]:[]),...(message.mediaId?[{ref:{kind:'photo',id:message.mediaId,message:message.id},text:t('case_photo'),photo:message.mediaId}]:[])]),...reportPhotos.map(id=>({ref:{kind:'photo',id,message:''},text:t('case_photo'),photo:id}))];
  const evidence=Array.from(new Map(candidates.map(item=>[`${item.ref.kind}:${item.ref.id}`,item])).values());
  return html`<form class="form-stack" @submit="${async(event:Event)=>{event.preventDefault();const form=event.target as HTMLFormElement,data=new FormData(form),sequence=locationSequence,profileId=own()?.id,target=s.selected;const selected=data.getAll('evidence').map(value=>JSON.parse(String(value)));if(selected.length>5){error(Error('invalid_evidence'));return;}if(await action('report',{...context,evidence:selected,reason:String(data.get('reason')).trim()},'reported')&&form.isConnected&&sequence===locationSequence&&own()?.id===profileId&&s.pane==='report'&&s.selected===target)close();}}"><p>${()=>t(('case_'+context.kind) as TranslationKey)}</p><label class="field"><span>${()=>t('reason')}</span><textarea name="reason" rows="4" minlength="3" maxlength="2000" required></textarea></label><p class="inline-note">${()=>t('evidenceConsent')}</p>${evidence.map(item=>html`<label class="check-row evidence-choice"><input type="checkbox" name="evidence" value="${JSON.stringify(item.ref)}"><span>${item.photo?html`<img src="${mediaUrl(item.photo,true)}" alt="${t('imageDescription')}">`:item.text}</span></label>`)}<button class="primary wide" disabled="${()=>s.busy}">${()=>t('report')}</button></form>`;
}
const titles: Record<Exclude<Pane, ''>, TranslationKey> = { profile: 'profile', edit: 'edit', chats: 'messages', chat: 'messages', filters: 'filters', location: 'location', places: 'places', gatherings: 'gatherings', newPlace: 'addPlace', newGathering: 'addGathering', activity:'activity',settings: 'settings', more: 'more', report: 'report', moderation: 'moderation' };
function paneContent() {
  switch (s.pane) { case 'profile': return profilePane(); case 'edit': return editPane(); case 'chats': return chatList(); case 'chat': return chatPane(); case 'filters': return filterPane(); case 'location': return locationPane(); case 'places': return placesPane(); case 'gatherings': return placesPane(true); case 'newPlace': return createPlacePane(false); case 'newGathering': return createPlacePane(true); case 'settings': return settingsPane(); case 'more': return morePane(); case 'report': return reportPane(); case 'moderation': return cases.pane(true);case 'activity':return cases.pane(); default: return ''; }
}

html`<div class="nav-items">${() => ((['map', 'chat', 'user'] as const).map((symbol, index) => {
  const label: TranslationKey = (['map', 'messages', 'profileShort'] as TranslationKey[])[index]; const pane: Pane = (['', 'chats', 'profile'] as Pane[])[index];
  return html`<button class="${() => s.pane === pane && (pane !== 'profile' || s.selected === own()?.id) || (pane === 'chats' && s.pane === 'chat') ? 'nav-button active' : 'nav-button'}" aria-label="${() => t(label)}" title="${() => t(label)}" @click="${() => pane ? open(pane, pane === 'profile' ? own()?.id || '' : '') : close()}">${icon(symbol, 24)}<span>${() => t(label)}</span>${() => (index === 1 ? html`<b class="nav-badge" hidden="${() => !unread()}">${unread}</b>` : '')}</button>`;
}))}</div><div class="nav-bottom"><button class="${() => ['more', 'settings', 'places', 'gatherings', 'newPlace', 'newGathering', 'activity', 'moderation'].includes(s.pane) ? 'nav-button active' : 'nav-button'}" aria-label="${() => t('more')}" title="${() => t('more')}" @click="${() => open('more')}">${icon('more', 25)}<span>${() => t('more')}</span></button></div>`(document.querySelector('#navigation')!);
html`<div class="wordmark">Dzimumakts<span class="wordmark-dot">.</span></div>`(document.querySelector('#topbar')!);
html`<div class="${() => `nearby-panel${s.compact ? ' compact' : ''}${filteredProfiles().length ? '' : ' empty'}`}"><div class="nearby-heading"><h1><button class="nearby-toggle" aria-expanded="${() => !s.compact}" aria-controls="nearby-people" @click="${() => { s.compact = !s.compact; }}">${() => t('nearby')}<span class="nearby-count">${() => filteredProfiles().length}</span>${icon('chevron', 16)}</button></h1><button class="icon-button filter-button" aria-label="${() => t('filters')}" @click="${() => open('filters')}">${icon('filter', 20)}${() => s.filter !== 'everyone' || s.photosOnly || s.minAge !== 18 || s.maxAge !== 99 || s.interests || s.genderFilters.length || s.orientationFilters.length || s.genderUndisclosed || s.orientationUndisclosed ? html`<i></i>` : ''}</button></div><div class="filter-tabs">${() => ((['everyone', 'online', 'favorites'] as const).map(filter => html`<button class="${() => s.filter === filter ? 'active' : ''}" aria-pressed="${() => s.filter === filter}" @click="${() => { s.filter = filter; drawMap(); }}">${filter === 'favorites' ? icon('star', 14) : ''}${() => t(filter === 'online' ? 'activeOnly' : filter)}</button>`))}</div><div class="people-list" id="nearby-people">${() => filteredProfiles().length ? filteredProfiles().map(row) : emptyState(s.filter === 'favorites' ? 'star' : 'people', s.filter === 'favorites' ? 'noFavorites' : 'noPeople', s.filter === 'favorites' ? 'noFavoritesText' : 'noPeopleText')}</div></div>`(document.querySelector('#nearby')!);
html`<div class="map-actions"><button class="map-location" aria-label="${() => t(own()?.locationSet ? 'location' : 'chooseLocation')}" title="${() => t(own()?.locationSet ? 'location' : 'chooseLocation')}" @click="${() => open('location')}">${icon('target', 20)}<span>${() => t(own()?.locationSet ? 'location' : 'chooseLocation')}</span></button><div class="zoom-buttons"><button aria-label="${() => t('zoomIn')}" @click="${() => map.zoomIn()}">${icon('plus', 20)}</button><button aria-label="${() => t('zoomOut')}" @click="${() => map.zoomOut()}">${icon('minus', 20)}</button></div></div><span class="map-disclaimer">${() => t('preview')} · 18+</span>`(document.querySelector('#map-controls')!);
html`<div class="notices-stack">${() => !s.connected && s.authenticated ? html`<div class="notice error-notice" role="alert"><span>${t('unavailable')}</span><button @click="${() => refresh()}">${t('retry')}</button></div>` : ''}${() => s.error ? html`<div class="notice error-notice" role="alert"><span>${t(s.error)}</span><button aria-label="${t('close')}" @click="${() => { s.error = ''; }}">${icon('close', 17)}</button></div>` : ''}${() => s.mapError && s.authenticated ? html`<div class="notice">${t('mapUnavailable')}</div>` : ''}${() => s.notice ? html`<div class="notice success-notice" role="status">${icon('check', 18)}${s.notice}</div>` : ''}</div>`(document.querySelector('#notices')!);
html`${() => s.pane ? html`<div class="sheet-scrim" @click="${close}"></div><section class="${s.pane === 'chat' ? 'sheet chat-sheet' : 'sheet'}" data-pane="${s.pane}" role="dialog" aria-modal="true" aria-labelledby="sheet-title"><header class="sheet-heading">${()=>s.restricted?languages():''}${() => s.pane === 'chat' ? html`<button class="icon-button" aria-label="${t('back')}" @click="${() => open('chats')}">${icon('back', 21)}</button>` : ''}<h2 id="sheet-title" tabindex="-1">${() => s.pane === 'profile' && s.selected !== own()?.id ? displayName(currentProfile()) : s.pane ? t(titles[s.pane]) : ''}</h2><button class="icon-button" hidden="${()=>s.restricted}" aria-label="${() => t('close')}" @click="${close}">${icon('close', 21)}</button></header><div class="sheet-content">${() => (paneContent())}</div></section>` : ''}`(document.querySelector('#overlay')!);
html`${() => !s.authenticated ? html`<div class="entry-overlay"><div class="entry"><header><div class="entry-wordmark">Dzimumakts<span>.</span></div>${languages()}</header><div class="entry-content"><span class="eyebrow">${() => t('latvia')} · 18+</span><h1>${() => t('welcome')}</h1><p class="entry-description">${() => t('welcomeText')}</p><form @submit="${enter}"><label class="check-row"><input type="checkbox" name="adult" required><span>${() => t('adultRules')}</span></label><button class="primary wide" disabled="${() => s.busy || !s.ready}">${() => t(!s.ready || s.busy ? 'loading' : 'enter')}${icon('arrow', 20)}</button></form>${() => s.authEnabled ? html`<a class="text-button wide returning-signin" href="/auth/login">${t('returningSignIn')}</a>` : ''}<p class="entry-privacy">${icon('shield', 17)}${() => t('guestHint')}</p>${() => !s.connected ? html`<button class="text-button wide" @click="${boot}">${t('retry')}</button>` : ''}<details class="entry-details"><summary>${() => t('rules')}</summary><p>${() => t('rulesText')}</p></details><details class="entry-details"><summary>${() => t('privacy')}</summary><p>${() => t('privacyText')}</p><p>${() => t('previewPrivacy')}</p></details></div><footer><span>© ${new Date().getFullYear()} Dzimumakts</span><span>${() => t('preview')} · LV</span></footer></div></div>` : ''}`(document.querySelector('#gate')!);
document.documentElement.dataset.tuvumaUi = 'arrow';
document.documentElement.dataset.tuvumaDesign = 'map-first-dark';
document.documentElement.lang = s.lang;
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && s.pane) close();
  if (event.key === 'Tab' && s.pane) { const sheet = document.querySelector('.sheet'); const focusable = Array.from(sheet?.querySelectorAll<HTMLElement>('button:not([disabled]),a[href],input:not([disabled]),textarea:not([disabled]),select:not([disabled]),summary,[tabindex="0"]') || []).filter(element => element.getClientRects().length && !element.closest('[hidden]') && (!element.closest('details:not([open])') || element.matches('details:not([open]) > summary'))); if (!focusable?.length) return; const first = focusable[0], last = focusable[focusable.length - 1]; if (event.shiftKey && (document.activeElement === first || document.activeElement === sheet?.querySelector('#sheet-title'))) { event.preventDefault(); last.focus(); } else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); } }
});
document.addEventListener('visibilitychange', () => { if (document.hidden) disconnectEvents(); else void refreshVisible(); });
window.addEventListener('online', () => { void refresh(); connectEvents(); });
window.addEventListener('offline', () => { s.connected = false; });
// A bounded fallback keeps the app usable when a network blocks WebSockets.
setInterval(() => { if(!document.hidden&&Date.now()-lastVisibleRefresh>=60000){void refreshVisible();return;} if ((socket?.readyState !== WebSocket.OPEN || Date.now() - lastSelection > 60000) && !document.hidden && !s.busy && !['edit', 'newPlace', 'newGathering', 'report', 'filters'].includes(s.pane)) void refresh(); }, 15000);
syncFocus();
void boot();
