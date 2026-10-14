import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremoteMemberDailyActions} from './types';
import {requireService,isMember,isGuestActor} from './auth';
import {cleanTicket,cleanEmail,accountScope,activityId,actionId,now,parseMicros,parsedMicros,rigaBucket,saturatingU32,I64_MIN} from './primitives';

export function ensureTracking(ctx:Context,ticket:string){
  const table=ctx.db.ticketremote_action_statistics_tracking;
  if(!table.id.find(ticket))table.insert({id:ticket,startedAt:now(ctx),streamingStartedAt:undefined});
}
function countedKind(operation:string){return ['register_current','open_latest_and_register'].includes(operation)?'registration':operation==='control_code'?'control_code':undefined;}
function bucketAt(clock:string,days:number){
  const micros=parsedMicros(clock);if(micros===undefined)return;
  try{return rigaBucket(Number(micros/1000n),days);}catch{return;}
}
function increment(row:TicketremoteMemberDailyActions,kind:string,hour:number,success:boolean){
  const [attempts,successes]=kind==='registration'?[row.registrationAttempts,row.registrationSuccesses]:kind==='control_code'?[row.controlCodeAttempts,row.controlCodeSuccesses]:[[],[]];
  if(hour<0||hour>=attempts.length||hour>=successes.length)return false;
  if(success){if(successes[hour]>=attempts[hour])return false;successes[hour]=saturatingU32(successes[hour]+1);}
  else attempts[hour]=saturatingU32(attempts[hour]+1);
  return true;
}
export function recordAttempt(ctx:Context,ticket:string,email:string,operation:string){
  const kind=countedKind(operation);if(!kind)return;
  const bucket=bucketAt(now(ctx),30);if(!bucket)return;
  ensureTracking(ctx,ticket);
  const table=ctx.db.ticketremote_member_daily_actions,scope=accountScope(email),id=activityId(ticket,scope,bucket.day),existing=table.id.find(id);
  const row=existing??{id,ticketId:ticket,accountScopeId:scope,day:bucket.day,registrationAttempts:Array(24).fill(0),registrationSuccesses:Array(24).fill(0),controlCodeAttempts:Array(24).fill(0),controlCodeSuccesses:Array(24).fill(0),expiresAt:bucket.expiresAt};
  if(!increment(row,kind,bucket.hour,false))return;
  if(existing)table.id.update(row);else table.insert(row);
  return kind;
}
export function recordSuccess(ctx:Context,ticket:string,backend:string,command:string){
  const receipts=ctx.db.ticketremote_command_receipt,receipt=receipts.id.find(actionId(ticket,backend,command));
  if(!receipt||receipt.statisticsKind===undefined||receipt.statisticsSucceeded)return;
  const bucket=bucketAt(receipt.createdAt,30);if(!bucket||parseMicros(bucket.expiresAt)<=ctx.timestamp.microsSinceUnixEpoch)return;
  const table=ctx.db.ticketremote_member_daily_actions,row=table.id.find(activityId(ticket,accountScope(receipt.requestedEmail),bucket.day));
  if(!row||!increment(row,receipt.statisticsKind,bucket.hour,true))return;
  table.id.update(row);receipt.statisticsSucceeded=true;receipts.id.update(receipt);
}
export const ticketremote_record_streaming_second=db.reducer({ticketId:t.string(),second:t.i64(),emails:t.array(t.string())},(ctx,{ticketId,second,emails})=>{
  requireService(ctx);
  const micros=ctx.timestamp.microsSinceUnixEpoch,current=micros>=0n?micros/1000000n:(micros-999999n)/1000000n;
  if(second<0n||second>current||current-second>2n)throw new SenderError('streaming_second_invalid');
  let bucket:ReturnType<typeof rigaBucket>;
  const date=new Date(Number(second)*1000);
  if(!Number.isFinite(date.getTime())||date.getUTCFullYear()>262142)throw new SenderError('streaming_second_invalid');
  try{bucket=rigaBucket(Number(second)*1000,37);}catch(error){throw new SenderError(error instanceof Error?error.message:String(error));}
  const ticket=cleanTicket(ticketId);ensureTracking(ctx,ticket);
  const tracking=ctx.db.ticketremote_action_statistics_tracking,start=tracking.id.find(ticket);
  if(!start)throw new SenderError('tracking_unavailable');
  if(start.streamingStartedAt===undefined){start.streamingStartedAt=now(ctx);tracking.id.update(start);}
  const table=ctx.db.ticketremote_member_daily_activity;
  for(const email of Array.from(new Set(emails.map(cleanEmail))).sort()){
    if(!email||!(isMember(ctx,ticket,email)||isGuestActor(ctx,ticket,email)))continue;
    const scope=accountScope(email),id=activityId(ticket,scope,bucket.day),existing=table.id.find(id);
    const row=existing??{id,ticketId:ticket,accountScopeId:scope,day:bucket.day,hourlyTicks:Array(24).fill(0),lastTickSlot:I64_MIN,firstTickAt:'',lastTickAt:'',updatedAt:now(ctx),expiresAt:bucket.expiresAt,coverageFloorSlot:undefined,slotCoverage:undefined,hourlyStreamingSeconds:undefined,lastStreamingSecond:undefined};
    if(row.lastStreamingSecond!==undefined&&second<=row.lastStreamingSecond)continue;
    const hours=row.hourlyStreamingSeconds??Array(24).fill(0);hours.length=Math.min(hours.length,24);while(hours.length<24)hours.push(0);
    hours[bucket.hour]=saturatingU32(hours[bucket.hour]+1);row.hourlyStreamingSeconds=hours;row.lastStreamingSecond=second;row.updatedAt=now(ctx);
    if(existing)table.id.update(row);else table.insert(row);
  }
});
export const ticketremote_member_record_activity_tick=db.reducer({ticketId:t.string()},()=>{throw new SenderError('browser_activity_retired');});
export const ticketremote_record_member_activity_slots=db.reducer({ticketId:t.string(),email:t.string(),slots:t.array(t.i64())},()=>{throw new SenderError('browser_activity_retired');});
