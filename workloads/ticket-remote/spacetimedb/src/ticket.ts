import type {Context} from './schema';
import {cleanTicket,trim,nonEmpty} from './primitives';

export function ensureTicket(ctx:Context,ticketId:string,displayName:string,clock:string){
  const id=cleanTicket(ticketId),table=ctx.db.ticketremote_ticket,existing=table.id.find(id);
  if(existing){
    if(trim(displayName)&&existing.displayName!==trim(displayName))return table.id.update({...existing,displayName:trim(displayName),updatedAt:clock});
    return existing;
  }
  return table.insert({id,displayName:nonEmpty(displayName,'ViVi timed ticket'),createdAt:clock,updatedAt:clock});
}
