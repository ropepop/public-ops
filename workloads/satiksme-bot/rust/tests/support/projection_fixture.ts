// Appended only to the disposable module by runtime_database.py, never published to production.
export const fixtureProjectionCompare = spacetimedb.procedure(
  { name: named('fixture_projection_compare') }, { scenario: t.string() }, t.string(),
  (ctx, { scenario }) => ctx.withTx((tx) => {
    requireServiceRole(tx);
    const publicTables = ['public_stop_sighting', 'public_vehicle_sighting', 'public_area_report',
      'public_incident', 'public_incident_event', 'public_incident_comment', 'public_vehicle_report_position'];
    const sourceTables = ['stop_sighting', 'vehicle_sighting', 'area_report', 'incident_vote',
      'incident_vote_event', 'incident_comment', 'report_dedupe', 'report_dump'];
    for (const name of [...publicTables, ...sourceTables]) {
      const table = tx.db[named(name)];
      for (const row of [...table.iter()]) table.id.delete(row.id);
    }
    const now = nowDate(tx).getTime();
    const stamp = (offset: number) => new Date(now + offset).toISOString();
    const person = { stableId: 'telegram:707', userId: '707', nickname: 'fixture', hidden: false };
    const stop = (id: string, stopId: string, offset = -60000) => ({ ...person, id, stopId, createdAt: stamp(offset) });
    for (const row of [stop('stable', 'fixture-stable'), stop('moving', 'fixture-a'),
      stop('old-sibling', 'fixture-a', -120000), stop('expires', 'fixture-expires', -INCIDENT_LOOKBACK_MS - 1),
      stop('boundary', 'fixture-boundary', -INCIDENT_LOOKBACK_MS), stop('survives', 'fixture-survives')]) {
      tx.db.satiksmebot_stop_sighting.insert(row);
    }
    const vehicle = sanitizeVehicleSighting(tx, { ...person, id: 'vehicle-source', mode: 'bus', routeLabel: '3',
      direction: 'out', destination: 'Fixture', publicVehicleId: 'vehicle:pub-12345678', createdAt: stamp(-60000) });
    tx.db.satiksmebot_vehicle_sighting.insert(vehicle);
    const vehicleId = [...reportProjectionIDs('vehicle', vehicle)][0];
    savePublicVehicleReportPosition(tx, vehicleId, { latitude: 56.95, longitude: 24.12, reportedAt: publicTimestamp(vehicle.createdAt) });
    const area = sanitizeAreaReport(tx, { ...person, id: 'area-source', latitude: 56.95, longitude: 24.12,
      radiusMeters: 100, description: 'Fixture area', createdAt: stamp(-60000) });
    tx.db.satiksmebot_area_report.insert(area);
    const vote = sanitizeIncidentVote(tx, { ...person, incidentId: 'stop:fixture-survives', value: 'CLEARED',
      createdAt: stamp(-INCIDENT_LOOKBACK_MS - 1), updatedAt: stamp(-INCIDENT_LOOKBACK_MS - 1) });
    tx.db.satiksmebot_incident_vote.insert(vote);
    for (const [id, offset] of [['expires', -INCIDENT_LOOKBACK_MS - 1], ['boundary', -INCIDENT_LOOKBACK_MS], ['tie-a', -1000], ['tie-b', -1000]] as const) {
      tx.db.satiksmebot_incident_comment.insert(sanitizeIncidentComment(tx, { ...person, id, incidentId: 'stop:fixture-survives', body: id, createdAt: stamp(offset) }));
      tx.db.satiksmebot_incident_vote_event.insert(sanitizeIncidentVoteEvent(tx, { ...person, id, incidentId: 'stop:fixture-survives', source: 'vote', value: 'CLEARED', createdAt: stamp(offset) }));
    }
    // Establish yesterday's public rows, then exercise expiry with the actual transaction clock.
    const earlier = new Proxy(tx, { get: (target, key) => key === 'timestamp'
      ? { toDate: () => new Date(now - 2), toISOString: () => stamp(-2) } : Reflect.get(target, key, target) });
    refreshPublicProjections(earlier);
    const snapshot = () => Object.fromEntries(publicTables.map(name => [name,
      [...tx.db[named(name)].iter()].sort((a, b) => a.id.localeCompare(b.id))]));
    const details = () => [...tx.db.satiksmebot_public_incident.iter()]
      .filter(row => (parseISO(row.lastReportAt)?.getTime() || 0) > now - INCIDENT_LOOKBACK_MS)
      .sort((a, b) => a.id.localeCompare(b.id)).map(row => publicIncidentDetailPayload(tx, row.id));
    const before = snapshot();
    const stableKeys = new Set(publicTables.flatMap(name => before[name]
      .filter(row => (row.incidentId || row.id) === 'stop:fixture-stable').map(row => `${name}:${row.id}`)));
    let stableWrites = 0;
    const check = (name: string, id: string) => { if (stableKeys.has(`${name}:${id}`)) stableWrites++; };
    const watchedDB = new Proxy({}, { get(_target, key) {
      const table = Reflect.get(tx.db, key, tx.db);
      const name = asString(key).slice(SATIKSMEBOT_DB_PREFIX.length);
      if (!publicTables.includes(name)) return table;
      return new Proxy({}, { get(_owner, method) {
        const owner = table;
        if (method === 'insert') return (row: any) => { check(name, row.id); return owner.insert(row); };
        if (method === 'id') return new Proxy({}, { get(_index, operation) {
          const index = owner.id;
          if (operation === 'delete') return (id: string) => { check(name, id); return index.delete(id); };
          const value = Reflect.get(index, operation, index);
          return typeof value === 'function' ? value.bind(index) : value;
        } });
        const value = Reflect.get(owner, method, owner);
        return typeof value === 'function' ? value.bind(owner) : value;
      } });
    } });
    const watched = new Proxy({}, { get: (_target, key) => key === 'db' ? watchedDB : Reflect.get(tx, key, tx) });
    if (scenario === 'stop') servicePutStopSighting(watched, { sightingJson: serialize(stop('moving', 'fixture-b')) });
    else if (scenario === 'vehicle') servicePutVehicleSighting(watched, { sightingJson: serialize({ ...vehicle, scopeKey: '', publicVehicleId: 'vehicle:pub-87654321' }) });
    else if (scenario === 'hidden') servicePutVehicleSighting(watched, { sightingJson: serialize({ ...vehicle, id: 'hidden-sibling', hidden: true }) });
    else if (scenario === 'area') servicePutAreaReport(watched, { reportJson: serialize({ ...area, scopeKey: '', longitude: 24.14 }) });
    else if (scenario === 'vote') serviceRecordIncidentVote(watched, { voteJson: serialize({ ...vote, value: 'ONGOING', updatedAt: stamp(0) }),
      eventJson: serialize({ ...person, id: 'new-vote', incidentId: vote.incidentId, source: 'vote', value: 'ONGOING', createdAt: stamp(0) }) });
    else if (scenario === 'event-move') serviceRecordIncidentVote(watched, { voteJson: serialize({ ...vote, value: 'ONGOING', updatedAt: stamp(0) }),
      eventJson: serialize({ ...person, id: ' tie-a ', incidentId: vehicleId, source: 'vote', value: 'ONGOING', createdAt: stamp(0) }) });
    else if (scenario === 'comment') servicePutIncidentComment(watched, { commentJson: serialize({ ...person, id: 'new-comment', incidentId: vote.incidentId, body: 'new', createdAt: stamp(0) }) });
    else if (scenario === 'cleanup') serviceCleanupExpiredState({ withTx: (fn: any) => fn(watched) }, { nowIso: stamp(0), cutoffIso: stamp(-INCIDENT_LOOKBACK_MS) });
    else throw new SenderError('unknown fixture scenario');
    const actual = snapshot();
    const actualDetails = details();
    refreshPublicProjections(tx);
    if (serialize(actual) !== serialize(snapshot()) || serialize(actualDetails) !== serialize(details())) {
      throw new SenderError(`scoped projection differs from full rebuild: ${scenario}`);
    }
    if (stableWrites !== 0) throw new SenderError(`unrelated public rows were rewritten: ${scenario}`);
    return serialize({ scenario, projectionTables: publicTables.length, sameTransaction: true, stableWrites });
  })
);

