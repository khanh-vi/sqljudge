/**
 * Kiểm tra bộ dịch đại số quan hệ → T-SQL (src/lib/relalg.ts).
 * Không cần CSDL: kiểm cú pháp, SQL sinh ra và thông báo lỗi.
 * (Kết quả chạy thật đã đối chiếu với SQL viết tay trên SQL Server.)
 */

import { compileRelAlg, loadPracticeContext, schemaFromMetadata, type RelAlgResult } from '../src/lib/relalg';
import { quanLyGiaoVuSchema } from '../src/fixtures/environments.fixture';

let failed = 0;
function assert(condition: boolean, message: string) {
  if (!condition) {
    console.error(`❌ RELALG FAILED: ${message}`);
    failed++;
    return;
  }
  console.log(`✅ RELALG PASSED: ${message}`);
}

const schema = schemaFromMetadata(quanLyGiaoVuSchema);
const ok = (src: string) => {
  const r = compileRelAlg(src, schema);
  if (!r.ok) throw new Error(`Không dịch được:\n${src}\n→ ${r.error.line}:${r.error.col} ${r.error.message}`);
  return r;
};
const err = (src: string) => {
  const r = compileRelAlg(src, schema);
  if (r.ok) throw new Error(`Lẽ ra phải lỗi:\n${src}\n→ ${r.sql}`);
  return r.error;
};
const sqlOf = (r: RelAlgResult) => (r.ok ? r.sql : '');

console.log('\n--- Đại số quan hệ: cú pháp ---');
{
  const unicode = ok(`π_{MAHV, HO}(σ_{MALOP = 'K11' ∧ GIOITINH ≠ 'Nam'}(HOCVIEN))`);
  const latex = ok(`\\pi_{MAHV, HO}(\\sigma_{MALOP = 'K11' \\land GIOITINH \\neq 'Nam'}(HOCVIEN))`);
  const ascii = ok(`π[MAHV, HO](σ[MALOP = 'K11' AND GIOITINH <> 'Nam'](HOCVIEN))`);
  const bare = ok(`π MAHV, HO (σ MALOP = 'K11' and GIOITINH != 'Nam' (HOCVIEN))`);
  assert(sqlOf(unicode) === sqlOf(latex), 'LaTeX (\\pi, \\sigma, \\land, \\neq) dịch giống ký hiệu Unicode');
  assert(sqlOf(unicode) === sqlOf(ascii), 'Chỉ số dưới [..] và AND/<> dịch giống _{..} và ∧/≠');
  assert(sqlOf(unicode) === sqlOf(bare), 'σ/π viết liền không ngoặc vẫn dịch được');
  assert(unicode.columns.join(',') === 'MAHV,HO', 'Cột kết quả đúng thứ tự π');
  assert(/WHERE \(a\.\[MALOP\] = N'K11' AND a\.\[GIOITINH\] <> N'Nam'\)/.test(unicode.sql), 'Chuỗi thành N\'..\', ≠ thành <>');
  assert(/^SELECT DISTINCT/m.test(unicode.sql), 'Kết quả cuối là SELECT DISTINCT (tập hợp)');
  const lower = ok(`π_{mahv}(hocvien)`);
  assert(lower.columns[0] === 'MAHV' && lower.sql.includes('[HOCVIEN]'), 'Tên bảng/thuộc tính không phân biệt hoa thường');
}

