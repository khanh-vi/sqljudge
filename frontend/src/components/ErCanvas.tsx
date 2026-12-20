'use client';

import * as React from 'react';
import { Maximize, Minus, Plus } from 'lucide-react';
import {
  displayName,
  formatCard,
  type Card,
  type ErAttr,
  type ErEntity,
  type ErModel,
} from '@/lib/er';
import { nameOf, type ErNameTarget, type ErTarget } from '@/lib/er-edit';

export type ErSelection = { kind: 'entity' | 'rel'; id: string } | null;

/** Bốn bản số có thể chọn khi bấm vào bản số trên bảng vẽ. */
const CARDS: Card[] = [
  { min: 0, max: 1 },
  { min: 1, max: 1 },
  { min: 0, max: 'n' },
  { min: 1, max: 'n' },
];

const ENT_H = 40;
const REL_H = 58;
const entW = (name: string) => Math.max(104, name.length * 8.5 + 28);
const relW = (name: string) => Math.max(100, name.length * 8.5 + 44);
const attrRx = (name: string) => Math.max(30, name.length * 4 + 14);

/**
 * Chọn góc đặt thuộc tính quanh một hình: né các hướng có đường nối (avoid) và giãn đều nhau.
 * Thử 36 hướng, mỗi lần lấy hướng xa đường nối và xa thuộc tính đã đặt nhất; hoà thì ưu tiên phía trên.
 */
function attrSpots(cx: number, cy: number, n: number, rx: number, ry: number, avoid: number[]) {
  const TWO_PI = 2 * Math.PI;
  const gap = (a: number, b: number) => {
    const d = Math.abs(a - b) % TWO_PI;
    return d > Math.PI ? TWO_PI - d : d;
  };
  const cands = Array.from({ length: 36 }, (_, i) => -Math.PI / 2 + (TWO_PI * i) / 36);
  const chosen: number[] = [];
  for (let k = 0; k < n; k++) {
    let best = cands[0];
    let bestScore = -1;
    for (const c of cands) {
      if (chosen.includes(c)) continue;
      const toLink = avoid.length ? Math.min(...avoid.map((a) => gap(a, c))) : Math.PI;
      const toAttr = chosen.length ? Math.min(...chosen.map((a) => gap(a, c))) : Math.PI;
      const score = Math.min(toLink * 1.4, toAttr) - gap(c, -Math.PI / 2) * 0.01;
      if (score > bestScore) {
        bestScore = score;
        best = c;
      }
    }
    chosen.push(best);
  }
  return chosen.map((a) => ({ x: cx + rx * Math.cos(a), y: cy + ry * Math.sin(a) }));
}

