/**
 * Các thao tác sửa sơ đồ ER từ bảng vẽ: nối hai hình, đổi tên hình hoặc thuộc tính.
 * Hàm thuần, không đụng tới giao diện, để kiểm thử được (tests/er-edit.test.ts).
 */
import type { ErModel, ErRel } from './er';

/** Một hình trên bảng vẽ. */
export type ErTarget = { kind: 'entity'; id: string } | { kind: 'rel'; id: string };
/** Thứ có tên sửa được: một hình, hoặc thuộc tính thứ `index` của hình `owner`. */
export type ErNameTarget = ErTarget | { kind: 'attr'; owner: string; index: number };

export const nextId = (prefix: string, ids: string[]) => {
  let n = ids.length + 1;
  while (ids.includes(`${prefix}${n}`)) n++;
  return `${prefix}${n}`;
};

/** Tên mặc định chưa trùng: MKH1, MKH2… */
export const freshName = (prefix: string, names: string[]) => {
  let n = names.length + 1;
  while (names.includes(`${prefix}${n}`)) n++;
  return `${prefix}${n}`;
};

export interface ConnectResult {
  model: ErModel;
  /** Hình nên được chọn sau khi nối. */
  sel: ErTarget;
  /** Mối kết hợp vừa tạo (để mở ô đặt tên ngay); không có nếu chỉ thêm nhánh. */
  created?: ErTarget;
}

/**
 * Kéo từ `from` thả vào `to`:
 * - thực thể → thực thể: tạo mối kết hợp hai ngôi (thả vào chính nó: mối kết hợp đệ quy);
 * - thực thể → mối kết hợp, hoặc ngược lại: thêm một nhánh nối thực thể vào mối kết hợp.
 * Trả `null` khi không nối được (hai mối kết hợp, hình không còn, nhánh đã có).
 */
export function connect(m: ErModel, from: ErTarget, to: ErTarget): ConnectResult | null {
  if (from.kind === 'rel' && to.kind === 'rel') return null;

  if (from.kind === 'entity' && to.kind === 'entity') {
    const a = m.entities.find((e) => e.id === from.id);
    const b = m.entities.find((e) => e.id === to.id);
    if (!a || !b) return null;
    const id = nextId('r', m.rels.map((r) => r.id));
    const self = a === b;
    const rel: ErRel = {
      id,
      name: freshName('MKH', m.rels.map((r) => r.name)),
      ends: [
        { entity: a.id, card: { min: 0, max: 'n' } },
        { entity: b.id, card: { min: 0, max: 'n' } },
      ],
      attrs: [],
      x: Math.round((a.x + b.x) / 2 + (self ? 150 : 0)),
      y: Math.round((a.y + b.y) / 2 + (self ? 110 : 0)),
    };
    const target: ErTarget = { kind: 'rel', id };
    return { model: { ...m, rels: [...m.rels, rel] }, sel: target, created: target };
  }

  const entityId = from.kind === 'entity' ? from.id : to.id;
  const relId = from.kind === 'rel' ? from.id : to.id;
  const rel = m.rels.find((r) => r.id === relId);
  if (!rel || !m.entities.some((e) => e.id === entityId)) return null;
  if (rel.ends.some((x) => x.entity === entityId)) return null;
  const next: ErRel = { ...rel, ends: [...rel.ends, { entity: entityId, card: { min: 0, max: 'n' } }] };
  return {
    model: { ...m, rels: m.rels.map((r) => (r.id === relId ? next : r)) },
    sel: { kind: 'rel', id: relId },
  };
}

/** Tên hiện tại của thứ cần sửa (chuỗi gốc, kể cả tên thay thế ngăn bởi `|`). */
export function nameOf(m: ErModel, t: ErNameTarget): string | undefined {
  if (t.kind === 'entity') return m.entities.find((e) => e.id === t.id)?.name;
  if (t.kind === 'rel') return m.rels.find((r) => r.id === t.id)?.name;
  const owner = m.entities.find((e) => e.id === t.owner) ?? m.rels.find((r) => r.id === t.owner);
  return owner?.attrs[t.index]?.name;
}

/**
 * Đổi tên. Viết hoa như ô sửa ở khung bên phải, bỏ khoảng trắng hai đầu.
 * Tên rỗng hoặc không đổi thì trả lại đúng `m` (không ghi lịch sử hoàn tác).
 */
export function rename(m: ErModel, t: ErNameTarget, raw: string): ErModel {
  const name = raw.trim().toUpperCase();
  const old = nameOf(m, t);
  if (!name || old === undefined || name === old) return m;
  if (t.kind === 'entity') return { ...m, entities: m.entities.map((e) => (e.id === t.id ? { ...e, name } : e)) };
  if (t.kind === 'rel') return { ...m, rels: m.rels.map((r) => (r.id === t.id ? { ...r, name } : r)) };
  const fix = <T extends { id: string; attrs: ErModel['entities'][number]['attrs'] }>(o: T): T =>
    o.id === t.owner ? { ...o, attrs: o.attrs.map((a, i) => (i === t.index ? { ...a, name } : a)) } : o;
  return { entities: m.entities.map(fix), rels: m.rels.map(fix) };
}
