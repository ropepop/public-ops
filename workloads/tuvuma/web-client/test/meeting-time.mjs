import assert from 'node:assert/strict';
import { build } from 'esbuild';

// Date controls use the visitor's labelled local time zone, including DST.
process.env.TZ = 'Europe/Riga';
const result = await build({ entryPoints: [new URL('../src/meeting-time.ts', import.meta.url).pathname], bundle: true, format: 'esm', write: false });
const { localFields, nextMeeting, meetingDay, meetingTimestamp } = await import(`data:text/javascript;base64,${Buffer.from(result.outputFiles[0].text).toString('base64')}`);
const now = Date.parse('2026-09-26T01:59:00Z');
assert.deepEqual(nextMeeting(now), { day: '2026-09-26', time: '06:00' });
assert.equal(meetingTimestamp('2026-09-27', '18:30', now), Date.parse('2026-09-27T15:30:00Z'));
assert.deepEqual(nextMeeting(Date.parse('2026-12-31T21:59:00Z')), { day: '2027-01-01', time: '01:00' });
assert.deepEqual(localFields(new Date('2026-01-01T22:30:00Z')), { day: '2026-01-02', time: '00:30' });
assert.deepEqual(meetingDay(0, '01:00', Date.parse('2026-09-26T20:45:00Z')), { day: '2026-09-26', time: '23:59' });
assert.deepEqual(meetingDay(1, '18:30', now), { day: '2026-09-27', time: '18:30' });
for (const [day, time] of [['', ''], ['2026-09-26', '04:00'], ['2027-01-01', '12:00'], ['2026-02-30', '12:00']]) {
  assert.throws(() => meetingTimestamp(day, time, now), /invalid_event_time/);
}
// Riga skips 03:00–03:59 at the spring transition; do not silently move the event.
assert.throws(() => meetingTimestamp('2026-03-29', '03:30', Date.parse('2026-03-28T12:00:00Z')), /invalid_event_time/);
assert.equal(meetingTimestamp('2026-03-29', '04:30', Date.parse('2026-03-28T12:00:00Z')), Date.parse('2026-03-29T01:30:00Z'));
console.log('PASS: meeting dates preserve local time, roll over correctly and reject invalid/past/DST-gap times');
