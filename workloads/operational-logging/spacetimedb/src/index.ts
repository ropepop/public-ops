import {
  CaseConversionPolicy, Range, SenderError, schema, table, t,
  type Infer, type ReducerCtx, type ReducerExport,
} from 'spacetimedb/server';
import { ScheduleAt, Timestamp } from 'spacetimedb';

const OPERATOR_IDENTITY = 'c200ba2b19cf478fbb75ce99bd969ebe47cb313909a7ebf4d5f19c6bf3e325f9';
const SCHEMA_VERSION = 1;
const CLEANUP_INTERVAL_MICROS = 300_000_000n;
const CLEANUP_BATCH_SIZE = 1000;
const MAX_TICKET_LATENCY_PHASES_PER_TRACE = 8;
const MAX_TICKET_LATENCY_PHASES_PER_MINUTE = 30;
const MAX_TICKET_LATENCY_MILLIS = 120_000n;
const MAX_DURATION_MILLIS = 604_800_000n;
const MAX_COUNT = 1_000_000_000n;
const MAX_BYTE_COUNT = 1_099_511_627_776n;
const MAX_COMPLETION_PHASES = 64;
const MAX_PHASE_BUNDLE_BYTES = 8256;
const MAX_LEGACY_EVENTS = 64;
const MAX_LEGACY_BATCH_BYTES = 65536;
const MAX_DETAIL_JSON_BYTES = 1024;
const MAX_EVENT_ID_LEN = 240;
const MAX_RAW_EVENT_ID_LEN = 220;
const MULTIMUSIC_RETENTION_MICROS = 432_000_000_000n;
const MAX_MULTIMUSIC_EVENTS_PER_MINUTE = 180;
const ARCHIVE_EXPIRES_AT_MICROS = 253_402_300_799_999_999n;

const reporterRow = t.row('OperationallogReporter', {
  id: t.string().primaryKey(), identity: t.string(), domain: t.string(),
  label: t.string(), enabled: t.bool(), updatedAt: t.timestamp(),
});
const eventRow = t.row('OperationallogEvent', {
  id: t.string().primaryKey(), schemaVersion: t.u16(), domain: t.string(),
  recordType: t.string(), writerLabel: t.string(), source: t.string(),
  operation: t.string(), event: t.string(), level: t.string(), status: t.string(),
  result: t.string(), scopeId: t.string(), correlationId: t.string(),
  parentId: t.string(), component: t.string(), detailJson: t.string(),
  durationMillis: t.u64(), totalDurationMillis: t.u64(), count: t.u64(),
  byteCount: t.u64(), retentionClass: t.string(), occurredAt: t.timestamp(),
  recordedAt: t.timestamp(), expiresAt: t.timestamp(),
});
const scheduleRow = t.row('OperationallogRetentionSchedule', {
  scheduled_id: t.u64().primaryKey().autoInc(), scheduled_at: t.scheduleAt(),
  batchSize: t.u32(), updatedAt: t.timestamp(),
});
const legacyInput = t.object('OperationallogLegacyEventInput', {
  id: t.string(), domain: t.string(), recordType: t.string(), source: t.string(),
  operation: t.string(), event: t.string(), level: t.string(), status: t.string(),
  result: t.string(), scopeId: t.string(), correlationId: t.string(),
  parentId: t.string(), component: t.string(), detailJson: t.string(),
  durationMillis: t.u64(), totalDurationMillis: t.u64(), count: t.u64(),
  byteCount: t.u64(), occurredAtMicros: t.i64(), expiresAtMicros: t.i64(), archive: t.bool(),
});
const multimusicInput = t.object('MultimusicTestEventInput', {
  eventId: t.string(), buildId: t.string(), runId: t.string(), sequence: t.u64(),
  elapsedMillis: t.u64(), event: t.string(), fieldsJson: t.string(),
});
const multimusicRow = t.row('MultimusicTestEvent', {
  eventId: t.string().primaryKey(), schemaVersion: t.u16(), writerLabel: t.string(),
  buildId: t.string(), runId: t.string(), sequence: t.u64(), elapsedMillis: t.u64(),
  event: t.string(), fieldsJson: t.string(), recordedAt: t.timestamp(), expiresAt: t.timestamp(),
});

const operationallog_reporter = table({ name: 'operationallog_reporter' }, reporterRow);
const operationallog_event = table({
  name: 'operationallog_event',
  indexes: [
    { accessor: 'domainOccurredAt', name: 'operationallog_event_domain_occurredAt_idx_btree', algorithm: 'btree', columns: ['domain', 'occurredAt'] },
    { accessor: 'domainCorrelationOccurredAt', name: 'operationallog_event_domain_correlationId_occurredAt_idx_btree', algorithm: 'btree', columns: ['domain', 'correlationId', 'occurredAt'] },
    { accessor: 'domainScopeOccurredAt', name: 'operationallog_event_domain_scopeId_occurredAt_idx_btree', algorithm: 'btree', columns: ['domain', 'scopeId', 'occurredAt'] },
    { accessor: 'expiresAt', name: 'operationallog_event_expiresAt_idx_btree', algorithm: 'btree', columns: ['expiresAt'] },
  ],
}, eventRow);
const operationallog_retention_schedule = table({
  name: 'operationallog_retention_schedule',
  scheduled: (): ReducerExport<any, any> => operationallog_scheduled_cleanup,
}, scheduleRow);
const multimusic_test_event = table({
  name: 'multimusic_test_event',
  indexes: [
    { accessor: 'buildRecordedAt', name: 'multimusic_test_event_build_recordedAt_idx_btree', algorithm: 'btree', columns: ['buildId', 'recordedAt'] },
    { accessor: 'runSequence', name: 'multimusic_test_event_run_sequence_idx_btree', algorithm: 'btree', columns: ['runId', 'sequence'] },
    { accessor: 'recordedAt', name: 'multimusic_test_event_recordedAt_idx_btree', algorithm: 'btree', columns: ['recordedAt'] },
    { accessor: 'expiresAt', name: 'multimusic_test_event_expiresAt_idx_btree', algorithm: 'btree', columns: ['expiresAt'] },
  ],
}, multimusicRow);
const spacetimedb = schema({
  operationallog_reporter, operationallog_event, operationallog_retention_schedule, multimusic_test_event,
}, { CASE_CONVERSION_POLICY: CaseConversionPolicy.None });
// shortcut: omit SDK 2.8’s empty submodule section for CLI 2.6; remove after the CLI upgrade.
if (spacetimedb.moduleDef.submodules.length) throw new Error('flat logging module required');
delete (spacetimedb.moduleDef as Partial<typeof spacetimedb.moduleDef>).submodules;
export default spacetimedb;

