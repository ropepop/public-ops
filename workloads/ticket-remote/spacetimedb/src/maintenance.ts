import {SenderError,t} from 'spacetimedb/server';
import {db,type Context,type Viewer} from './schema';
import {clientEmail,requireOwner,OPERATOR_IDENTITY} from './auth';
import {cleanTicket,trim,now} from './primitives';
import {coldTicketBlocked} from './cold_state';

export const ticketremote_owner_set_maintenance=db.reducer({ticketId:t.string(),paused:t.bool()},(ctx,{ticketId,paused})=>{
  const ticket=cleanTicket(ticketId);
  if(trim(ctx.sender.toHexString())!==OPERATOR_IDENTITY){const email=clientEmail(ctx,ticket);requireOwner(ctx,ticket,email);}
  const table=ctx.db.ticketremote_maintenance,row={ticketId:ticket,paused,updatedAt:now(ctx)};
  if(table.ticketId.find(ticket))table.ticketId.update(row);else table.insert(row);
  if(paused){
    const phones=ctx.db.ticketremote_phone_control_state;
    for(const phone of phones.ticketBackend.filter(ticket)){
      if(phone.ready)phones.id.update({...phone,ready:false,busy:true,expiresAt:row.updatedAt,updatedAt:row.updatedAt});
    }
  }
});
export function maintenancePaused(ctx:Pick<Viewer,'db'>,ticket:string){return ctx.db.ticketremote_maintenance.ticketId.find(cleanTicket(ticket))?.paused??false;}
export function requireNewPhoneAdmission(ctx:Context,ticket:string){
  if(coldTicketBlocked(ctx,ticket))throw new SenderError('ticket_cold_restart');
  if(maintenancePaused(ctx,ticket))throw new SenderError('ticket_maintenance');
}