export const fixtureAtomicNotifications = spacetimedb.procedure(
  { name: named('fixture_atomic_notifications') }, { scenario: t.string() }, t.string(),
  (ctx, { scenario }) => ctx.withTx((tx) => {
    requireServiceRole(tx);
    const id = `atomic-${scenario}`;
    if (scenario === 'verify-abort') {
      if (tx.db.satiksmebot_stop_sighting.id.find('atomic-abort') || tx.db.satiksmebot_report_dump.id.find('report:stop:atomic-abort')) throw new SenderError('aborted report or notification survived');
      return serialize({ rolledBack: true });
    }
    const person = { stableId: 'telegram:909', userId: '909', nickname: 'fixture' };
    const report = { ...person, id, stopId: id, hidden: false, createdAt: nowISO(tx) };
    const vote = { ...person, incidentId: stopIncidentID(report.stopId), value: 'ONGOING', createdAt: report.createdAt, updatedAt: report.createdAt };
    const event = { ...vote, id, source: 'map_report' };
    const apply = () => recordServiceStopSightingWithVotePayload(tx, serialize(report), serialize(vote), serialize(event), 0);
    if (apply().deduped) throw new SenderError('initial fixture report was not accepted');
    if (scenario === 'abort') throw new SenderError('fixture transaction aborted after report and notification');
    const queued = tx.db.satiksmebot_report_dump.id.find(`report:stop:${id}`);
    if (!queued) throw new SenderError('accepted report notification missing');
    const payload = parseJSON(queued.payload, 'invalid notification');
    if (payload.notification !== 'satiksme-report' || payload.kind !== 'stop' || payload.stopId !== report.stopId || queued.createdAt !== report.createdAt) throw new SenderError('notification changed report facts');
    tx.db.satiksmebot_report_dump.id.delete(queued.id);
    apply();
    if (tx.db.satiksmebot_report_dump.id.find(queued.id)) throw new SenderError('delivered report replay queued twice');
    const area = { ...person, id: 'atomic-analyzer-area', latitude: 56.97, longitude: 24.14, radiusMeters: 100,
      description: 'synthetic analyzer area', hidden: false, createdAt: report.createdAt };
    const areaId = areaIncidentID(areaScopeKey(area));
    recordServiceAreaReportWithVotePayload(tx, serialize(area), serialize({ ...vote, incidentId: areaId }),
      serialize({ ...event, id: area.id, incidentId: areaId, source: 'telegram_chat' }), 0);
    if (tx.db.satiksmebot_report_dump.id.find(`report:area:${area.id}`)) throw new SenderError('analyzer area unexpectedly queued');
    return serialize({ atomic: true, replayQuiet: true });
  })
);

