import {empty,type Profile,type State,type Lifecycle,type Action,type Api} from './state';
import type {Language} from './i18n';
import type L from 'leaflet';

type Context={s:State,lifecycle:Lifecycle,api:Api,action:Action,refresh:()=>Promise<void>,connectEvents:()=>void,syncFocus:()=>void,setLanguage:(language:Language,persist?:boolean)=>void,signInReturn:()=>void,error:(error:unknown)=>void,close:()=>void,map:Pick<L.Map,'setView'>,eventsNeedRefresh:()=>boolean};
export function createLocation({s,lifecycle,api,action,refresh,connectEvents,syncFocus,setLanguage,signInReturn,error,close,map,eventsNeedRefresh}:Context){
const own=()=>s.snap.me;
let entryLocation:Promise<{lat:number,lng:number}|undefined>|undefined;
let lastVisibleRefresh=Date.now(),refreshingLocation=false;
async function boot() {
  try {
    const session = await api<{ authenticated: boolean; profile: Profile | null; authEnabled: boolean; admin: boolean;restricted:boolean }>('/api/session');
    s.authenticated = session.authenticated; s.restricted=session.restricted; s.authEnabled = session.authEnabled;
    if (session.profile) { s.snap = { ...empty, me: session.profile, admin: session.admin }; if(session.profile.language)setLanguage(session.profile.language, false); if (session.profile.locationSet) map.setView([session.profile.lat, session.profile.lng], 13); }
    s.connected = true; if(!s.restricted&&!document.hidden){if(session.authenticated)void refreshLocation();else entryLocation??=locate();} await refresh(); connectEvents(); syncFocus();
  } catch (e) { s.connected = false; error(e); }
  finally { s.ready = true; signInReturn(); }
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
  const profileId=own()?.id,sequence=lifecycle.sequence;refreshingLocation=true;
  try {
    const permission=await navigator.permissions.query({name:'geolocation'});
    if(permission.state==='granted'&&!document.hidden&&s.authenticated&&!s.restricted&&own()?.id===profileId&&sequence===lifecycle.sequence)await locate(false,true);
  } catch {} finally {refreshingLocation=false;}
}
function cancelLocation() { lifecycle.sequence++; s.locating = false; }
async function locate(exact = false, automatic = false) {
  if (s.locating || s.busy || !s.connected) return;
  if (!navigator.geolocation) { s.error = 'locationUnavailable'; return; }
  const sequence = ++lifecycle.sequence, profileId = own()?.id, target = s.selected, pane = s.pane, beforeEntry = !s.authenticated;
  if (exact && (!s.authenticated || pane !== 'chat' || !target)) return;
  s.locating = true; s.error = '';
  const current = () => sequence === lifecycle.sequence && own()?.id === profileId && s.pane === pane && s.selected === target && (!automatic || !document.hidden && s.authenticated && !s.restricted);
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
  } finally { if (sequence === lifecycle.sequence) s.locating = false; }
}
async function saveLocation(lat: number, lng: number, source: 'device' | 'city' | 'map', automatic = false) {
  cancelLocation();
  if (await action('location', { lat: Math.round(lat * 100) / 100, lng: Math.round(lng * 100) / 100, source }, automatic ? undefined : 'locationSaved')) {
    const profile = own();
    if (!automatic && profile?.locationSet) map.setView([profile.lat, profile.lng], 13);
    if (!automatic && s.pane === 'location') close();
  }
}
function periodic(){ if(!document.hidden&&Date.now()-lastVisibleRefresh>=60000){void refreshVisible();return;} if (eventsNeedRefresh() && !document.hidden && !s.busy && !['edit', 'newPlace', 'newGathering', 'report', 'filters'].includes(s.pane)) void refresh(); }
return {boot,enter,refreshVisible,cancelLocation,locate,saveLocation,periodic};
}