type Context = ReducerCtx<typeof spacetimedb.schemaType>;
type Event = Infer<typeof eventRow>;
type LegacyInput = Infer<typeof legacyInput>;
type MultimusicEvent = Infer<typeof multimusicRow>;
type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

export const init = spacetimedb.init(ctx => ensureRetentionSchedule(ctx));

export const operationallog_set_reporter = spacetimedb.reducer({
  reporterIdentity: t.string(), domain: t.string(), label: t.string(), enabled: t.bool(),
}, (ctx, args) => {
  requireOperator(ctx);
  const identity = cleanIdentity(args.reporterIdentity);
  const domain = fixed(args.domain, 'reporter domain', ['deployment', 'pixel', 'ticket', 'multimusic_test']);
  const label = token(args.label, 'reporter label', 48);
  const id = `${domain}:${identity}`;
  const rows = ctx.db.operationallog_reporter;
  if (args.enabled && [...rows.iter()].some(row => row.enabled && row.identity === identity && row.domain !== domain)) {
    fail('reporter identity is already enabled for another domain');
  }
  const row = { id, identity, domain, label, enabled: args.enabled, updatedAt: ctx.timestamp };
  if (rows.id.find(id)) rows.id.update(row); else rows.insert(row);
});

export const operationallog_refresh_retention_schedule = spacetimedb.reducer(ctx => {
  requireOperator(ctx);
  ensureRetentionSchedule(ctx);
});

export const operationallog_append_multimusic_test_events = spacetimedb.reducer({
  events: t.array(multimusicInput),
}, (ctx, { events }) => {
  const writerLabel = requireReporter(ctx, 'multimusic_test');
  if (!events.length || events.length > 32) fail('test event batch must contain 1-32 events');
  // Include the complete HTTP argument shape, rather than only the detail strings.
  if (bytes(JSON.stringify([events], (_, value) => typeof value === 'bigint' ? Number(value) : value)) > 32768) fail('test event batch exceeds 32768 bytes');
  const rows = events.map(input => ({
    eventId: hex(input.eventId, 'test event id', 32), schemaVersion: SCHEMA_VERSION, writerLabel,
    buildId: token(input.buildId, 'test build id', 80), runId: correlation(input.runId, 'test run id'),
    sequence: bounded(input.sequence, MAX_COUNT, 'test sequence exceeds safe limit'),
    elapsedMillis: duration(input.elapsedMillis), event: input.event,
    fieldsJson: cleanMultimusicFields(input.event, input.fieldsJson), recordedAt: ctx.timestamp,
    expiresAt: new Timestamp(ctx.timestamp.microsSinceUnixEpoch + MULTIMUSIC_RETENTION_MICROS),
  }));
  const pending = new Map<string, MultimusicEvent>();
  for (const row of rows) {
    const existing = pending.get(row.eventId) ?? ctx.db.multimusic_test_event.eventId.find(row.eventId);
    if (existing) {
      if (!sameMultimusicPayload(existing, row)) fail('test event id collision with different payload');
    } else pending.set(row.eventId, row);
  }
  if (!pending.size) return;
  let recent = 0;
  const from = new Timestamp(ctx.timestamp.microsSinceUnixEpoch - 60_000_000n);
  for (const _row of ctx.db.multimusic_test_event.recordedAt.filter(new Range({ tag: 'included', value: from }))) {
    if (++recent + pending.size > MAX_MULTIMUSIC_EVENTS_PER_MINUTE) fail('test event admission limit exceeded');
  }
  for (const row of pending.values()) ctx.db.multimusic_test_event.insert(row);
});

export const operationallog_append_deployment_run = spacetimedb.reducer({
  eventId: t.string(), runId: t.string(), source: t.string(), action: t.string(),
  lifecycle: t.string(), status: t.string(), releaseId: t.string(), profile: t.string(),
  target: t.string(), totalDurationMillis: t.u64(),
}, (ctx, args) => {
  const writerLabel = requireReporter(ctx, 'deployment');
  const id = token(args.eventId, 'event id', 180);
  const runId = token(args.runId, 'run id', 120);
  const source = fixed(args.source, 'deployment source', ['ops', 'pixel']);
  const action = token(args.action, 'action', 80);
  const lifecycle = fixed(args.lifecycle, 'run lifecycle', ['started', 'finished']);
  const status = runStatus(args.status, lifecycle);
  const releaseId = optionalToken(args.releaseId, 'release id', 160);
  const profile = optionalToken(args.profile, 'profile', 48);
  const target = optionalToken(args.target, 'target', 160);
  const totalDurationMillis = duration(args.totalDurationMillis);
  insertEvent(ctx, {
    id: prefixedId('deployment', id), schemaVersion: SCHEMA_VERSION, domain: 'deployment',
    recordType: 'run', writerLabel, source, operation: action, event: lifecycle,
    level: levelForStatus(status), status, result: 'none', scopeId: releaseId,
    correlationId: runId, parentId: 'none', component: target,
    detailJson: JSON.stringify({ profile }), durationMillis: 0n, totalDurationMillis,
    count: 0n, byteCount: 0n, retentionClass: 'deployment_30d', occurredAt: ctx.timestamp,
    recordedAt: ctx.timestamp, expiresAt: expiresAt('deployment', ctx.timestamp),
  });
});

export const operationallog_append_deployment_completed_run = spacetimedb.reducer({
  eventId: t.string(), runId: t.string(), source: t.string(), action: t.string(),
  status: t.string(), releaseId: t.string(), profile: t.string(), target: t.string(),
  totalDurationMillis: t.u64(), phaseBundle: t.string(),
}, (ctx, args) => {
  const writerLabel = requireReporter(ctx, 'deployment');
  const id = token(args.eventId, 'event id', 180);
  const runId = token(args.runId, 'run id', 120);
  const source = fixed(args.source, 'deployment source', ['ops', 'pixel']);
  const action = token(args.action, 'action', 80);
  const status = runStatus(args.status, 'finished');
  const releaseId = optionalToken(args.releaseId, 'release id', 160);
  const profile = optionalToken(args.profile, 'profile', 48);
  const target = optionalToken(args.target, 'target', 160);
  const totalDurationMillis = duration(args.totalDurationMillis);
  const phases = completedPhases(args.phaseBundle, runId);
  const common = {
    schemaVersion: SCHEMA_VERSION, domain: 'deployment', writerLabel, source,
    operation: action, result: 'none', scopeId: releaseId, correlationId: runId,
    parentId: 'none', component: target, detailJson: JSON.stringify({ profile }),
    count: 0n, byteCount: 0n, retentionClass: 'deployment_30d', occurredAt: ctx.timestamp,
    recordedAt: ctx.timestamp, expiresAt: expiresAt('deployment', ctx.timestamp),
  };
  for (const phase of phases) insertEvent(ctx, {
    ...common, id: prefixedId('deployment', phase.id), recordType: 'phase', event: phase.name,
    level: levelForStatus(phase.status), status: phase.status,
    durationMillis: phase.durationMillis, totalDurationMillis: phase.totalDurationMillis,
  });
  insertEvent(ctx, {
    ...common, id: prefixedId('deployment', id), recordType: 'run', event: 'finished',
    level: levelForStatus(status), status, durationMillis: 0n, totalDurationMillis,
  });
});

