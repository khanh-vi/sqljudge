import assert from 'node:assert/strict';
import { canGoBackTo, navSection, withOrigin } from '../src/lib/nav';

const at = (url: string, organizer = true) => {
  const u = new URL(url, 'http://x');
  return navSection(u.pathname, u.searchParams, organizer);
};

assert.equal(at('/problems'), '/problems');
assert.equal(at('/problems/qlbh-01'), '/problems');
assert.equal(at('/problems/qlbh-01?from=bank'), '/ngan-hang-de');
assert.equal(at('/problems/qlbh-01?from=bank', false), '/problems');
assert.equal(at('/problems/qlbh-01?contest=demo'), '/contests');
assert.equal(at('/problems/qlbh-01?class=IT004'), '/classes');
assert.equal(at('/problems/editor?slug=a'), '/ngan-hang-de');
assert.equal(at('/submissions?user=a&class=IT004'), '/classes');
assert.equal(at('/submissions/5'), null);
assert.equal(at('/contests/demo/standings'), '/contests');
assert.equal(at('/'), null);

assert.equal(withOrigin('/problems/a', { class: 'IT004.DEMO', from: null }), '/problems/a?class=IT004.DEMO');
assert.equal(withOrigin('/problems/a', { class: undefined }), '/problems/a');
assert.equal(withOrigin('/submissions?user=a', { class: 'X' }), '/submissions?user=a&class=X');

assert.equal(canGoBackTo('/contests', '/contests/demo'), true);
assert.equal(canGoBackTo(null, '/contests/demo'), false);
assert.equal(canGoBackTo('/contests/create', '/contests/demo'), false);
assert.equal(canGoBackTo('/login', '/classes/A'), false);
assert.equal(canGoBackTo('/problems/a', '/problems/b', /^\/problems\//), false);
