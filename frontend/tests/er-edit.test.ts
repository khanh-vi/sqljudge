import { parseEr, validateEr, type ErModel } from '../src/lib/er';
import { connect, nameOf, rename } from '../src/lib/er-edit';

let failed = 0;
function check(name: string, cond: boolean, detail?: unknown) {
  if (cond) console.log(`✅ ER-EDIT PASSED: ${name}`);
  else {
    failed++;
    console.log(`❌ ER-EDIT FAILED: ${name}`, detail ?? '');
  }
}

const base: ErModel = parseEr(`ENTITY KHOA: MAKHOA*, TENKHOA
ENTITY GIAOVIEN: MAGV*, HOTEN
ENTITY MONHOC: MAMH*
REL THUOC: GIAOVIEN(1,1), KHOA(1,n)`);
const [khoa, gv, mh] = base.entities;
const thuoc = base.rels[0];

// --- nối thực thể với thực thể
const a = connect(base, { kind: 'entity', id: gv.id }, { kind: 'entity', id: mh.id });
check('thực thể → thực thể tạo mối kết hợp mới', !!a && a.model.rels.length === 2);
const newRel = a?.model.rels[1];
check(
  'mối kết hợp mới nối đúng hai thực thể, bản số (0,n)',
  !!newRel && newRel.ends.map((e) => e.entity).join() === `${gv.id},${mh.id}` && newRel.ends.every((e) => e.card.min === 0 && e.card.max === 'n'),
  newRel,
);
check('mối kết hợp mới được chọn và mở ô đặt tên', a?.sel.id === newRel?.id && a?.created?.id === newRel?.id);
check('id và tên không trùng cái đã có', newRel?.id !== thuoc.id && newRel?.name === 'MKH2', newRel);
check('đặt giữa hai thực thể', !!newRel && newRel.x === Math.round((gv.x + mh.x) / 2) && newRel.y === Math.round((gv.y + mh.y) / 2));
check('không đổi sơ đồ gốc', base.rels.length === 1);
check('sơ đồ sau khi nối vẫn hợp lệ', !!a && validateEr(a.model).filter((i) => i.level === 'error').length === 0, a && validateEr(a.model));

// --- đệ quy
const self = connect(base, { kind: 'entity', id: gv.id }, { kind: 'entity', id: gv.id });
check('thả vào chính nó: mối kết hợp đệ quy', !!self && self.model.rels[1].ends.every((e) => e.entity === gv.id) && self.model.rels[1].x === gv.x + 150);

// --- thêm nhánh
const b = connect(base, { kind: 'rel', id: thuoc.id }, { kind: 'entity', id: mh.id });
check('mối kết hợp → thực thể thêm nhánh', !!b && b.model.rels.length === 1 && b.model.rels[0].ends.length === 3 && b.created === undefined);
const b2 = connect(base, { kind: 'entity', id: mh.id }, { kind: 'rel', id: thuoc.id });
check('thực thể → mối kết hợp cũng thêm nhánh', !!b2 && b2.model.rels[0].ends.at(-1)?.entity === mh.id && b2.sel.id === thuoc.id);
check('nhánh đã có thì không thêm lần nữa', connect(base, { kind: 'entity', id: khoa.id }, { kind: 'rel', id: thuoc.id }) === null);

// --- không nối được
const two = connect(base, { kind: 'entity', id: gv.id }, { kind: 'entity', id: mh.id })!.model;
check('mối kết hợp → mối kết hợp: không nối', connect(two, { kind: 'rel', id: two.rels[0].id }, { kind: 'rel', id: two.rels[1].id }) === null);
check('hình không còn: không nối', connect(base, { kind: 'entity', id: 'khong-co' }, { kind: 'entity', id: gv.id }) === null);

// --- đổi tên
const r1 = rename(base, { kind: 'entity', id: gv.id }, '  giang vien ');
check('đổi tên thực thể: viết hoa, bỏ khoảng trắng hai đầu', r1.entities[1].name === 'GIANG VIEN', r1.entities[1].name);
check('đổi tên mối kết hợp', rename(base, { kind: 'rel', id: thuoc.id }, 'lam_viec').rels[0].name === 'LAM_VIEC');
const r2 = rename(base, { kind: 'attr', owner: gv.id, index: 1 }, 'hoten_gv');
check('đổi tên thuộc tính, giữ cờ khoá của thuộc tính khác', r2.entities[1].attrs[1].name === 'HOTEN_GV' && r2.entities[1].attrs[0].key === true, r2.entities[1].attrs);
check('tên rỗng: giữ nguyên, trả đúng đối tượng cũ', rename(base, { kind: 'entity', id: gv.id }, '   ') === base);
check('tên không đổi: trả đúng đối tượng cũ (không ghi lịch sử)', rename(base, { kind: 'entity', id: gv.id }, 'giaovien') === base);
check('thuộc tính không tồn tại: giữ nguyên', rename(base, { kind: 'attr', owner: gv.id, index: 9 }, 'X') === base);
check('nameOf đọc tên thuộc tính', nameOf(base, { kind: 'attr', owner: khoa.id, index: 1 }) === 'TENKHOA');

if (failed) {
  console.log(`\n${failed} kiểm tra ER-EDIT lỗi`);
  process.exit(1);
}
console.log('\nTất cả kiểm tra ER-EDIT đạt');
