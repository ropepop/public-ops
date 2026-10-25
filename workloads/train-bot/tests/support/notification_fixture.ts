// Appended only to disposable database modules by notification_journey.py.
export const fixtureNotificationRows = spacetimedb.procedure(
  { name: named('fixture_notification_rows') }, t.string(),
  (ctx) => ctx.withTx((tx) => {
    requireServiceRole(tx);
    return serialize({ events: tx.db.trainbot_notification_event ? rowsFrom(tx.db.trainbot_notification_event.iter()) : [],
      deliveries: tx.db.trainbot_notification_delivery ? rowsFrom(tx.db.trainbot_notification_delivery.iter()) : [],
      riders: rowsFrom(tx.db.trainbot_rider.iter()) });
  })
);

export const fixtureNotificationReport = spacetimedb.procedure(
  { name: named('fixture_notification_report') },
  { id: t.string(), kind: t.string(), ageMillis: t.u32(), abort: t.bool() }, t.string(),
  (ctx, { id, kind, ageMillis, abort }) => ctx.withTx((tx) => {
    requireServiceRole(tx);
    const now = nowDate(tx).getTime() - ageMillis;
    const at = new Date(now).toISOString();
    const clock = new Proxy(tx, { get: (target, key) => key === 'timestamp'
      ? { toDate: () => new Date(now), toISOString: () => at } : (() => { const value = Reflect.get(target, key, target); return typeof value === 'function' ? value.bind(target) : value; })() });
    const actor = `telegram:${100000 + id.split('').reduce((n, c) => n + c.charCodeAt(0), 0)}`;
    if (kind === 'report') serviceSubmitReport(clock, { id, trainId: 'train-0', stableId: actor, nickname: 'fixture', signal: 'INSPECTION_STARTED' });
    else serviceSubmitStationSighting(clock, { id, stationId: 'riga', stationName: 'Rīga', destinationStationId: 'ogre', destinationStationName: 'Ogre', matchedTrainId: kind === 'nearby' ? '' : 'train-0', stableId: actor, nickname: 'fixture' });
    const queued = tx.db.trainbot_notification_event?.id.find(id);
    if (!queued) throw new SenderError('accepted report has no durable notification');
    if (abort) throw new SenderError('fixture abort after report and notification');
    return serialize({ id, createdAt: at, expiresAt: queued.expiresAt });
  })
);