export const fixtureAnalyzerRetention = spacetimedb.procedure(
  { name: named('fixture_analyzer_retention') }, t.string(),
  (ctx) => ctx.withTx((tx) => {
    requireServiceRole(tx);
    const now = nowDate(tx).getTime();
    const cutoff = new Date(now - INCIDENT_LOOKBACK_MS).toISOString();
    const old = new Date(now - INCIDENT_LOOKBACK_MS - 1).toISOString();
    const pendingId = 'retention-pending';
    const message = sanitizeChatAnalyzerMessage(tx, { id: pendingId, chatId: 'fixture', messageId: '1', senderId: '909',
      text: 'synthetic', messageDate: old, receivedAt: old, status: 'pending', appliedActionId: 'fixture-claim' });
    tx.db.satiksmebot_chat_analyzer_message.insert(message);
    for (const [id, status, at] of [['retention-completed', 'completed', old], ['retention-failed', 'failed', old],
      ['retention-running', 'running', old], ['retention-boundary', 'completed', cutoff], ['retention-claimed', 'failed', old]]) {
      tx.db.satiksmebot_chat_analyzer_batch.insert(sanitizeChatAnalyzerBatch({ id, status, startedAt: at, finishedAt: status === 'running' ? '' : at }));
      tx.db.satiksmebot_chat_analyzer_batch_message.insert({ id: `${id}:link`, batchId: id,
        chatMessageId: id === 'retention-claimed' ? pendingId : 'gone', messageId: '1', status, processedAt: at });
    }
    tx.db.satiksmebot_chat_analyzer_batch_message.insert({ id: 'retention-orphan', batchId: 'gone', chatMessageId: 'gone', messageId: '1', status: 'completed', processedAt: old });
    tx.db.satiksmebot_report_dump.insert(sanitizeReportDumpItem(tx, { id: 'retention-pending-delivery', payload: 'synthetic history', createdAt: old, nextAttemptAt: nowISO(tx) }));
    serviceCleanupExpiredState({ withTx: (fn: any) => fn(tx) }, { nowIso: nowISO(tx), cutoffIso: cutoff });
    for (const id of ['retention-completed', 'retention-failed']) {
      if (tx.db.satiksmebot_chat_analyzer_batch.id.find(id) || tx.db.satiksmebot_chat_analyzer_batch_message.id.find(`${id}:link`)) throw new SenderError('terminal history retained');
    }
    for (const id of ['retention-running', 'retention-boundary', 'retention-claimed']) {
      if (!tx.db.satiksmebot_chat_analyzer_batch.id.find(id) || !tx.db.satiksmebot_chat_analyzer_batch_message.id.find(`${id}:link`)) throw new SenderError('required history removed');
    }
    if (tx.db.satiksmebot_chat_analyzer_batch_message.id.find('retention-orphan') || !tx.db.satiksmebot_chat_analyzer_message.id.find(pendingId)
      || !tx.db.satiksmebot_report_dump.id.find('retention-pending-delivery')) throw new SenderError('retention crossed pending ownership');
    return serialize({ terminalExpired: true, pendingPreserved: true, orphanExpired: true });
  })
);

export const fixtureNotifications = spacetimedb.procedure(
  { name: named('fixture_notifications') }, t.string(),
  (ctx) => ctx.withTx((tx) => {
    requireServiceRole(tx);
    return serialize(rowsFrom(tx.db.satiksmebot_report_dump.iter()).map(reportDumpItemPayload));
  })
);
