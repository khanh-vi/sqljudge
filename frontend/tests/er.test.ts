import { ErParseError, gradeEr, norm, parseEr, printEr, tableToString, toRelational, validateEr, type ErModel } from '../src/lib/er';
import { ER_EXERCISES } from '../src/lib/er-exercises';

let failed = 0;
function check(name: string, cond: boolean, detail?: unknown) {
  if (cond) console.log(`✅ ER PASSED: ${name}`);
  else {
    failed++;
    console.log(`❌ ER FAILED: ${name}`, detail ?? '');
  }
}
const clone = (m: ErModel): ErModel => JSON.parse(JSON.stringify(m));
const tables = (m: ErModel) => toRelational(m).tables.map(tableToString);

// --- chuẩn hoá tên
check('norm bỏ dấu, khoảng trắng, chữ thường', norm('Giáo viên') === 'GIAOVIEN' && norm('Đề án') === 'DEAN' && norm('ma_gv') === 'MAGV');

// --- cú pháp
const ex1 = parseEr(ER_EXERCISES[0].key);
const ex2 = parseEr(ER_EXERCISES[1].key);
check('ER01: 5 thực thể, 5 mối kết hợp', ex1.entities.length === 5 && ex1.rels.length === 5);
check('ER02: thực thể yếu, đa trị, dẫn xuất', ex2.entities[3].weak === true && ex2.entities[0].attrs[2].multi === true && ex2.entities[0].attrs[3].derived === true);
check('ER02: mối kết hợp định danh', ex2.rels.find((r) => r.name.startsWith('CO'))?.identifying === true);
check('In ra rồi đọc lại giữ nguyên', printEr(parseEr(printEr(ex2))) === printEr(ex2), printEr(ex2));
check('Mọi đề đều được bố trí vị trí', [...ex1.entities, ...ex1.rels].every((n) => n.x > 0 && n.y > 0));

const err = (src: string) => {
  try {
    parseEr(src);
    return null;
  } catch (e) {
    return e instanceof ErParseError ? e : null;
  }
};
check('Lỗi: nhắc tới thực thể chưa khai báo (có số dòng)', err('ENTITY A: X*\nREL R: A(1,1), B(0,n)')?.line === 2);
check('Lỗi: bản số sai dạng', !!err('ENTITY A: X*\nENTITY B: Y*\nREL R: A(2,n), B(0,n)'));
check('Lỗi: dòng lạ', err('ENTITY A: X*\nTABLE B')?.line === 2);
check('Chú thích -- và # được bỏ qua', parseEr('-- đề\nENTITY A: X* # khoá\n').entities[0].attrs.length === 1);

// --- kiểm tra sơ đồ
check('Đáp án hợp lệ', validateEr(ex1).length === 0 && validateEr(ex2).length === 0, [validateEr(ex1), validateEr(ex2)]);
check('Cảnh báo thực thể không có khoá', validateEr(parseEr('ENTITY A: X')).some((i) => i.level === 'warn'));
check('Cảnh báo thực thể yếu thiếu mối kết hợp định danh', validateEr(parseEr('ENTITY A: X*\nWEAK ENTITY B: Y*\nREL R: A(0,n), B(1,1)')).length === 1);

// --- chuyển sang quan hệ
const t1 = tables(ex1);
check('ER01: GIAOVIEN nhận khoá ngoại MAKHOA (1-n)', t1.includes('GIAOVIEN(MAGV*, HOTEN, HOCVI, NGSINH, MAKHOA→KHOA)'), t1);
check('ER01: KHOA nhận MAGV (1-1, nhánh bắt buộc)', t1.includes('KHOA(MAKHOA*, TENKHOA, NGTLAP, MAGV→GIAOVIEN)'), t1);
check('ER01: THI (n-n) thành quan hệ mới', t1.includes('THI(MAHV*→HOCVIEN, MAMH*→MONHOC, NGTHI, DIEM)'), t1);
const t2 = tables(ex2);
check('ER02: thực thể yếu có khoá của thực thể chủ', t2.includes('THANNHAN(MANV*→NHANVIEN, TENTN*, NGSINH, QUANHE)'), t2);
check('ER02: mối kết hợp đệ quy đổi tên cột trùng', t2.some((t) => t.startsWith('NHANVIEN(') && t.includes('MANV_GIAMSAT→NHANVIEN')), t2);
check('ER02: QUANLY 1-1 đưa MANV và NGNHANCHUC vào PHONGBAN', t2.includes('PHONGBAN(MAPB*, TENPB, MANV→NHANVIEN, NGNHANCHUC)'), t2);
check('ER02: đa trị thành quan hệ riêng', t2.includes('PHONGBAN_DIADIEM(MAPB*→PHONGBAN, DIADIEM*)'), t2);
check('ER02: bỏ thuộc tính dẫn xuất, có ghi chú', !t2.some((t) => t.includes('SONV')) && toRelational(ex2).notes.some((n) => n.includes('SONV')));
check('ER02: DEAN nhận MAPB (CHUTRI 1-n)', t2.includes('DEAN(MADA*, TENDA, MAPB→PHONGBAN)'), t2);

