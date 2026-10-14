const numeric = new WeakMap<object, Map<string,string>>();
export function parseJSON(input:Buffer|string):any {
  const text=typeof input==='string'?input:new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(input);
  let depth=0,string=false,escape=false,start=0;
  for(let i=0;i<text.length;i++) {
    const char=text[i];
    if(string){if(escape)escape=false;else if(char==='\\')escape=true;else if(char==='"'){
      string=false;if(!(JSON.parse(text.slice(start,i+1)) as any).isWellFormed())throw Error('request_failed');
    }}
    else if(char==='"'){string=true;start=i;}
    else if(char==='{'||char==='['){if(++depth>=128)throw Error('request_failed');}
    else if(char==='}'||char===']')depth--;
    else if(char==='-'||char>='0'&&char<='9'){
      let end=i+1;while(end<text.length&&/[0-9.eE+-]/.test(text[end]))end++;
      if(!Number.isFinite(JSON.parse(text.slice(i,end))))throw Error('request_failed');i=end-1;
    }
  }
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
