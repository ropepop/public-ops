import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremoteMonitoringHealth,TicketremotePushDelivery} from './types';
import {requireService,requireOwner,requireAdmin,isAdmin} from './auth';
import {cleanTicket,cleanEmail,phoneId,accountScope,digest,byteLength,saturatingI64} from './primitives';

const CHECK_MS=300000n,CLAIM_MS=60000n,HISTORY_TTL_MS=21600000n,MAX_ATTEMPTS=3;
function storeHealth(ctx:Context,row:TicketremoteMonitoringHealth){
  const table=ctx.db.ticketremote_monitoring_health;if(table.id.find(row.id))table.id.update(row);else table.insert(row);
}
function emptyHealth(ticket:string,clock:bigint):TicketremoteMonitoringHealth{
  return {id:phoneId(ticket,'pixel'),ticketId:ticket,backendId:'pixel',enabled:false,epoch:String(clock),status:'disabled',reason:'',enabledAtMs:clock,lastCheckedAtMs:0n,problemStartedAtMs:0n,incidentId:'',alertSent:false,sessionId:'',sequence:0n};
}
export const ticketremote_set_monitoring=db.reducer({ticketId:t.string(),actorEmail:t.string(),enabled:t.bool()},(ctx,{ticketId,actorEmail,enabled})=>{
  requireService(ctx);const ticket=cleanTicket(ticketId);requireOwner(ctx,ticket,cleanEmail(actorEmail));
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n,health=emptyHealth(ticket,clock),previous=ctx.db.ticketremote_monitoring_health.id.find(health.id);
  if(previous){if(previous.enabled===enabled)return;health.epoch=String(ctx.timestamp.microsSinceUnixEpoch);}
  health.enabled=enabled;health.status=enabled?'checking':'disabled';
  for(const delivery of ctx.db.ticketremote_push_delivery.ticketId.filter(ticket))ctx.db.ticketremote_push_delivery.id.delete(delivery.id);
  const config={id:health.id,ticketId:ticket,backendId:'pixel',enabled,epoch:health.epoch},table=ctx.db.ticketremote_monitoring_config;
  if(table.id.find(config.id))table.id.update(config);else table.insert(config);
  storeHealth(ctx,health);
});
function validObservation(status:string,reason:string){
  return status==='ready'?['ticket_detail_activated','ticket_detail_unused'].includes(reason):status==='not_ready'?['login','ticket_list','blocked','unknown','busy'].includes(reason):status==='unavailable'&&reason==='capture_unavailable';
}
function confirmedProblem(status:string,reason:string){
  return status==='not_ready'&&['login','ticket_list','blocked'].includes(reason);
}
function attemptedProblem(ctx:Context,row:TicketremoteMonitoringHealth){
  return !!row.incidentId&&Array.from(ctx.db.ticketremote_push_delivery.ticketId.filter(row.ticketId)).some(delivery=>delivery.incidentId===row.incidentId&&delivery.kind==='problem'&&(delivery.status==='sent'||delivery.status==='sending'||delivery.attempts>0));
}
function observe(row:TicketremoteMonitoringHealth,status:string,reason:string,clock:bigint,sameSession:boolean,preserveIncident:boolean){
  const sameIssue=sameSession&&row.status===status&&row.reason===reason,previous=row.lastCheckedAtMs;
  row.lastCheckedAtMs=clock;row.status=status;row.reason=reason;
  if(status==='ready'){row.problemStartedAtMs=0n;row.incidentId='';row.alertSent=false;return;}
  if(!sameIssue||row.problemStartedAtMs===0n){row.problemStartedAtMs=clock;if(!preserveIncident){row.incidentId='';row.alertSent=false;}}
  if(confirmedProblem(status,reason)&&sameIssue&&!row.incidentId&&saturatingI64(clock-previous)>=CHECK_MS)row.incidentId=`${row.epoch}:${row.problemStartedAtMs}`;
}
export const ticketremote_report_monitoring=db.reducer({ticketId:t.string(),backendId:t.string(),epoch:t.string(),sessionId:t.string(),sequence:t.u64(),status:t.string(),reason:t.string(),observedAtMs:t.i64()},(ctx,{ticketId,backendId,epoch,sessionId,sequence,status,reason,observedAtMs})=>{
  requireService(ctx);
  const id=phoneId(ticketId,backendId),row=ctx.db.ticketremote_monitoring_health.id.find(id);
  if(!row)throw new SenderError('monitoring_disabled');
  const activeSession=ctx.db.ticketremote_phone_control_state.id.find(id)?.sessionId??'';
  if(!validObservation(status,reason))throw new SenderError('invalid_monitoring_observation');
  if(!row.enabled||row.epoch!==epoch)throw new SenderError('monitoring_epoch_changed');
  if(!sessionId||sessionId!==activeSession)throw new SenderError('phone_control_session_changed');
  if(sequence===0n)throw new SenderError('invalid_monitoring_observation');
  if(row.sessionId===sessionId&&sequence<=row.sequence)return;
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n;
  if(observedAtMs<saturatingI64(row.enabledAtMs-5000n)||observedAtMs<saturatingI64(row.lastCheckedAtMs-5000n)||observedAtMs>saturatingI64(clock+5000n)||saturatingI64(clock-observedAtMs)>30000n)throw new SenderError('monitoring_observation_stale');
  const sameSession=row.sessionId===sessionId,preserve=row.alertSent||attemptedProblem(ctx,row);
  row.sessionId=sessionId;row.sequence=sequence;
  let observed=observedAtMs>row.enabledAtMs?observedAtMs:row.enabledAtMs;if(observed<row.lastCheckedAtMs)observed=row.lastCheckedAtMs;if(observed>clock)observed=clock;
  observe(row,status==='not_ready'&&!confirmedProblem(status,reason)?'unavailable':status,reason,observed,sameSession,preserve);reconcileDeliveries(ctx,row,clock);storeHealth(ctx,row);
});
function deleteSubscription(ctx:Context,id:string){
  for(const row of ctx.db.ticketremote_push_delivery.subscriptionId.filter(id))ctx.db.ticketremote_push_delivery.id.delete(row.id);
  ctx.db.ticketremote_push_subscription.id.delete(id);
}
export const ticketremote_set_push_subscription=db.reducer({ticketId:t.string(),email:t.string(),endpoint:t.string(),p256dh:t.string(),auth:t.string(),enabled:t.bool()},(ctx,args)=>{
  requireService(ctx);const ticket=cleanTicket(args.ticketId),email=cleanEmail(args.email);requireAdmin(ctx,ticket,email);
  const {endpoint,p256dh,auth,enabled}=args;
  if(!endpoint.startsWith('https://')||byteLength(endpoint)>2048||/[\x00-\x20\x7f]/.test(endpoint))throw new SenderError('invalid_push_subscription');
  const id=`${ticket}:${accountScope(email)}:${digest(endpoint)}`;
  if(!enabled){deleteSubscription(ctx,id);return;}
  const validKey=(value:string,min:number,max:number)=>value.length>=min&&value.length<=max&&/^[A-Za-z0-9_=-]+$/.test(value);
  if(!validKey(p256dh,80,100)||!validKey(auth,20,30))throw new SenderError('invalid_push_subscription');
  const table=ctx.db.ticketremote_push_subscription;
  if(!table.id.find(id)&&Array.from(table.ticketEmail.filter([ticket,email])).length>=10)throw new SenderError('push_device_limit');
  const row={id,ticketId:ticket,email,endpoint,p256dh,auth};if(table.id.find(id))table.id.update(row);else table.insert(row);
  const health=ctx.db.ticketremote_monitoring_health.id.find(phoneId(ticket,'pixel'));
  if(health?.enabled&&health.incidentId)reconcileDeliveries(ctx,health,ctx.timestamp.microsSinceUnixEpoch/1000n);
});
function reconcileDeliveries(ctx:Context,health:TicketremoteMonitoringHealth,clock:bigint){
  const table=ctx.db.ticketremote_push_delivery;
  for(const row of table.ticketId.filter(health.ticketId)){
    if(row.kind!=='problem'||!confirmedProblem('not_ready',row.reason)||health.status==='ready'){table.id.delete(row.id);continue;}
    if(health.status!=='ready'&&(row.incidentId!==health.incidentId||row.reason!==health.reason)){
      if(row.status==='pending'&&row.attempts===0)table.id.delete(row.id);
      else if(row.status==='pending'){row.status='failed';table.id.update(row);}
      continue;
    }
  }
  if(!health.incidentId||!confirmedProblem(health.status,health.reason))return;
  if(health.incidentId!==`${health.epoch}:${health.problemStartedAtMs}`||Array.from(table.ticketId.filter(health.ticketId)).some(delivery=>delivery.incidentId===health.incidentId&&delivery.kind==='problem'&&delivery.reason!==health.reason&&(delivery.status==='sending'||delivery.attempts>0)))return;
  for(const subscription of ctx.db.ticketremote_push_subscription.ticketEmail.filter(health.ticketId)){
    if(!isAdmin(ctx,health.ticketId,subscription.email)){deleteSubscription(ctx,subscription.id);continue;}
    const id=`${subscription.id}:${health.incidentId}`;if(table.id.find(id))continue;
    table.insert({id,ticketId:health.ticketId,subscriptionId:subscription.id,incidentId:health.incidentId,kind:'problem',reason:health.reason,status:'pending',attempts:0,nextAttemptAtMs:clock,claimId:'',claimUntilMs:0n,expiresAtMs:clock+HISTORY_TTL_MS});
  }
}
function deliveryCurrent(row:TicketremotePushDelivery,health:TicketremoteMonitoringHealth){
  return health.enabled&&row.kind==='problem'&&confirmedProblem(health.status,health.reason)&&health.incidentId===row.incidentId&&health.reason===row.reason;
}
export const ticketremote_claim_push_delivery=db.reducer({ticketId:t.string(),deliveryId:t.string(),claimId:t.string()},(ctx,{ticketId,deliveryId,claimId})=>{
  requireService(ctx);if(!claimId||byteLength(claimId)>100)throw new SenderError('invalid_push_claim');
  const table=ctx.db.ticketremote_push_delivery,row=table.id.find(deliveryId);
  if(!row||row.ticketId!==cleanTicket(ticketId))throw new SenderError('push_delivery_unavailable');
  const subscription=ctx.db.ticketremote_push_subscription.id.find(row.subscriptionId);if(!subscription)throw new SenderError('push_subscription_unavailable');
  if(!isAdmin(ctx,row.ticketId,subscription.email)){deleteSubscription(ctx,subscription.id);return;}
  const health=ctx.db.ticketremote_monitoring_health.id.find(phoneId(row.ticketId,'pixel'));if(!health)throw new SenderError('monitoring_disabled');
  if(!deliveryCurrent(row,health)){table.id.delete(row.id);return;}
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n;
  if(row.status==='sending'&&row.claimId===claimId&&row.claimUntilMs>clock)return;
  if(!((row.status==='pending'&&row.nextAttemptAtMs<=clock||row.status==='sending'&&row.claimUntilMs<=clock)&&row.attempts<MAX_ATTEMPTS))throw new SenderError('push_delivery_not_due');
  row.status='sending';row.attempts++;row.claimId=claimId;row.claimUntilMs=clock+CLAIM_MS;table.id.update(row);
});
export const ticketremote_finish_push_delivery=db.reducer({ticketId:t.string(),deliveryId:t.string(),claimId:t.string(),outcome:t.string()},(ctx,{ticketId,deliveryId,claimId,outcome})=>{
  requireService(ctx);if(!['sent','retry','invalid','failed'].includes(outcome))throw new SenderError('invalid_push_outcome');
  const table=ctx.db.ticketremote_push_delivery,row=table.id.find(deliveryId);if(!row)return;
  if(row.ticketId!==cleanTicket(ticketId)||row.status!=='sending'||row.claimId!==claimId)return;
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n;
  if(row.kind!=='problem'||!confirmedProblem('not_ready',row.reason)){table.id.delete(row.id);return;}
  if(outcome==='invalid'){deleteSubscription(ctx,row.subscriptionId);return;}
  if(outcome==='sent'){
    row.status='sent';const health=ctx.db.ticketremote_monitoring_health.id.find(phoneId(row.ticketId,'pixel'));
    if(health){if(health.incidentId===row.incidentId&&health.status!=='ready'){health.alertSent=true;storeHealth(ctx,health);}else if(health.status==='ready'){table.id.delete(row.id);return;}}
  }else if(outcome==='retry'&&row.attempts<MAX_ATTEMPTS){row.status='pending';row.nextAttemptAtMs=clock+30000n*BigInt(row.attempts);}
  // Failed receipts stay until the incident ends, preventing another alert cycle.
  else row.status='failed';
  row.claimId='';row.claimUntilMs=0n;table.id.update(row);
});
export function checkMonitoringDue(ctx:Context,ticket:string,clock:bigint){
  const row=ctx.db.ticketremote_monitoring_health.id.find(phoneId(ticket,'pixel'));
  if(row){
    const preserve=row.alertSent||attemptedProblem(ctx,row),due=row.lastCheckedAtMs===0n?row.enabledAtMs:row.lastCheckedAtMs+CHECK_MS;
    if(row.enabled&&saturatingI64(clock-due)>=CHECK_MS&&row.reason!=='observation_overdue'){
      row.status='unavailable';row.reason='observation_overdue';row.problemStartedAtMs=due;
      if(!preserve){row.incidentId='';row.alertSent=false;}
      storeHealth(ctx,row);
    }
    reconcileDeliveries(ctx,row,clock);
  }
  for(const delivery of ctx.db.ticketremote_push_delivery.ticketId.filter(ticket)){
    if(delivery.status==='sending'&&delivery.attempts>=MAX_ATTEMPTS&&delivery.claimUntilMs<=clock){
      // The sender exhausted its budget without confirming delivery.
      ctx.db.ticketremote_push_delivery.id.update({...delivery,status:'failed',claimId:'',claimUntilMs:0n});
    }
    if(delivery.expiresAtMs>clock)continue;
    const current=ctx.db.ticketremote_monitoring_health.id.find(phoneId(ticket,'pixel'));
    if(current?.enabled&&current.incidentId===delivery.incidentId)continue;
    ctx.db.ticketremote_push_delivery.id.delete(delivery.id);
  }
  for(const subscription of ctx.db.ticketremote_push_subscription.ticketEmail.filter(ticket))if(!isAdmin(ctx,ticket,subscription.email))deleteSubscription(ctx,subscription.id);
}
