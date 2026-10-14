import { SenderError } from 'spacetimedb/server';
import { sha256 } from '@noble/hashes/sha2.js';

export const I64_MIN = -(1n << 63n), I64_MAX = (1n << 63n) - 1n;
const encoder = new TextEncoder();
export const bytes = (value: string) => encoder.encode(value).length;
export function fail(message: string): never { throw new SenderError(message); }
export const key = (a: string, b: string, kind: string) => `${a}:${b}:${kind}`;
export const thread = (a: string, b: string) => a < b ? key(a,b,'chat') : key(b,a,'chat');
export const language = (value: string) => ['lv','en','ru'].includes(value) ? value : 'lv';
export function hash(value: string): string {
  return Array.from(sha256(encoder.encode(value)), b => b.toString(16).padStart(2,'0')).join('');
}
export function string(value: any, field: string, max: number): string {
  const input = typeof value?.[field] === 'string' ? value[field] : '';
  // Rust trim uses Unicode White_Space; JavaScript trim additionally removes the BOM.
  const result = input.replace(/^\p{White_Space}+|\p{White_Space}+$/gu,'');
  if (Array.from(result).length > max || /[\x00-\x09\x0b-\x1f\x7f-\x9f]/u.test(result)) fail(`invalid_${field}`);
  return result;
}
export function coords(lat: number, lng: number): [number,number] {
  if (!Number.isFinite(lat) || !Number.isFinite(lng) || lat < 55.5 || lat > 58.2 || lng < 20.5 || lng > 28.5) fail('location_outside_latvia');
  return [Math.round(lat * 100) / 100, Math.round(lng * 100) / 100];
}
export function point(value: any): [number,number] {
  if (typeof value?.lat !== 'number' && typeof value?.lat !== 'bigint') fail('invalid_lat');
  if (typeof value?.lng !== 'number' && typeof value?.lng !== 'bigint') fail('invalid_lng');
  return coords(Number(value.lat),Number(value.lng));
}
export function checkedI64(value: bigint): bigint {
  if (value < I64_MIN || value > I64_MAX) fail('history_limit');
  return value;
}
export function firstHistoryRank(tail: bigint, before: bigint, timestamp: (rank: bigint) => bigint): bigint {
  if (before === 0n) return tail;
  let low=tail, high=0n;
  while (low < high) {
    const mid=low+(high-low)/2n;
    if (timestamp(mid) < before) high=mid; else low=mid+1n;
  }
  return low;
}

const numeric = new WeakMap<object,Map<string,string>>();
export function parseJSON(text: string): any {
  let depth=0, quoted=false, escape=false, start=0;
  try {
    for (let i=0;i<text.length;i++) {
      const char=text[i];
      if (quoted) {
        if (escape) escape=false;
        else if (char==='\\') escape=true;
        else if (char==='"') { quoted=false; if (!JSON.parse(text.slice(start,i+1)).isWellFormed()) fail('invalid_json'); }
      } else if (char==='"') { quoted=true; start=i; }
      else if (char==='{' || char==='[') { if (++depth >= 128) fail('invalid_json'); }
      else if (char==='}' || char===']') depth--;
      else if (char==='-' || char>='0' && char<='9') {
        let end=i+1; while (end<text.length && /[0-9.eE+-]/.test(text[end])) end++;
        if (!Number.isFinite(JSON.parse(text.slice(i,end)))) fail('invalid_json'); i=end-1;
      }
    }
    return (JSON.parse as any)(text,function(this: object, field: string, value: any, context?: {source?: string}) {
      if (typeof value !== 'number') return value;
      if (context?.source) {
        let fields=numeric.get(this); if (!fields) numeric.set(this,fields=new Map()); fields.set(field,context.source);
        if (/^-?\d+$/.test(context.source) && !Number.isSafeInteger(value)) {
          const integer=BigInt(context.source);
          if (integer>=I64_MIN && integer<(1n<<64n)) return integer;
        }
      }
      return value;
    });
  } catch { return fail('invalid_json'); }
}
export function integer(value: any, field: string, signed: boolean): bigint | undefined {
  const source=value && typeof value==='object' ? numeric.get(value)?.get(field) : undefined;
  if (!source || !(signed ? /^-?\d+$/ : /^\d+$/).test(source) || source==='-0') return undefined;
  const result=BigInt(source);
  return result >= (signed ? I64_MIN : 0n) && result <= (signed ? I64_MAX : (1n<<64n)-1n) ? result : undefined;
}
export const json = (value: unknown): string => JSON.stringify(value,(_field,value) => typeof value==='bigint' ? (JSON as any).rawJSON(value.toString()) : value);
