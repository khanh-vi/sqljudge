/**
 * Mô hình thực thể – kết hợp (ER) theo ký hiệu Chen dùng trong môn Cơ sở dữ liệu:
 * thực thể (hình chữ nhật, thực thể yếu viền đôi), thuộc tính (hình elip, khoá gạch dưới,
 * đa trị viền đôi, dẫn xuất nét đứt), mối kết hợp (hình thoi) và bản số (min,max) đặt cạnh
 * thực thể: mỗi thể hiện của thực thể tham gia mối kết hợp ít nhất min, nhiều nhất max lần.
 *
 * Thư viện gồm:
 *  - parseEr / printEr: cú pháp văn bản (dùng để viết đáp án và cho sinh viên gõ thay vì vẽ);
 *  - validateEr: lỗi và cảnh báo về sơ đồ;
 *  - toRelational: chuyển sơ đồ sang lược đồ quan hệ theo các quy tắc trong bài giảng;
 *  - gradeEr: so sơ đồ của sinh viên với đáp án, trả về từng mục đúng / sai.
 *
 * Cú pháp văn bản (mỗi dòng một khai báo, dòng bắt đầu bằng # hoặc -- là chú thích):
 *
 *   ENTITY KHOA: MAKHOA*, TENKHOA, NGTLAP
 *   WEAK ENTITY THANNHAN: TENTN*, NGSINH          -- * trên thực thể yếu là khoá bộ phận
 *   ENTITY PHONGBAN: MAPB*, TENPB, {DIADIEM}, /SONV -- {đa trị}, /dẫn xuất
 *   REL THUOC: GIAOVIEN(1,1), KHOA(1,n)
 *   REL THI: HOCVIEN(0,n), MONHOC(0,n); NGTHI, DIEM  -- sau dấu ; là thuộc tính của mối kết hợp
 *   IDENTIFYING REL CO: NHANVIEN(0,n), THANNHAN(1,1)
 *
 * Trong đáp án, một tên có thể có nhiều cách viết được chấp nhận, ngăn bởi | (GIAOVIEN|GV).
 */

export type Max = 1 | 'n';
export interface Card {
  min: 0 | 1;
  max: Max;
}
export interface ErAttr {
  name: string;
  key?: boolean;
  multi?: boolean;
  derived?: boolean;
}
export interface ErEntity {
  id: string;
  name: string;
  weak?: boolean;
  attrs: ErAttr[];
  x: number;
  y: number;
}
export interface ErEnd {
  entity: string; // id của thực thể
  card: Card;
}
export interface ErRel {
  id: string;
  name: string;
  identifying?: boolean;
  ends: ErEnd[];
  attrs: ErAttr[];
  x: number;
  y: number;
}
export interface ErModel {
  entities: ErEntity[];
  rels: ErRel[];
}

export class ErParseError extends Error {
  constructor(
    message: string,
    public line: number,
  ) {
    super(message);
  }
}

/* ------------------------------- tên ------------------------------------- */

/** Các cách viết được chấp nhận của một tên (đáp án dùng A|B). */
export const alts = (name: string): string[] =>
  name
    .split('|')
    .map((s) => s.trim())
    .filter(Boolean);
/** Tên hiển thị: cách viết đầu tiên. */
export const displayName = (name: string): string => alts(name)[0] ?? '';
/** Chuẩn hoá để so tên: bỏ dấu, bỏ khoảng trắng và ký tự đặc biệt, viết hoa. */
export const norm = (s: string): string =>
  s
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toUpperCase()
    .replace(/[^A-Z0-9]/g, '');
const sameName = (keyName: string, studentName: string) => {
  const s = alts(studentName).map(norm).filter(Boolean);
  return alts(keyName).some((a) => s.includes(norm(a)));
};

export const formatCard = (c: Card) => `(${c.min},${c.max})`;

/* ------------------------------ cú pháp ---------------------------------- */