// --- chấm
const full1 = gradeEr(ex1, ex1);
check('Chấm đáp án với chính nó: đủ điểm', full1.passed === full1.total && full1.total > 10, full1);
const full2 = gradeEr(ex2, ex2);
check('ER02 với chính nó: đủ điểm', full2.passed === full2.total, full2.checks.filter((c) => !c.ok));

const stu = parseEr(`
ENTITY Khoa: makhoa*, tenkhoa, ngtlap
ENTITY Giáo viên: ma gv*, ho ten, hoc vi, ngay sinh
ENTITY Môn học: mamh*, tenmh, tclt, tcth
ENTITY Lớp: malop*, tenlop, siso
ENTITY Học viên: mahv*, ho, ten, ngsinh
REL Làm việc: Giáo viên(1,1), Khoa(1,n)
REL Trưởng khoa: Khoa(1,1), Giáo viên(0,1)
REL Phụ trách: Môn học(1,1), Khoa(0,n)
REL Gồm: Học viên(1,1), Lớp(1,n)
REL Thi: Học viên(0,n), Môn học(0,n); ngày thi, điểm
`);
const g = gradeEr(stu, ex1);
const bad = g.checks.filter((c) => !c.ok).map((c) => c.message);
// "ngay sinh" ≠ NGSINH, "ngày thi" ≠ NGTHI: tên thuộc tính phải đúng như đề cho
check('Tên có dấu / cách nhau vẫn khớp; tên thuộc tính sai bị bắt', bad.length === 2 && bad.some((m) => m.includes('NGSINH')) && bad.some((m) => m.includes('NGTHI')), bad);
check('Mối kết hợp đặt tên khác vẫn được ghép theo cặp thực thể', g.checks.some((c) => c.ok && c.message.includes('bạn đặt tên Làm việc')));

const wrongCard = clone(ex1);
wrongCard.rels[0].ends[0].card = { min: 0, max: 'n' };
const gw = gradeEr(wrongCard, ex1);
check('Bắt bản số sai, chỉ ra nhánh', gw.total - gw.passed === 1 && gw.checks.some((c) => !c.ok && c.message.includes('GIAOVIEN (0,n)')), gw.checks.filter((c) => !c.ok));

const missing = clone(ex1);
missing.entities = missing.entities.filter((e) => e.name !== 'LOP');
missing.rels = missing.rels.filter((r) => !r.ends.some((x) => x.entity === 'e4'));
const gm = gradeEr(missing, ex1);
check('Thiếu thực thể: báo thiếu cả thực thể lẫn mối kết hợp liên quan', gm.checks.some((c) => !c.ok && c.message === 'Thiếu thực thể LOP') && gm.checks.some((c) => !c.ok && c.message.includes('vì thiếu thực thể')));

const asEntity = parseEr(ER_EXERCISES[0].key.replace('REL THI|KETQUATHI|DUTHI: HOCVIEN(0,n), MONHOC(0,n); NGTHI, DIEM', 'ENTITY KETQUA: NGTHI, DIEM\nREL R1: HOCVIEN(0,n), KETQUA(1,1)\nREL R2: MONHOC(0,n), KETQUA(1,1)'));
const ge = gradeEr(asEntity, ex1);
check('Vẽ mối kết hợp thành thực thể: bị bắt (thiếu THI, thừa KETQUA)', ge.checks.some((c) => !c.ok && c.message.startsWith('Thiếu mối kết hợp THI')) && ge.checks.some((c) => !c.ok && c.message === 'Thực thể thừa: KETQUA'));

