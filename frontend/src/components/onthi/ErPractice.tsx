'use client';

import * as React from 'react';
import { useRouter, useSearchParams } from 'next/navigation';
import { CircleCheck, CircleX, Diamond, FileText, CircleHelp, LayoutGrid, ListChecks, Maximize, Minus, Plus, RectangleHorizontal, Redo2, Table2, Trash2, TriangleAlert, Undo2 } from 'lucide-react';
import { Markdown } from '@/components/Markdown';
import { Splitter, useStoredSize } from '@/components/Splitter';
import {
  ErParseError,
  displayName,
  formatCard,
  layoutEr,
  parseEr,
  printEr,
  toRelational,
  validateEr,
  type ErAttr,
  type ErEntity,
  type ErGrade,
  type ErModel,
  type ErRel,
} from '@/lib/er';
import { getDataProvider, type ErProblem } from '@/services/data-provider';

const SANDBOX = 'tu-do';
const SANDBOX_START = `ENTITY KHOA: MAKHOA*, TENKHOA
ENTITY GIAOVIEN: MAGV*, HOTEN
REL THUOC: GIAOVIEN(1,1), KHOA(1,n)`;
const EMPTY: ErModel = { entities: [], rels: [] };

function readDraft(key: string): ErModel | null {
  try {
    const raw = window.localStorage.getItem(key);
    const m = raw ? (JSON.parse(raw) as ErModel) : null;
    return m && Array.isArray(m.entities) && Array.isArray(m.rels) ? m : null;
  } catch {
    return null;
  }
}

const nextId = (prefix: string, ids: string[]) => {
  let n = ids.length + 1;
  while (ids.includes(`${prefix}${n}`)) n++;
  return `${prefix}${n}`;
};

type Sel = { kind: 'entity' | 'rel'; id: string } | null;

