import assert from 'node:assert/strict';
import { defaultAssignmentDeadline, parseVietnamDateTimeLocal } from '../src/lib/assignment-deadline';

for (const timezone of ['UTC', 'Asia/Ho_Chi_Minh', 'America/Los_Angeles']) {
  process.env.TZ = timezone;
  const deadline = parseVietnamDateTimeLocal('2026-12-13T17:00');
  assert.equal(new Date(deadline).toISOString(), '2026-12-13T10:00:00.000Z', timezone);
  assert.equal(new Intl.DateTimeFormat('en-GB', {
    timeZone: 'Asia/Ho_Chi_Minh', hour: '2-digit', minute: '2-digit', hour12: false,
  }).format(deadline), '17:00', timezone);
  assert.equal(defaultAssignmentDeadline(new Date('2026-12-31T18:00:00Z')), '2027-01-08T23:59', timezone);
  assert.equal(new Date(parseVietnamDateTimeLocal(defaultAssignmentDeadline(new Date('2026-12-31T18:00:00Z')))).toISOString(), '2027-01-08T16:59:00.000Z', timezone);
  assert.ok(Number.isNaN(parseVietnamDateTimeLocal('')), timezone);
}