const selfSwap = clone(ex2);
const gs = selfSwap.rels.find((r) => r.name === 'GIAMSAT')!;
gs.ends.reverse(); // đổi thứ tự hai nhánh đệ quy: vẫn đúng
check('Mối kết hợp đệ quy: thứ tự nhánh không quan trọng', gradeEr(selfSwap, ex2).passed === gradeEr(selfSwap, ex2).total);

const notWeak = clone(ex2);
notWeak.entities[3].weak = false;
notWeak.rels.find((r) => r.identifying)!.identifying = false;
const gnw = gradeEr(notWeak, ex2);
check('Quên thực thể yếu: bị bắt cả thực thể lẫn mối kết hợp định danh', gnw.total - gnw.passed === 2, gnw.checks.filter((c) => !c.ok));

const noMulti = clone(ex2);
noMulti.entities[0].attrs[2].multi = false;
check('Quên đa trị: bị bắt', gradeEr(noMulti, ex2).checks.some((c) => !c.ok && c.message.includes('đa trị')));

// --- bộ đề: mỗi đáp án đọc được, không lỗi, chấm với chính nó được 100%
const keyOf = (code: string) => parseEr(ER_EXERCISES.find((e) => e.code === code)!.key);
check('Mã và slug đề không trùng', new Set(ER_EXERCISES.map((e) => e.code)).size === ER_EXERCISES.length && new Set(ER_EXERCISES.map((e) => e.slug)).size === ER_EXERCISES.length);
for (const ex of ER_EXERCISES) {
  const m = parseEr(ex.key);
  const g = gradeEr(m, m);
  check(`${ex.code}: đáp án hợp lệ và tự chấm đủ điểm`, validateEr(m).length === 0 && g.passed === g.total, [validateEr(m), g.checks.filter((c) => !c.ok)]);
  // mọi tên thực thể trong đáp án phải xuất hiện trong đề (đề ghi tên trong ngoặc)
  const missing = m.entities.filter((e) => !ex.statement.includes(`(${e.name.split('|')[0]}`));
  check(`${ex.code}: đề ghi tên mọi thực thể`, missing.length === 0, missing.map((e) => e.name));
}

/** Thay một đoạn trong đáp án rồi chấm, trả về các mục sai. */
const wrongs = (code: string, from: string, to: string) => {
  const src = ER_EXERCISES.find((e) => e.code === code)!.key;
  if (!src.includes(from)) throw new Error(`${code}: không có "${from}"`);
  return gradeEr(parseEr(src.replace(from, to)), keyOf(code)).checks.filter((c) => !c.ok).map((c) => c.message);
};