export const operationallog_append_pixel_event = spacetimedb.reducer({
  correlationId: t.string(), eventType: t.string(), component: t.string(),
  cleanupCategory: t.string(), status: t.string(), result: t.string(), priority: t.string(),
  buildId: t.string(), durationMillis: t.u64(), count: t.u64(), byteCount: t.u64(),
}, (ctx, args) => {
  const writerLabel = requireReporter(ctx, 'pixel');
  const correlationId = correlation(args.correlationId, 'correlation id');
  const eventType = fixed(args.eventType, 'event type', [
    'app_session', 'manual_action', 'component_transition', 'health_change', 'setting_change',
    'cleanup_result', 'scheduling_failure', 'permission_change', 'dropped_event_summary',
  ]);
  const component = fixed(args.component, 'component', [
    'orchestrator', 'stack', 'automation', 'speedtest', 'cellmapper', 'ticket_readiness',
    'touch_brightness', 'cpu', 'gpu', 'thermal', 'permissions', 'cleanup', 'scheduler',
    'diagnostics', 'supervisor', 'management', 'ssh', 'vpn', 'telemetry',
  ]);
  const cleanupCategory = fixed(args.cleanupCategory, 'cleanup category', [
    'none', 'ticket_hierarchy_xml', 'deployment_action_results', 'support_bundles',
    'root_command_history', 'stack_logs', 'dns_history', 'retired_artifacts',
    'deployment_archives', 'app_cache',
  ]);
  if (eventType === 'cleanup_result' && cleanupCategory === 'none') fail('cleanup result events require a cleanup category');
  if (eventType !== 'cleanup_result' && cleanupCategory !== 'none') fail('cleanup categories are only valid for cleanup result events');
  const status = fixed(args.status, 'status', [
    'unknown', 'healthy', 'degraded', 'failed', 'stale', 'enabled', 'disabled',
    'running', 'completed', 'skipped', 'unavailable',
  ]);
  const result = fixed(args.result, 'result', ['none', 'ok', 'failed', 'cancelled', 'dropped', 'rejected', 'retrying']);
  const priority = fixed(args.priority, 'priority', ['low', 'normal', 'high', 'critical']);
  const buildId = token(args.buildId, 'build id', 96);
  if (looksLikeIPv4(buildId)) fail('build id must not be an IP address');
  const durationMillis = duration(args.durationMillis);
  const count = bounded(args.count, MAX_COUNT, 'count exceeds the safe limit');
  const byteCount = bounded(args.byteCount, MAX_BYTE_COUNT, 'byte count exceeds one tebibyte');
  const level = ['failed', 'unavailable'].includes(status) || ['failed', 'rejected'].includes(result) ? 'error'
    : ['degraded', 'stale'].includes(status) || ['cancelled', 'dropped', 'retrying'].includes(result)
      || ['high', 'critical'].includes(priority) ? 'warn' : 'info';
  insertEvent(ctx, {
    id: prefixedId('pixel', correlationId), schemaVersion: SCHEMA_VERSION, domain: 'pixel',
    recordType: 'event', writerLabel, source: 'pixel', operation: eventType, event: cleanupCategory,
    level, status, result, scopeId: buildId, correlationId, parentId: 'none', component,
    detailJson: JSON.stringify({ priority }), durationMillis, totalDurationMillis: 0n, count,
    byteCount, retentionClass: 'pixel_24h', occurredAt: ctx.timestamp, recordedAt: ctx.timestamp,
    expiresAt: expiresAt('pixel', ctx.timestamp),
  });
});

export const operationallog_append_ticket_event = spacetimedb.reducer({
  id: t.string(), ticketId: t.string(), source: t.string(), level: t.string(),
  event: t.string(), correlationId: t.string(), detailJson: t.string(),
}, (ctx, args) => {
  const writerLabel = requireReporter(ctx, 'ticket');
  const rawId = token(args.id, 'event id', MAX_RAW_EVENT_ID_LEN);
  const ticketId = token(args.ticketId, 'ticket id', 160);
  const source = token(args.source, 'source', 64);
  const level = logLevel(args.level);
  const event = token(args.event, 'event', 120);
  const correlationId = optionalToken(args.correlationId, 'correlation id', 160);
  const detailJson = cleanDetailJson(args.detailJson);
  const sampled = ['info', 'debug', 'trace'].includes(level) && (source === 'ticket_remote_browser' || [
    'command_queued', 'keyframe_requested', 'stream_stalled', 'stream_recovery_requested',
    'public_open_grace_retained', 'pixel_direct_phone_report_update', 'pixel_ticket_control_code_fast_state',
    'pixel_direct_desired_state_observed', 'pixel_direct_pending_command_hot_scan',
  ].includes(event));
  const micros = ctx.timestamp.microsSinceUnixEpoch;
  const minute = micros >= 0n ? micros / 60_000_000n : (micros - 59_999_999n) / 60_000_000n;
  const id = prefixedId('ticket', sampled ? `sample:${ticketId}:${source}:${event}:${minute}` : rawId);
  insertEvent(ctx, {
    id, schemaVersion: SCHEMA_VERSION, domain: 'ticket', recordType: sampled ? 'sampled_event' : 'event',
    writerLabel, source, operation: event, event, level, status: 'none', result: 'none', scopeId: ticketId,
    correlationId, parentId: 'none', component: source, detailJson, durationMillis: 0n,
    totalDurationMillis: 0n, count: 0n, byteCount: 0n, retentionClass: 'ticket_6h',
    occurredAt: ctx.timestamp, recordedAt: ctx.timestamp, expiresAt: expiresAt('ticket', ctx.timestamp),
  });
});