export const fixtureNotificationDeadlines = spacetimedb.procedure(
  { name: named('fixture_notification_deadlines') }, t.string(),
  (ctx) => ctx.withTx((tx) => {
    requireServiceRole(tx);
    const base = nowDate(tx).getTime();
    const clock = (millis: number) => new Proxy(tx, { get: (target, key) => key === 'timestamp'
      ? { toDate: () => new Date(millis), toISOString: () => new Date(millis).toISOString() } : (() => { const value = Reflect.get(target, key, target); return typeof value === 'function' ? value.bind(target) : value; })() });
    const at = (millis: number) => ({ withTx: (fn: any) => fn(clock(millis)) });
    const ride = tx.db.trainbot_rider.stableId.find('telegram:83').currentRide;
    let checks = 0;
    for (const [kind, window] of [['report', 15 * 60000], ['station_sighting', 30 * 60000]] as const) {
      for (const phase of ['claim', 'check', 'retry', 'history']) {
        const id = `deadline-${kind}-${phase}`;
        const actor = `telegram:${700000 + checks}`;
        if (kind === 'report') serviceSubmitReport(tx, { id, trainId: 'train-0', stableId: actor, nickname: 'fixture', signal: 'INSPECTION_STARTED' });
        else serviceSubmitStationSighting(tx, { id, stationId: 'riga', stationName: 'Rīga', destinationStationId: '', destinationStationName: '', matchedTrainId: 'train-0', stableId: actor, nickname: 'fixture' });
        const event = tx.db.trainbot_notification_event.id.find(id);
        if (parseISO(event.expiresAt)!.getTime() !== base + window) throw new SenderError('deadline is not anchored to original report');
        const planned = [{ recipientId: phase === 'history' ? '-500' : '83',
          watchKind: phase === 'history' ? 'history' : 'ride', watchId: 'train-0', watchStartedAt: ride.checkedInAt,
          watchUntil: ride.autoCheckoutAt, muteTrainId: 'train-0', payload: {} }];
        const retention = kind === 'station_sighting' && phase === 'history';
        if (retention) planned.push({ ...planned[0], recipientId: '-501' });
        serviceExpandNotificationEvent(tx, { eventId: id, deliveriesJson: serialize(planned) });
        let delivery = rowsFrom(tx.db.trainbot_notification_delivery.eventId.filter(id))[0];
        const claimed = parseJSON(serviceClaimNotification(at(base + window - (phase === 'claim' ? 0 : 500))), 'invalid claim').delivery;
        if (phase === 'claim') {
          if (claimed || tx.db.trainbot_notification_delivery.id.find(delivery.id).status !== 'expired') throw new SenderError('claim admitted stale warning');
        } else {
          if (!claimed || claimed.id !== delivery.id) throw new SenderError('fresh delivery was not claimed');
          if (phase === 'check') {
            const result = parseJSON(serviceCheckNotification(at(base + window), { id: delivery.id, leaseToken: claimed.leaseToken }), 'invalid check');
            if (result.allowed) throw new SenderError('pre-send check admitted stale warning');
          } else {
            if (phase === 'history') tx.db.trainbot_notification_delivery.id.update({ ...claimed, attempts: 1000 });
            serviceFinishNotification(clock(base + (phase === 'history' ? 7 * 86400000 : window - 500)), {
              id: delivery.id, leaseToken: claimed.leaseToken, outcome: 'retry', retryAfterSeconds: 0, messageId: '',
            });
            delivery = tx.db.trainbot_notification_delivery.id.find(delivery.id);
            if (delivery.status !== (phase === 'history' ? 'pending' : 'expired')) throw new SenderError('retry crossed passenger/history lifetime boundary');
            if (retention) {
              const completed = parseJSON(serviceClaimNotification(at(base + window)), 'invalid second claim').delivery;
              if (!completed || completed.recipientId !== '-501') throw new SenderError('terminal receipt fixture was not claimed');
              serviceFinishNotification(clock(base + window), { id: completed.id, leaseToken: completed.leaseToken, outcome: 'sent', retryAfterSeconds: 0, messageId: 'fixture-ack' });
              cleanupExpiredState(clock(base + 7 * 86400000), { nowIso: new Date(base + 7 * 86400000).toISOString(),
                retentionCutoffIso: new Date(base + 6 * 86400000).toISOString(), oldestKeptServiceDate: formatServiceDateFor(new Date(base)) });
              if (tx.db.trainbot_notification_delivery.id.find(completed.id)) throw new SenderError('terminal receipt retained behind pending history');
              if (!tx.db.trainbot_notification_delivery.id.find(delivery.id) || !tx.db.trainbot_notification_event.id.find(id)) throw new SenderError('pending history removed by retention');
              serviceFinishNotification(clock(base + 7 * 86400000), { id: completed.id, leaseToken: completed.leaseToken, outcome: 'sent', retryAfterSeconds: 0, messageId: 'fixture-ack' });
              let rejected = false;
              try { serviceFinishNotification(tx, { id: delivery.id, leaseToken: 'wrong', outcome: 'sent', retryAfterSeconds: 0, messageId: 'fixture-ack' }); } catch (_) { rejected = true; }
              if (!rejected) throw new SenderError('existing delivery accepted the wrong lease');
            }
          }
        }
        for (const row of rowsFrom(tx.db.trainbot_notification_delivery.eventId.filter(id))) tx.db.trainbot_notification_delivery.id.delete(row.id);
        tx.db.trainbot_notification_event.id.delete(id);
        checks++;
      }
    }
    return serialize({ checks });
  })
);
