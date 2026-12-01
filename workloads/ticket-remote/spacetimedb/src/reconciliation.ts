import {SenderError} from 'spacetimedb/server';
import {declineActivationRefresh} from './activation_refresh';
import {acknowledgeColdRestart} from './cold_restart';
import {actionTarget,actionTerminal,actionIsActivation,actionReason} from './action_records';
import {finalizeActivationFailure} from './activation_history';
import {attemptForCommand,reauthTerminal,finishReauthAttempt} from './reauth_state';
import {updateScheduleResult} from './schedules';
import {promoteQueue} from './queue_promotion';
import {upsertCommandSignal} from './stream';
import {trim,validScheduleIdentifier,actionId,parseJson,boundedText,nonEmpty,addMillis} from './primitives';
import type {Context} from './schema';
import type {TicketremoteStreamCommand} from './types';

export function failActionForCommand(ctx:Context,command:TicketremoteStreamCommand,reason:string,clock:string){
  if(command.commandType!=='ticket_action_v3')return;let payload:unknown;try{payload=parseJson(command.payloadJson);}catch{payload={};}
  const fields=payload&&typeof payload==='object'&&!Array.isArray(payload)?payload as Record<string,unknown>:{},request=typeof fields.actionId==='string'?trim(fields.actionId):'';if(!validScheduleIdentifier(request))return;
  const target=typeof fields.target==='string'?actionTarget(fields.target):'',activation=actionIsActivation(target),existing=ctx.db.ticketremote_ticket_action_v3.id.find(actionId(command.ticketId,command.backendId,request));
  if(existing&&!actionTerminal(existing.status))ctx.db.ticketremote_ticket_action_v3.id.update({...existing,status:activation?'needs_attention':'failed',phase:activation?'needs_attention':'failed',switchAvailable:false,switchExpiresAt:'',reason:actionReason(reason,'ticket_action_failed'),updatedAt:clock,completedAt:clock,expiresAt:addMillis(clock,21600000n)});
  if(activation&&existing?.status!=='succeeded')finalizeActivationFailure(ctx,command.ticketId,command.backendId,typeof fields.attemptId==='string'?fields.attemptId:'','failed',reason,clock);
}
export function updateCommandStatus(ctx:Context,id:string,status:string,reason:string,clock:string){
  if(!['acknowledged','dispatched','failed','expired'].includes(status))return;const table=ctx.db.ticketremote_stream_command,command=table.id.find(trim(id));if(!command)return;
  if(status==='dispatched'&&!['pending','dispatched'].includes(command.status))return;
  acknowledgeColdRestart(ctx,command,status,reason,clock);const terminal=status!=='dispatched';
  if(terminal){
    const failureReason=status==='acknowledged'?'ticket_action_result_missing':reason;failActionForCommand(ctx,command,failureReason,clock);
    if(command.commandType==='vivi_reauth'){
      const attempt=attemptForCommand(ctx,command);if(attempt&&!reauthTerminal(attempt.status)){
        try{finishReauthAttempt(ctx,attempt,attempt.status==='running'?'needs_attention':'failed','complete',status==='acknowledged'?'visual_proof_failed':status==='expired'?'command_expired':'internal_failure','spacetimedb','0','0',clock);}catch(error){if(!(error instanceof SenderError))throw error;}
      }
    }
    if(command.commandType==='ticket_action_v3'&&status!=='expired')declineActivationRefresh(ctx,command,clock);
    // An acknowledgment cannot invent the terminal action result.
    updateScheduleResult(ctx,command.id,status==='expired'?'expired':'failed',failureReason,'failed','spacetimedb',clock,true);
    if(status==='acknowledged')table.id.delete(command.id);
    else{const retain=status==='expired'&&command.commandType==='ticket_action_v3';table.id.update({...command,status,reason:boundedText(reason,240),payloadJson:retain?command.payloadJson:'{}',updatedAt:clock,expiresAt:addMillis(clock,retain?21600000n:120000n)});}
  }else{
    updateScheduleResult(ctx,command.id,'running',nonEmpty(reason,'dispatched'),'running','phone_worker',clock,false);
    if(['ticket_action_v3','vivi_reauth'].includes(command.commandType))table.id.update({...command,status:'dispatched',reason:boundedText(nonEmpty(reason,command.reason),240),updatedAt:clock});else table.id.delete(command.id);
  }
  upsertCommandSignal(ctx,command.ticketId,command.backendId,command.revision,clock);if(terminal)promoteQueue(ctx,command.ticketId,command.backendId,clock);
}