export const operationallog_append_ticket_latency_phase = spacetimedb.reducer({
  traceId: t.string(), ticketId: t.string(), action: t.string(), phase: t.string(),
  status: t.string(), component: t.string(), proof: t.string(), durationMillis: t.u64(),
  totalDurationMillis: t.u64(), frameSequence: t.u64(), overBudget: t.bool(),
}, (ctx, args) => {
  const writerLabel = requireReporter(ctx, 'ticket');
  const traceId = correlation(args.traceId, 'trace id');
  const ticketId = token(args.ticketId, 'ticket id', 160);
  const action = fixed(args.action, 'ticket latency action', ['reset', 'slider_activate', 'reset_activate', 'stream_start']);
  const phase = fixed(args.phase, 'ticket latency phase', Object.keys(LATENCY_COMPONENTS));
  const status = fixed(args.status, 'ticket latency status', ['ok', 'failed', 'timeout', 'cancelled']);
  const component = fixed(args.component, 'ticket latency component', ['browser', 'spacetime', 'pixel_executor', 'pixel_capture', 'relay']);
  const proof = fixed(args.proof, 'ticket latency proof', ['intent', 'none', 'reducer_commit', 'subscription_row', 'executor_start', 'state_transition', 'encoded_frame', 'relay_frame', 'rendered_frame']);
  if (component !== LATENCY_COMPONENTS[phase]) fail('ticket latency component does not match phase');
  if (status !== 'ok') {
    if (proof !== 'none' || args.frameSequence !== 0n) fail('unsuccessful ticket latency phase requires empty proof');
  } else {
    if (proof !== LATENCY_PROOFS[phase]) fail('ticket latency proof does not match phase');
    const framePhase = ['frame_captured', 'relay_sent', 'browser_rendered'].includes(phase);
    if (framePhase !== (args.frameSequence > 0n)) fail(framePhase ? 'frame proof requires a positive frame sequence' : 'non-frame phase must not carry a frame sequence');
  }
  const durationMillis = bounded(args.durationMillis, MAX_TICKET_LATENCY_MILLIS, 'phase duration exceeds ticket latency limit');
  const totalDurationMillis = bounded(args.totalDurationMillis, MAX_TICKET_LATENCY_MILLIS, 'total duration exceeds ticket latency limit');
  if (totalDurationMillis !== 0n && totalDurationMillis < durationMillis) fail('total duration must not be less than phase duration');
  const count = bounded(args.frameSequence, MAX_COUNT, 'count exceeds the safe limit');
  const row: Event = {
    id: prefixedId('ticket', `latency:${traceId}:${phase}`), schemaVersion: SCHEMA_VERSION,
    domain: 'ticket', recordType: 'latency_phase', writerLabel, source: 'ticket_action_proof',
    operation: action, event: phase, level: status === 'ok' ? 'info' : status === 'cancelled' ? 'warn' : 'error',
    status, result: proof, scopeId: ticketId, correlationId: traceId, parentId: 'none', component,
    detailJson: JSON.stringify({ overBudget: args.overBudget }), durationMillis, totalDurationMillis,
    count, byteCount: 0n, retentionClass: 'ticket_6h', occurredAt: ctx.timestamp,
    recordedAt: ctx.timestamp, expiresAt: expiresAt('ticket', ctx.timestamp),
  };
  // Exact retries remain valid after a filled admission window; changed retries still collide.
  if (!ctx.db.operationallog_event.id.find(row.id)) enforceLatencyAdmission(ctx, traceId);
  insertEvent(ctx, row);
});

const LATENCY_COMPONENTS: Record<string, string> = {
  browser_intent: 'browser', reducer_committed: 'spacetime', phone_observed: 'pixel_executor',
  executor_started: 'pixel_executor', action_completed: 'pixel_executor', frame_captured: 'pixel_capture',
  relay_sent: 'relay', browser_rendered: 'browser',
};
const LATENCY_PROOFS: Record<string, string> = {
  browser_intent: 'intent', reducer_committed: 'reducer_commit', phone_observed: 'subscription_row',
  executor_started: 'executor_start', action_completed: 'state_transition', frame_captured: 'encoded_frame',
  relay_sent: 'relay_frame', browser_rendered: 'rendered_frame',
};

export const operationallog_import_legacy_events = spacetimedb.reducer({ events: t.array(legacyInput) }, (ctx, { events }) => {
  requireOperator(ctx);
  if (!events.length || events.length > MAX_LEGACY_EVENTS) fail('legacy import must contain 1-64 events');
  let size = 0;
  for (const row of events) {
    size += 96;
    for (const value of Object.values(row)) if (typeof value === 'string') size += bytes(value);
  }
  if (size > MAX_LEGACY_BATCH_BYTES) fail('legacy import exceeds the bounded payload limit');
  const rows = events.map(row => cleanLegacyEvent(row, ctx.timestamp));
  for (const row of rows) insertLegacyEvent(ctx, row);
});

export const operationallog_scheduled_cleanup = spacetimedb.reducer({ arg: scheduleRow }, ctx => {
  // Rust defines an internal call by its absent client connection; SDK 2.8's flag is always false.
  if (ctx.connectionId !== null) fail('scheduled cleanup is internal only');
  const expired: Event[] = [];
  for (const row of ctx.db.operationallog_event.expiresAt.filter(new Range(null, { tag: 'included', value: ctx.timestamp }))) {
    expired.push(row);
    if (expired.length === CLEANUP_BATCH_SIZE) break;
  }
  for (const row of expired) ctx.db.operationallog_event.id.delete(row.id);
  const expiredTests: MultimusicEvent[] = [];
  for (const row of ctx.db.multimusic_test_event.expiresAt.filter(new Range(null, { tag: 'included', value: ctx.timestamp }))) {
    expiredTests.push(row);
    if (expiredTests.length === CLEANUP_BATCH_SIZE) break;
  }
  for (const row of expiredTests) ctx.db.multimusic_test_event.eventId.delete(row.eventId);
  ensureRetentionSchedule(ctx);
});

function ensureRetentionSchedule(ctx: Context): void {
  const table = ctx.db.operationallog_retention_schedule;
  const existing = [...table.iter()].sort((a, b) => a.scheduled_id < b.scheduled_id ? -1 : a.scheduled_id > b.scheduled_id ? 1 : 0);
  const values = { scheduled_at: ScheduleAt.interval(CLEANUP_INTERVAL_MICROS), batchSize: CLEANUP_BATCH_SIZE, updatedAt: ctx.timestamp };
  if (existing.length) {
    table.scheduled_id.update({ ...existing[0], ...values });
    for (const duplicate of existing.slice(1)) table.scheduled_id.delete(duplicate.scheduled_id);
  } else table.insert({ scheduled_id: 0n, ...values });
}

function insertEvent(ctx: Context, row: Event): void {
  const table = ctx.db.operationallog_event;
  const existing = table.id.find(row.id);
  if (existing) {
    if (existing.domain === 'ticket' && existing.recordType === 'sampled_event' && row.domain === 'ticket' && row.recordType === 'sampled_event') return;
    if (samePayload(existing, row)) return;
    fail('event id collision with different payload');
  }
  table.insert(row);
}

function insertLegacyEvent(ctx: Context, row: Event): void {
  const table = ctx.db.operationallog_event;
  const existing = table.id.find(row.id);
  if (!existing) { table.insert(row); return; }
  if (sameLegacyProvenance(existing, row)) {
    if (samePayload(existing, row)) return;
    table.id.update({ ...row, recordedAt: existing.recordedAt });
    return;
  }
  fail('event id collision with different legacy provenance');
}

