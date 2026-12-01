import {SenderError} from 'spacetimedb/server';
import type {Context,Viewer} from './schema';
import type {TicketremoteMemberIdentity,TicketremoteInvitation} from './types';
import {cleanTicket,cleanEmail,trim,memberId,validIdentifier,parseMillis,parseJson} from './primitives';

export const SERVICE_OIDC_ISSUER='https://example.invalid/oidc';
export const SERVICE_OIDC_AUDIENCE='train-bot-web';
export const SERVICE_OIDC_SUBJECT='service:ticket-remote';
export const SERVICE_ROLE='ticketremote_service';
export const MEMBER_PROXY_ROLE='ticketremote_member_proxy';
export const GUEST_ROLE='ticketremote_guest_proxy';
export const OPERATOR_IDENTITY='0000000000000000000000000000000000000000000000000000000000000000';
type Claims=Record<string,unknown>;
export const text=(value:unknown)=>typeof value==='string'?value:'';
export function jwtPayload(ctx:Context):Claims{
  if(!ctx.senderAuth.jwt)throw new SenderError('auth required');
  try{const value:unknown=parseJson(ctx.senderAuth.jwt.rawPayload);return value&&typeof value==='object'&&!Array.isArray(value)?value as Claims:{};}
  catch{throw new SenderError('invalid auth payload');}
}
export function audienceIncludes(payload:Claims,expected:string){
  expected=trim(expected);if(!expected)return false;
  const audience=payload.aud;
  return typeof audience==='string'?trim(audience)===expected:Array.isArray(audience)&&audience.some(value=>typeof value==='string'&&trim(value)===expected);
}
export function rolesInclude(payload:Claims,expected:string){
  const roles=payload.roles;
  return typeof roles==='string'?roles.split(',').some(value=>trim(value)===expected):Array.isArray(roles)&&roles.some(value=>typeof value==='string'&&trim(value)===expected);
}
export function serviceClaimsValid(payload:Claims){
  return trim(text(payload.iss))===SERVICE_OIDC_ISSUER&&audienceIncludes(payload,SERVICE_OIDC_AUDIENCE)
    &&trim(text(payload.sub))===SERVICE_OIDC_SUBJECT&&rolesInclude(payload,SERVICE_ROLE);
}
export function hasService(ctx:Context){
  try{return serviceClaimsValid(jwtPayload(ctx));}catch{return false;}
}
export function requireService(ctx:Context){if(!hasService(ctx))throw new SenderError('service role required');}
export function isMember(ctx:Context,ticket:string,email:string){return ctx.db.ticketremote_ticket_member.id.find(memberId(ticket,email))?.active??false;}
export function isAdmin(ctx:Context,ticket:string,email:string){
  const row=ctx.db.ticketremote_ticket_member.id.find(memberId(ticket,email));return !!row?.active&&['owner','admin'].includes(row.role);
}
export function isOwner(ctx:Context,ticket:string,email:string){
  const row=ctx.db.ticketremote_ticket_member.id.find(memberId(ticket,email));return !!row?.active&&row.role==='owner';
}
export function requireAdmin(ctx:Context,ticket:string,email:string){if(!isAdmin(ctx,ticket,email))throw new SenderError('forbidden');}
export function requireOwner(ctx:Context,ticket:string,email:string){if(!isOwner(ctx,ticket,email))throw new SenderError('owner role required');}
export function upsertMemberIdentity(ctx:Context,ticket:string,email:string,clock:string){
  const table=ctx.db.ticketremote_member_identity,id=ctx.sender.toHexString(),row={id,identity:ctx.sender,ticketId:cleanTicket(ticket),email:cleanEmail(email),updatedAt:clock};
  if(table.id.find(id))table.id.update(row);else table.insert(row);
}
export function registerServiceIdentity(ctx:Context,ticket:string,clock:string){
  const table=ctx.db.ticketremote_service_identity,id=ctx.sender.toHexString(),existing=table.id.find(id);
  if(existing)table.id.update({...existing,ticketId:ticket,updatedAt:clock});else table.insert({id,identity:ctx.sender,ticketId:ticket,createdAt:clock,updatedAt:clock});
}
export function connectGuest(ctx:Context){
  const claims=guestClaims(jwtPayload(ctx));if(!claims)return false;guestActor(ctx,'example-service-10',false);
  const table=ctx.db.ticketremote_guest_identity,id=ctx.sender.toHexString(),row={id,identity:ctx.sender,invitationId:claims.id,sessionId:claims.session};
  if(table.id.find(id))table.id.update(row);else table.insert(row);return true;
}
export function clientEmail(ctx:Context,ticket:string){
  if(!ctx.senderAuth.hasJWT)throw new SenderError('auth required');
  const payload=jwtPayload(ctx),config=ctx.db.ticketremote_auth_config.ticketId.find(cleanTicket(ticket));
  if(!config)throw new SenderError('auth config required');
  const email=cleanEmail(text(payload.email));
  if(!email||payload.email_verified!==true)throw new SenderError('verified email required');
  const publicAuth=trim(text(payload.iss)).replace(/\/+$/,'')===trim(config.issuer).replace(/\/+$/,'')&&audienceIncludes(payload,config.audience);
  const proxyAuth=trim(text(payload.iss))===SERVICE_OIDC_ISSUER&&audienceIncludes(payload,SERVICE_OIDC_AUDIENCE)
    &&trim(text(payload.sub))===`member:${email}`&&rolesInclude(payload,MEMBER_PROXY_ROLE);
  if(!publicAuth&&!proxyAuth)throw new SenderError('invalid member authentication');
  if(!isMember(ctx,ticket,email))throw new SenderError('ticket membership required');
  return email;
}
export function guestClaims(payload:Claims){
  const id=text(payload.invitation_id),session=text(payload.trial_session_id);
  return validIdentifier(id)&&validIdentifier(session)&&payload.iss===SERVICE_OIDC_ISSUER&&audienceIncludes(payload,SERVICE_OIDC_AUDIENCE)
    &&payload.sub===`guest:${id}:${session}`&&rolesInclude(payload,GUEST_ROLE)&&!rolesInclude(payload,SERVICE_ROLE)&&!rolesInclude(payload,MEMBER_PROXY_ROLE)
    ?{id,session}:undefined;
}
export const invitationAvailable=(row:TicketremoteInvitation)=>!row.revokedAt&&!row.redeemedAt;
export function trialAvailableUntil(row:TicketremoteInvitation){
  if(!invitationAvailable(row)||row.activationsUsed+row.activationsReserved>=5||row.controlCodesUsed+row.controlCodesReserved>=5)return 0n;
  const expiry=parseMillis(row.expiresAt);
  if(row.streamUsedMs<row.streamAllowanceMs)return expiry;
  if(!row.leaseCharged)return 0n;
  const streamUntil=row.leaseUntilMs-BigInt(row.streamUsedMs-row.streamAllowanceMs);
  return streamUntil<expiry?streamUntil:expiry;
}
export const trialAvailable=(row:TicketremoteInvitation,millis:bigint)=>millis<trialAvailableUntil(row);
export function guestActor(ctx:Context,ticket:string,requireTrial:boolean){
  const claims=guestClaims(jwtPayload(ctx));if(!claims)throw new SenderError('invitation_guest_auth_required');
  const row=ctx.db.ticketremote_invitation.id.find(claims.id);
  if(!row||row.ticketId!==cleanTicket(ticket))throw new SenderError('invitation_invalid');
  if(!invitationAvailable(row)||row.activeSessionId!==claims.session)throw new SenderError('invitation_session_changed');
  if(requireTrial&&!trialAvailable(row,ctx.timestamp.microsSinceUnixEpoch/1000n))throw new SenderError('invitation_registration_required');
  return `guest:${claims.id}`;
}
export function viewerActor(ctx:Context,ticket:string){
  let guest=false;try{guest=!!guestClaims(jwtPayload(ctx));}catch{}
  return guest?guestActor(ctx,ticket,true):clientEmail(ctx,ticket);
}
export function resultActor(ctx:Context,ticket:string){
  let guest=false;try{guest=!!guestClaims(jwtPayload(ctx));}catch{}
  return guest?guestActor(ctx,ticket,false):clientEmail(ctx,ticket);
}
export function guestViewBinding(ctx:Viewer):TicketremoteMemberIdentity|undefined{
  const binding=[...ctx.db.ticketremote_guest_identity.identity.filter(ctx.sender)][0];
  if(!binding)return;
  const row=ctx.db.ticketremote_invitation.id.find(binding.invitationId);
  if(!row||!invitationAvailable(row)||row.activeSessionId!==binding.sessionId)return;
  return {id:binding.id,identity:binding.identity,ticketId:row.ticketId,email:`guest:${row.id}`,updatedAt:row.startedAt};
}
export function memberViewBinding(ctx:Viewer,ownerOnly=false){
  if(!ownerOnly){const guest=guestViewBinding(ctx);if(guest)return guest;}
  const binding=[...ctx.db.ticketremote_member_identity.byIdentity.filter(ctx.sender)][0];
  if(!binding)return;
  const row=ctx.db.ticketremote_ticket_member.id.find(memberId(binding.ticketId,binding.email));
  return row?.active&&(!ownerOnly||row.role==='owner')?binding:undefined;
}
export function serviceTicket(ctx:Viewer){
  const binding=[...ctx.db.ticketremote_service_identity.identity.filter(ctx.sender)][0];
  return binding?cleanTicket(binding.ticketId):undefined;
}
export function privilegedTicket(ctx:Viewer){
  const ticket=serviceTicket(ctx);if(ticket)return ticket;
  const binding=memberViewBinding(ctx);if(!binding)return;
  const member=ctx.db.ticketremote_ticket_member.id.find(memberId(binding.ticketId,binding.email));
  return member&&['owner','admin'].includes(member.role)?binding.ticketId:undefined;
}
export function activeGuest(ctx:Viewer,ticket:string,actor:string){
  if(!actor.startsWith('guest:'))return false;
  const row=ctx.db.ticketremote_invitation.id.find(actor.slice(6));return !!row&&row.ticketId===ticket&&invitationAvailable(row);
}
export function isGuestActor(ctx:Context,ticket:string,actor:string){
  if(!actor.startsWith('guest:'))return false;
  const row=ctx.db.ticketremote_invitation.id.find(actor.slice(6));return !!row&&row.ticketId===cleanTicket(ticket)&&invitationAvailable(row);
}
