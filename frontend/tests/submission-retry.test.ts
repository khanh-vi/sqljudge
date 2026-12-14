import assert from 'node:assert/strict';
import { submissionRetry } from '../src/app/(portal)/submissions/[id]/retry';

const contest = { id: 17, slug: 'it004-demo', start_time: '2026-01-01T00:00:00Z', end_time: '2026-01-01T02:00:00Z' };
const active = Date.parse('2026-01-01T01:00:00Z');
assert.deepEqual(submissionRetry('qlgv-05', 17, contest, active), {
  href: '/problems/qlgv-05?contest=it004-demo', label: 'Làm lại đề này',
});
assert.deepEqual(submissionRetry('qlgv-05', undefined, null, active), {
  href: '/problems/qlgv-05', label: 'Làm lại đề này',
});
assert.deepEqual(submissionRetry('qlgv-05', 17, contest, Date.parse(contest.end_time)), {
  href: '/problems/qlgv-05', label: 'Làm lại để luyện tập (không tính điểm thi)',
});
assert.equal(submissionRetry('qlgv-05', 17, null, active).href, null);
assert.equal(submissionRetry('qlgv-05', 18, contest, active).href, null);
assert.equal(submissionRetry('qlgv-05', 17, { ...contest, end_time: 'invalid' }, active).href, null);
assert.equal(submissionRetry('qlgv-05', 17, { ...contest, slug: '' }, active).href, null);