function samePayload(left: Event, right: Event): boolean {
  return Object.keys(left).every(key => key === 'writerLabel' || key === 'occurredAt'
    || key === 'recordedAt' || key === 'expiresAt' || left[key as keyof Event] === right[key as keyof Event]);
}

function sameMultimusicPayload(left: MultimusicEvent, right: MultimusicEvent): boolean {
  return left.buildId === right.buildId && left.runId === right.runId
    && left.sequence === right.sequence && left.elapsedMillis === right.elapsedMillis
    && left.event === right.event && left.fieldsJson === right.fieldsJson;
}

type TestField = 'bool' | 'hex32' | { values: readonly string[] } | { min: number; max: number; integer?: boolean; canonicalInteger?: boolean };
type TestFields = { required: Record<string, TestField>; optional?: Record<string, TestField> };
const testCount: TestField = { min: 0, max: 1_000_000_000, integer: true };
const testMillis: TestField = { min: 0, max: 604_800_000, integer: true };
const testIndex: TestField = { min: -1, max: 1000, integer: true };
const testPositive: TestField = { min: 1, max: 1_000_000_000, integer: true };
const testSigned: TestField = { min: -2_147_483_648, max: 2_147_483_647, integer: true };
const testFlag: TestField = { min: 0, max: 1, integer: true };
const testPhase: TestField = { values: ['received', 'rejected', 'completed', 'cancelled', 'error'] };
const testAggregate: Record<string, TestField> = {};
for (const name of ['intents', 'gestureToSendMaxMs', 'renders', 'renderQueueMaxMs', 'rowsScanned', 'renderTotalMs', 'renderMaxMs', 'framesQueued', 'observerCallbacks', 'mutations', 'viewportWidth', 'viewportHeight', 'devicePixelRatio', 'visualWidth', 'visualHeight', 'visualScale']) {
  testAggregate[name] = { min: 0, max: 1_000_000_000_000 };
}
for (const name of ['renderAtLeast4Count', 'adapterOver50Count', 'progressRenders', 'progressRowsScanned']) testAggregate[name] = testCount;
testAggregate.adapterTaskMaxMs = { min: 0, max: 604_800_000 };
testAggregate.commandStartedMs = { min: 0, max: 604_800_000 };
for (const name of ['feedbackFrameMs', 'completedFrameMs']) testAggregate[name] = { min: 0, max: 60_000 };
testAggregate.commandFrameOutcome = { min: 1, max: 6, integer: true, canonicalInteger: true };
testAggregate.commandTimingDroppedCount = { min: 0, max: 1_000_000_000, integer: true, canonicalInteger: true };
for (const control of ['bar', 'play', 'next', 'previous', 'slider']) {
  for (const coordinate of ['X', 'Y', 'Width', 'Height']) testAggregate[control + coordinate] = { min: coordinate === 'X' || coordinate === 'Y' ? -1_000_000_000_000 : 0, max: 1_000_000_000_000 };
}
const MULTIMUSIC_FIELDS: Record<string, TestFields> = {
  'native.lifecycle': { required: { phase: { values: ['resume', 'suspend'] }, active: 'bool', preparing: 'bool', queueCount: testCount } },
  'native.command': { required: { command: { values: ['play', 'pause', 'next', 'previous', 'seek', 'clear', 'restore'] }, phase: testPhase }, optional: { reason: { values: ['inactive', 'unavailable', 'unmapped', 'invalid_seek', 'invalidSelection', 'unmappedQueue', 'awaitingNext', 'nativeFailure', 'timedOut', 'foreignPlayback', 'noMatch', 'cleared', 'unauthorized', 'cancelled'] } } },
  'native.controls': {
    required: { command: { values: ['play', 'pause', 'next', 'previous', 'seek'] }, commandId: 'hex32', commandStartedMs: testAggregate.commandStartedMs, commandFrameOutcome: testAggregate.commandFrameOutcome },
    optional: { feedbackFrameMs: testAggregate.feedbackFrameMs, completedFrameMs: testAggregate.completedFrameMs, nativeConfirmedMs: { min: 0, max: 60_000 }, commandTimingDroppedCount: testAggregate.commandTimingDroppedCount },
  },
  'native.selection': { required: { phase: testPhase, trackCount: testCount }, optional: { reason: { values: ['inactive', 'unauthorized', 'invalid', 'no_matches'] } } },
  'native.stage': { required: { stage: { values: ['authorization', 'subscription', 'region', 'catalog_search', 'save_queue', 'prepare_queue', 'play_queue'] }, phase: { values: ['begin', 'end'] }, elapsedMs: testMillis, outcome: { values: ['success', 'error', 'cancelled'] } }, optional: { index: testIndex, domain: { values: ['MPErrorDomain', 'MPMusicPlayerControllerErrorDomain', 'NSOSStatusErrorDomain', 'NSURLErrorDomain', 'other'] }, code: testSigned } },
  'native.state': {
    required: { state: { values: ['playing', 'paused', 'stopped'] }, index: testIndex, positionMs: testMillis, queueCount: testCount, itemPresent: 'bool', synchronized: 'bool', preparing: 'bool', active: 'bool', authorized: 'bool' },
    optional: {
      rawPlaybackState: { min: 0, max: 5, integer: true, canonicalInteger: true },
      rawNativeIndex: { min: -1, max: 1000, integer: true, canonicalInteger: true }, catalogIDPresent: 'bool',
      savedCursor: { min: -1, max: 50, integer: true, canonicalInteger: true },
      nativeOffset: { min: -1, max: 50, integer: true, canonicalInteger: true },
      catalogMatchCount: { min: 0, max: 50, integer: true, canonicalInteger: true }, matchAtNativeIndex: 'bool',
      ownershipReason: { values: ['no_checkpoint', 'inactive_checkpoint', 'missing_item', 'missing_catalog_id', 'invalid_native_index', 'id_mismatch', 'mapped'] },
    },
  },
  'native.queue': { required: { phase: { values: ['replacement_requested', 'append_requested', 'append_returned', 'clear_requested', 'restore_requested', 'recovery_started', 'recovery_suppressed', 'starved', 'completed'] }, queueCount: testCount, skippedCount: testCount }, optional: { metadataOnlyCount: { min: 0, max: 50, integer: true } } },
  'diagnostics.lifecycle': { required: { phase: { values: ['enabled', 'disabled'] } } },
  'diagnostics.buffer': { required: { droppedCount: testCount, queueCount: { min: 0, max: 5000, integer: true } } },
  'diagnostics.upload': { required: { phase: { values: ['completed', 'error'] }, count: { min: 0, max: 32, integer: true }, elapsedMs: { min: 0, max: 120000, integer: true } }, optional: { reason: { values: ['network_error', 'timeout', 'authorization_failed', 'rate_limited', 'rejected'] } } },
  'web.aggregate': { required: {}, optional: testAggregate },
  'web.snapshot.queue': { required: { delivery: testCount, pending: testCount } },
  'web.snapshot.completed': { required: { delivery: testCount, pending: testCount, elapsedMs: testMillis } },
  'web.snapshot.painted': { required: { delivery: testCount } },
  'web.snapshot.failed': { required: { delivery: testCount, pending: testCount, elapsedMs: testMillis, domain: { values: ['WKErrorDomain', 'NSURLErrorDomain', 'other'] }, code: testSigned } },
  'web.navigation.start': { required: { navigation: testPositive } },
  'web.navigation.finish': { required: { navigation: testPositive, musicOrigin: testFlag } },
  'web.navigation.fail': { required: { navigation: testPositive, code: testSigned } },
  'web.navigation.cancel': { required: { navigation: testPositive, code: testSigned } },
  'web.navigation.policy': { required: { type: testSigned, mainFrame: testFlag, musicOrigin: testFlag } },
  'web.navigation.terminated': { required: {} },
  'web.bridge.activation': { required: { ready: testFlag } },
  'web.bridge.receive': { required: { sequence: testPositive, type: { values: ['selection', 'command', 'status'] } } },
};
function cleanMultimusicFields(event: string, raw: string): string {
  const schema = Object.hasOwn(MULTIMUSIC_FIELDS, event) ? MULTIMUSIC_FIELDS[event] : undefined;
  if (!schema) fail('unsupported test event');
  if (bytes(raw) > MAX_DETAIL_JSON_BYTES) fail('test fields exceed 1024 bytes');
  let value: Record<string, unknown>;
  try { value = JSON.parse(raw); } catch { fail('test fields must be valid JSON'); }
  if (!value || typeof value !== 'object' || Array.isArray(value)) fail('test fields must be an object');
  if (Object.keys(value).length > 48) fail('test fields contain too many entries');
  for (const name of Object.keys(schema.required)) if (!Object.hasOwn(value, name)) fail('missing required test field');
  const out: Record<string, string | number | boolean> = {};
  for (const name of Object.keys(value).sort()) {
    const rule = (Object.hasOwn(schema.required, name) ? schema.required[name] : undefined)
      ?? (schema.optional && Object.hasOwn(schema.optional, name) ? schema.optional[name] : undefined)
      ?? (event !== 'native.controls' && ['commandId', 'selectionId', 'documentId', 'snapshotId'].includes(name) ? 'hex32' : undefined);
    if (!rule) fail('unsupported test field');
    const item = value[name];
    if (rule === 'hex32') {
      if (typeof item !== 'string') fail('test correlation id must be text');
      out[name] = hex(item, 'test correlation id', 32);
    } else if (rule === 'bool') {
      if (typeof item !== 'boolean' && item !== 'true' && item !== 'false') fail('test field must be boolean');
      out[name] = item === true || item === 'true';
    } else if ('values' in rule) {
      if (typeof item !== 'string' || !rule.values.includes(item)) fail('unsupported test field value');
      out[name] = item;
    } else {
      if (typeof item !== 'number' && (typeof item !== 'string' || !/^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?$/.test(item))) fail('test field must be numeric');
      if (rule.canonicalInteger && typeof item === 'string' && !/^(?:0|-?[1-9][0-9]*)$/.test(item)) fail('test field must be a canonical integer');
      const number = Number(item);
      if (!Number.isFinite(number) || number < rule.min || number > rule.max || rule.integer && !Number.isSafeInteger(number)) fail('test field exceeds safe range');
      out[name] = number;
    }
  }
  if (event === 'native.controls' || event === 'web.aggregate' && ['commandStartedMs', 'feedbackFrameMs', 'completedFrameMs', 'commandFrameOutcome'].some(name => Object.hasOwn(out, name))) {
    if (!Object.hasOwn(out, 'commandId') || !Object.hasOwn(out, 'commandStartedMs') || !Object.hasOwn(out, 'commandFrameOutcome')) fail('command timing sample requires id start and outcome');
    if ((out.commandFrameOutcome === 1) !== Object.hasOwn(out, 'completedFrameMs')) fail('completed frame requires completed timing outcome');
    if (event === 'native.controls') {
      if (out.commandFrameOutcome === 1 && (!Object.hasOwn(out, 'nativeConfirmedMs') || Number(out.completedFrameMs) < Number(out.nativeConfirmedMs))) fail('native frame requires earlier confirmed completion');
      if ([2, 3].includes(Number(out.commandFrameOutcome)) && Object.hasOwn(out, 'nativeConfirmedMs')) fail('failed command cannot claim native confirmation');
    }
  }
  const canonical = JSON.stringify(out);
  if (bytes(canonical) > MAX_DETAIL_JSON_BYTES) fail('test fields exceed 1024 bytes');
  return canonical;
}

