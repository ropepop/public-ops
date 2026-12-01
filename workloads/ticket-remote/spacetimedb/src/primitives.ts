import {sha256} from '@noble/hashes/sha2.js';
import type {Context} from './schema';

export const I64_MIN=-(1n<<63n),I64_MAX=(1n<<63n)-1n;
export const trim=(value:string)=>value.replace(/^\p{White_Space}+|\p{White_Space}+$/gu,'');
export const cleanEmail=(value:string)=>trim(value).replace(/[A-Z]/g,c=>c.toLowerCase());
export const cleanTicket=(value:string)=>trim(value)||'example-service-10';
const encoder=new TextEncoder();
export const byteLength=(value:string)=>encoder.encode(value).length;
export function digest(value:string){return Array.from(sha256(encoder.encode(value)),n=>n.toString(16).padStart(2,'0')).join('');}
export function accountScope(value:string){return digest(cleanEmail(value));}
export const cleanBackend=(value:string)=>trim(value)||'pixel';
export const memberId=(ticket:string,email:string)=>`${cleanTicket(ticket)}:${cleanEmail(email)}`;
export const phoneId=(ticket:string,backend:string)=>`${cleanTicket(ticket)}:${cleanBackend(backend)}`;
export const limitStateId=(ticket:string,email:string)=>`${cleanTicket(ticket)}:${accountScope(email)}:member-limits`;
export const activityId=(ticket:string,scope:string,day:string)=>`${cleanTicket(ticket)}:${trim(scope)}:${trim(day)}`;
export const actionId=(ticket:string,backend:string,command:string)=>`ticket-action-v3:${cleanTicket(ticket)}:${cleanBackend(backend)}:${trim(command)}`;
export const boundedText=(value:string,max:number)=>Array.from(value).slice(0,max).join('');
export const safeToken=(value:string,fallback:string)=>(trim(value)||fallback).replace(/[^A-Za-z0-9_-]/gu,'_');
export const nonEmpty=(value:string,fallback:string)=>trim(value)||fallback;
export const allowlisted=(value:string,allowed:readonly string[],fallback:string)=>allowed.includes(trim(value))?trim(value):fallback;
export function parseJson(value:string):unknown{
  return JSON.parse(value,(key,value)=>{
    if(!key.isWellFormed()||typeof value==='string'&&!value.isWellFormed()||typeof value==='number'&&!Number.isFinite(value))throw Error('invalid JSON value');
    return value;
  });
}
export function jsonWithIntegers(value:string,integerStrings=false){
  const integers=new WeakMap<object,Map<string,bigint>>();
  const parsed:unknown=JSON.parse(value,function(this:object,key:string,field:unknown,context?:{source?:string}){
    if(!key.isWellFormed()||typeof field==='string'&&!field.isWellFormed()||typeof field==='number'&&!Number.isFinite(field))throw Error('invalid JSON value');
    let integer:bigint|undefined;
    if(typeof field==='number'){
      // Native token text preserves Rust's integer/floating distinction and wide integers.
      const source=context?.source;if(source===undefined)throw Error('JSON number source required');
      if(/^-?(?:0|[1-9][0-9]*)$/.test(source)&&source!=='-0'){
        integer=BigInt(source);
      }
    }else if(integerStrings&&typeof field==='string'){
      const source=trim(field);
      if(/^[+-]?[0-9]+$/.test(source)){const value=BigInt(source);if(value>=I64_MIN&&value<=I64_MAX)integer=value;}
    }
    if(integer!==undefined){let fields=integers.get(this);if(!fields){fields=new Map();integers.set(this,fields);}fields.set(key,integer);}
    return field;
  });
  return {value:parsed,integer:(key:string)=>parsed!==null&&typeof parsed==='object'?integers.get(parsed)?.get(key):undefined};
}
export function safeJsonString(value:string,max:number){
  let raw=trim(value)||'{}';try{parseJson(raw);}catch{raw='{}';}
  return boundedText(raw,max);
}
export const saturatingI64=(value:bigint)=>value<I64_MIN?I64_MIN:value>I64_MAX?I64_MAX:value;
export const saturatingU32=(value:number)=>Math.min(0xffffffff,Math.max(0,value));
export const validIdentifier=(value:string)=>/^[A-Za-z0-9_-]{1,80}$/.test(value);
export const validScheduleIdentifier=(value:string)=>/^[A-Za-z0-9_:-]{1,120}$/.test(value);
export const validPublicIdentifier=(value:string)=>/^[A-Za-z0-9_-]{1,64}$/.test(value);
export const cleanRole=(value:string)=>['owner','admin'].includes(trim(value))?trim(value):'member';
export function publicHash(value:string,length:number){
  let hash=0x811c9dc5;
  for(const byte of encoder.encode(trim(value)))hash=Math.imul(hash^byte,0x01000193)>>>0;
  return hash.toString(36).padStart(length,'0').slice(0,length);
}
export const publicId=(email:string)=>publicHash(cleanEmail(email),4);
// All producer field names are ASCII; Rust's JSON map sorts them before serialization.
export const jsonObject=(value:Record<string,unknown>)=>JSON.stringify(Object.fromEntries(Object.keys(value).sort().map(key=>[key,value[key]])));
export function commandCanonical(operation:string,context:string,issuedAt:string,payload:Record<string,string>){
  // The current command owner admits only its ASCII field names and string values.
  return JSON.stringify([operation,context,issuedAt,Object.fromEntries(Object.keys(payload).sort().map(key=>[key,payload[key]]))]);
}
export function iso(micros:bigint):string{
  let seconds=micros/1000000n,fraction=micros%1000000n;
  if(fraction<0n){seconds--;fraction+=1000000n;}
  const date=new Date(Number(seconds)*1000),year=date.getUTCFullYear();
  if(!Number.isFinite(year)||year < -262143||year > 262142)return '1970-01-01T00:00:00Z';
  let base=date.toISOString().slice(0,-5);
  if(year<0||year>9999)base=base.replace(/^[+-]\d{6}/,(year<0?'-':'+')+String(Math.abs(year)).padStart(4,'0'));
  const decimal=fraction===0n?'':fraction%1000n===0n?'.'+String(fraction/1000n).padStart(3,'0'):'.'+String(fraction).padStart(6,'0');
  return base+decimal+'+00:00';
}
// Date owns calendar arithmetic; explicit fields prevent its permissive overflow parsing.
export function parsedMicros(value:string):bigint|undefined{
  const match=/^([+-]\d+|\d{1,4})\p{White_Space}*-\p{White_Space}*(\d{1,2})\p{White_Space}*-\p{White_Space}*(\d{1,2})[Tt ]\p{White_Space}*(\d{1,2})\p{White_Space}*:\p{White_Space}*(\d{1,2})\p{White_Space}*:\p{White_Space}*(\d{1,2})(?:\.(\d+))?\p{White_Space}*(Z|UTC|[+-]\d{2}(?::|\p{White_Space}*)\d{2})$/iu.exec(trim(value));
  if(!match)return;
  const [year,month,day,hour,minute,second]=match.slice(1,7).map(Number);
  if(year < -262143||year > 262142||month<1||month>12||day<1||day>31||hour>23||minute>59||second>60)return;
  const date=new Date(0);date.setUTCFullYear(year,month-1,day);date.setUTCHours(hour,minute,Math.min(second,59),0);
  if(date.getUTCFullYear()!==year||date.getUTCMonth()!==month-1||date.getUTCDate()!==day)return;
  const zone=match[8],offset=/^[+-]/.test(zone)?zone.match(/^([+-])(\d{2})(?::|\p{White_Space}*)(\d{2})$/u):null;
  if(offset&&(Number(offset[2])>23||Number(offset[3])>59))return;
  const minutes=offset?(Number(offset[2])*60+Number(offset[3]))*(offset[1]==='-'?-1:1):0;
  const fraction=BigInt((match[7]??'').slice(0,6).padEnd(6,'0'));
  return BigInt(date.getTime()-minutes*60000)*1000n+fraction+(second===60?1000000n:0n);
}
export const parseMicros=(value:string)=>parsedMicros(value)??0n;
export const parseMillis=(value:string)=>parseMicros(value)/1000n;
export function frameOrdinal(value:string){return value.replace(/[^0-9]/gu,'').slice(0,24)||'0';}
export function frameOrdinalNumber(value:string){
  value=trim(value);if(!/^[+-]?[0-9]+$/.test(value))return 0n;
  const parsed=BigInt(value);return parsed<I64_MIN||parsed>I64_MAX?0n:parsed;
}
export const canonicalTime=(value:string)=>iso(parseMicros(value));
export const addMillis=(value:string,millis:bigint)=>iso(saturatingI64(parseMicros(value)+saturatingI64(millis*1000n)));
export const now=(ctx:Context)=>iso(ctx.timestamp.microsSinceUnixEpoch);
export const nowOr=(ctx:Context,value:string)=>trim(value)||now(ctx);
const riga=new Intl.DateTimeFormat('en-CA',{timeZone:'Europe/Riga',era:'short',year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'});
function parts(ms:number){
  const values=riga.formatToParts(new Date(ms)),result=Object.fromEntries(values.filter(p=>p.type!=='literal'&&p.type!=='era').map(p=>[p.type,Number(p.value)]));
  if(values.find(p=>p.type==='era')?.value==='BC')result.year=1-result.year;
  return result;
}
export function rigaBucket(ms:number,retentionDays:number){
  const local=parts(ms),year=local.year<0?'-'+String(-local.year).padStart(3,'0'):String(local.year).padStart(4,'0'),day=`${year}-${String(local.month).padStart(2,'0')}-${String(local.day).padStart(2,'0')}`;
  const expiry=new Date(0);expiry.setUTCFullYear(local.year,local.month-1,local.day+retentionDays);expiry.setUTCHours(0,0,0,0);
  const wanted=expiry.getTime(),matches:number[]=[];
  for(const probe of [wanted-86400000,wanted,wanted+86400000]){
    const p=parts(probe),wall=new Date(0);wall.setUTCFullYear(p.year,p.month-1,p.day);wall.setUTCHours(p.hour,p.minute,p.second,0);
    const offset=wall.getTime()-probe,candidate=wanted-offset,q=parts(candidate);
    if(q.year===expiry.getUTCFullYear()&&q.month===expiry.getUTCMonth()+1&&q.day===expiry.getUTCDate()&&!q.hour&&!q.minute&&!q.second)matches.push(candidate);
  }
  if(!matches.length)throw Error('activity expiry boundary unavailable');
  return {day,hour:local.hour,expiresAt:iso(BigInt(Math.min(...matches))*1000n)};
}
