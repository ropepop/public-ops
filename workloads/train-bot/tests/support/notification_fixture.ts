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
