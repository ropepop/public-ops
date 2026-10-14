// Independent old storage contract used only for the populated statistics migration.
import {schema,table,t,CaseConversionPolicy} from 'spacetimedb/server';
import {accountScope,iso,rigaBucket} from './primitives';

const receipt=t.row('TicketremoteCommandReceipt',{
  id:t.string().primaryKey(),ticketId:t.string(),backendId:t.string(),commandId:t.string(),requestedEmail:t.string(),fingerprint:t.string(),createdAt:t.string(),expiresAt:t.string(),
});
const activity=t.row('TicketremoteMemberDailyActivity',{
  id:t.string().primaryKey(),ticketId:t.string(),accountScopeId:t.string(),day:t.string(),hourlyTicks:t.array(t.u32()),lastTickSlot:t.i64(),firstTickAt:t.string(),lastTickAt:t.string(),updatedAt:t.string(),expiresAt:t.string(),
});
const db=schema({
  ticketremote_command_receipt:table({name:'ticketremote_command_receipt',indexes:[{accessor:'ticketExpiresAt',algorithm:'btree',columns:['ticketId','expiresAt']}]},receipt),
  ticketremote_member_daily_activity:table({name:'ticketremote_member_daily_activity',indexes:[{accessor:'ticketDay',algorithm:'btree',columns:['ticketId','day']},{accessor:'ticketExpiresAt',algorithm:'btree',columns:['ticketId','expiresAt']}]},activity),
},{CASE_CONVERSION_POLICY:CaseConversionPolicy.None});
if(db.moduleDef.submodules.length)throw Error('unexpected fixture submodule');
delete (db.moduleDef as Partial<typeof db.moduleDef>).submodules;
export default db;
export const fixture_migration_seed=db.reducer(ctx=>{
  const micros=ctx.timestamp.microsSinceUnixEpoch,clock=iso(micros);
  ctx.db.ticketremote_command_receipt.insert({id:'ticket-action-v3:stats-migration:pixel:old',ticketId:'stats-migration',backendId:'pixel',commandId:'old',requestedEmail:'user@example.invalid',fingerprint:'old-fingerprint',createdAt:clock,expiresAt:'2100-01-01T00:00:00Z'});
  const scope=accountScope('user@example.invalid'),date=new Date(Number(micros/1000n)-86400000);date.setUTCHours(12,0,0,0);
  const day=rigaBucket(date.getTime(),30).day;
  ctx.db.ticketremote_member_daily_activity.insert({id:`stats-migration:${scope}:${day}`,ticketId:'stats-migration',accountScopeId:scope,day,hourlyTicks:[1],lastTickSlot:BigInt(date.getTime())/5000n,firstTickAt:clock,lastTickAt:clock,updatedAt:clock,expiresAt:'2100-01-01T00:00:00Z'});
});
