export function localFields(value: Date) {
  const pad = (n: number) => String(n).padStart(2, '0');
  return { day: `${value.getFullYear()}-${pad(value.getMonth() + 1)}-${pad(value.getDate())}`, time: `${pad(value.getHours())}:${pad(value.getMinutes())}` };
}

export function nextMeeting(now: number) {
  return localFields(new Date(Math.ceil((now + 60 * 60_000) / (15 * 60_000)) * 15 * 60_000));
}

export function meetingDay(offset: number, time: string, now: number) {
  const value = new Date(now); value.setDate(value.getDate() + offset);
  const day = localFields(value).day, next = nextMeeting(now);
  if (!time || new Date(`${day}T${time}`).getTime() <= now) time = offset || next.day === day ? next.time : '23:59';
  return { day, time };
}

export function meetingTimestamp(day: string, time: string, now: number) {
  const value = new Date(`${day}T${time}`), timestamp = value.getTime();
  const fields = localFields(value);
  if (!Number.isFinite(timestamp) || fields.day !== day || fields.time !== time || timestamp <= now || timestamp > now + 90 * 86400_000) throw new Error('invalid_event_time');
  return timestamp;
}
