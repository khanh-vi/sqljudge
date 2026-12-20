'use client';

import * as React from 'react';
import { useSearchParams } from 'next/navigation';
import { CircleCheck, CircleX, Diamond, FileText, CircleHelp, LayoutGrid, ListChecks, PanelLeftClose, PanelLeftOpen, PanelRightClose, PanelRightOpen, Plus, RectangleHorizontal, Redo2, Table2, Trash2, TriangleAlert, Undo2 } from 'lucide-react';
import { ErCanvas, type ErSelection } from '@/components/ErCanvas';
import { Markdown } from '@/components/Markdown';
import { Splitter, useStoredSize } from '@/components/Splitter';
import {
  ErParseError,
  displayName,
  layoutEr,
  parseEr,
  printEr,
  toRelational,
  validateEr,
  type Card,
  type ErAttr,
  type ErEntity,
  type ErGrade,
  type ErModel,
  type ErRel,
} from '@/lib/er';
import { readDraft, writeDraft, type DraftOwner } from '@/lib/practice-draft';
import { connect, nextId, rename, type ErNameTarget, type ErTarget } from '@/lib/er-edit';
import { getDataProvider, type ErProblem } from '@/services/data-provider';
import { canSavePractice, getErDiagram, getPracticeProgress } from '@/services/practice';

const SANDBOX = 'tu-do';
const SANDBOX_START = `ENTITY KHOA: MAKHOA*, TENKHOA
ENTITY GIAOVIEN: MAGV*, HOTEN
REL THUOC: GIAOVIEN(1,1), KHOA(1,n)`;
const EMPTY: ErModel = { entities: [], rels: [] };

function readModel(base: string, owner: DraftOwner): ErModel | null {
  try {
    const raw = readDraft(base, owner);
    const m = raw ? (JSON.parse(raw) as ErModel) : null;
    return m && Array.isArray(m.entities) && Array.isArray(m.rels) ? m : null;
  } catch {
    return null;
  }
}

type Sel = ErSelection;

