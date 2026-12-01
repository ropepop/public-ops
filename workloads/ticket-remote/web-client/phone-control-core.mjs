import { phoneControlRegistrationReady } from '../spacetimedb/src/phone_readiness.ts';
export { phoneControlReady, phoneControlRecoveryPending } from '../spacetimedb/src/phone_readiness.ts';

// Control authority comes only from the current subscribed phone observation.
export function phoneControlNow(clock, monotonic, wall) {
  if (!clock) return NaN;
  const elapsed = monotonic - clock.receivedMonotonic;
  if (!Number.isFinite(elapsed) || elapsed < 0 || elapsed >= 30000 ||
    Math.abs(wall - clock.receivedWall - elapsed) > 250) return NaN;
  return clock.serverUpperAtReceipt + elapsed;
}

export function phoneRegistrationRegion(row, now = Date.now()) {
  return phoneControlRegistrationReady(row, now) ? { ...row, proofActionId: row.contextRevision } : null;
}

export function phoneRegistrationSnapshot(row, layoutRevision, now = Date.now()) {
  const region = phoneRegistrationRegion(row, now);
  return region ? { ...region, layoutRevision } : null;
}

export function phoneRegistrationMatches(snapshot, row, layoutRevision, now = Date.now()) {
  const current = phoneRegistrationSnapshot(row, layoutRevision, now);
  return Boolean(snapshot && current && [
    'sessionId', 'sessionGeneration', 'contextRevision', 'pictureContext', 'view', 'layoutRevision',
    'leftBasisPoints', 'topBasisPoints', 'rightBasisPoints', 'bottomBasisPoints',
  ].every((key) => snapshot[key] === current[key]));
}
