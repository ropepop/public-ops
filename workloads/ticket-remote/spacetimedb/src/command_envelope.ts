import {SenderError} from 'spacetimedb/server';
import {byteLength,commandCanonical,digest,parseMillis,saturatingI64} from './primitives';

export function requireCommandVersion(version:number){
  if(version===2)return;
  throw new SenderError(version===1?'ticket_client_reload_required':'unsupported_ticket_command_version');
}
export function commandPayload(operation:string,payload:string):Record<string,string>{
  if(byteLength(payload)>2048)throw new SenderError('invalid_ticket_command_payload');
  let value:unknown;try{value=JSON.parse(payload);}catch{throw new SenderError('invalid_ticket_command_payload');}
  if(!value||typeof value!=='object'||Array.isArray(value))throw new SenderError('invalid_ticket_command_payload');
  const allowed=operation==='control_code'?['sessionId','digits']:['vivi_full_reset','vivi_logout_login','vivi_logout_login_redetect'].includes(operation)?['credentialRevision']:
    ['open_latest_unactivated','open_latest_and_register','register_current','show_recent_activated','return_to_latest_unactivated','redetect_latest'].includes(operation)?['source','reason']:undefined;
  if(!allowed)throw new SenderError('invalid_ticket_command_operation');
  for(const [key,field] of Object.entries(value))if(!allowed.includes(key)||typeof field!=='string'||!field.isWellFormed())throw new SenderError('invalid_ticket_command_payload');
  return value as Record<string,string>;
}
export const commandFingerprint=(operation:string,context:string,issuedAt:string,payload:Record<string,string>)=>digest(commandCanonical(operation,context,issuedAt,payload));
export function commandTimeValid(issuedAt:string,clock:string){
  const issued=parseMillis(issuedAt),age=saturatingI64(parseMillis(clock)-issued);return issued>0n&&age>=-2000n&&age<30000n;
}
