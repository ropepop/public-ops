import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {requireService,requireAdmin,invitationAvailable,trialAvailable} from './auth';
import {upsertMember} from './members';
import {cleanTicket,cleanEmail,memberId,validIdentifier,trim,byteLength,digest,saturatingI64,parseMillis,addMillis,now} from './primitives';
import type {TicketremoteInvitation} from './types';

const validHash=(value:string)=>/^[0-9a-f]{64}$/.test(value);
function invitation(ctx:Context,ticket:string,id:string){const row=ctx.db.ticketremote_invitation.id.find(id);if(!row||row.ticketId!==cleanTicket(ticket))throw new SenderError('invitation_invalid');return row;}
function invitationWithHash(ctx:Context,hash:string){return ctx.db.ticketremote_invitation.tokenHash.find(hash)??Array.from(ctx.db.ticketremote_invitation.iter()).find(row=>row.shareTokenHash===hash);}
function invitationByHash(ctx:Context,ticket:string,hash:string){
  if(!validHash(hash))throw new SenderError('invitation_invalid');const row=invitationWithHash(ctx,hash);if(!row||row.ticketId!==cleanTicket(ticket))throw new SenderError('invitation_invalid');return row;
}
function releaseUnused(row:TicketremoteInvitation,millis:bigint){
  const after=millis>row.leaseStartedAtMs?millis:row.leaseStartedAtMs,difference=saturatingI64(row.leaseUntilMs-after),unused=Number(BigInt.asUintN(32,difference>0n?difference:0n));
  if(row.leaseCharged)row.streamUsedMs=Math.max(0,row.streamUsedMs-unused);row.leaseCharged=false;row.leaseUntilMs=millis;
}
function createInvitation(ctx:Context,ticketId:string,id:string,hash:string,label:string,actor:string,duration:number,stream:number){
  requireService(ctx);const ticket=cleanTicket(ticketId);requireAdmin(ctx,ticket,actor);
  if(!validIdentifier(id)||!validHash(hash)||Array.from(label).length>120||duration<1||duration>525600||![5,15,30].includes(stream))throw new SenderError('invitation_invalid_settings');
  const existing=ctx.db.ticketremote_invitation.id.find(id);
  if(existing){if(existing.ticketId===ticket&&existing.tokenHash===hash&&existing.createdBy===cleanEmail(actor)&&existing.label===trim(label)&&existing.streamAllowanceMs===stream*60000&&existing.expiresAt===addMillis(existing.createdAt,BigInt(duration)*60000n))return;throw new SenderError('invitation_id_reused');}
  if(invitationWithHash(ctx,hash))throw new SenderError('invitation_token_reused');const clock=now(ctx);
  ctx.db.ticketremote_invitation.insert({id,ticketId:ticket,tokenHash:hash,label:trim(label),createdBy:cleanEmail(actor),createdAt:clock,expiresAt:addMillis(clock,BigInt(duration)*60000n),streamAllowanceMs:stream*60000,streamUsedMs:0,activationsUsed:0,controlCodesUsed:0,activationsReserved:0,controlCodesReserved:0,resultDeliveryUntilMs:0n,startedAt:'',activeSessionId:'',leaseSequence:0n,leaseStartedAtMs:0n,leaseUntilMs:0n,leaseCharged:false,revokedAt:'',redeemedAt:'',redeemedEmail:'',shareCode:undefined,shareTokenHash:undefined});
}
function shareInvitation(ctx:Context,ticket:string,id:string,actor:string,code:string){
  requireService(ctx);requireAdmin(ctx,ticket,actor);const row=invitation(ctx,ticket,id);if(!invitationAvailable(row))throw new SenderError('invitation_invalid');if(row.shareCode!==undefined)return;
  if(byteLength(code)!==8||!/^\d{8}$/.test(code))throw new SenderError('invitation_invalid_code');const hash=digest(code),existing=invitationWithHash(ctx,hash);
  if(existing&&existing.id!==row.id)throw new SenderError('invitation_token_reused');ctx.db.ticketremote_invitation.id.update({...row,shareCode:code,shareTokenHash:hash});
}
export const ticketremote_create_invitation=db.reducer({ticketId:t.string(),invitationId:t.string(),tokenHash:t.string(),label:t.string(),actorEmail:t.string(),durationMinutes:t.u32(),streamMinutes:t.u32()},(ctx,args)=>createInvitation(ctx,args.ticketId,args.invitationId,args.tokenHash,args.label,args.actorEmail,args.durationMinutes,args.streamMinutes));
export const ticketremote_create_shareable_invitation=db.reducer({ticketId:t.string(),invitationId:t.string(),code:t.string(),label:t.string(),actorEmail:t.string(),durationMinutes:t.u32(),streamMinutes:t.u32()},(ctx,args)=>{
  createInvitation(ctx,args.ticketId,args.invitationId,digest(args.code),args.label,args.actorEmail,args.durationMinutes,args.streamMinutes);shareInvitation(ctx,args.ticketId,args.invitationId,args.actorEmail,args.code);
});
export const ticketremote_share_invitation=db.reducer({ticketId:t.string(),invitationId:t.string(),actorEmail:t.string(),code:t.string()},(ctx,args)=>shareInvitation(ctx,args.ticketId,args.invitationId,args.actorEmail,args.code));
export const ticketremote_revoke_invitation=db.reducer({ticketId:t.string(),invitationId:t.string(),actorEmail:t.string()},(ctx,args)=>{
  requireService(ctx);requireAdmin(ctx,args.ticketId,args.actorEmail);const row=invitation(ctx,args.ticketId,args.invitationId);if(!row.revokedAt)row.revokedAt=now(ctx);releaseUnused(row,ctx.timestamp.microsSinceUnixEpoch/1000n);ctx.db.ticketremote_invitation.id.update(row);
});
export const ticketremote_start_invitation=db.reducer({ticketId:t.string(),tokenHash:t.string(),sessionId:t.string(),takeover:t.bool()},(ctx,args)=>{
  requireService(ctx);if(!validIdentifier(args.sessionId))throw new SenderError('invitation_invalid_session');const row=invitationByHash(ctx,args.ticketId,args.tokenHash),millis=ctx.timestamp.microsSinceUnixEpoch/1000n;
  if(!invitationAvailable(row))throw new SenderError('invitation_invalid');if(row.activeSessionId!==args.sessionId){if(row.activeSessionId&&!args.takeover)throw new SenderError('invitation_continue_here_required');releaseUnused(row,millis);row.activeSessionId=args.sessionId;}
  if(!trialAvailable(row,millis))throw new SenderError('invitation_registration_required');if(!row.startedAt)row.startedAt=now(ctx);ctx.db.ticketremote_invitation.id.update(row);
});
function reserveStream(row:TicketremoteInvitation,session:string,sequence:bigint,millis:bigint,resultOnly:boolean){
  if(!invitationAvailable(row)||row.activeSessionId!==session)throw new SenderError('invitation_session_changed');if(sequence===row.leaseSequence&&sequence!==0n)return;
  if(sequence<=row.leaseSequence)throw new SenderError('invitation_stream_sequence_stale');if(row.leaseUntilMs>millis)throw new SenderError('invitation_stream_lease_active');
  if(resultOnly){if(row.resultDeliveryUntilMs<=millis)throw new SenderError('invitation_result_expired');row.leaseSequence=sequence;row.leaseStartedAtMs=millis;row.leaseUntilMs=millis+5000n<row.resultDeliveryUntilMs?millis+5000n:row.resultDeliveryUntilMs;row.leaseCharged=false;return;}
  if(!trialAvailable(row,millis))throw new SenderError('invitation_registration_required');
  const reserved=[5000n,BigInt(row.streamAllowanceMs-row.streamUsedMs),parseMillis(row.expiresAt)-millis].reduce((a,b)=>a<b?a:b),bounded=reserved>0n?reserved:0n;
  row.streamUsedMs+=Number(bounded);row.leaseCharged=true;row.leaseSequence=sequence;row.leaseStartedAtMs=millis;row.leaseUntilMs=millis+bounded;
}
export const ticketremote_reserve_invitation_stream=db.reducer({ticketId:t.string(),invitationId:t.string(),sessionId:t.string(),sequence:t.u64(),resultOnly:t.bool()},(ctx,args)=>{
  requireService(ctx);const row=invitation(ctx,args.ticketId,args.invitationId);reserveStream(row,args.sessionId,args.sequence,ctx.timestamp.microsSinceUnixEpoch/1000n,args.resultOnly);ctx.db.ticketremote_invitation.id.update(row);
});
export const ticketremote_release_invitation_stream=db.reducer({ticketId:t.string(),invitationId:t.string(),sessionId:t.string(),sequence:t.u64()},(ctx,args)=>{
  requireService(ctx);const row=invitation(ctx,args.ticketId,args.invitationId);if(row.activeSessionId===args.sessionId&&row.leaseSequence===args.sequence){releaseUnused(row,ctx.timestamp.microsSinceUnixEpoch/1000n);ctx.db.ticketremote_invitation.id.update(row);}
});
export const ticketremote_redeem_invitation=db.reducer({ticketId:t.string(),tokenHash:t.string(),email:t.string()},(ctx,args)=>{
  requireService(ctx);const email=cleanEmail(args.email);if(!email||!email.includes('@')||email.startsWith('guest:'))throw new SenderError('verified_email_required');
  const row=invitationByHash(ctx,args.ticketId,args.tokenHash),id=memberId(args.ticketId,email),member=ctx.db.ticketremote_ticket_member.id.find(id);if(member){if(member.active)return;throw new SenderError('invitation_member_removed');}
  if(!invitationAvailable(row))throw new SenderError('invitation_invalid');const clock=now(ctx);upsertMember(ctx,args.ticketId,email,'member',clock);
  ctx.db.ticketremote_member_source.insert({id,ticketId:cleanTicket(args.ticketId),email,source:'invite',invitationId:row.id,invitationLabel:row.label,invitedBy:row.createdBy,registeredAt:clock});
  row.redeemedAt=clock;row.redeemedEmail=email;releaseUnused(row,ctx.timestamp.microsSinceUnixEpoch/1000n);row.activeSessionId='';ctx.db.ticketremote_invitation.id.update(row);
});
