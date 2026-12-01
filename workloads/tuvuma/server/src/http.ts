import type {IncomingMessage} from 'node:http';

export type Reply={status:number,headers:Record<string,string|string[]>,body:string|Buffer};
export const json=(status:number,value:unknown):Reply=>({status,headers:{'content-type':'application/json; charset=utf-8','cache-control':'no-store'},body:JSON.stringify(value)});
export const redirect=(location:string):Reply=>{if(/[^\x20-\x7e]/.test(location))throw Error('invalid_login');return{status:302,headers:{location},body:''};};
export const param=(url:URL,name:string)=>url.searchParams.get(name)??'';
export function header(request:IncomingMessage,name:string) {
  for(let n=0;n<request.rawHeaders.length;n+=2)if(request.rawHeaders[n].toLowerCase()===name){const value=request.rawHeaders[n+1];return /[^\x20-\x7e\t]/.test(value)?'':value;}
  return '';
}
export function cookie(request:IncomingMessage,name:string) {
  let value='';for(const part of header(request,'cookie').split(';')){const raw=part.trim(),at=raw.indexOf('=');if(at>=0&&raw.slice(0,at)===name)value=raw.slice(at+1);}return value;
}
