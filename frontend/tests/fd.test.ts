/**
 * Kiểm tra thư viện phụ thuộc hàm (src/lib/fd.ts) bằng các ví dụ có đáp án biết trước.
 */

import {
  FdSystem,
  checkAnswer,
  generateExercise,
  parseAttrList,
  parseFds,
  parseKeyList,
  type FdExerciseKind,
} from '../src/lib/fd';

let failed = 0;
function assert(condition: boolean, message: string) {
  if (!condition) {
    console.error(`❌ FD FAILED: ${message}`);
    failed++;
    return;
  }
  console.log(`✅ FD PASSED: ${message}`);
}

const sys = (attrs: string, fds: string) => {
  const a = parseAttrList(attrs);
  return new FdSystem(a, parseFds(fds, a));
};
const fmtKeys = (s: FdSystem, keys: string[][]) => keys.map((k) => s.format(k)).sort().join(' ');

console.log('\n--- Phụ thuộc hàm: đọc dữ liệu ---');
{
  assert(parseAttrList('Q(A, B, C, D)').join('') === 'ABCD', 'Q(A, B, C, D)');
  assert(parseAttrList('Q(ABCD)').join('') === 'ABCD', 'Q(ABCD) viết liền');
  assert(parseAttrList('KETQUA(MAHV, MAMH, DIEM)').join(',') === 'MAHV,MAMH,DIEM', 'Thuộc tính nhiều ký tự');
  const attrs = parseAttrList('ABCDE');
  const f1 = parseFds('F = {AB → C; C -> DE; f3: E=>A}', attrs);
  assert(f1.length === 3 && f1[1].rhs.join('') === 'DE' && f1[2].lhs.join('') === 'E', 'F = {..}, ->, =>, nhãn f3:');
  const f2 = parseFds('A → B, C, D → E', attrs);
  assert(f2.length === 2 && f2[0].rhs.join('') === 'BC' && f2[1].lhs.join('') === 'D', 'Dấu phẩy cuối trước → là chỗ ngăn');
  const multi = parseAttrList('MAHV, MAMH, LANTHI, DIEM, HO');
  const f3 = parseFds('MAHV, MAMH, LANTHI → DIEM\nMAHV → HO', multi);
  assert(f3[0].lhs.length === 3 && f3[1].rhs[0] === 'HO', 'Phụ thuộc với thuộc tính nhiều ký tự, ngăn bằng xuống dòng');
  let threw = false;
  try {
    parseFds('AB → X', attrs);
  } catch {
    threw = true;
  }
  assert(threw, 'Thuộc tính lạ bị báo lỗi');
  assert(parseKeyList('AB, CD', attrs).length === 2 && parseKeyList('{A,B}; {C, D}', attrs)[1].join('') === 'CD', 'Đọc danh sách khóa');
}

console.log('\n--- Phụ thuộc hàm: bao đóng ---');
{
  const s = sys('ABCDEF', 'AB → C; BC → AD; D → E; CF → B');
  const c = s.closure(['A', 'B']);
  assert(s.format(c.result) === 'ABCDE', '{A,B}⁺ = ABCDE (ví dụ Ullman)');
  assert(c.steps.length === 3 && c.steps[0].added.join('') === 'C', 'Các bước bao đóng: thêm C, rồi D, rồi E');
  assert(s.implies({ lhs: ['A', 'B'], rhs: ['D'] }) && !s.implies({ lhs: ['A', 'B'], rhs: ['F'] }), 'F ⊨ AB → D nhưng không ⊨ AB → F');
}

console.log('\n--- Phụ thuộc hàm: khóa ---');
{
  const s1 = sys('ABCDEG', 'A → C; A → EG; B → D; G → E');
  const k1 = s1.keys();
  assert(fmtKeys(s1, k1.keys) === 'AB', 'Một khóa AB');
  assert(s1.format(k1.source) === 'AB' && s1.format(k1.middle) === 'G', 'Tập nguồn AB, tập trung gian G');

  const s2 = sys('ABCD', 'AB → C; C → D; D → A');
  const k2 = s2.keys();
  assert(fmtKeys(s2, k2.keys) === 'AB BC BD', 'Ba khóa AB, BC, BD');
  assert(k2.trials.some((t) => t.verdict === 'contains-key'), 'Bỏ qua tập chứa khóa đã tìm');

  const s3 = sys('ABCDE', 'A → B');
  assert(fmtKeys(s3, s3.keys().keys) === 'ACDE', 'Thuộc tính không xuất hiện trong F thuộc mọi khóa');
  assert(s2.isKey(['B', 'D']) && !s2.isKey(['A', 'B', 'D']) && s2.isSuperkey(['A', 'B', 'D']), 'isKey / isSuperkey');
}