{
  const r = ok(`-- học viên lớp K11\nA ← σ_{MALOP = 'K11'}(HOCVIEN)\nB ← A ⋈ LOP;\nKQ ← π_{MAHV, TENLOP}(B)`);
  assert(r.steps.length === 3, 'Mỗi phép gán là một bước');
  assert(r.steps.map((s) => s.name).join(',') === 'A,B,KQ', 'Tên các bước theo tên gán');
  assert(r.steps[1].line === 3, 'Bước ghi đúng số dòng (bỏ qua chú thích)');
  assert(/WITH \[A\] AS \(/.test(r.sql) && r.sql.includes('[KQ] AS ('), 'CTE mang tên quan hệ người học đặt');
  assert(!r.steps[0].sql.includes('[KQ]'), 'SQL của một bước chỉ chứa các CTE nó cần');
  assert(r.steps[2].columns.join(',') === 'MAHV,TENLOP', 'Cột của từng bước');
}

{
  const r = ok(`T ← σ_{MALOP='K11'}(HOCVIEN)\nT ← σ_{GIOITINH='Nam'}(T)\nT`);
  assert(r.sql.includes('[T_2] AS (') && r.sql.includes('FROM [T] AS a'), 'Gán lại cùng tên: CTE sau thành T_2, đọc T cũ');
}

{
  const r = ok(`HV2 ← HOCVIEN\nπ_{HOCVIEN.MAHV, HV2.MAHV}(σ_{HOCVIEN.NGSINH = HV2.NGSINH ∧ HOCVIEN.MAHV < HV2.MAHV}(HOCVIEN × HV2))`);
  assert(r.columns.join(',') === 'MAHV,MAHV', 'Tự kết qua phép gán: ghi rõ HOCVIEN.MAHV / HV2.MAHV');
}

{
  const r = ok(`π_{MALOP, TENLOP}(HOCVIEN ⋈_{HOCVIEN.MALOP = LOP.MALOP} LOP)`);
  assert(r.ok, 'Sau kết bằng HOCVIEN.MALOP = LOP.MALOP, MALOP không còn mơ hồ');
  const nat = ok(`π_{HOCVIEN.MALOP, LOP.TENLOP}(HOCVIEN ⋈ LOP)`);
  assert(nat.columns.join(',') === 'MALOP,TENLOP', 'Kết tự nhiên: thuộc tính chung ghi rõ bằng tên bảng nào cũng được');
  const attrs = ok(`HOCVIEN ⋈_{MALOP} LOP`);
  assert(/ON a\.\[MALOP\] = b\.\[MALOP\]/.test(attrs.sql) && attrs.columns.filter((c) => c === 'MALOP').length === 1, '⋈_{MALOP}: kết theo thuộc tính liệt kê, giữ một cột');
}

{
  const left = ok(`KHOA ⟕_{KHOA.TRGKHOA = GIAOVIEN.MAGV} GIAOVIEN`);
  const right = ok(`π_{MAGV}(GIANGDAY) ⟖ GIAOVIEN`);
  const full = ok(`π_{MAGV}(GIANGDAY) ⟗ π_{MAGV, HOTEN}(GIAOVIEN)`);
  assert(left.sql.includes('LEFT JOIN'), '⟕ → LEFT JOIN');
  assert(right.sql.includes('RIGHT JOIN') && /SELECT b\.\[MAGV\]/.test(right.sql), '⟖ tự nhiên lấy cột chung từ bên phải');
  assert(full.sql.includes('COALESCE(a.[MAGV], b.[MAGV])'), '⟗ tự nhiên gộp cột chung bằng COALESCE');
}

{
  const g = ok(`MALOP ℑ_{COUNT(MAHV) → SL}(HOCVIEN)`);
  assert(/COUNT\(a\.\[MAHV\]\) AS \[SL\]/.test(g.sql) && g.sql.includes('GROUP BY a.[MALOP]'), 'G ℑ F: gom nhóm + đặt tên');
  const one = ok(`ℑ_{MALOP, AVG(SISO) → TB}(LOP)`);
  assert(one.sql.includes('AVG(CAST(a.[SISO] AS FLOAT))'), 'AVG ép FLOAT; thuộc tính gom nhóm ghi chung trong chỉ số được');
  const pre = ok(`_{MALOP}ℑ_{COUNT(*)}(HOCVIEN)`);
  assert(pre.columns.join(',') === 'MALOP,COUNT(*)', 'Dạng _{G}ℑ_{F}; tên cột mặc định là COUNT(*)');
  const reuse = ok(`T ← MAHV ℑ_{COUNT(DISTINCT MAMH)}(KETQUATHI)\nσ_{COUNT(DISTINCT MAMH) ≥ 4}(T)`);
  assert(reuse.sql.includes('COUNT(DISTINCT a.[MAMH])') && reuse.sql.includes('>= 4'), 'Dùng lại cột chưa đặt tên bằng chính biểu thức hàm');
}

{
  const d = ok(`π_{MAHV, MAMH}(KETQUATHI) ÷ π_{MAMH}(σ_{MAKHOA = 'KHMT'}(MONHOC))`);
  assert(d.columns.join(',') === 'MAHV' && (d.sql.match(/NOT EXISTS/g) ?? []).length === 2, '÷ dịch bằng hai NOT EXISTS lồng nhau');
  const s = ok(`π_{MAHV}(KETQUATHI) − π_{TRGLOP}(LOP) ∪ π_{MAHV}(HOCVIEN) ∩ π_{MAHV}(HOCVIEN)`);
  assert(s.sql.includes('EXCEPT') && s.sql.includes('UNION') && s.sql.includes('INTERSECT'), '∪ ∩ − dịch thành UNION/INTERSECT/EXCEPT');
}

{
  const date = ok(`σ_{NGTHI = '20/07/2006' ∧ YEAR(NGTHI) ≥ 2006}(KETQUATHI)`);
  assert(date.sql.includes("= '20060720'"), "Ngày dd/mm/yyyy thành 'yyyymmdd' (không phụ thuộc DATEFORMAT)");
  const arith = ok(`σ_{MUCLUONG > HESO * 1.1 + 100 ∨ ¬(TCLT = 3)}(GIAOVIEN × π_{TCLT}(MONHOC))`);
  assert(arith.sql.includes('((a.[HESO] * 1.1) + 100)') && arith.sql.includes('NOT ('), 'Số học và ¬ trong điều kiện');
  const nul = ok(`σ_{TRGKHOA = NULL}(KHOA)`);
  assert(nul.sql.includes('IS NULL'), '= NULL thành IS NULL');
  const rho = ok(`π_{X.MAMH}(ρ_{X}(MONHOC) ⋈_{X.MAMH = DIEUKIEN.MAMH_TRUOC} DIEUKIEN)`);
  assert(rho.ok, 'ρ_{X} đổi tên quan hệ');
  const ren = ok(`T(Ma, Ten) ← π_{MAKHOA, TENKHOA}(KHOA)\nσ_{Ma = 'KHMT'}(T)`);
  assert(ren.columns.join(',') === 'Ma,Ten' && ren.sql.includes('AS [Ten]'), 'T(A, B) ← E đổi tên thuộc tính');
  const multi = ok(`KQ ← π_{MAHV}(\n  σ_{MALOP = 'K11'}(\n    HOCVIEN))`);
  assert(multi.steps.length === 1, 'Biểu thức trải nhiều dòng');
}

{
  const nested = ok('σ_{HESO = - -HESO}(GIAOVIEN)');
  assert(nested.sql.includes('-(-(a.[HESO]))') && !nested.sql.includes('--'), 'Nested unary minus does not become a SQL comment');
}

void (async () => {
  const fallback = { environment: 'qlgv', runner: 'gv-runner' };
  const problems = {
    sales: { slug: 'sales', environment_slug: 'qlbh' },
    education: { slug: 'education', environment_slug: 'qlgv' },
  };
  const { promise: salesGate, resolve: releaseSales } = Promise.withResolvers<void>();
  const getProblem = async (slug: string) => {
    if (slug === 'sales') await salesGate;
    return problems[slug as keyof typeof problems] ?? null;
  };
  const getSchema = async (environment: string) => ({ environment });
  const salesPending = loadPracticeContext('sales', fallback, getProblem, getSchema);
  const education = await loadPracticeContext('education', fallback, getProblem, getSchema);
  const free = await loadPracticeContext(null, fallback, getProblem, getSchema);
  releaseSales();
  const sales = await salesPending;
  if (education.schema?.environment !== 'qlgv' || education.runner !== 'education'
    || free.schema?.environment !== 'qlgv' || free.runner !== 'gv-runner'
    || sales.schema?.environment !== 'qlbh' || sales.runner !== 'sales') {
    throw new Error('Practice schema and runner must match each selection even when requests complete out of order');
  }
})().catch((error: unknown) => {
  console.error(error);
  process.exitCode = 1;
});

{
  const w = ok(`HOCVIEN ⋈ MONHOC`);
  assert(w.warnings.length === 1 && w.sql.includes('CROSS JOIN'), 'Kết tự nhiên không có thuộc tính chung: cảnh báo + thành ×');
}

console.log('\n--- Đại số quan hệ: thông báo lỗi ---');
{
  const e1 = err(`π_{MAHV}(HOCVIENN)`);
  assert(e1.message.includes('Không có bảng hoặc quan hệ "HOCVIENN"') && e1.col === 10, 'Bảng sai tên: báo đúng cột');
  const e2 = err(`π_{MALOP}(HOCVIEN ⋈_{HOCVIEN.MAHV = LOP.TRGLOP} LOP)`);
  assert(e2.message.includes('mơ hồ') && e2.message.includes('HOCVIEN.MALOP'), 'Thuộc tính mơ hồ: gợi ý ghi rõ');
  const e3 = err(`π_{MAHV}(HOCVIEN) ∪ π_{MAHV, HO}(HOCVIEN)`);
  assert(e3.message.includes('cùng số thuộc tính'), '∪ khác số thuộc tính');
  const e4 = err(`π_{MAHV}(σ_{MALOP = 'K11'}(HOCVIEN)`);
  assert(e4.message.includes('Thiếu ")"'), 'Thiếu ngoặc đóng');
  const e5 = err(`σ_{MALOP = 'K11}(HOCVIEN)`);
  assert(e5.message.includes('Chuỗi chưa có dấu nháy đóng'), 'Chuỗi chưa đóng');
  const e6 = err(`A ← HOCVIEN\nπ_{MAHV}(A)\nLOP`);
  assert(e6.line === 2 && e6.message.includes('chưa gán'), 'Biểu thức chưa gán ở giữa bài');
  const e7 = err(`π_{MAHVV}(HOCVIEN)`);
  assert(e7.message.includes('Không có thuộc tính "MAHVV"') && e7.message.includes('MAHV'), 'Thuộc tính sai tên: liệt kê thuộc tính có');
  const e8 = err(`σ_{MALOP}(HOCVIEN)`);
  assert(e8.message.includes('điều kiện'), 'σ với giá trị không phải điều kiện');
  const e9 = err(`π_{MAHV}(KETQUATHI) ÷ π_{MALOP}(LOP)`);
  assert(e9.message.includes('không có trong số bị chia'), '÷ với số chia lạ');
  const e10 = err(`σ_{COUNT(MAHV) > 1}(HOCVIEN)`);
  assert(e10.message.includes('chỉ dùng trong phép ℑ'), 'Hàm gom nhóm ngoài ℑ');
  const e11 = err(`π_{MAHV}(HOCVIEN) @ LOP`);
  assert(e11.message.includes('Ký tự lạ'), 'Ký tự lạ');
  const e12 = err(``);
  assert(e12.message.includes('Chưa có biểu thức'), 'Bài trống');
}

if (failed) {
  console.error(`\n❌ ${failed} kiểm tra đại số quan hệ thất bại`);
  process.exit(1);
}
console.log('\n✅ Đại số quan hệ: tất cả kiểm tra đều đạt');
