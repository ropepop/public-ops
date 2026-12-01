import {meetingTimestamp} from './meeting-time';
import type {State,Lifecycle,Action,Api,Pane} from './state';
import type {TranslationKey} from './i18n';
import type L from 'leaflet';

type Context={s:State,lifecycle:Lifecycle,api:Api,action:Action,refresh:()=>Promise<void>,notify:(key:TranslationKey)=>void,error:(error:unknown,privateUpload?:boolean)=>void,close:()=>void,open:(pane:Pane,target?:string)=>void,map:Pick<L.Map,'setView'>,photoBlob:(file:File)=>Promise<Blob>};
export function createActions({s,lifecycle,api,action,refresh,notify,error,close,open,map,photoBlob}:Context){
const own=()=>s.snap.me;
let messageAttempt:{target:string,text:string,nonce:string}|undefined;
async function upload(event: Event, isPrivate = false) {
  const input = event.target as HTMLInputElement; const file = input.files?.[0]; if (!file || s.uploading) return;
  const sequence = lifecycle.sequence, profileId = own()?.id, target = s.selected, pane = s.pane;
  const current = () => sequence === lifecycle.sequence && s.authenticated && own()?.id === profileId && s.pane === pane && s.selected === target;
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
  const sequence = lifecycle.sequence, profileId = own()?.id, age = Number(data.get('age'));
  if (await action('profile', { ...own(), name: `${data.get('name') || ''}`.trim(), age, ...(own()?.age === 0 && age > 0 ? { ageDisclosed: true } : {}), bio: `${data.get('bio')}`.trim(), genders:data.getAll('genders'),orientations:data.getAll('orientations'),lookingFor:data.getAll('lookingFor'),genderText:`${data.get('genderText')||''}`.trim(),orientationText:`${data.get('orientationText')||''}`.trim(),interests: `${data.get('interests')}`.split(',').map(x => x.trim()).filter(Boolean).slice(0, 10), language: s.lang }, 'saved') && form.isConnected && sequence === lifecycle.sequence && s.authenticated && own()?.id === profileId && s.pane === 'edit') open('profile', profileId);
}
async function sendMessage(event: Event) {
  event.preventDefault(); const form = event.target as HTMLFormElement; const input = form.elements.namedItem('message') as HTMLInputElement; const value = input.value, text = value.trim(); if (!text) return;
  const sequence = lifecycle.sequence, profileId = own()?.id, target = s.selected, pane = s.pane;
  if (!s.authenticated || !profileId || pane !== 'chat' || !target) return;
  if (!messageAttempt || messageAttempt.target !== target || messageAttempt.text !== text) messageAttempt = { target, text, nonce: crypto.randomUUID() };
  const attempt = messageAttempt;
  if (await action('message', attempt)) {
    if (messageAttempt === attempt) messageAttempt = undefined;
    if (sequence === lifecycle.sequence && s.authenticated && own()?.id === profileId && s.pane === pane && s.selected === target && input.isConnected && input.value === value) {
      input.value = ''; if (form.contains(document.activeElement)) input.focus();
    }
  }
}
async function submitPlace(event: Event, gathering: boolean, point: { lat: number; lng: number }) {
  event.preventDefault(); const form = event.target as HTMLFormElement, data = new FormData(form);
  const position = { lat: point.lat, lng: point.lng }, sequence = lifecycle.sequence, profileId = own()?.id, pane = s.pane;
  try {
    const startsAt = gathering ? meetingTimestamp(`${data.get('day')}`, `${data.get('time')}`, Date.now()) : undefined;
    const saved = await action(gathering ? 'gathering' : 'place', { title: `${data.get('title')}`.trim(), description: `${data.get('description')}`.trim(), ...position, ...(gathering ? { startsAt } : {}) }, 'saved');
    if (saved && form.isConnected && sequence === lifecycle.sequence && own()?.id === profileId && s.pane === pane) {
      map.setView([position.lat, position.lng], 13); open(gathering ? 'gatherings' : 'places');
    }
  } catch (cause) { error(cause); }
}
async function submitReport(event:Event,context:{kind:string,target:string,resourceId:string}){event.preventDefault();const form=event.target as HTMLFormElement,data=new FormData(form),sequence=lifecycle.sequence,profileId=own()?.id,target=s.selected;const selected=data.getAll('evidence').map(value=>JSON.parse(String(value)));if(selected.length>5){error(Error('invalid_evidence'));return;}if(await action('report',{...context,evidence:selected,reason:String(data.get('reason')).trim()},'reported')&&form.isConnected&&sequence===lifecycle.sequence&&own()?.id===profileId&&s.pane==='report'&&s.selected===target)close();}
return {upload,saveProfile,sendMessage,submitPlace,submitReport};
}