export function ErPractice({ owner }: { owner: DraftOwner }) {
  const params = useSearchParams();
  const [exercises, setExercises] = React.useState<ErProblem[]>([]);
  const [requestError, setRequestError] = React.useState<string | null>(null);
  const [busy, setBusy] = React.useState(false);
  const exercise = exercises.find((e) => e.slug === params.get('de')) ?? null;
  const slug = params.get('de') ?? SANDBOX;
  const draft = `er-draft:${slug}`;
  const [solved, setSolved] = React.useState<string[]>([]);
  const loadSolved = React.useCallback(() => {
    if (canSavePractice()) getPracticeProgress().then((p) => setSolved(p.er), () => {});
  }, []);
  React.useEffect(loadSolved, [loadSolved]);

  React.useEffect(() => {
    let active = true;
    getDataProvider().getErProblems().then((items) => {
      if (active) setExercises(items);
    }).catch((error: unknown) => {
      if (active) setRequestError(error instanceof Error ? error.message : 'Không tải được danh sách đề sơ đồ ER.');
    });
    return () => { active = false; };
  }, []);

  const [model, setModel] = React.useState<ErModel>(EMPTY);
  const [sel, setSel] = React.useState<Sel>(null);
  const [leftTab, setLeftTab] = React.useState<'de' | 'ky-hieu'>('de');
  const [outTab, setOutTab] = React.useState<'kiem-tra' | 'quan-he' | 'van-ban'>('kiem-tra');
  const [grade, setGrade] = React.useState<ErGrade | null>(null);
  // Yêu cầu bảng vẽ mở ô đặt tên (hình vừa tạo). seq tăng để mở lại cả khi cùng hình.
  const [editReq, setEditReq] = React.useState<{ target: ErNameTarget; seq: number } | null>(null);
  const requestEdit = (target: ErNameTarget) => setEditReq((r) => ({ target, seq: (r?.seq ?? 0) + 1 }));
  const [leftW, setLeftW] = useStoredSize('er-rong-trai');
  const [rightW, setRightW] = useStoredSize('er-rong-phai');
  // Ẩn khung hai bên để bảng vẽ rộng hơn: 1 là đang ẩn, null là đang hiện.
  const [leftOff, setLeftOff] = useStoredSize('er-an-trai');
  const [rightOff, setRightOff] = useStoredSize('er-an-phai');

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
      writeDraft(draft, owner, JSON.stringify(next));
    },
    [draft, owner],
  );

  React.useEffect(() => {
    const saved = readModel(draft, owner);
    const m = saved ?? (slug === SANDBOX ? parseEr(SANDBOX_START) : EMPTY);
    modelRef.current = m;
    setModel(m);
    past.current = [];
    future.current = [];
    setHistVer((v) => v + 1);
    setSel(null);
    setGrade(null);
    // Trình duyệt chưa có bản nháp thì nạp sơ đồ đã chấm gần nhất trên server.
    let active = true;
    if (slug !== SANDBOX && !saved && canSavePractice()) {
      getErDiagram(slug).then(({ diagram }) => {
        if (active && diagram && modelRef.current === m) {
          modelRef.current = diagram;
          setModel(diagram);
        }
      }, () => {});
    }
    return () => { active = false; };
  }, [draft, owner, slug]);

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

  const go = (s: string | null) => window.history.replaceState(null, '', s ? `/on-thi?phan=er&de=${s}` : '/on-thi?phan=er');

  /* ------------------------------ thao tác ------------------------------ */

  /** Thêm thực thể (tại `pos` nếu nhấp đúp nền) rồi mở ô đặt tên ngay trên bảng vẽ. */
  const addEntity = (pos?: { x: number; y: number }) => {
    const id = nextId('e', modelRef.current.entities.map((e) => e.id));
    update((m) => {
      const spot = pos ?? freeSpot(m);
      return { ...m, entities: [...m.entities, { id, name: `THUCTHE${m.entities.length + 1}`, attrs: [{ name: 'MA', key: true }], ...spot }] };
    });
    setSel({ kind: 'entity', id });
    requestEdit({ kind: 'entity', id });
  };

  /** Nút "Mối kết hợp": nối thực thể đang chọn với một thực thể khác. Kéo nút ⊕ trên bảng vẽ thì chọn được thực thể. */
  const addRel = () => {
    const m0 = modelRef.current;
    if (m0.entities.length === 0) return;
    const id = nextId('r', m0.rels.map((r) => r.id));
    update((m) => {
      const first = (sel?.kind === 'entity' && m.entities.find((e) => e.id === sel.id)) || m.entities[0];
      const second = m.entities.find((e) => e.id !== first.id) ?? first;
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
    setSel({ kind: 'rel', id });
    requestEdit({ kind: 'rel', id });
  };

  const connectNodes = (from: ErTarget, to: ErTarget) => {
    const res = connect(modelRef.current, from, to);
    if (!res) return;
    update(() => res.model);
    setSel(res.sel);
    if (res.created) requestEdit(res.created);
  };
  const setCard = (relId: string, end: number, card: Card) =>
    update((m) => ({
      ...m,
      rels: m.rels.map((r) => (r.id === relId ? { ...r, ends: r.ends.map((x, i) => (i === end ? { ...x, card } : x)) } : r)),
    }));
  const renameNode = (t: ErNameTarget, name: string) => update((m) => rename(m, t, name));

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
    <div className={`er-ws${leftOff ? ' no-left' : ''}${rightOff ? ' no-right' : ''}`} style={{ '--er-left': leftW ? `${leftW}px` : undefined, '--er-right': rightW ? `${rightW}px` : undefined } as React.CSSProperties}>
      <section className="er-left">
        <div className="er-picker" role="tablist" aria-label="Chọn đề">
          <button type="button" className={`ra-pick${!exercise ? ' active' : ''}`} onClick={() => go(null)}>
            Vẽ tự do
          </button>
          {exercises.map((e) => (
            <button key={e.slug} type="button" className={`ra-pick${exercise?.slug === e.slug ? ' active' : ''}`} onClick={() => go(e.slug)} title={`${e.code} · ${e.title}`}>
              {e.code.replace(/^ER/, '')}{solved.includes(e.slug) && ' ✓'}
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
          <button
            type="button"
            className="btn btn-sm btn-ghost er-icon-btn"
            onClick={() => setLeftOff(leftOff ? null : 1)}
            aria-expanded={!leftOff}
            aria-label={leftOff ? 'Hiện khung đề bài' : 'Ẩn khung đề bài'}
            title={leftOff ? 'Hiện khung đề bài' : 'Ẩn khung đề bài để bảng vẽ rộng hơn'}
          >
            {leftOff ? <><PanelLeftOpen />Đề bài</> : <PanelLeftClose />}
          </button>
          <span className="er-sep" />
          <button type="button" className="btn btn-sm" onClick={() => addEntity()}>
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
            title={'Kéo hình để di chuyển, bấm vào hình để sửa ở khung bên phải\nNhấp đúp vào hình hoặc thuộc tính (hoặc chọn rồi bấm Enter / F2): đổi tên\nBấm vào bản số trên đường nối, ví dụ (0,n): chọn bản số khác\nKéo nút ⊕ ở cạnh hình sang thực thể khác: nối (thả vào chính nó: đệ quy)\nNhấp đúp nền: thêm thực thể\nDelete: xoá hình đang chọn\nCtrl+Z / Ctrl+Y: hoàn tác / làm lại\nCtrl + lăn chuột: phóng to, thu nhỏ'}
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
          <span className="er-sep" />
          <button
            type="button"
            className="btn btn-sm btn-ghost er-icon-btn"
            onClick={() => setRightOff(rightOff ? null : 1)}
            aria-expanded={!rightOff}
            aria-label={rightOff ? 'Hiện khung kiểm tra' : 'Ẩn khung kiểm tra'}
            title={rightOff ? 'Hiện khung kiểm tra' : 'Ẩn khung kiểm tra để bảng vẽ rộng hơn'}
          >
            {rightOff ? <>Kiểm tra<PanelRightOpen /></> : <PanelRightClose />}
          </button>
        </div>
        <ErCanvas
          model={model}
          sel={sel}
          onSelect={setSel}
          onMoveStart={beginMove}
          onMove={move}
          onMoveEnd={commitMove}
          onAddEntity={addEntity}
          onConnect={connectNodes}
          onRename={renameNode}
          onSetCard={setCard}
          editRequest={editReq}
        />
        <p className="er-hint small muted">Nhấp đúp vào hình để đổi tên · Bấm vào bản số như (0,n) để đổi · Kéo nút ⊕ ở cạnh hình sang thực thể khác để nối · Nhấp đúp nền để thêm thực thể</p>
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
                      loadSolved();
                    } catch (error: unknown) {
                      setRequestError(error instanceof Error ? error.message : 'Không chấm được sơ đồ.');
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
                          setRequestError(error instanceof Error ? error.message : 'Không tải được đáp án.');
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
        <span className="small muted">Bản số của từng nhánh (nhỏ nhất, lớn nhất)</span>
        {rel.ends.map((end, i) => (
          <div key={i} className="er-end-row">
            <select className="er-end-entity" value={end.entity} onChange={(ev) => setEnd(i, { entity: ev.target.value })} aria-label="Thực thể">
              {!entities.some((e) => e.id === end.entity) && <option value={end.entity}>(đã xoá)</option>}
              {entities.map((e) => (
                <option key={e.id} value={e.id}>
                  {displayName(e.name) || '?'}
                </option>
              ))}
            </select>
            <span className="muted">(</span>
            <select className="er-end-card" value={end.card.min} onChange={(ev) => setEnd(i, { card: { ...end.card, min: Number(ev.target.value) as 0 | 1 } })} aria-label="Bản số nhỏ nhất" title="Nhỏ nhất: mỗi thực thể tham gia ít nhất mấy lần">
              <option value={0}>0</option>
              <option value={1}>1</option>
            </select>
            <span className="muted">,</span>
            <select className="er-end-card" value={end.card.max} onChange={(ev) => setEnd(i, { card: { ...end.card, max: ev.target.value === '1' ? 1 : 'n' } })} aria-label="Bản số lớn nhất" title="Lớn nhất: mỗi thực thể tham gia nhiều nhất mấy lần">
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
