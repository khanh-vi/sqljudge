'use client';

import * as React from 'react';
import { Maximize, Minus, Plus } from 'lucide-react';
import {
  displayName,
  formatCard,
  type ErAttr,
  type ErEntity,
  type ErModel,
} from '@/lib/er';

export type ErSelection = { kind: 'entity' | 'rel'; id: string } | null;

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
}: {
  model: ErModel;
  sel?: ErSelection;
  readOnly?: boolean;
  onSelect?: (s: ErSelection) => void;
  onMoveStart?: () => void;
  onMove?: (s: NonNullable<ErSelection>, x: number, y: number) => void;
  onMoveEnd?: () => void;
  onAddEntity?: () => void;
}) {
  const svgRef = React.useRef<SVGSVGElement>(null);
  const drag = React.useRef<{ s: NonNullable<ErSelection>; dx: number; dy: number; moved: boolean } | null>(null);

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
  const onPointerMove = (ev: React.PointerEvent) => {
    if (readOnly) return;
    const d = drag.current;
    if (!d) return;
    const p = toSvg(ev);
    d.moved = true;
    onMove?.(d.s, Math.max(40, Math.round(p.x - d.dx)), Math.max(30, Math.round(p.y - d.dy)));
  };
  const onPointerUp = () => {
    if (readOnly) return;
    if (drag.current) onMoveEnd?.();
    drag.current = null;
  };

  const entById = new Map(model.entities.map((e) => [e.id, e]));
  const isSel = (kind: 'entity' | 'rel', id: string) => !readOnly && sel?.kind === kind && sel.id === id;

  return (
    <div className="er-canvas-wrap">
      <div className="er-canvas" ref={wrapRef}>
        <svg
          ref={svgRef}
          width={Math.round(width * zoom)}
          height={Math.round(height * zoom)}
          viewBox={`0 0 ${width} ${height}`}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerDown={() => {
            if (!readOnly) onSelect?.(null);
          }}
          onDoubleClick={(ev) => {
            if (!readOnly && ev.target === svgRef.current) onAddEntity?.();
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
                  <text x={lx} y={ly} className="er-card" textAnchor="middle" dominantBaseline="middle">
                    {formatCard(end.card)}
                  </text>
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
                owner={e.id}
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
            return <Attrs key={r.id} owner={r.id} attrs={r.attrs} cx={r.x} cy={r.y} rx={115} ry={70} avoid={avoid} weak={false} />;
          })}

          {/* thực thể */}
          {model.entities.map((e) => {
            const name = displayName(e.name) || '?';
            const w = entW(name);
            return (
              <g
                key={e.id}
                className={`er-node er-entity${isSel('entity', e.id) ? ' selected' : ''}`}
                style={readOnly ? { cursor: 'default' } : undefined}
                transform={`translate(${e.x - w / 2},${e.y - ENT_H / 2})`}
                onPointerDown={(ev) => startDrag(ev, { kind: 'entity', id: e.id }, e.x, e.y)}
              >
                <rect width={w} height={ENT_H} rx={3} />
                {e.weak && <rect x={4} y={4} width={w - 8} height={ENT_H - 8} rx={2} />}
                <text x={w / 2} y={ENT_H / 2} textAnchor="middle" dominantBaseline="central">
                  {name}
                </text>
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
                className={`er-node er-rel${isSel('rel', r.id) ? ' selected' : ''}`}
                style={readOnly ? { cursor: 'default' } : undefined}
                transform={`translate(${r.x - w / 2},${r.y - REL_H / 2})`}
                onPointerDown={(ev) => startDrag(ev, { kind: 'rel', id: r.id }, r.x, r.y)}
              >
                <polygon points={pts(0)} />
                {r.identifying && <polygon points={pts(6)} />}
                <text x={w / 2} y={REL_H / 2} textAnchor="middle" dominantBaseline="central">
                  {name}
                </text>
              </g>
            );
          })}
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
}: {
  owner: string;
  attrs: ErAttr[];
  cx: number;
  cy: number;
  rx: number;
  ry: number;
  avoid: number[];
  weak: boolean;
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
          <g key={`${owner}-${i}`} className={`er-attr${a.derived ? ' derived' : ''}`}>
            <line x1={cx} y1={cy} x2={x} y2={y} />
            <ellipse cx={x} cy={y} rx={arx} ry={15} />
            {a.multi && <ellipse cx={x} cy={y} rx={arx - 4} ry={11} />}
            <text x={x} y={y} textAnchor="middle" dominantBaseline="central">
              {name}
            </text>
            {a.key && <line className={`er-key${weak ? ' partial' : ''}`} x1={x - tw / 2} y1={y + 8} x2={x + tw / 2} y2={y + 8} />}
          </g>
        );
      })}
    </g>
  );
}