// ER03: vẽ chi tiết hoá đơn thành thực thể
const w3 = wrongs('ER03', 'REL CTHD|CHITIET|GOM|CO: HOADON(1,n), SANPHAM(0,n); SL', 'ENTITY CTHD: SL\nREL R1: HOADON(1,n), CTHD(1,1)\nREL R2: SANPHAM(0,n), CTHD(1,1)');
check('ER03: chi tiết hoá đơn vẽ thành thực thể bị bắt', w3.includes('Thực thể thừa: CTHD') && w3.some((m) => m.startsWith('Thiếu mối kết hợp CTHD')), w3);
// ER03: quên khách vãng lai (bắt buộc có khách)
const w3b = wrongs('ER03', 'REL MUA: HOADON(0,1)', 'REL MUA: HOADON(1,1)');
check('ER03: quên khách vãng lai bị bắt đúng nhánh', w3b.length === 1 && w3b[0].includes('HOADON (1,1)'), w3b);
// ER04: hai mối kết hợp giữa LOP và HOCVIEN, sinh viên đặt tên khác hẳn
const w4 = wrongs('ER04', 'REL THUOC|GOM|THUOCLOP: HOCVIEN(1,1), LOP(1,n)\nREL LOPTRUONG|TRUONGLOP|LATRUONG: LOP(1,1), HOCVIEN(0,1)', 'REL QUANLY: LOP(1,1), HOCVIEN(0,1)\nREL SINHHOAT: HOCVIEN(1,1), LOP(1,n)');
check('ER04: hai mối kết hợp cùng cặp, đặt tên khác vẫn ghép đúng', w4.length === 0, w4);
// ER04: môn tiên quyết vẽ thành 1-n
const w4b = wrongs('ER04', 'MONHOC(0,n), MONHOC(0,n)', 'MONHOC(0,1), MONHOC(0,n)');
check('ER04: môn tiên quyết vẽ thành 1-n bị bắt', w4b.length === 1 && w4b[0].startsWith('Bản số trong DIEUKIEN'), w4b);
// ER05: đảo bản số của tỉnh lỵ
const w5 = wrongs('ER05', 'REL TINHLY|LATINHLY: TINH(1,1), THANHPHO(0,1)', 'REL TINHLY|LATINHLY: TINH(0,1), THANHPHO(1,1)');
check('ER05: đảo bản số tỉnh lỵ bị bắt ở cả hai nhánh', w5.length === 1 && w5[0].includes('TINH (0,1)') && w5[0].includes('THANHPHO (1,1)'), w5);
const t5 = tables(keyOf('ER05'));
check('ER05: khoá ngoại 1-1 nằm ở nhánh bắt buộc', t5.includes('TINH(MATINH*, TENTINH, MATP→THANHPHO)') && t5.includes('HOCHIEU(SOHC*, NGCAP, NGHETHAN, CCCD→CONGDAN)'), t5);
// ER06: tách mối kết hợp ba ngôi thành ba mối kết hợp hai ngôi
const w6 = wrongs('ER06', 'REL GIANGDAY|PHANCONG|DAY: GIAOVIEN(0,n), MONHOC(0,n), LOP(1,n); HOCKY, NAM, TUNGAY, DENNGAY', 'REL D1: GIAOVIEN(0,n), MONHOC(0,n)\nREL D2: MONHOC(0,n), LOP(1,n)\nREL D3: GIAOVIEN(0,n), LOP(1,n); HOCKY, NAM, TUNGAY, DENNGAY');
check('ER06: tách ba ngôi thành ba hai ngôi bị bắt', w6.some((m) => m.startsWith('Thiếu mối kết hợp GIANGDAY')) && w6.filter((m) => m.startsWith('Mối kết hợp thừa')).length === 3, w6);
check('ER06: ba ngôi thành một quan hệ gồm khoá của ba thực thể', tables(keyOf('ER06')).some((t) => t.startsWith('GIANGDAY(MAGV*→GIAOVIEN, MAMH*→MONHOC, MALOP*→LOP')));
// ER07: phòng vẽ thành thực thể mạnh có khoá SOPHONG
const w7 = wrongs('ER07', 'WEAK ENTITY PHONG|PHONGBENH: SOPHONG*, LOAIPHONG', 'ENTITY PHONG|PHONGBENH: SOPHONG*, LOAIPHONG');
check('ER07: phòng vẽ thành thực thể mạnh bị bắt', w7.includes('PHONG phải là thực thể yếu'), w7);
check('ER07: giường có khoá gồm khoa, phòng, số giường', tables(keyOf('ER07')).includes('GIUONG(MAKHOA*→PHONG, SOPHONG*→PHONG, SOGIUONG*)'));
// ER08: vẽ đặt phòng thành n-n giữa khách và phòng (cách sai hay gặp)
const asRel = ER_EXERCISES.find((e) => e.code === 'ER08')!.key
  .replace('ENTITY DATPHONG|PHIEUDAT|LANDAT: MADP*, NGDEN, NGDI, /SODEM\n', '')
  .replace('REL DAT|CUA|DATBOI: DATPHONG(1,1), KHACH(0,n)\nREL CHO|DATCHO|GIU: DATPHONG(1,1), PHONG(0,n)', 'REL DATPHONG: KHACH(0,n), PHONG(0,n); MADP, NGDEN, NGDI');
const g8 = gradeEr(parseEr(asRel), keyOf('ER08')).checks.filter((c) => !c.ok).map((c) => c.message);
check('ER08: đặt phòng vẽ thành n-n bị bắt (thiếu thực thể, thừa mối kết hợp)', g8.includes('Thiếu thực thể DATPHONG') && g8.some((m) => m.startsWith('Mối kết hợp thừa: DATPHONG')), g8);

if (failed) {
  console.log(`\n❌ Sơ đồ ER: ${failed} kiểm tra không đạt`);
  process.exit(1);
}
console.log('\n✅ Sơ đồ ER: tất cả kiểm tra đều đạt');