export function ErCanvas({
  model,
  sel = null,
  readOnly = false,
  onSelect,
  onMoveStart,
  onMove,
  onMoveEnd,
  onAddEntity,
  onConnect,
  onRename,
  onSetCard,
  editRequest = null,
}: {
  model: ErModel;
  sel?: ErSelection;
  readOnly?: boolean;
  onSelect?: (s: ErSelection) => void;
  onMoveStart?: () => void;
  onMove?: (s: NonNullable<ErSelection>, x: number, y: number) => void;
  onMoveEnd?: () => void;
  /** Nhấp đúp nền: thêm thực thể tại vị trí đó (toạ độ sơ đồ). */
  onAddEntity?: (pos?: { x: number; y: number }) => void;
  /** Kéo nút nối của `from` thả vào `to`. */
  onConnect?: (from: ErTarget, to: ErTarget) => void;
  /** Đổi tên ngay trên bảng vẽ (nhấp đúp, hoặc Enter / F2 khi đang chọn). */
  onRename?: (t: ErNameTarget, name: string) => void;
  /** Chọn bản số cho nhánh thứ `end` của mối kết hợp, khi bấm vào bản số trên đường nối. */
  onSetCard?: (rel: string, end: number, card: Card) => void;
  /** Mở ô đặt tên cho một hình từ bên ngoài, ví dụ hình vừa tạo. Đổi `seq` để mở lại. */
  editRequest?: { target: ErNameTarget; seq: number } | null;
}) {
  const svgRef = React.useRef<SVGSVGElement>(null);
  const drag = React.useRef<{ s: NonNullable<ErSelection>; dx: number; dy: number; moved: boolean } | null>(null);
  const canEdit = !readOnly && !!onRename;
  const canLink = !readOnly && !!onConnect;
  const canCard = !readOnly && !!onSetCard;

  /* --- đổi tên tại chỗ --- */
  const lastDown = React.useRef<{ key: string; time: number } | null>(null);
  const [editing, setEditing] = React.useState<{ target: ErNameTarget; value: string } | null>(null);
  // Ref để Enter / Esc rồi blur (khi ô nhập biến mất) không ghi tên hai lần hay ghi sau khi đã huỷ.
  const editRef = React.useRef<{ target: ErNameTarget; value: string } | null>(null);
  const setEdit = (e: { target: ErNameTarget; value: string } | null) => {
    lastDown.current = null;
    editRef.current = e;
    setEditing(e);
  };
  const startEdit = React.useCallback(
    (t: ErNameTarget) => {
      if (!canEdit) return;
      const value = nameOf(model, t);
      if (value === undefined) return;
      editRef.current = { target: t, value };
      lastDown.current = null; // lần nhấn sau khi đổi tên không tính là nhấp đúp
      setEditing(editRef.current);
    },
    [canEdit, model],
  );
  const commitEdit = () => {
    const e = editRef.current;
    if (!e) return;
    setEdit(null);
    onRename?.(e.target, e.value);
  };
  // Focus sau khi vẽ xong (không dùng autoFocus): ô nhập mở ngay trong lúc nhấn chuột,
  // focus sớm quá thì trình duyệt có thể chuyển focus đi và ô nhập tự đóng.
  const inputRef = React.useRef<HTMLInputElement>(null);
  const editKey = editing ? JSON.stringify(editing.target) : '';
  React.useEffect(() => {
    if (!editKey) return;
    const t = window.setTimeout(() => {
      inputRef.current?.focus();
      inputRef.current?.select();
    }, 0);
    return () => window.clearTimeout(t);
  }, [editKey]);
  const handledSeq = React.useRef(0);
  React.useEffect(() => {
    if (editRequest && editRequest.seq !== handledSeq.current) {
      handledSeq.current = editRequest.seq;
      startEdit(editRequest.target);
    }
  }, [editRequest, startEdit]);
  React.useEffect(() => {
    if (!canEdit || !sel) return;
    const onKey = (ev: KeyboardEvent) => {
      const t = ev.target;
      if (t instanceof HTMLElement && t.closest('input, textarea, select, button')) return;
      if (ev.key === 'Enter' || ev.key === 'F2') {
        ev.preventDefault();
        startEdit(sel);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [canEdit, sel, startEdit]);

  /* --- nhấp đúp: tự nhận từ hai lần nhấn liên tiếp, vì khi kéo đã giữ con trỏ (pointer capture)
     nên sự kiện dblclick có thể rơi vào nền thay vì vào hình --- */
  const isDouble = (key: string) => {
    const now = Date.now();
    const prev = lastDown.current;
    lastDown.current = { key, time: now };
    if (prev && prev.key === key && now - prev.time < 400) {
      lastDown.current = null;
      return true;
    }
    return false;
  };

  /* --- bấm vào bản số để đổi --- */
  const [cardMenu, setCardMenu] = React.useState<{ rel: string; end: number; x: number; y: number } | null>(null);
  React.useEffect(() => {
    if (!cardMenu) return;
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape') setCardMenu(null);
    };
    const onDown = (ev: PointerEvent) => {
      if (!(ev.target instanceof Element && ev.target.closest('.er-card-menu'))) setCardMenu(null);
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('pointerdown', onDown, true);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('pointerdown', onDown, true);
    };
  }, [cardMenu]);
  const menuRel = cardMenu ? model.rels.find((r) => r.id === cardMenu.rel) : undefined;
  const menuEnd = cardMenu ? menuRel?.ends[cardMenu.end] : undefined;

  /* --- kéo nút ⊕ để nối --- */
  const [link, setLink] = React.useState<{ from: ErTarget; x: number; y: number; to: ErTarget | null } | null>(null);
  React.useEffect(() => {
    if (!link) return;
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape') setLink(null);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [link]);

  const nodes = [...model.entities, ...model.rels];
  const width = Math.max(1000, ...nodes.map((n) => n.x + 260));
  const height = Math.max(640, ...nodes.map((n) => n.y + 200));

  /* --- phóng to / thu nhỏ: đổi kích thước svg, giữ viewBox; tọa độ kéo thả đi qua getScreenCTM nên vẫn đúng --- */
  const wrapRef = React.useRef<HTMLDivElement>(null);
  const [zoom, setZoom] = React.useState(1);
  const zoomRef = React.useRef(1);
  const zoomAt = React.useCallback((target: number, cx?: number, cy?: number) => {
    const el = wrapRef.current;
    const z1 = zoomRef.current;
    const z2 = Math.min(2, Math.max(0.3, Math.round(target * 100) / 100));
    if (!el || z2 === z1) return;
    const mx = cx ?? el.clientWidth / 2;
    const my = cy ?? el.clientHeight / 2;
    const sx = (el.scrollLeft + mx) / z1;
    const sy = (el.scrollTop + my) / z1;
    zoomRef.current = z2;
    setZoom(z2);
    requestAnimationFrame(() => {
      el.scrollLeft = sx * z2 - mx;
      el.scrollTop = sy * z2 - my;
    });
  }, []);
  const fit = () => {
    const el = wrapRef.current;
    if (!el || nodes.length === 0) return zoomAt(1);
    const w = Math.max(...nodes.map((n) => n.x)) + 220;
    const h = Math.max(...nodes.map((n) => n.y)) + 150;
    zoomAt(Math.min(el.clientWidth / w, el.clientHeight / h, 1.5));
    requestAnimationFrame(() => el.scrollTo({ left: 0, top: 0 }));
  };
  React.useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const onWheel = (ev: WheelEvent) => {
      if (!ev.ctrlKey && !ev.metaKey) return;
      ev.preventDefault();
      const r = el.getBoundingClientRect();
      zoomAt(zoomRef.current * (ev.deltaY < 0 ? 1.1 : 1 / 1.1), ev.clientX - r.left, ev.clientY - r.top);
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [zoomAt]);

  const toSvg = (ev: React.PointerEvent) => {
    const svg = svgRef.current!;
    const pt = svg.createSVGPoint();
    pt.x = ev.clientX;
    pt.y = ev.clientY;
    const p = pt.matrixTransform(svg.getScreenCTM()!.inverse());
    return { x: p.x, y: p.y };
  };
  const startDrag = (ev: React.PointerEvent, s: NonNullable<ErSelection>, x: number, y: number) => {
    if (readOnly) return;
    ev.stopPropagation();
    const p = toSvg(ev);
    drag.current = { s, dx: p.x - x, dy: p.y - y, moved: false };
    onMoveStart?.();
    try {
      svgRef.current?.setPointerCapture(ev.pointerId);
    } catch {
      /* trình duyệt không cho giữ con trỏ: vẫn kéo được khi chuột còn trong khung */
    }
    onSelect?.(s);
  };
  const onNodeDown = (ev: React.PointerEvent, s: NonNullable<ErSelection>, x: number, y: number) => {
    if (readOnly) return;
    if (canEdit && isDouble(`${s.kind}:${s.id}`)) {
      ev.stopPropagation();
      ev.preventDefault(); // không để mousedown kéo focus khỏi ô nhập vừa mở
      onSelect?.(s);
      startEdit(s);
      return;
    }
    startDrag(ev, s, x, y);
  };
  const onAttrDown = (ev: React.PointerEvent, owner: ErTarget, index: number) => {
    if (readOnly) return;
    ev.stopPropagation();
    onSelect?.(owner);
    if (isDouble(`attr:${owner.id}:${index}`)) {
      ev.preventDefault();
      startEdit({ kind: 'attr', owner: owner.id, index });
    }
  };
  const startLink = (ev: React.PointerEvent, from: ErTarget) => {
    if (!canLink) return;
    ev.stopPropagation();
    ev.preventDefault();
    const p = toSvg(ev);
    setLink({ from, x: p.x, y: p.y, to: null });
    onSelect?.(from);
    try {
      svgRef.current?.setPointerCapture(ev.pointerId);
    } catch {
      /* như khi kéo hình */
    }
  };
  /** Hình nằm dưới điểm p (mối kết hợp vẽ đè lên thực thể nên xét trước). */
  const hitTest = (p: { x: number; y: number }): ErTarget | null => {
    for (const r of [...model.rels].reverse()) {
      const hw = relW(displayName(r.name) || '?') / 2;
      if (Math.abs(p.x - r.x) / hw + Math.abs(p.y - r.y) / (REL_H / 2) <= 1.05) return { kind: 'rel', id: r.id };
    }
    for (const e of [...model.entities].reverse()) {
      const hw = entW(displayName(e.name) || '?') / 2;
      if (Math.abs(p.x - e.x) <= hw + 4 && Math.abs(p.y - e.y) <= ENT_H / 2 + 4) return { kind: 'entity', id: e.id };
    }
    return null;
  };
  const onPointerMove = (ev: React.PointerEvent) => {
    if (readOnly) return;
    if (link) {
      const p = toSvg(ev);
      let to = hitTest(p);
      if (to && to.kind === 'rel' && link.from.kind === 'rel') to = null;
      setLink({ ...link, x: p.x, y: p.y, to });
      return;
    }
    const d = drag.current;
    if (!d) return;
    const p = toSvg(ev);
    d.moved = true;
    onMove?.(d.s, Math.max(40, Math.round(p.x - d.dx)), Math.max(30, Math.round(p.y - d.dy)));
  };
  const onPointerUp = () => {
    if (readOnly) return;
    if (link) {
      if (link.to) onConnect?.(link.from, link.to);
      setLink(null);
      return;
    }
    if (drag.current) onMoveEnd?.();
    drag.current = null;
  };
  const onPointerCancel = () => {
    setLink(null);
    if (drag.current) onMoveEnd?.();
    drag.current = null;
  };

  const entById = new Map(model.entities.map((e) => [e.id, e]));
  const isSel = (kind: 'entity' | 'rel', id: string) => !readOnly && sel?.kind === kind && sel.id === id;
  const isTarget = (kind: 'entity' | 'rel', id: string) => link?.to?.kind === kind && link.to.id === id;
  const nodeClass = (kind: 'entity' | 'rel', id: string) =>
    `er-node er-${kind === 'entity' ? 'entity' : 'rel'}${isSel(kind, id) ? ' selected' : ''}${isTarget(kind, id) ? ' link-target' : ''}`;
  const linkFrom = link
    ? link.from.kind === 'entity'
      ? model.entities.find((e) => e.id === link.from.id)
      : model.rels.find((r) => r.id === link.from.id)
    : undefined;

  /** Nút ⊕ ở cạnh phải hình: kéo sang hình khác để nối. */
  const handle = (s: ErTarget, w: number, h: number) =>
    canLink && (
      <g className="er-handle" transform={`translate(${w + 3},${h / 2})`} onPointerDown={(ev) => startLink(ev, s)}>
        <title>{s.kind === 'entity' ? 'Kéo sang thực thể khác để nối (thả vào chính nó: mối kết hợp đệ quy)' : 'Kéo sang thực thể để thêm nhánh'}</title>
        <circle r={9} />
        <path d="M-4 0H4M0 -4V4" />
      </g>
    );

  /** Ô nhập tên đặt giữa (cx, cy) trong toạ độ sơ đồ; phóng to thu nhỏ theo viewBox. */
  const inlineEditor = (cx: number, cy: number, w: number) =>
    editing && (
      <foreignObject x={cx - w / 2} y={cy - 15} width={w} height={30} className="er-inline">
        <input
          ref={inputRef}
          className="er-inline-input"
          value={editing.value}
          spellCheck={false}
          aria-label="Đổi tên"
          onChange={(ev) => setEdit({ ...editing, value: ev.target.value })}
          onPointerDown={(ev) => ev.stopPropagation()}
          onKeyDown={(ev) => {
            ev.stopPropagation();
            if (ev.key === 'Enter') {
              ev.preventDefault();
              commitEdit();
            } else if (ev.key === 'Escape') {
              ev.preventDefault();
              setEdit(null);
            }
          }}
          onBlur={commitEdit}
        />
      </foreignObject>
    );
  const editingNode =
    editing && editing.target.kind !== 'attr'
      ? editing.target.kind === 'entity'
        ? model.entities.find((e) => e.id === (editing.target as ErTarget).id)
        : model.rels.find((r) => r.id === (editing.target as ErTarget).id)
      : undefined;
  const editingAttr = editing && editing.target.kind === 'attr' ? editing.target : null;

  return (
    <div className="er-canvas-wrap">
      <div className="er-canvas" ref={wrapRef}>
        <svg
          ref={svgRef}
          width={Math.round(width * zoom)}
          height={Math.round(height * zoom)}
          viewBox={`0 0 ${width} ${height}`}
          className={`${canEdit ? 'editable' : ''}${link ? ' linking' : ''}`}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerCancel}
          onPointerDown={(ev) => {
            if (readOnly) return;
            onSelect?.(null);
            if (ev.target === svgRef.current && isDouble('nen') && onAddEntity) {
              ev.preventDefault();
              const p = toSvg(ev);
              onAddEntity({ x: Math.max(80, Math.round(p.x)), y: Math.max(40, Math.round(p.y)) });
            }
          }}
          role="img"
          aria-label="Sơ đồ ER"
        >
          {/* đường nối mối kết hợp – thực thể và bản số */}
          {model.rels.map((r) =>
            r.ends.map((end, i) => {
              const e = entById.get(end.entity);
              if (!e) return null;
              const same = r.ends.filter((x) => x.entity === end.entity);
              const k = same.indexOf(end);
              const dx = r.x - e.x;
              const dy = r.y - e.y;
              const len = Math.hypot(dx, dy) || 1;
              const ux = dx / len;
              const uy = dy / len;
              const off = (k - (same.length - 1) / 2) * 34;
              const px = -uy * off;
              const py = ux * off;
              const hw = entW(displayName(e.name)) / 2;
              const t = Math.min(hw / Math.max(Math.abs(ux), 1e-6), ENT_H / 2 / Math.max(Math.abs(uy), 1e-6)) + 24;
              const lx = e.x + px + ux * t - uy * 11;
              const ly = e.y + py + uy * t + ux * 11;
              return (
                <g key={`${r.id}-${i}`} className="er-link">
                  <line x1={e.x + px} y1={e.y + py} x2={r.x + px * 0.4} y2={r.y + py * 0.4} />
                  {canCard ? (
                    <g
                      className="er-card-btn"
                      onPointerDown={(ev) => {
                        ev.stopPropagation();
                        onSelect?.({ kind: 'rel', id: r.id });
                        setCardMenu({ rel: r.id, end: i, x: lx, y: ly });
                      }}
                    >
                      <title>{`Bấm để đổi bản số của ${displayName(e.name)} trong ${displayName(r.name)}`}</title>
                      <rect x={lx - 23} y={ly - 11} width={46} height={21} rx={6} />
                      <text x={lx} y={ly} className="er-card" textAnchor="middle" dominantBaseline="middle">
                        {formatCard(end.card)}
                      </text>
                    </g>
                  ) : (
                    <text x={lx} y={ly} className="er-card" textAnchor="middle" dominantBaseline="middle">
                      {formatCard(end.card)}
                    </text>
                  )}
                </g>
              );
            }),
          )}

          {/* thuộc tính */}
          {model.entities.map((e) => {
            const avoid = model.rels.flatMap((r) =>
              r.ends.filter((x) => x.entity === e.id).map(() => Math.atan2(r.y - e.y, r.x - e.x)),
            );
            return (
              <Attrs
                key={e.id}
                owner={{ kind: 'entity', id: e.id }}
                onAttrDown={canEdit ? onAttrDown : undefined}
                editIndex={editingAttr?.owner === e.id ? editingAttr.index : -1}
                renderEditor={inlineEditor}
                attrs={e.attrs}
                cx={e.x}
                cy={e.y}
                rx={Math.max(125, entW(displayName(e.name)) / 2 + 60)}
                ry={82}
                avoid={avoid}
                weak={!!e.weak}
              />
            );
          })}
          {model.rels.map((r) => {
            const avoid = r.ends
              .map((x) => entById.get(x.entity))
              .filter((e): e is ErEntity => !!e)
              .map((e) => Math.atan2(e.y - r.y, e.x - r.x));
            return (
              <Attrs
                key={r.id}
                owner={{ kind: 'rel', id: r.id }}
                onAttrDown={canEdit ? onAttrDown : undefined}
                editIndex={editingAttr?.owner === r.id ? editingAttr.index : -1}
                renderEditor={inlineEditor}
                attrs={r.attrs} cx={r.x} cy={r.y} rx={115}
                ry={70}
                avoid={avoid}
                weak={false}
              />
            );
          })}

          {/* đường nối tạm khi đang kéo nút ⊕ */}
          {link && linkFrom && (
            <line
              className="er-link-preview"
              x1={linkFrom.x}
              y1={linkFrom.y}
              x2={link.to ? (link.to.kind === 'entity' ? model.entities : model.rels).find((n) => n.id === link.to!.id)?.x ?? link.x : link.x}
              y2={link.to ? (link.to.kind === 'entity' ? model.entities : model.rels).find((n) => n.id === link.to!.id)?.y ?? link.y : link.y}
            />
          )}

          {/* thực thể */}
          {model.entities.map((e) => {
            const name = displayName(e.name) || '?';
            const w = entW(name);
            return (
              <g
                key={e.id}
                className={nodeClass('entity', e.id)}
                style={readOnly ? { cursor: 'default' } : undefined}
                transform={`translate(${e.x - w / 2},${e.y - ENT_H / 2})`}
                onPointerDown={(ev) => onNodeDown(ev, { kind: 'entity', id: e.id }, e.x, e.y)}
              >
                <rect width={w} height={ENT_H} rx={3} />
                {e.weak && <rect x={4} y={4} width={w - 8} height={ENT_H - 8} rx={2} />}
                <text x={w / 2} y={ENT_H / 2} textAnchor="middle" dominantBaseline="central">
                  {name}
                </text>
                {handle({ kind: 'entity', id: e.id }, w, ENT_H)}
              </g>
            );
          })}

          {/* mối kết hợp */}
          {model.rels.map((r) => {
            const name = displayName(r.name) || '?';
            const w = relW(name);
            const pts = (inset: number) =>
              `${w / 2},${inset} ${w - inset * 1.7},${REL_H / 2} ${w / 2},${REL_H - inset} ${inset * 1.7},${REL_H / 2}`;
            return (
              <g
                key={r.id}
                className={nodeClass('rel', r.id)}
                style={readOnly ? { cursor: 'default' } : undefined}
                transform={`translate(${r.x - w / 2},${r.y - REL_H / 2})`}
                onPointerDown={(ev) => onNodeDown(ev, { kind: 'rel', id: r.id }, r.x, r.y)}
              >
                <polygon points={pts(0)} />
                {r.identifying && <polygon points={pts(6)} />}
                <text x={w / 2} y={REL_H / 2} textAnchor="middle" dominantBaseline="central">
                  {name}
                </text>
                {handle({ kind: 'rel', id: r.id }, w, REL_H)}
              </g>
            );
          })}

          {cardMenu && menuRel && menuEnd && (
            <foreignObject x={Math.max(4, cardMenu.x - 104)} y={cardMenu.y + 13} width={208} height={38} className="er-inline">
              <div className="er-card-menu" role="menu" aria-label="Chọn bản số" onPointerDown={(ev) => ev.stopPropagation()}>
                {CARDS.map((c) => {
                  const on = c.min === menuEnd.card.min && c.max === menuEnd.card.max;
                  return (
                    <button
                      key={formatCard(c)}
                      type="button"
                      role="menuitemradio"
                      aria-checked={on}
                      className={on ? 'on' : undefined}
                      onClick={() => {
                        onSetCard?.(cardMenu.rel, cardMenu.end, c);
                        setCardMenu(null);
                      }}
                    >
                      {formatCard(c)}
                    </button>
                  );
                })}
              </div>
            </foreignObject>
          )}

          {editingNode &&
            inlineEditor(
              editingNode.x,
              editingNode.y,
              Math.max(150, editing!.target.kind === 'entity' ? entW(displayName(editingNode.name)) : relW(displayName(editingNode.name))),
            )}
        </svg>
      </div>
      <div className="er-zoom" role="group" aria-label="Phóng to, thu nhỏ">
        <button type="button" onClick={() => zoomAt(zoomRef.current / 1.2)} disabled={zoom <= 0.3} title="Thu nhỏ" aria-label="Thu nhỏ">
          <Minus />
        </button>
        <button type="button" className="er-zoom-pct" onClick={() => zoomAt(1)} title="Về 100%">
          {Math.round(zoom * 100)}%
        </button>
        <button type="button" onClick={() => zoomAt(zoomRef.current * 1.2)} disabled={zoom >= 2} title="Phóng to" aria-label="Phóng to">
          <Plus />
        </button>
        <button type="button" onClick={fit} title="Vừa khung: thấy toàn bộ sơ đồ" aria-label="Vừa khung">
          <Maximize />
        </button>
      </div>
    </div>
  );
}

function Attrs({
  owner,
  attrs,
  cx,
  cy,
  rx,
  ry,
  avoid,
  weak,
  onAttrDown,
  editIndex = -1,
  renderEditor,
}: {
  owner: ErTarget;
  attrs: ErAttr[];
  cx: number;
  cy: number;
  rx: number;
  ry: number;
  avoid: number[];
  weak: boolean;
  onAttrDown?: (ev: React.PointerEvent, owner: ErTarget, index: number) => void;
  editIndex?: number;
  renderEditor?: (cx: number, cy: number, w: number) => React.ReactNode;
}) {
  const spots = attrSpots(cx, cy, attrs.length, rx, ry, avoid);
  return (
    <g className="er-attrs">
      {attrs.map((a, i) => {
        const { x, y } = spots[i];
        const name = displayName(a.name) || '?';
        const arx = attrRx(name);
        const tw = name.length * 7.2;
        return (
          <g key={`${owner.id}-${i}`} className={`er-attr${a.derived ? ' derived' : ''}`}>
            <line x1={cx} y1={cy} x2={x} y2={y} />
            <ellipse className="er-attr-hit" cx={x} cy={y} rx={arx} ry={15} onPointerDown={onAttrDown && ((ev) => onAttrDown(ev, owner, i))} />
            {a.multi && <ellipse cx={x} cy={y} rx={arx - 4} ry={11} />}
            <text x={x} y={y} textAnchor="middle" dominantBaseline="central">
              {name}
            </text>
            {a.key && <line className={`er-key${weak ? ' partial' : ''}`} x1={x - tw / 2} y1={y + 8} x2={x + tw / 2} y2={y + 8} />}
            {i === editIndex && renderEditor?.(x, y, Math.max(120, arx * 2))}
          </g>
        );
      })}
    </g>
  );
}