function hex(value: string, label: string, length: number): string {
  if (!new RegExp(`^[0-9a-f]{${length}}$`).test(value)) fail(`${label} must be ${length} lowercase hexadecimal characters`);
  return value;
}

function sameLegacyProvenance(left: Event, right: Event): boolean {
  return left.writerLabel === 'legacy-import' && right.writerLabel === 'legacy-import'
    && left.id === right.id && left.domain === right.domain && left.recordType === right.recordType
    && left.occurredAt.microsSinceUnixEpoch === right.occurredAt.microsSinceUnixEpoch
    && left.expiresAt.microsSinceUnixEpoch === right.expiresAt.microsSinceUnixEpoch
    && left.durationMillis === right.durationMillis && left.totalDurationMillis === right.totalDurationMillis
    && left.count === right.count && left.byteCount === right.byteCount;
}

function requireOperator(ctx: Context): void {
  if (!ctx.senderAuth.hasJWT) fail('authenticated operator required');
  if (ctx.sender.toHexString() !== OPERATOR_IDENTITY) fail('operator identity required');
}

function requireReporter(ctx: Context, domain: string): string {
  if (!ctx.senderAuth.hasJWT) fail('authenticated reporter required');
  const identity = ctx.sender.toHexString();
  if (identity === OPERATOR_IDENTITY) return 'operator';
  const reporter = ctx.db.operationallog_reporter.id.find(`${domain}:${identity}`);
  if (!reporter?.enabled || reporter.domain !== domain || reporter.identity !== identity) fail('authorized domain reporter required');
  return reporter.label;
}