const ENTITY_RE = /^(weak\s+|yeu\s+)?(entity|thucthe)\s+([^:]+?)\s*(?::\s*(.*))?$/i;
const REL_RE = /^(identifying\s+|dinhdanh\s+)?(rel|mkh)\s+([^:]+?)\s*:\s*(.*)$/i;
const END_RE = /^([^(),;]+?)\s*\(\s*([01])\s*,\s*([1nN*])\s*\)$/;
const BAD_NAME = /[,;:(){}*/]/;

function parseAttrs(text: string, line: number): ErAttr[] {
  if (!text.trim()) return [];
  return text.split(',').map((raw) => {
    let t = raw.trim();
    const attr: ErAttr = { name: '' };
    if (t.endsWith('*')) {
      attr.key = true;
      t = t.slice(0, -1).trim();
    }
    if (t.startsWith('/')) {
      attr.derived = true;
      t = t.slice(1).trim();
    }
    if (t.startsWith('{') && t.endsWith('}')) {
      attr.multi = true;
      t = t.slice(1, -1).trim();
    }
    if (!t) throw new ErParseError(`Thuộc tính rỗng trong "${raw.trim() || text.trim()}"`, line);
    if (BAD_NAME.test(t)) throw new ErParseError(`Tên thuộc tính không hợp lệ: "${t}"`, line);
    attr.name = t;
    return attr;
  });
}

