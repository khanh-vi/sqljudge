import assert from 'node:assert/strict';
import { fdDone, fdItem, parseFdWork, readDraft, withFdAnswer, writeDraft, type FdWork } from '../src/lib/practice-draft';

const store = new Map<string, string>();
(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};

// Hai tài khoản chung máy không thấy bài của nhau.
writeDraft('ra-draft:a', 'an', 'bài của An');
assert.equal(readDraft('ra-draft:a', 'binh'), null);
assert.equal(readDraft('ra-draft:a', null), null);
assert.equal(readDraft('ra-draft:a', 'an'), 'bài của An');

// Bài làm lúc chưa đăng nhập chuyển cho người đăng nhập, và chỉ một người.
writeDraft('ra-draft:b', null, 'nháp');
assert.equal(readDraft('ra-draft:b', 'an'), 'nháp');
assert.equal(readDraft('ra-draft:b', 'binh'), null);
assert.equal(readDraft('ra-draft:b', null), null);
// Đã có bản nháp riêng thì không bị ghi đè.
writeDraft('ra-draft:a', null, 'khác');
assert.equal(readDraft('ra-draft:a', 'an'), 'bài của An');

// Dữ liệu hỏng không làm sập trang.
for (const raw of [null, '', '{', 'null', '[]', '{"items":1}']) assert.deepEqual(parseFdWork(raw), { items: {} });

let w: FdWork = { items: {} };
w = withFdAnswer(w, 'keys', 15, 'AB', 1);
assert.deepEqual(fdDone(w, 'keys', null), [], 'mới gõ, chưa kiểm tra thì chưa tính là đã làm');
w = withFdAnswer(w, 'keys', 15, 'AB', 2, false);
w = withFdAnswer(w, 'keys', 20, 'CD', 3, true);
w = withFdAnswer(w, 'closure', 15, 'ABC', 4, true);
assert.deepEqual(fdDone(w, 'keys', null), [{ seed: 20, state: 'ok' }, { seed: 15, state: 'bad' }]);
assert.deepEqual(fdDone(w, 'keys', []), [{ seed: 20, state: 'unsaved' }, { seed: 15, state: 'bad' }]);
assert.deepEqual(fdDone(w, 'keys', [7, 20]), [{ seed: 20, state: 'ok' }, { seed: 15, state: 'bad' }, { seed: 7, state: 'ok' }]);

// Gõ tiếp không đổi thứ tự; đã đúng rồi thử sai vẫn là đã đúng.
w = withFdAnswer(w, 'keys', 15, 'AB, AF', 9);
assert.equal(fdDone(w, 'keys', null)[0].seed, 20);
assert.equal(fdItem(w, 'keys', 15)?.checked, 'AB');
w = withFdAnswer(w, 'keys', 20, 'X', 10, false);
assert.equal(fdDone(w, 'keys', null)[0].state, 'ok');

for (let i = 0; i < 250; i++) w = withFdAnswer(w, 'keys', 1000 + i, 'A', 100 + i, true);
assert.equal(Object.keys(w.items).length, 200);
assert.ok(fdItem(w, 'keys', 1249));

console.log('practice-draft: ok');