function enforceLatencyAdmission(ctx: Context, traceId: string): void {
  let count = 0;
  for (const row of ctx.db.operationallog_event.domainCorrelationOccurredAt.filter(['ticket', traceId])) {
    if (row.recordType === 'latency_phase') count++;
  }
  if (count >= MAX_TICKET_LATENCY_PHASES_PER_TRACE) fail('ticket latency trace phase limit exceeded');
  count = 0;
  const from = new Timestamp(ctx.timestamp.microsSinceUnixEpoch - 60_000_000n);
  for (const row of ctx.db.operationallog_event.domainOccurredAt.filter(['ticket', new Range({ tag: 'included', value: from })])) {
    if (row.recordType === 'latency_phase' && ++count >= MAX_TICKET_LATENCY_PHASES_PER_MINUTE) fail('ticket latency phase admission limit exceeded');
  }
}

function cleanLegacyEvent(input: LegacyInput, recordedAt: Timestamp): Event {
  const domain = fixed(input.domain, 'import domain', ['deployment', 'pixel', 'ticket', 'chatgpt']);
  const recordType = fixed(input.recordType, 'record type', domain === 'deployment' ? ['run', 'phase'] : domain === 'chatgpt' ? ['event', 'attempt'] : ['event']);
  if (input.archive && domain !== 'chatgpt') fail('archive retention is reserved for imported ChatGPT history');
  if (domain === 'chatgpt' && !input.archive) fail('only retained ChatGPT archive rows may be imported');
  const occurredAt = new Timestamp(input.occurredAtMicros);
  const expiresAt = new Timestamp(input.archive ? ARCHIVE_EXPIRES_AT_MICROS : input.expiresAtMicros);
  if (!input.archive && expiresAt.microsSinceUnixEpoch < occurredAt.microsSinceUnixEpoch) fail('legacy expiry precedes occurrence time');
  const rawId = token(input.id, 'legacy event id', MAX_RAW_EVENT_ID_LEN);
  const source = token(input.source, 'source', 64);
  const operation = token(input.operation, 'operation', 120);
  const event = token(input.event, 'event', 120);
  const level = logLevel(input.level);
  const status = optionalToken(input.status, 'status', 48);
  const result = optionalToken(input.result, 'result', 48);
  const scopeId = optionalToken(input.scopeId, 'scope id', 180);
  const correlationId = optionalToken(input.correlationId, 'correlation id', 180);
  const parentId = optionalToken(input.parentId, 'parent id', 180);
  const component = optionalToken(input.component, 'component', 160);
  const detailJson = cleanDetailJson(input.detailJson);
  const durationMillis = duration(input.durationMillis);
  const totalDurationMillis = duration(input.totalDurationMillis);
  const count = bounded(input.count, MAX_COUNT, 'count exceeds the safe limit');
  const byteCount = bounded(input.byteCount, MAX_BYTE_COUNT, 'byte count exceeds one tebibyte');
  return {
    id: prefixedId(domain, rawId), schemaVersion: SCHEMA_VERSION, domain, recordType,
    writerLabel: 'legacy-import', source, operation, event, level, status, result, scopeId,
    correlationId, parentId, component, detailJson, durationMillis, totalDurationMillis,
    count, byteCount, retentionClass: input.archive ? 'archive' : retentionClass(domain),
    occurredAt, recordedAt, expiresAt,
  };
}

function retentionClass(domain: string): string {
  return domain === 'ticket' ? 'ticket_6h' : domain === 'pixel' ? 'pixel_24h' : domain === 'deployment' ? 'deployment_30d' : fail('unsupported live retention domain');
}
function expiresAt(domain: string, now: Timestamp): Timestamp {
  const micros = domain === 'ticket' ? 21_600_000_000n : domain === 'pixel' ? 86_400_000_000n
    : domain === 'deployment' ? 2_592_000_000_000n : fail('unsupported live retention domain');
  return new Timestamp(now.microsSinceUnixEpoch + micros);
}
function cleanIdentity(value: string): string {
  const identity = trim(value);
  if (!/^[0-9a-fA-F]{64}$/.test(identity)) fail('reporter identity must be a 64-character hexadecimal Spacetime identity');
  return identity.toLowerCase();
}
function correlation(value: string, label: string): string {
  value = trim(value);
  if (!/^[0-9a-f]{24}$/.test(value)) fail(`${label} must be 24 lowercase hexadecimal characters`);
  return value;
}
function runStatus(value: string, lifecycle: string): string {
  const status = token(value, 'run status', 16);
  if (lifecycle === 'started' && status === 'running' || lifecycle === 'finished' && ['ok', 'failed', 'cancelled'].includes(status)) return status;
  return fail('run status does not match its lifecycle');
}
function levelForStatus(status: string): string {
  return status === 'failed' ? 'error' : status === 'cancelled' || status === 'skipped' ? 'warn' : 'info';
}
function logLevel(value: string): string {
  return fixed(value, 'log level', ['trace', 'debug', 'info', 'warn', 'error', 'critical', 'failed']);
}
function duration(value: bigint): bigint { return bounded(value, MAX_DURATION_MILLIS, 'duration exceeds seven days'); }
function bounded(value: bigint, max: bigint, message: string): bigint { return value <= max ? value : fail(message); }

function completedPhases(value: string, runId: string): { id: string; name: string; status: string; durationMillis: bigint; totalDurationMillis: bigint }[] {
  value = trim(value);
  if (!value || value === '-') return [];
  if (bytes(value) > MAX_PHASE_BUNDLE_BYTES) fail('phase bundle exceeds the safe size limit');
  const rows = [];
  for (const entry of value.split('@')) {
    if (rows.length >= MAX_COMPLETION_PHASES) fail('phase bundle exceeds 64 entries');
    const fields = entry.split('=');
    if (fields.length < 2) fail('phase bundle entry is missing a status');
    if (fields.length < 3) fail('phase bundle entry is missing a duration');
    if (fields.length < 4) fail('phase bundle entry is missing a total duration');
    if (fields.length > 4) fail('phase bundle entry has too many fields');
    const name = token(fields[0], 'phase', 100);
    const status = fixed(fields[1], 'phase status', ['ok', 'failed', 'skipped']);
    const durationMillis = phaseDuration(fields[2], 'phase duration');
    const totalDurationMillis = phaseDuration(fields[3], 'phase total duration');
    rows.push({ id: token(`${runId}:phase:${name}:${totalDurationMillis}`, 'phase event id', 180), name, status, durationMillis, totalDurationMillis });
  }
  return rows;
}
function phaseDuration(value: string, label: string): bigint {
  value = trim(value);
  if (!/^[0-9]+$/.test(value)) fail(`${label} must be a non-negative integer`);
  const number = BigInt(value);
  if (number > (1n << 64n) - 1n) fail(`${label} must be a non-negative integer`);
  return duration(number);
}
function prefixedId(domain: string, value: string): string {
  const raw = token(value, 'event id', MAX_RAW_EVENT_ID_LEN);
  return token(raw.startsWith(`${domain}:`) ? raw : `${domain}:${raw}`, 'prefixed event id', MAX_EVENT_ID_LEN);
}
function trim(value: string): string { return value.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, ''); }
function bytes(value: string): number { return new TextEncoder().encode(value).length; }
function fail(message: string): never { throw new SenderError(message); }
function optionalToken(value: string, label: string, max: number): string {
  value = trim(value);
  return !value || value === '-' ? 'none' : token(value, label, max);
}
function fixed(value: string, label: string, allowed: string[]): string {
  value = trim(value);
  return allowed.includes(value) ? value : fail(`unsupported ${label}`);
}
function token(value: string, label: string, max: number): string {
  value = trim(value);
  if (!value || bytes(value) > max) fail(`${label} must be 1-${max} characters`);
  if (!/^[A-Za-z0-9._\-:/@=]+$/.test(value)) fail(`${label} contains unsupported characters`);
  if (sensitiveToken(value)) fail(`${label} contains sensitive-looking text`);
  return value;
}