export function ErPractice() {
  const router = useRouter();
  const params = useSearchParams();
  const [exercises, setExercises] = React.useState<ErProblem[]>([]);
  const [requestError, setRequestError] = React.useState<string | null>(null);
  const [busy, setBusy] = React.useState(false);
  const exercise = exercises.find((e) => e.slug === params.get('de')) ?? null;
  const slug = params.get('de') ?? SANDBOX;
  const draftKey = `er-draft:${slug}`;

  React.useEffect(() => {
    let active = true;
    getDataProvider().getErProblems().then((items) => {
      if (active) setExercises(items);
    }).catch((error: unknown) => {
      if (active) setRequestError(error instanceof Error ? error.message : 'Could not load ER problems');
    });
    return () => { active = false; };
  }, []);

  const [model, setModel] = React.useState<ErModel>(EMPTY);
  const [sel, setSel] = React.useState<Sel>(null);
  const [leftTab, setLeftTab] = React.useState<'de' | 'ky-hieu'>('de');
  const [outTab, setOutTab] = React.useState<'kiem-tra' | 'quan-he' | 'van-ban'>('kiem-tra');
  const [grade, setGrade] = React.useState<ErGrade | null>(null);
  const [leftW, setLeftW] = useStoredSize('er-rong-trai');
  const [rightW, setRightW] = useStoredSize('er-rong-phai');

  // Lịch sử để hoàn tác / làm lại. Giữ trong ref để không phải vẽ lại cả trang mỗi lần ghi;
  // histVer chỉ để nút Hoàn tác / Làm lại cập nhật trạng thái bật / tắt.
  const modelRef = React.useRef<ErModel>(EMPTY);
  const past = React.useRef<ErModel[]>([]);
  const future = React.useRef<ErModel[]>([]);
  const lastEdit = React.useRef<{ tag?: string; time: number }>({ time: 0 });
  const [, setHistVer] = React.useState(0);

  const show = React.useCallback(
    (next: ErModel) => {
      modelRef.current = next;
      setModel(next);
      setGrade(null);
      setHistVer((v) => v + 1);
      try {
        window.localStorage.setItem(draftKey, JSON.stringify(next));
      } catch {
        /* hết chỗ lưu thì thôi */
      }
    },
    [draftKey],
  );

  React.useEffect(() => {
    const m = readDraft(draftKey) ?? (slug === SANDBOX ? parseEr(SANDBOX_START) : EMPTY);
    modelRef.current = m;
    setModel(m);
    past.current = [];
    future.current = [];
    setHistVer((v) => v + 1);
    setSel(null);
    setGrade(null);
  }, [draftKey, slug]);

  /** Ghi một thay đổi vào lịch sử. Các thay đổi cùng `tag` cách nhau dưới 1 giây (gõ liên tục) gộp thành một bước. */
  const update = React.useCallback(
    (fn: (m: ErModel) => ErModel, tag?: string) => {
      const prev = modelRef.current;
      const next = fn(prev);
      if (next === prev) return;
      const now = Date.now();
      const merge = tag !== undefined && lastEdit.current.tag === tag && now - lastEdit.current.time < 1000;
      if (!merge) {
        past.current.push(prev);
        if (past.current.length > 100) past.current.shift();
      }
      future.current = [];
      lastEdit.current = { tag, time: now };
      show(next);
    },
    [show],
  );

  const undo = React.useCallback(() => {
    const prev = past.current.pop();
    if (!prev) return;
    future.current.push(modelRef.current);
    lastEdit.current = { time: 0 };
    show(prev);
  }, [show]);
  const redo = React.useCallback(() => {
    const next = future.current.pop();
    if (!next) return;
    past.current.push(modelRef.current);
    lastEdit.current = { time: 0 };
    show(next);
  }, [show]);

  const issues = React.useMemo(() => validateEr(model), [model]);
  const relational = React.useMemo(() => toRelational(model), [model]);

  const go = (s: string | null) => router.replace(s ? `/on-thi?phan=er&de=${s}` : '/on-thi?phan=er', { scroll: false });

  /* ------------------------------ thao tác ------------------------------ */

  const addEntity = () =>
    update((m) => {
      const id = nextId('e', m.entities.map((e) => e.id));
      const spot = freeSpot(m);
      setSel({ kind: 'entity', id });
      return { ...m, entities: [...m.entities, { id, name: `THUCTHE${m.entities.length + 1}`, attrs: [{ name: 'MA', key: true }], ...spot }] };
    });

  const addRel = () =>
    update((m) => {
      if (m.entities.length === 0) return m;
      const first = sel?.kind === 'entity' ? m.entities.find((e) => e.id === sel.id)! : m.entities[0];
      const second = m.entities.find((e) => e.id !== first.id) ?? first;
      const id = nextId('r', m.rels.map((r) => r.id));
      setSel({ kind: 'rel', id });
      const rel: ErRel = {
        id,
        name: `MKH${m.rels.length + 1}`,
        ends: [
          { entity: first.id, card: { min: 0, max: 'n' } },
          { entity: second.id, card: { min: 0, max: 'n' } },
        ],
        attrs: [],
        x: (first.x + second.x) / 2 + (first === second ? 150 : 0),
        y: (first.y + second.y) / 2 + (first === second ? 110 : 60),
      };
      return { ...m, rels: [...m.rels, rel] };
    });

  const removeSelected = React.useCallback(() => {
    if (!sel) return;
    update((m) =>
      sel.kind === 'entity'
        ? {
            entities: m.entities.filter((e) => e.id !== sel.id),
            rels: m.rels.map((r) => ({ ...r, ends: r.ends.filter((x) => x.entity !== sel.id) })),
          }
        : { ...m, rels: m.rels.filter((r) => r.id !== sel.id) },
    );
    setSel(null);
  }, [sel, update]);

  React.useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      const t = ev.target;
      if (t instanceof HTMLElement && t.closest('input, textarea, select')) return; // ô nhập có hoàn tác riêng của trình duyệt
      const mod = ev.ctrlKey || ev.metaKey;
      if (mod && ev.key.toLowerCase() === 'z') {
        ev.preventDefault();
        if (ev.shiftKey) redo();
        else undo();
        return;
      }
      if (mod && ev.key.toLowerCase() === 'y') {
        ev.preventDefault();
        redo();
        return;
      }
      if ((ev.key === 'Delete' || ev.key === 'Backspace') && sel) {
        ev.preventDefault();
        removeSelected();
      }
      if (ev.key === 'Escape') setSel(null);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [sel, removeSelected, undo, redo]);

  // Kéo: chỉ đổi state trong lúc kéo; khi thả mới ghi một bước lịch sử và lưu nháp.
  const dragStart = React.useRef<ErModel | null>(null);
  const beginMove = React.useCallback(() => {
    dragStart.current = modelRef.current;
  }, []);
  const move = React.useCallback((s: NonNullable<Sel>, x: number, y: number) => {
    const m = modelRef.current;
    const next =
      s.kind === 'entity'
        ? { ...m, entities: m.entities.map((e) => (e.id === s.id ? { ...e, x, y } : e)) }
        : { ...m, rels: m.rels.map((r) => (r.id === s.id ? { ...r, x, y } : r)) };
    modelRef.current = next;
    setModel(next);
  }, []);
  const commitMove = React.useCallback(() => {
    const start = dragStart.current;
    dragStart.current = null;
    if (!start || start === modelRef.current) return;
    past.current.push(start);
    if (past.current.length > 100) past.current.shift();
    future.current = [];
    lastEdit.current = { time: 0 };
    show(modelRef.current);
  }, [show]);

  const selected = sel ? (sel.kind === 'entity' ? model.entities.find((e) => e.id === sel.id) : model.rels.find((r) => r.id === sel.id)) : undefined;

  return (
    <div className="er-ws" style={{ '--er-left': leftW ? `${leftW}px` : undefined, '--er-right': rightW ? `${rightW}px` : undefined } as React.CSSProperties}>
      <section className="er-left">
        <div className="er-picker" role="tablist" aria-label="Chọn đề">
          <button type="button" className={`ra-pick${!exercise ? ' active' : ''}`} onClick={() => go(null)}>
            Vẽ tự do
          </button>
          {exercises.map((e) => (
            <button key={e.slug} type="button" className={`ra-pick${exercise?.slug === e.slug ? ' active' : ''}`} onClick={() => go(e.slug)} title={`${e.code} · ${e.title}`}>
              {e.code.replace(/^ER/, '')}
            </button>
          ))}
        </div>
        <div className="tabs" role="tablist">
          <button type="button" role="tab" aria-selected={leftTab === 'de'} className={`tab${leftTab === 'de' ? ' active' : ''}`} onClick={() => setLeftTab('de')}>
            <FileText />
            Đề
          </button>
          <button type="button" role="tab" aria-selected={leftTab === 'ky-hieu'} className={`tab${leftTab === 'ky-hieu' ? ' active' : ''}`} onClick={() => setLeftTab('ky-hieu')}>
            <Diamond />
            Ký hiệu
          </button>
        </div>
        <div className="er-left-body">
          {requestError && <p role="alert">{requestError}</p>}
          {leftTab === 'de' ? (
            exercise ? (
              <>
                <h2 className="er-title">
                  {exercise.code} · {exercise.title}
                </h2>
                <Markdown source={exercise.statement} />
              </>
            ) : (
              <div className="small">
                <h2 className="er-title">Vẽ tự do</h2>
                <p className="muted">Không chấm điểm. Xem lược đồ quan hệ ở tab Quan hệ.</p>
              </div>
            )
          ) : (
            <Legend />
          )}
        </div>
      </section>

      <Splitter target="prev" size={leftW} onResize={setLeftW} min={200} maxRatio={0.4} label="Đổi độ rộng khung đề" />

      <section className="er-center">
        <div className="er-toolbar">
          <button type="button" className="btn btn-sm" onClick={addEntity}>
            <RectangleHorizontal />
            Thực thể
          </button>
          <button type="button" className="btn btn-sm" onClick={addRel} disabled={model.entities.length === 0}>
            <Diamond />
            Mối kết hợp
          </button>
          <span className="er-sep" />
          <button type="button" className="btn btn-sm btn-ghost er-icon-btn" onClick={undo} disabled={past.current.length === 0} title="Hoàn tác (Ctrl+Z)" aria-label="Hoàn tác">
            <Undo2 />
          </button>
          <button type="button" className="btn btn-sm btn-ghost er-icon-btn" onClick={redo} disabled={future.current.length === 0} title="Làm lại (Ctrl+Y)" aria-label="Làm lại">
            <Redo2 />
          </button>
          <span className="er-sep" />
          <button type="button" className="btn btn-sm btn-ghost er-icon-btn" onClick={() => update((m) => layoutEr(m, true))} title="Xếp lại vị trí các hình" aria-label="Xếp lại">
            <LayoutGrid />
          </button>
          <span className="spacer" />
          <span
            className="er-help"
            tabIndex={0}
            title={'Kéo để di chuyển, bấm vào hình để sửa\nDelete: xoá hình đang chọn\nCtrl+Z / Ctrl+Y: hoàn tác / làm lại\nCtrl + lăn chuột: phóng to, thu nhỏ\nNhấp đúp nền: thêm thực thể'}
            aria-label="Phím tắt"
          >
            <CircleHelp />
          </span>
          <button
            type="button"
            className="btn btn-sm btn-ghost er-icon-btn"
            title="Xoá toàn bộ sơ đồ"
            aria-label="Xoá hết"
            onClick={() => {
              if (window.confirm('Xoá toàn bộ sơ đồ đang vẽ?')) {
                update(() => EMPTY);
                setSel(null);
              }
            }}
          >
            <Trash2 />
          </button>
        </div>
        <ErCanvas model={model} sel={sel} onSelect={setSel} onMoveStart={beginMove} onMove={move} onMoveEnd={commitMove} onAddEntity={addEntity} />
      </section>

      <Splitter target="next" size={rightW} onResize={setRightW} min={300} maxRatio={0.45} label="Đổi độ rộng khung kiểm tra" />

      <section className="er-right">
        {selected && (
          <div className="er-inspector">
            {selected && sel?.kind === 'entity' && (
              <EntityEditor entity={selected as ErEntity} onChange={(e) => update((m) => ({ ...m, entities: m.entities.map((x) => (x.id === e.id ? e : x)) }), `sua:${e.id}`)} onDelete={removeSelected} />
            )}
            {selected && sel?.kind === 'rel' && (
              <RelEditor rel={selected as ErRel} entities={model.entities} onChange={(r) => update((m) => ({ ...m, rels: m.rels.map((x) => (x.id === r.id ? r : x)) }), `sua:${r.id}`)} onDelete={removeSelected} />
            )}
          </div>
        )}

        <div className="tabs" role="tablist">
          <button type="button" role="tab" aria-selected={outTab === 'kiem-tra'} className={`tab${outTab === 'kiem-tra' ? ' active' : ''}`} onClick={() => setOutTab('kiem-tra')}>
            <ListChecks />
            Kiểm tra
          </button>
          <button type="button" role="tab" aria-selected={outTab === 'quan-he'} className={`tab${outTab === 'quan-he' ? ' active' : ''}`} onClick={() => setOutTab('quan-he')}>
            <Table2 />
            Quan hệ
          </button>
          <button type="button" role="tab" aria-selected={outTab === 'van-ban'} className={`tab${outTab === 'van-ban' ? ' active' : ''}`} onClick={() => setOutTab('van-ban')}>
            <FileText />
            Văn bản
          </button>
        </div>
        <div className="er-out">
          {outTab === 'kiem-tra' && (
            <>
              {issues.length > 0 && (
                <ul className="er-issues">
                  {issues.map((i, k) => (
                    <li key={k} className={i.level}>
                      <TriangleAlert />
                      <button type="button" className="linklike" onClick={() => i.ref && setSel({ kind: i.ref.startsWith('e') ? 'entity' : 'rel', id: i.ref })}>
                        {i.message}
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              {exercise ? (
                <>
                  <button type="button" className="btn btn-primary btn-sm" disabled={busy} onClick={async () => {
                    setBusy(true);
                    setRequestError(null);
                    try {
                      setGrade(await getDataProvider().gradeErProblem(exercise.slug, model));
                    } catch (error: unknown) {
                      setRequestError(error instanceof Error ? error.message : 'Could not grade ER diagram');
                    } finally {
                      setBusy(false);
                    }
                  }}>
                    <ListChecks />
                    Chấm sơ đồ
                  </button>
                  {grade && <GradeView grade={grade} />}
                  {grade && (
                    <button
                      type="button"
                      className="btn btn-sm btn-ghost er-show-key"
                      disabled={busy}
                      onClick={async () => {
                        if (!window.confirm('Thay sơ đồ đang vẽ bằng đáp án? Bản đang vẽ sẽ mất.')) return;
                        setBusy(true);
                        setRequestError(null);
                        try {
                          const answer = await getDataProvider().getErProblemKey(exercise.slug);
                          update(() => layoutEr(parseEr(answer), true));
                        } catch (error: unknown) {
                          setRequestError(error instanceof Error ? error.message : 'Could not load ER answer');
                        } finally {
                          setBusy(false);
                        }
                      }}
                    >
                      Xem đáp án
                    </button>
                  )}
                </>
              ) : (
                issues.length === 0 && (
                  <p className="er-ok small">
                    <CircleCheck />
                    Không có lỗi
                  </p>
                )
              )}
            </>
          )}
          {outTab === 'quan-he' && <RelationalView rel={relational} />}
          {outTab === 'van-ban' && <TextView model={model} onApply={(m) => update(() => m)} />}
        </div>
      </section>
    </div>
  );
}

/** Chỗ trống cho thực thể mới: ô lưới đầu tiên chưa có hình nào gần. */
function freeSpot(m: ErModel) {
  const nodes = [...m.entities, ...m.rels];
  for (let row = 0; row < 20; row++)
    for (let col = 0; col < 4; col++) {
      const x = 170 + col * 300;
      const y = 140 + row * 240;
      if (!nodes.some((n) => Math.abs(n.x - x) < 220 && Math.abs(n.y - y) < 170)) return { x, y };
    }
  return { x: 170, y: 140 };
}

/* -------------------------------- vẽ ---------------------------------- */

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

function ErCanvas({
  model,
  sel,
  onSelect,
  onMoveStart,
  onMove,
  onMoveEnd,
  onAddEntity,
}: {
  model: ErModel;
  sel: Sel;
  onSelect: (s: Sel) => void;
  onMoveStart: () => void;
  onMove: (s: NonNullable<Sel>, x: number, y: number) => void;
  onMoveEnd: () => void;
  onAddEntity: () => void;
}) {
  const svgRef = React.useRef<SVGSVGElement>(null);
  const drag = React.useRef<{ s: NonNullable<Sel>; dx: number; dy: number; moved: boolean } | null>(null);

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
    // giữ nguyên điểm dưới con trỏ (hoặc giữa khung) khi phóng to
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
      if (!ev.ctrlKey && !ev.metaKey) return; // lăn thường để cuộn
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
  const startDrag = (ev: React.PointerEvent, s: NonNullable<Sel>, x: number, y: number) => {
    ev.stopPropagation();
    const p = toSvg(ev);
    drag.current = { s, dx: p.x - x, dy: p.y - y, moved: false };
    onMoveStart();
    try {
      svgRef.current?.setPointerCapture(ev.pointerId);
    } catch {
      /* trình duyệt không cho giữ con trỏ: vẫn kéo được khi chuột còn trong khung */
    }
    onSelect(s);
  };
  const onPointerMove = (ev: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const p = toSvg(ev);
    d.moved = true;
    onMove(d.s, Math.max(40, Math.round(p.x - d.dx)), Math.max(30, Math.round(p.y - d.dy)));
  };
  const onPointerUp = () => {
    if (drag.current) onMoveEnd();
    drag.current = null;
  };

  const entById = new Map(model.entities.map((e) => [e.id, e]));
  const isSel = (kind: 'entity' | 'rel', id: string) => sel?.kind === kind && sel.id === id;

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
          onPointerDown={() => onSelect(null)}
          onDoubleClick={(ev) => {
            if (ev.target === svgRef.current) onAddEntity();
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
              const off = (k - (same.length - 1) / 2) * 34; // tách các nhánh của mối kết hợp đệ quy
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
            const avoid = model.rels.flatMap((r) => r.ends.filter((x) => x.entity === e.id).map(() => Math.atan2(r.y - e.y, r.x - e.x)));
            return <Attrs key={e.id} owner={e.id} attrs={e.attrs} cx={e.x} cy={e.y} rx={Math.max(125, entW(displayName(e.name)) / 2 + 60)} ry={82} avoid={avoid} weak={!!e.weak} />;
          })}
          {model.rels.map((r) => {
            const avoid = r.ends.map((x) => entById.get(x.entity)).filter((e): e is ErEntity => !!e).map((e) => Math.atan2(e.y - r.y, e.x - r.x));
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
            const pts = (inset: number) => `${w / 2},${inset} ${w - inset * 1.7},${REL_H / 2} ${w / 2},${REL_H - inset} ${inset * 1.7},${REL_H / 2}`;
            return (
              <g
                key={r.id}
                className={`er-node er-rel${isSel('rel', r.id) ? ' selected' : ''}`}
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

function Attrs({ owner, attrs, cx, cy, rx, ry, avoid, weak }: { owner: string; attrs: ErAttr[]; cx: number; cy: number; rx: number; ry: number; avoid: number[]; weak: boolean }) {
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

/* ------------------------------- sửa ---------------------------------- */

function AttrList({ attrs, onChange, allowKey }: { attrs: ErAttr[]; onChange: (a: ErAttr[]) => void; allowKey: boolean }) {
  const set = (i: number, patch: Partial<ErAttr>) => onChange(attrs.map((a, k) => (k === i ? { ...a, ...patch } : a)));
  const flag = (i: number, f: 'key' | 'multi' | 'derived', label: string, title: string) => (
    <button type="button" className={`er-flag${attrs[i][f] ? ' on' : ''}`} onClick={() => set(i, { [f]: !attrs[i][f] || undefined })} title={title} aria-pressed={!!attrs[i][f]}>
      {label}
    </button>
  );
  return (
    <div className="er-attr-list">
      {attrs.map((a, i) => (
        <div key={i} className="er-attr-row">
          <input value={a.name} onChange={(ev) => set(i, { name: ev.target.value.toUpperCase() })} aria-label="Tên thuộc tính" spellCheck={false} />
          {allowKey && flag(i, 'key', 'K', 'Khoá')}
          {flag(i, 'multi', '{ }', 'Đa trị')}
          {flag(i, 'derived', '/', 'Dẫn xuất')}
          <button type="button" className="er-flag" onClick={() => onChange(attrs.filter((_, k) => k !== i))} aria-label="Xoá thuộc tính">
            ×
          </button>
        </div>
      ))}
      <button type="button" className="btn btn-sm btn-ghost" onClick={() => onChange([...attrs, { name: '' }])}>
        <Plus />
        Thuộc tính
      </button>
    </div>
  );
}

function EntityEditor({ entity, onChange, onDelete }: { entity: ErEntity; onChange: (e: ErEntity) => void; onDelete: () => void }) {
  return (
    <div className="er-form">
      <div className="er-form-head">
        <strong>Thực thể</strong>
        <button type="button" className="btn btn-sm btn-ghost" onClick={onDelete}>
          <Trash2 />
          Xoá
        </button>
      </div>
      <input className="er-name" value={entity.name} onChange={(ev) => onChange({ ...entity, name: ev.target.value.toUpperCase() })} aria-label="Tên thực thể" spellCheck={false} />
      <label className="er-check">
        <input type="checkbox" checked={!!entity.weak} onChange={(ev) => onChange({ ...entity, weak: ev.target.checked || undefined })} />
        Thực thể yếu (K là khoá bộ phận)
      </label>
      <AttrList attrs={entity.attrs} onChange={(attrs) => onChange({ ...entity, attrs })} allowKey />
    </div>
  );
}

function RelEditor({ rel, entities, onChange, onDelete }: { rel: ErRel; entities: ErEntity[]; onChange: (r: ErRel) => void; onDelete: () => void }) {
  const setEnd = (i: number, patch: Partial<ErRel['ends'][number]>) => onChange({ ...rel, ends: rel.ends.map((e, k) => (k === i ? { ...e, ...patch } : e)) });
  return (
    <div className="er-form">
      <div className="er-form-head">
        <strong>Mối kết hợp</strong>
        <button type="button" className="btn btn-sm btn-ghost" onClick={onDelete}>
          <Trash2 />
          Xoá
        </button>
      </div>
      <input className="er-name" value={rel.name} onChange={(ev) => onChange({ ...rel, name: ev.target.value.toUpperCase() })} aria-label="Tên mối kết hợp" spellCheck={false} />
      <label className="er-check">
        <input type="checkbox" checked={!!rel.identifying} onChange={(ev) => onChange({ ...rel, identifying: ev.target.checked || undefined })} />
        Mối kết hợp định danh (cho thực thể yếu)
      </label>
      <div className="er-ends">
        {rel.ends.map((end, i) => (
          <div key={i} className="er-end-row">
            <select value={end.entity} onChange={(ev) => setEnd(i, { entity: ev.target.value })} aria-label="Thực thể">
              {!entities.some((e) => e.id === end.entity) && <option value={end.entity}>(đã xoá)</option>}
              {entities.map((e) => (
                <option key={e.id} value={e.id}>
                  {displayName(e.name) || '?'}
                </option>
              ))}
            </select>
            <span className="muted">(</span>
            <select value={end.card.min} onChange={(ev) => setEnd(i, { card: { ...end.card, min: Number(ev.target.value) as 0 | 1 } })} aria-label="min">
              <option value={0}>0</option>
              <option value={1}>1</option>
            </select>
            <span className="muted">,</span>
            <select value={end.card.max} onChange={(ev) => setEnd(i, { card: { ...end.card, max: ev.target.value === '1' ? 1 : 'n' } })} aria-label="max">
              <option value={1}>1</option>
              <option value="n">n</option>
            </select>
            <span className="muted">)</span>
            {rel.ends.length > 2 && (
              <button type="button" className="er-flag" onClick={() => onChange({ ...rel, ends: rel.ends.filter((_, k) => k !== i) })} aria-label="Xoá nhánh">
                ×
              </button>
            )}
          </div>
        ))}
        {entities.length > 0 && (
          <button type="button" className="btn btn-sm btn-ghost" onClick={() => onChange({ ...rel, ends: [...rel.ends, { entity: entities[0].id, card: { min: 0, max: 'n' } }] })}>
            <Plus />
            Nhánh (mối kết hợp nhiều ngôi)
          </button>
        )}
      </div>
      <AttrList attrs={rel.attrs} onChange={(attrs) => onChange({ ...rel, attrs })} allowKey={false} />
    </div>
  );
}

/* ------------------------------- kết quả ------------------------------- */

function GradeView({ grade }: { grade: ErGrade }) {
  const pct = Math.round((100 * grade.passed) / Math.max(grade.total, 1));
  const bad = grade.checks.filter((c) => !c.ok);
  const good = grade.checks.filter((c) => c.ok);
  return (
    <div className="er-grade">
      <div className={`er-score${pct === 100 ? ' full' : ''}`}>
        <strong>{pct === 100 ? 'Chính xác' : `${grade.passed}/${grade.total} mục đúng`}</strong>
        <span className="er-bar">
          <span style={{ width: `${pct}%` }} />
        </span>
      </div>
      <ul className="er-checks">
        {[...bad, ...good].map((c, i) => (
          <li key={i} className={c.ok ? 'ok' : 'bad'}>
            {c.ok ? <CircleCheck /> : <CircleX />}
            {c.message}
          </li>
        ))}
      </ul>
    </div>
  );
}

function RelationalView({ rel }: { rel: ReturnType<typeof toRelational> }) {
  if (!rel.tables.length) return <p className="small muted">Chưa có thực thể nào.</p>;
  return (
    <div className="er-rel-view">
      {rel.tables.map((t) => (
        <div key={t.name} className="er-table">
          <code>
            {t.name}(
            {t.cols.map((c, i) => (
              <React.Fragment key={c.name}>
                {i > 0 && ', '}
                <span className={c.pk ? 'pk' : undefined} title={c.fk ? `khoá ngoại → ${c.fk}` : undefined}>
                  {c.fk ? <em>{c.name}</em> : c.name}
                </span>
              </React.Fragment>
            ))}
            )
          </code>
          <span className="small muted">{t.rule}</span>
        </div>
      ))}
      {rel.notes.map((n, i) => (
        <p key={i} className="ra-warn small">
          {n}
        </p>
      ))}
      <p className="small muted">Gạch dưới: khoá chính. In nghiêng: khoá ngoại (rê chuột để xem bảng được tham chiếu).</p>
    </div>
  );
}

function TextView({ model, onApply }: { model: ErModel; onApply: (m: ErModel) => void }) {
  const printed = React.useMemo(() => printEr(model), [model]);
  const [text, setText] = React.useState(printed);
  const [error, setError] = React.useState<{ message: string; line: number } | null>(null);
  React.useEffect(() => setText(printed), [printed]);
  const apply = () => {
    try {
      const parsed = parseEr(text);
      // giữ vị trí các hình trùng tên với sơ đồ hiện tại
      const posE = new Map(model.entities.map((e) => [displayName(e.name), e]));
      const posR = new Map(model.rels.map((r) => [displayName(r.name), r]));
      const merged: ErModel = {
        entities: parsed.entities.map((e) => {
          const old = posE.get(displayName(e.name));
          return old ? { ...e, x: old.x, y: old.y } : { ...e, x: 0, y: 0 };
        }),
        rels: parsed.rels.map((r) => {
          const old = posR.get(displayName(r.name));
          return old ? { ...r, x: old.x, y: old.y } : { ...r, x: 0, y: 0 };
        }),
      };
      onApply(layoutEr(merged));
      setError(null);
    } catch (e) {
      if (e instanceof ErParseError) setError({ message: e.message, line: e.line });
      else throw e;
    }
  };
  return (
    <div className="er-text">
      <textarea value={text} onChange={(ev) => setText(ev.target.value)} spellCheck={false} rows={12} aria-label="Sơ đồ dạng văn bản" />
      {error && (
        <p className="ra-error-msg small">
          Dòng {error.line}: {error.message}
        </p>
      )}
      <div className="er-text-actions">
        <button type="button" className="btn btn-sm btn-primary" onClick={apply} disabled={text === printed}>
          Áp dụng vào sơ đồ
        </button>
        <span className="small muted">Gõ thay vì vẽ cũng được.</span>
      </div>
      <pre className="small muted er-syntax">{`ENTITY KHOA: MAKHOA*, TENKHOA
WEAK ENTITY THANNHAN: TENTN*, NGSINH
ENTITY PHONGBAN: MAPB*, {DIADIEM}, /SONV
REL THUOC: GIAOVIEN(1,1), KHOA(1,n)
REL THI: HOCVIEN(0,n), MONHOC(0,n); DIEM
IDENTIFYING REL CO: NHANVIEN(0,n), THANNHAN(1,1)
*  khoá   {X} đa trị   /X dẫn xuất   ; thuộc tính của mối kết hợp`}</pre>
    </div>
  );
}

function Legend() {
  const rows: [React.ReactNode, string][] = [
    [
      <svg key="e" width="90" height="34" viewBox="0 0 90 34"><rect x="2" y="2" width="86" height="30" rx="3" /></svg>,
      'Thực thể',
    ],
    [
      <svg key="w" width="90" height="34" viewBox="0 0 90 34"><rect x="2" y="2" width="86" height="30" rx="3" /><rect x="6" y="6" width="78" height="22" rx="2" /></svg>,
      'Thực thể yếu (không có khoá riêng, nhận diện qua thực thể chủ)',
    ],
    [
      <svg key="r" width="90" height="40" viewBox="0 0 90 40"><polygon points="45,2 88,20 45,38 2,20" /></svg>,
      'Mối kết hợp',
    ],
    [
      <svg key="ri" width="90" height="40" viewBox="0 0 90 40"><polygon points="45,2 88,20 45,38 2,20" /><polygon points="45,7 78,20 45,33 12,20" /></svg>,
      'Mối kết hợp định danh (nối thực thể yếu với thực thể chủ)',
    ],
    [
      <svg key="k" width="90" height="34" viewBox="0 0 90 34"><ellipse cx="45" cy="17" rx="40" ry="14" /><text x="45" y="17" textAnchor="middle" dominantBaseline="central">MAGV</text><line className="er-key" x1="29" y1="25" x2="61" y2="25" /></svg>,
      'Thuộc tính khoá (gạch dưới; nét đứt là khoá bộ phận của thực thể yếu)',
    ],
    [
      <svg key="m" width="90" height="34" viewBox="0 0 90 34"><ellipse cx="45" cy="17" rx="40" ry="14" /><ellipse cx="45" cy="17" rx="36" ry="10" /></svg>,
      'Thuộc tính đa trị',
    ],
    [
      <svg key="d" width="90" height="34" viewBox="0 0 90 34" className="derived"><ellipse cx="45" cy="17" rx="40" ry="14" /></svg>,
      'Thuộc tính dẫn xuất (tính được từ dữ liệu khác)',
    ],
  ];
  return (
    <div className="er-legend">
      {rows.map(([icon, text], i) => (
        <div key={i} className="er-legend-row">
          {icon}
          <span className="small">{text}</span>
        </div>
      ))}
      <p className="small">
        <strong>Bản số (min,max)</strong> ghi cạnh thực thể: mỗi thể hiện của thực thể tham gia mối kết hợp ít nhất <em>min</em>, nhiều nhất <em>max</em> lần. Ví dụ GIAOVIEN (1,1) —
        THUỘC — (1,n) KHOA: mỗi giáo viên thuộc đúng một khoa, mỗi khoa có ít nhất một giáo viên.
      </p>
      <p className="small muted">
        Khi chuyển sang quan hệ: nhánh có max = 1 nhận khoá ngoại; mối kết hợp n-n và nhiều ngôi thành quan hệ mới; thuộc tính đa trị thành quan hệ mới; thuộc tính dẫn xuất bị bỏ.
      </p>
    </div>
  );
}