console.log('\n--- Phụ thuộc hàm: dạng chuẩn ---');
{
  const nf1 = sys('ABCDEG', 'A → C; A → EG; B → D; G → E').normalForm();
  assert(nf1.form === '1NF' && nf1.violation!.fd.lhs.join('') === 'A', '1NF: C phụ thuộc một phần khóa AB');
  const nf2 = sys('ABC', 'A → B; B → C').normalForm();
  assert(nf2.form === '2NF' && nf2.violation!.fd.lhs.join('') === 'B', '2NF: A → B → C bắc cầu');
  const nf3 = sys('ABCD', 'AB → C; C → D; D → A').normalForm();
  assert(nf3.form === '3NF' && nf3.prime.join('') === 'ABCD', '3NF: mọi thuộc tính đều là thuộc tính khóa, nhưng C không phải siêu khóa');
  const bc = sys('ABC', 'A → BC').normalForm();
  assert(bc.form === 'BCNF' && !bc.violation, 'BCNF');
  const ex = sys('MAHV, MAMH, LANTHI, DIEM, HOTEN', 'MAHV, MAMH, LANTHI → DIEM; MAHV → HOTEN').normalForm();
  assert(ex.form === '1NF' && ex.violation!.reason.includes('HOTEN'), 'Ví dụ KETQUATHI: HOTEN phụ thuộc một phần khóa');
}

console.log('\n--- Phụ thuộc hàm: phủ tối thiểu ---');
{
  const s = sys('ABC', 'A → BC; B → C; A → B; AB → C');
  const cover = s.minimalCover();
  assert(cover.fds.map((f) => s.formatFd(f)).sort().join('; ') === 'A → B; B → C', 'Phủ tối thiểu {A → B; B → C}');
  assert(cover.steps.length >= 3, 'Có các bước giải');
  assert(s.checkMinimalCover(parseFds('A → B; B → C', ['A', 'B', 'C'])).ok, 'Chấm: phủ đúng');
  const notEq = s.checkMinimalCover(parseFds('A → B', ['A', 'B', 'C']));
  assert(!notEq.ok && notEq.reason!.includes('tương đương'), 'Chấm: thiếu phụ thuộc → không tương đương');
  const redundant = s.checkMinimalCover(parseFds('A → B; B → C; A → C', ['A', 'B', 'C']));
  assert(!redundant.ok && redundant.reason!.includes('thừa'), 'Chấm: còn phụ thuộc thừa');
  const s2 = sys('ABCD', 'AB → C; A → B; C → D');
  const c2 = s2.minimalCover();
  assert(c2.fds.some((f) => s2.formatFd(f) === 'A → C'), 'Bỏ B thừa ở vế trái AB → C (vì A → B)');
  assert(s2.equivalent(c2.fds), 'Phủ tối thiểu tương đương F');
}

console.log('\n--- Phụ thuộc hàm: sinh đề và chấm ---');
{
  const kinds: FdExerciseKind[] = ['closure', 'keys', 'normal-form', 'minimal-cover'];
  const a = generateExercise(42, 'keys');
  const b = generateExercise(42, 'keys');
  assert(JSON.stringify(a) === JSON.stringify(b), 'Cùng hạt giống ra cùng đề');
  const forms = new Set<string>();
  let bad = 0;
  for (const kind of kinds) {
    for (let seed = 1; seed <= 200; seed++) {
      const ex = generateExercise(seed, kind);
      const s = new FdSystem(ex.attrs, ex.fds);
      let answer = '';
      if (kind === 'closure') answer = s.format(s.closure(ex.target!).result);
      if (kind === 'keys') answer = s.keys().keys.map((k) => s.format(k)).join(', ');
      if (kind === 'normal-form') {
        answer = s.normalForm().form;
        forms.add(answer);
      }
      if (kind === 'minimal-cover') answer = s.minimalCover().fds.map((f) => s.formatFd(f)).join('; ');
      if (!checkAnswer(ex, answer).correct) bad++;
    }
  }
  assert(bad === 0, `800 đề sinh ngẫu nhiên: đáp án của thư viện đều được chấm đúng (${bad} lỗi)`);
  assert(forms.size === 4, 'Đề dạng chuẩn ra đủ 1NF, 2NF, 3NF, BCNF');

  const ex = generateExercise(7, 'keys');
  const s = new FdSystem(ex.attrs, ex.fds);
  const key = s.keys().keys[0];
  const superkey = [...key, ...ex.attrs.filter((x) => !key.includes(x)).slice(0, 1)];
  const v = checkAnswer(ex, s.format(superkey));
  assert(!v.correct && v.feedback.includes('chưa tối thiểu'), 'Chấm khóa: nhận ra siêu khóa chưa tối thiểu');
  const nf = generateExercise(3, 'normal-form');
  const right = new FdSystem(nf.attrs, nf.fds).normalForm().form;
  assert(checkAnswer(nf, `dạng chuẩn ${right[0] === 'B' ? 'BC' : right[0]}`).correct, 'Chấm dạng chuẩn nhận "dạng chuẩn 3" / "BC"');
}

if (failed) {
  console.error(`\n❌ ${failed} kiểm tra phụ thuộc hàm thất bại`);
  process.exit(1);
}
console.log('\n✅ Phụ thuộc hàm: tất cả kiểm tra đều đạt');