function cleanDetailJson(value: string): string {
  const raw = trim(value) || '{}';
  if (bytes(raw) > MAX_DETAIL_JSON_BYTES) fail('detail JSON exceeds 1024 bytes');
  let parsed: Json;
  try {
    // JSON.parse alone accepts lone surrogates, overflowing numbers and their overwritten values.
    let depth = 0, inString = false, escape = false, start = 0;
    for (let i = 0; i < raw.length; i++) {
      const char = raw[i];
      if (inString) {
        if (escape) escape = false;
        else if (char === '\\') escape = true;
        else if (char === '"') {
          inString = false;
          if (!(JSON.parse(raw.slice(start, i + 1)) as string).isWellFormed()) throw new Error();
        }
      } else if (char === '"') { inString = true; start = i; }
      else if (char === '{' || char === '[') { if (++depth >= 128) throw new Error(); }
      else if (char === '}' || char === ']') depth--;
      else if (char === '-' || char >= '0' && char <= '9') {
        let end = i + 1;
        while (end < raw.length && /[0-9.eE+\-]/.test(raw[end])) end++;
        if (!Number.isFinite(JSON.parse(raw.slice(i, end)))) throw new Error();
        i = end - 1;
      }
    }
    parsed = JSON.parse(raw);
  } catch { fail('detail JSON must be valid JSON'); }
  if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) fail('detail JSON must be an object');
  validateSafeJson(parsed, 0, { fields: 0 });
  return raw;
}
function validateSafeJson(value: Json, depth: number, count: { fields: number }): void {
  if (depth > 4) fail('detail JSON nesting is too deep');
  if (Array.isArray(value)) {
    if (value.length > 16) fail('detail JSON array is too large');
    for (const item of value) validateSafeJson(item, depth + 1, count);
  } else if (value !== null && typeof value === 'object') {
    for (const key of Object.keys(value).sort()) {
      if (++count.fields > 32) fail('detail JSON has too many fields');
      if (!key || bytes(key) > 64 || !/^[A-Za-z0-9_\-]+$/.test(key)) fail('detail JSON contains an unsupported field name');
      const normalized = key.replace(/[^A-Za-z0-9]/g, '').toLowerCase();
      if (['token', 'password', 'secret', 'authorization', 'cookie', 'digits', 'controlcode', 'imagebase64', 'payloadjson', 'prompt', 'telegram', 'userid', 'chatid', 'email', 'session', 'jwt', 'credential', 'privatekey', 'apikey', 'resulttext', 'ocr', 'rawpayload'].some(marker => normalized.includes(marker))) fail('detail JSON contains a sensitive field name');
      validateSafeJson(value[key], depth + 1, count);
    }
  } else if (typeof value === 'string') {
    if ([...value].length > 240) fail('detail JSON string is too long');
    if (sensitiveText(value)) fail('detail JSON contains sensitive text');
  }
}
function asciiLower(value: string): string { return value.replace(/[A-Z]/g, char => char.toLowerCase()); }
function looksLikeIPv4(value: string): boolean {
  const parts = value.split('.');
  return parts.length === 4 && parts.every(part => /^[0-9]+$/.test(part) && Number(part) <= 255);
}
function containsIPv4(value: string): boolean { return value.split(/[^0-9.]/).some(looksLikeIPv4); }
function looksLikeEmail(value: string): boolean {
  return value.split(/\p{White_Space}+/u).some(part => {
    part = part.replace(/^[^A-Za-z0-9@._+\-]+|[^A-Za-z0-9@._+\-]+$/g, '');
    const at = part.indexOf('@');
    const domain = part.slice(at + 1);
    return at > 0 && domain.includes('.') && !domain.startsWith('.') && !domain.endsWith('.');
  });
}
function structuredId(value: string): boolean {
  return value.includes(':run:') || value.includes(':phase:') || value.startsWith('sample:')
    || value.includes(':sample:') || /[0-9]{8}[Tt][0-9]{6}[Zz]/.test(value)
    || /[0-9]{4}-[0-9]{2}-[0-9]{2}[Tt][0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]+)?[Zz]/.test(value)
    || value.split(/[-_]/).filter(part => part.length >= 2 && /^[A-Za-z0-9]+$/.test(part)).length >= 5;
}
function longOpaque(value: string): boolean {
  if (bytes(value) < 48 || structuredId(value)) return false;
  const parts = value.split('.');
  if (parts.length === 3 && parts.every(part => part.length >= 8 && /^[A-Za-z0-9+\/=_\-]+$/.test(part))) return true;
  if (!/^[A-Za-z0-9+\/=_\-]+$/.test(value)) return false;
  return value.length >= 64 || /[a-z]/.test(value) && /[A-Z]/.test(value) && /[0-9]/.test(value);
}
function sensitiveToken(value: string): boolean {
  const lower = asciiLower(value);
  return lower.includes('://') || ['/users/', '/home/', '/root/', '/private/', '/etc/', '/var/', '/tmp/', '/opt/', '/srv/', '/data/', '/data/local/', '\\users\\'].some(marker => lower.includes(marker))
    || looksLikeEmail(value) || containsIPv4(value) || longOpaque(value);
}
function sensitiveText(value: string): boolean {
  const lower = asciiLower(value);
  return ['http://', 'https://', 'bearer ', 'token', 'password', 'secret', 'cookie', 'authorization', 'prompt', '/users/', '/home/', '/root/', '\\users\\'].some(marker => lower.includes(marker))
    || looksLikeEmail(value) || containsIPv4(value) || /[0-9]{5}|[A-Za-z0-9+\/=_\-]{64}/.test(value);
}
