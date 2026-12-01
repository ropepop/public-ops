import type { TicketremotePhoneControlState } from './types';

type Observation = TicketremotePhoneControlState | null | undefined;
export const PHONE_CONTROL_TTL_MS = 3000;

export function phoneControlRecoveryPending(row: Observation) {
  return row?.reason === 'ticket_action_recovery_pending' || row?.reason === 'ticket_action_navigation_dispatch_uncertain';
}

export function phoneControlReady(row: Observation, now = Date.now(), expectedContext = row?.contextRevision) {
  if (!row || row.ready !== true || row.busy !== false || row.reason !== '' ||
      !['activated_detail', 'unactivated_detail'].includes(row.view) ||
      !row.sessionId?.startsWith('pc-') || !row.contextRevision?.startsWith(row.sessionId + ':') ||
      row.contextRevision !== expectedContext) return false;
  const observed = Date.parse(row.observedAt), expires = Date.parse(row.expiresAt);
  return observed > 0 && observed <= now && now < expires && expires - observed <= PHONE_CONTROL_TTL_MS;
}

export function validRegistrationBounds(row: TicketremotePhoneControlState) {
  const { leftBasisPoints: left, topBasisPoints: top, rightBasisPoints: right, bottomBasisPoints: bottom } = row;
  return [left, top, right, bottom].every(v => Number.isInteger(v) && v >= 0 && v <= 10000) &&
    left < right && top < bottom;
}

export function phoneControlRegistrationReady(row: Observation, now = Date.now(), expectedContext = row?.contextRevision) {
  return row?.view === 'unactivated_detail' && phoneControlReady(row, now, expectedContext) && validRegistrationBounds(row);
}
