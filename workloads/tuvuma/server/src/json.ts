import {validJsonLexemes} from '../../shared/json-lexemes';

const numeric = new WeakMap<object, Map<string,string>>();
export function parseJSON(input:Buffer|string):any {
  const text=typeof input==='string'?input:new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(input);
  if(!validJsonLexemes(text))throw Error('request_failed');
  return (JSON.parse as any)(text,function(this:object,key:string,value:any,context?:{source?:string}) {
    if(typeof value!=='number')return value;
    if(!Number.isFinite(value))throw Error('request_failed');
    if(context?.source){let fields=numeric.get(this);if(!fields)numeric.set(this,fields=new Map());fields.set(key,context.source);
      if(/^-?\d+$/.test(context.source)&&!Number.isSafeInteger(value)) {
        const integer=BigInt(context.source);
        if(integer>=-(1n<<63n)&&integer<(1n<<64n))return (JSON as any).rawJSON(context.source);
      }
    }
    return value;
  });
}
export function unsignedField(value:any,key:string):bigint|undefined {
  const source=value&&typeof value==='object'?numeric.get(value)?.get(key):undefined;
  if(!source||!/^\d+$/.test(source))return undefined;
  const integer=BigInt(source);return integer<(1n<<64n)?integer:undefined;
}
