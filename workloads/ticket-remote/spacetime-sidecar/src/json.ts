import {HttpError} from './errors';
export type Fields = Record<string, 'string' | 'bool' | 'u32' | 'u64' | 'i64' | 'strings' | 'i64s' | 'bool?'>;

export function decode(body: Buffer, fields: Fields): Record<string, any> {
  if (!body.length) throw new HttpError(400, 'JSON request body is required');
  try {
    const text = new TextDecoder('utf-8', {fatal:true,ignoreBOM:true}).decode(body);
    let depth = 0, quoted = false, escape = false, start = 0;
    const keys = new Set<string>();
    for (let i=0; i<text.length; ++i) {
      const c=text[i];
      if (quoted) {
        if (escape) {escape=false; continue;}
        if (c==='\\') {escape=true; continue;}
        if (c==='"') {
          quoted=false;
          const decoded=JSON.parse(text.slice(start,i+1));
          if (!decoded.isWellFormed()) throw Error('invalid unicode escape');
          if (depth===1 && /^\s*:/.test(text.slice(i+1))) {
            if (keys.has(decoded)) throw Error('duplicate field');
            keys.add(decoded);
          }
        }
      } else if(c==='"') {quoted=true;start=i;}
      else if(c==='{' || c==='[') {if (++depth >= 128) throw Error('recursion limit exceeded');}
      else if(c==='}' || c===']') {--depth;}
    }
    const value=JSON.parse(text, (_key, v, context) => {
      if (typeof v === 'number') {
        if (!Number.isFinite(v)) throw Error('number out of range');
        if (/^-?\d+$/.test(context.source) && context.source!=='-0') return BigInt(context.source);
      }
      return v;
    });
    if (!value || typeof value!=='object' || Array.isArray(value)) throw Error('expected object');
    for (const key of Object.keys(value)) if (!Object.hasOwn(fields,key)) throw Error('unknown field');
    const integer=(v:any, min:bigint, max:bigint) => typeof v==='bigint' && v>=min && v<=max;
    for (const [key,type] of Object.entries(fields)) {
      const v=value[key];
      if (type==='bool?' && v===undefined) {value[key]=false;continue;}
      const valid = type==='string' ? typeof v==='string' : type==='bool' || type==='bool?' ? typeof v==='boolean'
        : type==='u32' ? integer(v,0n,4294967295n) : type==='u64' ? integer(v,0n,18446744073709551615n)
        : type==='i64' ? integer(v,-9223372036854775808n,9223372036854775807n)
        : type==='strings' ? Array.isArray(v) && v.every(x=>typeof x==='string')
        : Array.isArray(v) && v.every(x=>integer(x,-9223372036854775808n,9223372036854775807n));
      if (!valid) throw Error(`invalid field ${key}`);
      if (type==='u32') value[key]=Number(v);
    }
    return value;
  } catch(error) {
    throw new HttpError(400, `invalid JSON request body: ${error instanceof Error ? error.message : 'invalid JSON'}`);
  }
}