export function parseEr(text: string): ErModel {
  const entities: ErEntity[] = [];
  const pendingRels: { line: number; name: string; identifying: boolean; ends: { name: string; card: Card }[]; attrs: ErAttr[] }[] = [];

  text.split(/\r?\n/).forEach((rawLine, i) => {
    const line = i + 1;
    const src = rawLine.replace(/(^|\s)(#|--).*$/, '').trim();
    if (!src) return;
    let m = ENTITY_RE.exec(src);
    if (m) {
      const name = m[3].trim();
      if (BAD_NAME.test(name)) throw new ErParseError(`Tên thực thể không hợp lệ: "${name}"`, line);
      entities.push({ id: `e${entities.length + 1}`, name, weak: !!m[1] || undefined, attrs: parseAttrs(m[4] ?? '', line), x: 0, y: 0 });
      return;
    }
    m = REL_RE.exec(src);
    if (m) {
      const name = m[3].trim();
      if (BAD_NAME.test(name)) throw new ErParseError(`Tên mối kết hợp không hợp lệ: "${name}"`, line);
      const [endsPart, attrPart = ''] = m[4].split(';');
      const ends = endsPart.split(/,(?![^(]*\))/).map((e) => {
        const em = END_RE.exec(e.trim());
        if (!em) throw new ErParseError(`Không hiểu "${e.trim()}". Viết dạng THUCTHE(min,max), ví dụ KHOA(1,n)`, line);
        const max: Max = em[3] === '1' ? 1 : 'n';
        return { name: em[1].trim(), card: { min: Number(em[2]) as 0 | 1, max } };
      });
      if (ends.length < 2) throw new ErParseError('Mối kết hợp cần ít nhất hai nhánh', line);
      pendingRels.push({ line, name, identifying: !!m[1], ends, attrs: parseAttrs(attrPart, line) });
      return;
    }
    throw new ErParseError('Dòng phải bắt đầu bằng ENTITY, WEAK ENTITY, REL hoặc IDENTIFYING REL', line);
  });

  const rels: ErRel[] = pendingRels.map((r, i) => ({
    id: `r${i + 1}`,
    name: r.name,
    identifying: r.identifying || undefined,
    attrs: r.attrs,
    x: 0,
    y: 0,
    ends: r.ends.map((e) => {
      const ent = entities.find((x) => alts(x.name).some((a) => norm(a) === norm(e.name)));
      if (!ent) throw new ErParseError(`Mối kết hợp ${r.name} nhắc tới thực thể ${e.name} chưa khai báo`, r.line);
      return { entity: ent.id, card: e.card };
    }),
  }));
  return layoutEr({ entities, rels });
}

const printAttr = (a: ErAttr) => `${a.derived ? '/' : ''}${a.multi ? `{${a.name}}` : a.name}${a.key ? '*' : ''}`;

export function printEr(m: ErModel): string {
  const nameOf = (id: string) => displayName(m.entities.find((e) => e.id === id)?.name ?? '?');
  const lines = m.entities.map(
    (e) => `${e.weak ? 'WEAK ' : ''}ENTITY ${e.name}${e.attrs.length ? `: ${e.attrs.map(printAttr).join(', ')}` : ''}`,
  );
  for (const r of m.rels) {
    const ends = r.ends.map((e) => `${nameOf(e.entity)}${formatCard(e.card)}`).join(', ');
    lines.push(`${r.identifying ? 'IDENTIFYING ' : ''}REL ${r.name}: ${ends}${r.attrs.length ? `; ${r.attrs.map(printAttr).join(', ')}` : ''}`);
  }
  return lines.join('\n');
}

/* ------------------------------ bố cục ----------------------------------- */

/** Xếp thực thể theo lưới, mối kết hợp ở giữa các thực thể nó nối. Giữ nguyên vị trí đã có (x,y khác 0). */
export function layoutEr(m: ErModel, force = false): ErModel {
  const cols = Math.max(2, Math.ceil(Math.sqrt(m.entities.length)));
  const entities = m.entities.map((e, i) =>
    !force && (e.x || e.y) ? e : { ...e, x: 180 + (i % cols) * 420, y: 150 + Math.floor(i / cols) * 330 },
  );
  const pos = new Map(entities.map((e) => [e.id, e]));
  const placed: { x: number; y: number }[] = [];
  const rels = m.rels.map((r) => {
    if (!force && (r.x || r.y)) return r;
    const pts = r.ends.map((e) => pos.get(e.entity)).filter((p): p is ErEntity => !!p);
    let x = pts.reduce((s, p) => s + p.x, 0) / (pts.length || 1);
    let y = pts.reduce((s, p) => s + p.y, 0) / (pts.length || 1);
    const self = pts.length > 1 && pts.every((p) => p.id === pts[0].id);
    if (self) {
      x += 150;
      y += 110;
    }
    // tránh trùng chỗ với thực thể hoặc mối kết hợp đã đặt
    while (placed.some((p) => Math.abs(p.x - x) < 150 && Math.abs(p.y - y) < 130) || entities.some((e) => Math.abs(e.x - x) < 140 && Math.abs(e.y - y) < 90)) {
      y += 65;
    }
    placed.push({ x, y });
    return { ...r, x, y };
  });
  return { entities, rels };
}

/* ------------------------------ kiểm tra --------------------------------- */

export interface ErIssue {
  level: 'error' | 'warn';
  message: string;
  ref?: string;
}

export function validateEr(m: ErModel): ErIssue[] {
  const out: ErIssue[] = [];
  const seen = new Map<string, string>();
  for (const e of m.entities) {
    const n = norm(e.name);
    if (!n) out.push({ level: 'error', message: 'Có thực thể chưa đặt tên', ref: e.id });
    else if (seen.has(n)) out.push({ level: 'error', message: `Trùng tên: ${e.name}`, ref: e.id });
    seen.set(n, e.id);
    const keys = e.attrs.filter((a) => a.key);
    if (!e.weak && keys.length === 0) out.push({ level: 'warn', message: `Thực thể ${e.name || '?'} chưa có thuộc tính khoá`, ref: e.id });
    if (e.weak && !m.rels.some((r) => r.identifying && r.ends.some((x) => x.entity === e.id)))
      out.push({ level: 'warn', message: `Thực thể yếu ${e.name || '?'} chưa có mối kết hợp định danh (hình thoi viền đôi)`, ref: e.id });
    for (const a of e.attrs) {
      if (!norm(a.name)) out.push({ level: 'error', message: `Thực thể ${e.name || '?'} có thuộc tính chưa đặt tên`, ref: e.id });
      if (a.key && (a.multi || a.derived)) out.push({ level: 'warn', message: `${e.name}.${a.name}: khoá không nên là thuộc tính đa trị hay dẫn xuất`, ref: e.id });
    }
    const an = e.attrs.map((a) => norm(a.name)).filter(Boolean);
    const dup = an.find((a, i) => an.indexOf(a) !== i);
    if (dup) out.push({ level: 'error', message: `Thực thể ${e.name} có hai thuộc tính trùng tên`, ref: e.id });
  }
  for (const r of m.rels) {
    if (!norm(r.name)) out.push({ level: 'error', message: 'Có mối kết hợp chưa đặt tên', ref: r.id });
    if (r.ends.length < 2) out.push({ level: 'error', message: `Mối kết hợp ${r.name || '?'} cần nối ít nhất hai nhánh`, ref: r.id });
    if (r.ends.some((x) => !m.entities.some((e) => e.id === x.entity)))
      out.push({ level: 'error', message: `Mối kết hợp ${r.name || '?'} nối tới thực thể đã xoá`, ref: r.id });
    if (r.identifying && !r.ends.some((x) => m.entities.find((e) => e.id === x.entity)?.weak))
      out.push({ level: 'warn', message: `Mối kết hợp định danh ${r.name} phải nối với một thực thể yếu`, ref: r.id });
  }
  return out;
}

/* ------------------------- chuyển sang quan hệ --------------------------- */

export interface RelCol {
  name: string;
  pk: boolean;
  fk?: string; // tên bảng được tham chiếu
}
export interface RelTable {
  name: string;
  cols: RelCol[];
  /** Quy tắc đã dùng, để giải thích cho sinh viên. */
  rule: string;
}

export function tableToString(t: RelTable): string {
  return `${t.name}(${t.cols.map((c) => `${c.name}${c.pk ? '*' : ''}${c.fk ? `→${c.fk}` : ''}`).join(', ')})`;
}

export function toRelational(m: ErModel): { tables: RelTable[]; notes: string[] } {
  const notes: string[] = [];
  const ent = new Map(m.entities.map((e) => [e.id, e]));
  const tableOf = new Map<string, RelTable>(); // id thực thể -> bảng
  const extra: RelTable[] = [];
  const dn = displayName;

  const addCol = (t: RelTable, col: RelCol, suffix: string) => {
    let name = col.name;
    if (t.cols.some((c) => norm(c.name) === norm(name))) name = `${col.name}_${suffix}`;
    let k = 2;
    while (t.cols.some((c) => norm(c.name) === norm(name))) name = `${col.name}_${suffix}${k++}`;
    t.cols.push({ ...col, name });
  };
  const simpleAttrs = (owner: string, attrs: ErAttr[]) =>
    attrs.filter((a) => {
      if (a.derived) notes.push(`Bỏ thuộc tính dẫn xuất ${owner}.${dn(a.name)} vì tính được từ dữ liệu khác.`);
      return !a.derived && !a.multi;
    });
  const pkCols = (t: RelTable) => t.cols.filter((c) => c.pk);

  // 1. thực thể mạnh
  for (const e of m.entities) {
    if (e.weak) continue;
    const t: RelTable = { name: dn(e.name), cols: [], rule: 'Thực thể → quan hệ, khoá của thực thể là khoá chính' };
    for (const a of simpleAttrs(dn(e.name), e.attrs)) addCol(t, { name: dn(a.name), pk: !!a.key }, t.name);
    if (!pkCols(t).length) notes.push(`${t.name} chưa có khoá chính.`);
    tableOf.set(e.id, t);
  }

  // 2. thực thể yếu: thêm khoá của thực thể chủ (lặp vì thực thể chủ có thể cũng là thực thể yếu)
  const usedRels = new Set<string>();
  let pending = m.entities.filter((e) => e.weak);
  for (let round = 0; pending.length && round <= m.entities.length; round++) {
    pending = pending.filter((w) => {
      const rel =
        m.rels.find((r) => r.identifying && r.ends.some((x) => x.entity === w.id)) ??
        m.rels.find((r) => r.ends.length === 2 && r.ends.some((x) => x.entity === w.id && x.card.max === 1 && x.card.min === 1));
      const ownerEnd = rel?.ends.find((x) => x.entity !== w.id);
      const owner = ownerEnd && tableOf.get(ownerEnd.entity);
      if (!rel || !owner) return true;
      const t: RelTable = { name: dn(w.name), cols: [], rule: `Thực thể yếu → quan hệ, khoá chính gồm khoá của ${owner.name} và khoá bộ phận` };
      for (const c of pkCols(owner)) addCol(t, { name: c.name, pk: true, fk: owner.name }, owner.name);
      for (const a of simpleAttrs(t.name, w.attrs)) addCol(t, { name: dn(a.name), pk: !!a.key }, t.name);
      for (const a of simpleAttrs(dn(rel.name), rel.attrs)) addCol(t, { name: dn(a.name), pk: false }, dn(rel.name));
      tableOf.set(w.id, t);
      usedRels.add(rel.id);
      return false;
    });
  }
  for (const w of pending) notes.push(`Không xác định được thực thể chủ của thực thể yếu ${dn(w.name)}, chưa chuyển được.`);

  // 3. mối kết hợp
  for (const r of m.rels) {
    if (usedRels.has(r.id)) continue;
    const ends = r.ends.filter((x) => tableOf.has(x.entity));
    if (ends.length !== r.ends.length || ends.length < 2) {
      notes.push(`Bỏ qua mối kết hợp ${dn(r.name)} vì thiếu thực thể ở một nhánh.`);
      continue;
    }
    const rn = dn(r.name);
    if (ends.length === 2 && (ends[0].card.max === 1 || ends[1].card.max === 1)) {
      const [a, b] = ends;
      // nhánh có max = 1 nhận khoá ngoại; nếu cả hai max = 1 thì ưu tiên nhánh tham gia bắt buộc (min = 1)
      const side = a.card.max === 1 && b.card.max === 1 ? (a.card.min === 1 ? a : b.card.min === 1 ? b : a) : a.card.max === 1 ? a : b;
      const other = side === a ? b : a;
      const t = tableOf.get(side.entity)!;
      const o = tableOf.get(other.entity)!;
      for (const c of pkCols(o)) addCol(t, { name: c.name, pk: false, fk: o.name }, rn);
      for (const a2 of simpleAttrs(rn, r.attrs)) addCol(t, { name: dn(a2.name), pk: false }, rn);
      const kind = a.card.max === 1 && b.card.max === 1 ? '1-1' : '1-n';
      t.rule += `; ${rn} (${kind}) → thêm khoá ngoại tham chiếu ${o.name}`;
    } else {
      const t: RelTable = {
        name: rn,
        cols: [],
        rule: ends.length === 2 ? `Mối kết hợp n-n → quan hệ mới, khoá chính gồm khoá của hai thực thể` : `Mối kết hợp ${ends.length} ngôi → quan hệ mới`,
      };
      for (const x of ends) {
        const o = tableOf.get(x.entity)!;
        for (const c of pkCols(o)) addCol(t, { name: c.name, pk: true, fk: o.name }, rn);
      }
      for (const a2 of simpleAttrs(rn, r.attrs)) addCol(t, { name: dn(a2.name), pk: false }, rn);
      if (ends.length > 2) notes.push(`${rn}: mối kết hợp ${ends.length} ngôi, khoá chính đang lấy khoá của mọi thực thể; xem lại theo bản số.`);
      extra.push(t);
    }
  }

  // 4. thuộc tính đa trị
  for (const e of m.entities) {
    const owner = tableOf.get(e.id);
    if (!owner) continue;
    for (const a of e.attrs.filter((x) => x.multi && !x.derived)) {
      const t: RelTable = { name: `${owner.name}_${dn(a.name)}`, cols: [], rule: `Thuộc tính đa trị → quan hệ mới gồm khoá của ${owner.name} và giá trị` };
      for (const c of pkCols(owner)) addCol(t, { name: c.name, pk: true, fk: owner.name }, owner.name);
      addCol(t, { name: dn(a.name), pk: true }, t.name);
      extra.push(t);
    }
  }

  const tables = m.entities.map((e) => tableOf.get(e.id)).filter((t): t is RelTable => !!t);
  return { tables: [...tables, ...extra], notes };
}

/* -------------------------------- chấm ----------------------------------- */

export interface ErCheck {
  ok: boolean;
  message: string;
}
export interface ErGrade {
  checks: ErCheck[];
  passed: number;
  total: number;
}

const sameCard = (a: Card, b: Card) => a.min === b.min && a.max === b.max;

function permutations<T>(xs: T[]): T[][] {
  if (xs.length <= 1) return [xs];
  return xs.flatMap((x, i) => permutations([...xs.slice(0, i), ...xs.slice(i + 1)]).map((p) => [x, ...p]));
}

/**
 * Ghép các nhánh của mối kết hợp trong đáp án với các nhánh của sinh viên (cùng thực thể),
 * chọn cách ghép có nhiều bản số đúng nhất (cần cho mối kết hợp đệ quy như GIAMSAT).
 */
function matchEnds(keyEnds: { entity: string; card: Card }[], stuEnds: ErEnd[]) {
  let best: { pairs: [Card, Card, string][]; good: number } | null = null;
  for (const perm of permutations(stuEnds)) {
    if (perm.some((s, i) => s.entity !== keyEnds[i].entity)) continue;
    const pairs = keyEnds.map((k, i) => [k.card, perm[i].card, k.entity] as [Card, Card, string]);
    const good = pairs.filter(([a, b]) => sameCard(a, b)).length;
    if (!best || good > best.good) best = { pairs, good };
  }
  return best;
}

function attrCheck(where: string, keyAttrs: ErAttr[], stuAttrs: ErAttr[], includeKeys: boolean): ErCheck {
  const problems: string[] = [];
  const used = new Set<ErAttr>();
  for (const ka of keyAttrs.filter((a) => includeKeys || !a.key)) {
    const sa = stuAttrs.find((s) => !used.has(s) && sameName(ka.name, s.name));
    if (!sa) {
      problems.push(`thiếu ${displayName(ka.name)}`);
      continue;
    }
    used.add(sa);
    if (!!ka.multi !== !!sa.multi) problems.push(`${sa.name} ${ka.multi ? 'phải' : 'không phải'} là thuộc tính đa trị`);
    if (!!ka.derived !== !!sa.derived) problems.push(`${sa.name} ${ka.derived ? 'phải' : 'không phải'} là thuộc tính dẫn xuất`);
  }
  const keyNames = keyAttrs.filter((a) => !includeKeys && a.key);
  const extra = stuAttrs.filter((s) => !used.has(s) && !(s.key && !includeKeys) && !keyNames.some((k) => sameName(k.name, s.name)));
  if (extra.length) problems.push(`thừa ${extra.map((s) => s.name || '(chưa đặt tên)').join(', ')}`);
  return { ok: problems.length === 0, message: problems.length ? `Thuộc tính của ${where}: ${problems.join('; ')}` : `Thuộc tính của ${where}` };
}

export function gradeEr(student: ErModel, key: ErModel): ErGrade {
  const checks: ErCheck[] = [];
  const map = new Map<string, ErEntity>(); // id thực thể đáp án -> thực thể sinh viên
  const usedE = new Set<string>();

  for (const ke of key.entities) {
    const se = student.entities.find((s) => !usedE.has(s.id) && sameName(ke.name, s.name));
    const kn = displayName(ke.name);
    if (!se) {
      checks.push({ ok: false, message: `Thiếu thực thể ${kn}` });
      continue;
    }
    usedE.add(se.id);
    map.set(ke.id, se);
    checks.push({ ok: true, message: `Thực thể ${kn}` });
    if (ke.weak || se.weak) {
      const ok = !!ke.weak === !!se.weak;
      checks.push({ ok, message: ok ? `${kn} là thực thể yếu` : `${kn} ${ke.weak ? 'phải là' : 'không phải là'} thực thể yếu` });
    }
    const kk = ke.attrs.filter((a) => a.key);
    const sk = se.attrs.filter((a) => a.key);
    const keyOk = kk.length === sk.length && kk.every((k) => sk.some((s) => sameName(k.name, s.name)));
    const label = ke.weak ? 'Khoá bộ phận' : 'Khoá';
    checks.push({
      ok: keyOk,
      message: keyOk ? `${label} của ${kn}` : `${label} của ${kn} chưa đúng (bạn chọn: ${sk.map((s) => s.name).join(', ') || 'chưa có'})`,
    });
    checks.push(attrCheck(kn, ke.attrs, se.attrs, false));
  }
  for (const se of student.entities) if (!usedE.has(se.id)) checks.push({ ok: false, message: `Thực thể thừa: ${se.name || '(chưa đặt tên)'}` });

  const usedR = new Set<string>();
  const sName = (id: string) => displayName(student.entities.find((e) => e.id === id)?.name ?? '?');
  for (const kr of key.rels) {
    const kn = displayName(kr.name);
    const mapped = kr.ends.map((e) => ({ entity: map.get(e.entity)?.id ?? '', card: e.card }));
    const between = kr.ends.map((e) => displayName(key.entities.find((x) => x.id === e.entity)?.name ?? '?')).join(' – ');
    if (mapped.some((e) => !e.entity)) {
      checks.push({ ok: false, message: `Chưa có mối kết hợp ${kn} (${between}) vì thiếu thực thể` });
      continue;
    }
    const cands = student.rels.filter((sr) => !usedR.has(sr.id) && sr.ends.length === mapped.length && matchEnds(mapped, sr.ends));
    const sr =
      cands.find((c) => sameName(kr.name, c.name)) ??
      [...cands].sort((a, b) => (matchEnds(mapped, b.ends)?.good ?? 0) - (matchEnds(mapped, a.ends)?.good ?? 0))[0];
    if (!sr) {
      checks.push({ ok: false, message: `Thiếu mối kết hợp ${kn} giữa ${between}` });
      continue;
    }
    usedR.add(sr.id);
    checks.push({ ok: true, message: `Mối kết hợp ${kn} giữa ${between}${sameName(kr.name, sr.name) ? '' : ` (bạn đặt tên ${sr.name})`}` });
    const best = matchEnds(mapped, sr.ends)!;
    const wrong = best.pairs.filter(([a, b]) => !sameCard(a, b)).map(([, b, id]) => `${sName(id)} ${formatCard(b)}`);
    checks.push({ ok: wrong.length === 0, message: wrong.length ? `Bản số trong ${kn} chưa đúng ở nhánh ${wrong.join(', ')}` : `Bản số trong ${kn}` });
    if (kr.identifying || sr.identifying)
      checks.push({ ok: !!kr.identifying === !!sr.identifying, message: kr.identifying && sr.identifying ? `${kn} là mối kết hợp định danh` : `${kn} ${kr.identifying ? 'phải là' : 'không phải là'} mối kết hợp định danh` });
    if (kr.attrs.length || sr.attrs.length) checks.push(attrCheck(`mối kết hợp ${kn}`, kr.attrs, sr.attrs, true));
  }
  for (const sr of student.rels)
    if (!usedR.has(sr.id)) checks.push({ ok: false, message: `Mối kết hợp thừa: ${sr.name || '(chưa đặt tên)'} (${sr.ends.map((e) => sName(e.entity)).join(' – ')})` });

  const passed = checks.filter((c) => c.ok).length;
  return { checks, passed, total: checks.length };
}
