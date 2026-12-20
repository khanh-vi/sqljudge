'use client';

import * as React from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { BookOpen, Code, Copy, Eye, FileText, ListOrdered, Play, RefreshCw, Send, Sigma, Table } from 'lucide-react';
import type { Problem, ResultSetDiff, SchemaMetadata } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { useAsync, useCurrentUser } from '@/lib/ui';
import { compileRelAlg, loadPracticeContext, schemaFromMetadata, type RelAlgResult } from '@/lib/relalg';
import { DifficultyBadge, Empty, Loading, StatusIcon, tint } from '@/components/ui-kit';
import { Splitter, useStoredSize } from '@/components/Splitter';
import { Markdown } from '@/components/Markdown';
import { ResultPanel, type ResultState } from '@/components/ResultPanel';
import { ErrorPointer, RaEditor, SymbolBar, type RaEditorHandle } from './RaEditor';

export const RA_TAG = 'dai-so-quan-he';
/** Giới hạn bài nộp của máy chủ (MAX_SOURCE_CODE_BYTES trong routes/submissions.rs) */
const MAX_SOURCE_BYTES = 65_536;

type Cell = string | number | boolean | null;
type Rows = { columns: string[]; rows: Cell[][]; total: number };
type RunState = { kind: 'idle' } | { kind: 'running' } | { kind: 'error'; message: string } | { kind: 'rows'; data: Rows };

const EXAMPLES: { label: string; code: string }[] = [
  {
    label: 'Chọn và chiếu',
    code: `-- Học viên lớp K11 sinh năm 1986\nπ_{MAHV, HO, TEN}(σ_{MALOP = 'K11' ∧ YEAR(NGSINH) = 1986}(HOCVIEN))`,
  },
  {
    label: 'Kết và gán',
    code: `-- Học viên thi CSDL lần 1 không đạt, kèm tên lớp\nA ← σ_{MAMH = 'CSDL' ∧ LANTHI = 1 ∧ KQUA = 'Khong Dat'}(KETQUATHI)\nB ← A ⋈ HOCVIEN ⋈ LOP\nKQ ← π_{MAHV, HO, TEN, TENLOP}(B)`,
  },
  {
    label: 'Gom nhóm',
    code: `-- Khoa có nhiều giáo viên nhất\nT ← MAKHOA ℑ_{COUNT(MAGV) → SoGV}(GIAOVIEN)\nM ← ℑ_{MAX(SoGV) → Nhieu}(T)\nKQ ← π_{MAKHOA, TENKHOA}(σ_{SoGV = Nhieu}(T × M) ⋈ KHOA)`,
  },
  {
    label: 'Phép chia',
    code: `-- Lớp được dạy mọi môn mà giáo viên GV07 dạy\nπ_{MALOP, MAMH}(GIANGDAY) ÷ π_{MAMH}(σ_{MAGV = 'GV07'}(GIANGDAY))`,
  },
];

/** CSDL của một đề theo mã đề: QLBH-DS01 thuộc QLBH. */
const codeGroup = (code?: string) => code?.replace(/-DS.*$/, '');

function readStorage(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function writeStorage(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* bỏ qua */
  }
}

const rowsOf = (d: ResultSetDiff): Rows => ({ columns: d.actual.columns, rows: d.actual.rows, total: d.actual.total_rows });

function RowsTable({ data }: { data: Rows }) {
  return (
    <div className="ra-rows">
      <div className="muted small">
        {data.total} dòng{data.total > data.rows.length ? ` · hiện ${data.rows.length}` : ''}
      </div>
      <div className="data-wrap">
        <table className="data-table">
          <thead>
            <tr>
              {data.columns.map((c, i) => (
                <th key={i}>{c}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {data.rows.length === 0 && (
              <tr>
                <td className="muted" colSpan={Math.max(1, data.columns.length)}>
                  (quan hệ rỗng)
                </td>
              </tr>
            )}
            {data.rows.map((r, i) => (
              <tr key={i}>
                {r.map((v, j) => (
                  <td key={j} className={typeof v === 'number' ? 'n' : undefined}>
                    {v === null ? <span className="null">NULL</span> : String(v)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function RunView({ state }: { state: RunState }) {
  if (state.kind === 'idle') return null;
  if (state.kind === 'running') return <div className="muted small">Đang chạy…</div>;
  if (state.kind === 'error') return <div className="msg-line error small">{state.message}</div>;
  return <RowsTable data={state.data} />;
}

/* ------------------------------------------------------------------------- */

export function RelAlgPractice() {
  const provider = getDataProvider();
  const params = useSearchParams();
  const slug = params.get('de');
  const activeUsername = useCurrentUser()?.username ?? null;
  const [accepted, setAccepted] = React.useState<{ user: string | null; slugs: Set<string> }>({ user: activeUsername, slugs: new Set() });

  const base = useAsync(async () => {
    const all = await provider.getProblems();
    const list = all.filter((p) => p.tags.some((t) => t.slug === RA_TAG)).sort((a, b) => a.code.localeCompare(b.code));
    const env = all.find((p) => /qlgv|giao-vu/.test(p.environment_slug))?.environment_slug ?? list[0]?.environment_slug ?? 'qlgv';
    const runner = all.find((p) => p.environment_slug === env)?.slug ?? null;
    // Tải sẵn lược đồ của các đề trong danh sách, để đổi đề không phải chờ server.
    const schemas: Record<string, SchemaMetadata | null> = {};
    await Promise.all(
      [...new Set([env, ...list.map((p) => p.environment_slug)])].map(async (name) => {
        schemas[name] = await provider.getSchemaMetadata(name);
      }),
    );
    return { list, env, runner, schemas };
  }, [activeUsername]);

  const select = (next: string | null) => {
    const sp = new URLSearchParams(params.toString());
    if (next) sp.set('de', next);
    else sp.delete('de');
    // Đổi địa chỉ ngay trên trình duyệt: router.replace phải chờ server web trả lời rồi mới đổi đề.
    window.history.replaceState(null, '', `/on-thi?${sp.toString()}`);
  };

  if (base.loading) return <Loading />;
  if (base.error || !base.data) {
    return (
      <div className="container">
        <div className="card">
          <Empty icon={<Sigma />} title="Không tải được dữ liệu">
            {base.error}
          </Empty>
        </div>
      </div>
    );
  }

  return <PracticeSelection key={slug ?? 'san-tap'} slug={slug} base={base.data} onSelect={select}
    accepted={accepted.user === activeUsername ? accepted.slugs : null}
    onAccepted={(value) => setAccepted((previous) => ({
      user: activeUsername,
      slugs: new Set([...(previous.user === activeUsername ? previous.slugs : []), value]),
    }))}
  />;
}

interface PracticeSelectionProps {
  slug: string | null;
  base: { list: Problem[]; env: string; runner: string | null; schemas: Record<string, SchemaMetadata | null> };
  onSelect: (slug: string | null) => void;
  accepted: Set<string> | null;
  onAccepted: (slug: string) => void;
}

/** Đề trong danh sách hiện ngay từ dữ liệu đã tải; đề khác (mở bằng đường dẫn) mới gọi server. */
function PracticeSelection(props: PracticeSelectionProps) {
  const { slug, base, onSelect, accepted, onAccepted } = props;
  const problem = slug ? base.list.find((p) => p.slug === slug) ?? null : null;
  const schema = base.schemas[problem?.environment_slug ?? base.env];
  if ((slug && !problem) || !schema) return <RemotePracticeSelection {...props} />;
  return (
    <RaWorkspace
      list={base.list}
      schema={schema}
      problem={problem}
      loadingProblem={false}
      runnerSlug={problem?.slug ?? base.runner}
      onSelect={onSelect}
      accepted={accepted}
      onAccepted={onAccepted}
    />
  );
}

function RemotePracticeSelection({ slug, base, onSelect, accepted, onAccepted }: PracticeSelectionProps) {
  const provider = getDataProvider();
  const current = useAsync(
    () => loadPracticeContext(slug, { environment: base.env, runner: base.runner },
      (value) => provider.getProblemBySlug(value), (environment) => provider.getSchemaMetadata(environment)),
    [slug, base.env, base.runner],
  );
  if (current.loading) return <Loading />;
  if (current.error || !current.data || (slug && !current.data.problem) || !current.data.schema) {
    return <div className="container"><div className="card"><Empty icon={<Sigma />} title="Không tải được dữ liệu">{current.error}</Empty></div></div>;
  }
  return (
    <RaWorkspace
      list={base.list}
      schema={current.data.schema}
      problem={current.data.problem}
      loadingProblem={false}
      runnerSlug={current.data.runner}
      onSelect={onSelect}
      accepted={accepted}
      onAccepted={onAccepted}
    />
  );
}

function RaWorkspace({
  list,
  schema,
  problem,
  loadingProblem,
  runnerSlug,
  onSelect,
  accepted,
  onAccepted,
}: {
  list: Problem[];
  schema: SchemaMetadata | null;
  problem: Problem | null;
  loadingProblem: boolean;
  runnerSlug: string | null;
  onSelect: (slug: string | null) => void;
  accepted: Set<string> | null;
  onAccepted: (slug: string) => void;
}) {
  const provider = getDataProvider();
  const editor = React.useRef<RaEditorHandle>(null);
  const [leftTab, setLeftTab] = React.useState<'de' | 'luoc-do' | 'ky-hieu'>('de');
  const [leftW, setLeftW] = useStoredSize('ra-rong-trai');
  const [editorH, setEditorH] = useStoredSize('ra-cao-editor');
  const [outTab, setOutTab] = React.useState<'ket-qua' | 'tung-buoc' | 'sql'>('ket-qua');
  const draftKey = `ra-draft:${problem?.slug ?? 'san-tap'}`;
  const [code, setCode] = React.useState('');
  const [ready, setReady] = React.useState(false);
  const [result, setResult] = React.useState<ResultState>({ kind: 'idle' });
  const [freeRun, setFreeRun] = React.useState<RunState>({ kind: 'idle' });
  const [stepRuns, setStepRuns] = React.useState<Record<string, RunState>>({});
  const resultCode = React.useRef('');
  const stepCode = React.useRef('');
  const busy = result.kind === 'running' || freeRun.kind === 'running';

  React.useEffect(() => {
    setCode(readStorage(draftKey) ?? '');
    setReady(true);
  }, [draftKey]);

  const update = (v: string) => {
    setCode(v);
    writeStorage(draftKey, v);
  };

  const raSchema = React.useMemo(() => (schema ? schemaFromMetadata(schema) : {}), [schema]);
  const compiled: RelAlgResult | null = React.useMemo(
    () => (code.replace(/--.*$/gm, '').trim() ? compileRelAlg(code, raSchema) : null),
    [code, raSchema],
  );
  const visibleStepRuns = stepCode.current === code ? stepRuns : {};

  const execute = async (sql: string): Promise<ResultSetDiff> => {
    if (!runnerSlug) throw new Error('Chưa có đề nào trên CSDL này để chạy thử.');
    const size = new TextEncoder().encode(sql).length;
    if (size > MAX_SOURCE_BYTES) {
      throw new Error(`Câu SQL dịch ra dài ${Math.ceil(size / 1024)} KB, vượt giới hạn ${MAX_SOURCE_BYTES / 1024} KB. Hãy gộp bớt các phép gán.`);
    }
    return provider.runQuery(runnerSlug, 'mssql', sql);
  };

  const run = async () => {
    if (busy) return;
    setOutTab('ket-qua');
    resultCode.current = code;
    if (!compiled) {
      if (problem) setResult({ kind: 'error', message: 'Bạn chưa viết biểu thức nào.' });
      else setFreeRun({ kind: 'error', message: 'Bạn chưa viết biểu thức nào.' });
      return;
    }
    if (!compiled.ok) {
      const message = `Dòng ${compiled.error.line}, cột ${compiled.error.col}: ${compiled.error.message}`;
      if (problem) setResult({ kind: 'error', message });
      else setFreeRun({ kind: 'error', message });
      return;
    }
    if (!problem) {
      setFreeRun({ kind: 'running' });
      try {
        setFreeRun({ kind: 'rows', data: rowsOf(await execute(compiled.sql)) });
      } catch (e) {
        setFreeRun({ kind: 'error', message: e instanceof Error ? e.message : 'Chạy thất bại.' });
      }
      return;
    }
    setResult({ kind: 'running', mode: 'run' });
    try {
      setResult({ kind: 'run', diff: await execute(compiled.sql) });
    } catch (e) {
      setResult({ kind: 'error', message: e instanceof Error ? e.message : 'Chạy thử thất bại.' });
    }
  };

  const unsubscribe = React.useRef<(() => void) | null>(null);
  React.useEffect(() => () => unsubscribe.current?.(), []);

  const submit = async () => {
    if (busy || !problem) return;
    setOutTab('ket-qua');
    resultCode.current = code;
    if (!compiled || !compiled.ok) {
      setResult({ kind: 'error', message: compiled && !compiled.ok ? `Dòng ${compiled.error.line}: ${compiled.error.message}` : 'Bạn chưa viết biểu thức nào.' });
      return;
    }
    // Giữ biểu thức gốc dưới dạng chú thích để xem lại bài nộp, nếu còn vừa giới hạn của máy chủ
    const bytes = (s: string) => new TextEncoder().encode(s).length;
    const withRa = `-- Đại số quan hệ:\n${code
      .trim()
      .split('\n')
      .map((l) => `-- ${l}`)
      .join('\n')}\n${compiled.sql}`;
    const source = bytes(withRa) <= MAX_SOURCE_BYTES ? withRa : compiled.sql;
    if (bytes(source) > MAX_SOURCE_BYTES) {
      setResult({
        kind: 'error',
        message: `Câu SQL dịch ra dài ${Math.ceil(bytes(source) / 1024)} KB, vượt giới hạn ${MAX_SOURCE_BYTES / 1024} KB của bài nộp. Hãy gộp bớt các phép gán.`,
      });
      return;
    }
    setResult({ kind: 'running', mode: 'submit' });
    try {
      const { submissionId } = await provider.submitQuery(problem.id, 'mssql', source);
      unsubscribe.current?.();
      unsubscribe.current = provider.subscribeSubmissionProgress(submissionId, (ev) => {
        if (ev.verdict === 'Judging' || ev.verdict === 'Pending') {
          setResult({ kind: 'running', mode: 'submit', current: ev.current_dataset, total: ev.total_datasets });
          return;
        }
        const ok = ev.verdict === 'Accepted';
        const passed = ok ? ev.total_datasets : ev.current_dataset;
        setResult({
          kind: 'submit',
          submissionId,
          verdict: ev.verdict,
          passed,
          total: ev.total_datasets,
          score: ok ? 100 : Math.round((passed / Math.max(ev.total_datasets, 1)) * 100),
          diff: ev.diff,
        });
        if (ok) onAccepted(problem.slug);
        unsubscribe.current?.();
        unsubscribe.current = null;
      });
    } catch (e) {
      setResult({ kind: 'error', message: e instanceof Error ? e.message : 'Nộp bài thất bại.' });
    }
  };

  const runStep = async (sql: string) => {
    if (stepCode.current !== code) {
      stepCode.current = code;
      setStepRuns({});
    }
    setStepRuns((s) => ({ ...s, [sql]: { kind: 'running' } }));
    try {
      const data = rowsOf(await execute(sql));
      if (stepCode.current === code) setStepRuns((s) => ({ ...s, [sql]: { kind: 'rows', data } }));
    } catch (e) {
      if (stepCode.current === code) setStepRuns((s) => ({ ...s, [sql]: { kind: 'error', message: e instanceof Error ? e.message : 'Chạy thất bại.' } }));
    }
  };

  const reset = () => {
    if (code.trim() && !window.confirm('Xoá biểu thức đang viết?')) return;
    update('');
  };

  const steps = compiled?.ok
    ? [
        ...compiled.steps,
        ...(compiled.steps.length && compiled.steps[compiled.steps.length - 1].sql === compiled.sql
          ? []
          : [{ name: 'Kết quả', line: 0, columns: compiled.columns, sql: compiled.sql }]),
      ]
    : [];
  const index = problem ? list.findIndex((p) => p.slug === problem.slug) : -1;
  const tables = schema?.tables ?? [];

  return (
    <div className="workspace onthi-ws" style={{ '--ws-left': leftW ? `${leftW}px` : undefined } as React.CSSProperties}>
      {/* ---------------- Bên trái ---------------- */}
      <section className="pane" aria-label="Đề bài">
        <div className="pane-head">
          <div className="tabs" role="tablist">
            <button type="button" role="tab" aria-selected={leftTab === 'de'} className={`tab${leftTab === 'de' ? ' active' : ''}`} onClick={() => setLeftTab('de')}>
              <FileText />
              Đề
            </button>
            <button type="button" role="tab" aria-selected={leftTab === 'luoc-do'} className={`tab${leftTab === 'luoc-do' ? ' active' : ''}`} onClick={() => setLeftTab('luoc-do')}>
              <Table />
              Lược đồ
            </button>
            <button type="button" role="tab" aria-selected={leftTab === 'ky-hieu'} className={`tab${leftTab === 'ky-hieu' ? ' active' : ''}`} onClick={() => setLeftTab('ky-hieu')}>
              <BookOpen />
              Ký hiệu
            </button>
          </div>
        </div>

        <div className="pane-body">
          {leftTab === 'de' && (
            <>
              <nav className="ra-picker" aria-label="Chọn bài">
                <button type="button" className={`ra-pick${!problem && !loadingProblem ? ' active' : ''}`} onClick={() => onSelect(null)}>
                  Sân tập
                </button>
                {list.map((p, i) => (
                  <React.Fragment key={p.slug}>
                    {codeGroup(p.code) !== codeGroup(list[i - 1]?.code) && <span className="ra-group">{codeGroup(p.code)}</span>}
                    <button
                      type="button"
                      title={p.title}
                      className={`ra-pick${problem?.slug === p.slug ? ' active' : ''}`}
                      onClick={() => onSelect(p.slug)}
                    >
                      <StatusIcon state={p.is_solved || accepted?.has(p.slug) || (problem?.slug === p.slug && problem.is_solved) ? 'solved' : null} />
                      {p.code.replace(/^.*-DS/, '')}
                    </button>
                  </React.Fragment>
                ))}
              </nav>

              {loadingProblem ? (
                <Loading />
              ) : problem ? (
                <>
                  <h1 className="problem-title">{problem.title}</h1>
                  <div className="meta">
                    <span className="mono muted small">{problem.code}</span>
                    <DifficultyBadge value={problem.difficulty} />
                    {problem.tags
                      .filter((t) => t.slug !== RA_TAG)
                      .map((t) => (
                        <span key={t.slug} className="badge">
                          {t.name}
                        </span>
                      ))}
                  </div>
                  <Markdown source={problem.statement_md} />
                  <p className="small muted">
                    Biểu thức được dịch sang SQL rồi chấm như bài SQL thường: so theo vị trí cột, không xét tên cột và thứ tự dòng.
                  </p>
                  <div className="ra-nav">
                    {index > 0 && (
                      <button type="button" className="btn btn-sm" onClick={() => onSelect(list[index - 1].slug)}>
                        ← {list[index - 1].code}
                      </button>
                    )}
                    <span className="spacer" />
                    {index >= 0 && index < list.length - 1 && (
                      <button type="button" className="btn btn-sm" onClick={() => onSelect(list[index + 1].slug)}>
                        {list[index + 1].code} →
                      </button>
                    )}
                  </div>
                </>
              ) : (
                <>
                  <h1 className="problem-title">Sân tập</h1>
                  <p className="muted">
                    Viết tự do trên CSDL {schema?.environment_name ?? 'Quản lý giáo vụ'}. Chạy để xem kết quả, mở tab Từng bước để xem quan hệ trung gian của mỗi phép gán.
                  </p>
                  <div className="section-title">Mẫu</div>
                  <div className="ra-examples">
                    {EXAMPLES.map((ex) => (
                      <button
                        type="button"
                        key={ex.label}
                        className="ra-example"
                        onClick={() => {
                          if (code.trim() && !window.confirm('Thay biểu thức đang viết bằng mẫu này?')) return;
                          update(ex.code);
                        }}
                      >
                        <strong>{ex.label}</strong>
                        <code>{ex.code.split('\n').slice(1).join('\n')}</code>
                      </button>
                    ))}
                  </div>
                  {list.length === 0 && <p className="small muted">Chưa có bài tập đại số quan hệ nào trên máy chủ.</p>}
                </>
              )}
            </>
          )}

          {leftTab === 'luoc-do' && (
            <>
              <p className="small muted" style={{ marginTop: 0 }}>
                Bấm vào tên bảng hoặc thuộc tính để chèn vào biểu thức. Thuộc tính gạch chân là khoá chính.
              </p>
              <div className="ra-schema">
                {tables.map((t) => (
                  <div key={t.name} className="ra-rel" style={tint(t.name)}>
                    <button type="button" className="rel" onClick={() => editor.current?.insert(t.name)}>
                      {t.name}
                    </button>
                    <span className="paren">(</span>
                    {t.columns.map((c, i) => (
                      <React.Fragment key={c.name}>
                        <button type="button" className={`attr${c.is_pk ? ' pk' : ''}`} title={c.type} onClick={() => editor.current?.insert(c.name)}>
                          {c.name}
                        </button>
                        {i < t.columns.length - 1 && <span className="paren">, </span>}
                      </React.Fragment>
                    ))}
                    <span className="paren">)</span>
                    {t.sample_rows && t.sample_rows.length > 0 && (
                      <details className="raw-sql">
                        <summary>Dữ liệu mẫu · {t.sample_rows.length} dòng</summary>
                        <div className="data-wrap">
                          <table className="data-table">
                            <thead>
                              <tr>
                                {t.columns.map((c) => (
                                  <th key={c.name}>{c.name}</th>
                                ))}
                              </tr>
                            </thead>
                            <tbody>
                              {t.sample_rows.map((row, i) => (
                                <tr key={i}>
                                  {row.map((v, j) => (
                                    <td key={j}>{v === null ? <span className="null">NULL</span> : String(v)}</td>
                                  ))}
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                      </details>
                    )}
                  </div>
                ))}
                {tables.length === 0 && <p className="muted">Không có thông tin lược đồ.</p>}
              </div>
            </>
          )}

          {leftTab === 'ky-hieu' && <CheatSheet />}
        </div>
      </section>

      <Splitter target="prev" size={leftW} onResize={setLeftW} min={300} maxRatio={0.7} label="Đổi độ rộng khung đề" />

      {/* ---------------- Bên phải ---------------- */}
      <section className="pane editor-pane">
        <div className="pane-head">
          <div className="editor-title">
            <Sigma />
            Đại số quan hệ
          </div>
          <button type="button" className="btn btn-ghost btn-sm" onClick={reset}>
            <RefreshCw />
            Xoá
          </button>
        </div>
        <SymbolBar onInsert={(t) => editor.current?.insert(t)} />
        <div className="ra-edit-wrap" style={editorH ? { flex: `0 0 ${editorH}px` } : undefined}>
          {ready && (
            <RaEditor
              ref={editor}
              value={code}
              onChange={update}
              onRun={run}
              onSubmit={problem ? submit : undefined}
              errorAt={compiled && !compiled.ok ? compiled.error : null}
              placeholder={'KQ ← π_{MAHV, HO, TEN}(σ_{MALOP = \'K11\'}(HOCVIEN))'}
            />
          )}
        </div>
        <Splitter axis="y" target="prev" size={editorH} onResize={setEditorH} min={100} maxRatio={0.75} label="Đổi chiều cao ô soạn" />
        {compiled && !compiled.ok && <ErrorPointer source={code} {...compiled.error} />}
        {compiled?.ok && compiled.warnings.length > 0 && (
          <div className="ra-warn small">{compiled.warnings.join(' ')}</div>
        )}

        <div className="action-bar">
          {compiled?.ok && (
            <span className="lint ok hide-sm">
              Hợp lệ · {compiled.columns.length} thuộc tính{compiled.steps.length ? ` · ${compiled.steps.length} phép gán` : ''}
            </span>
          )}
          {compiled && !compiled.ok && <span className="lint bad small">Dòng {compiled.error.line}: chưa dịch được</span>}
          <span className="muted small hide-sm">
            <span className="kbd">Ctrl</span> + <span className="kbd">Enter</span> chạy
          </span>
          <span className="spacer" />
          <button type="button" className="btn" onClick={run} disabled={busy}>
            <Play />
            {problem ? 'Chạy thử' : 'Chạy'}
          </button>
          {problem && (
            <button type="button" className="btn btn-success" onClick={submit} disabled={busy}>
              <Send />
              Nộp bài
            </button>
          )}
        </div>

        <div className="ra-out-tabs tabs" role="tablist">
          <button type="button" role="tab" aria-selected={outTab === 'ket-qua'} className={`tab${outTab === 'ket-qua' ? ' active' : ''}`} onClick={() => setOutTab('ket-qua')}>
            <Eye />
            Kết quả
          </button>
          <button type="button" role="tab" aria-selected={outTab === 'tung-buoc'} className={`tab${outTab === 'tung-buoc' ? ' active' : ''}`} onClick={() => setOutTab('tung-buoc')}>
            <ListOrdered />
            Từng bước{steps.length > 0 && <span className="count">{steps.length}</span>}
          </button>
          <button type="button" role="tab" aria-selected={outTab === 'sql'} className={`tab${outTab === 'sql' ? ' active' : ''}`} onClick={() => setOutTab('sql')}>
            <Code />
            SQL
          </button>
        </div>

        <div className="result-panel" aria-live="polite">
          {outTab === 'ket-qua' &&
            (problem ? (
              <ResultPanel state={resultCode.current === code ? result : { kind: 'idle' }} />
            ) : freeRun.kind === 'idle' || resultCode.current !== code ? (
              <div className="result-empty">
                <div>
                  <Play />
                  Bấm Chạy để xem quan hệ kết quả.
                </div>
              </div>
            ) : (
              <RunView state={freeRun} />
            ))}

          {outTab === 'tung-buoc' &&
            (steps.length === 0 ? (
              <p className="muted small">
                {compiled && !compiled.ok ? 'Sửa lỗi để xem các bước.' : 'Viết biểu thức, mỗi phép gán T ← E sẽ là một bước.'}
              </p>
            ) : (
              <ol className="ra-steps">
                {steps.map((s, i) => {
                  const st = visibleStepRuns[s.sql] ?? { kind: 'idle' };
                  return (
                    <li key={`${s.name}-${i}`}>
                      <div className="head">
                        <span className="name">{s.name}</span>
                        {s.line > 0 && <span className="muted small">dòng {s.line}</span>}
                        <span className="cols">({s.columns.join(', ')})</span>
                        <button type="button" className="btn btn-sm" onClick={() => runStep(s.sql)} disabled={st.kind === 'running'}>
                          <Play />
                          Xem
                        </button>
                      </div>
                      <RunView state={st} />
                    </li>
                  );
                })}
              </ol>
            ))}

          {outTab === 'sql' &&
            (compiled?.ok ? (
              <div className="ra-sql">
                <button type="button" className="btn btn-sm" onClick={() => navigator.clipboard?.writeText(compiled.sql)}>
                  <Copy />
                  Chép
                </button>
                <pre>{compiled.sql}</pre>
                <p className="small muted">Câu SQL này được dịch ngay trên trình duyệt từ biểu thức bạn đang gõ (kể cả bản nháp lưu từ lần trước), chưa gửi lên server cho tới khi bạn bấm Chạy thử hoặc Nộp bài.</p>
                <p className="small muted">Mỗi phép toán là một CTE; tên CTE trùng tên quan hệ bạn gán. Kết quả cuối lấy DISTINCT vì quan hệ là tập hợp.</p>
              </div>
            ) : (
              <p className="muted small">Chưa có biểu thức hợp lệ.</p>
            ))}
        </div>
      </section>
    </div>
  );
}

/* ------------------------------------------------------------------------- */

const CHEAT: [string, string, string][] = [
  ['σ_{p}(R)', 'Chọn các bộ thoả p', "σ_{MALOP = 'K11'}(HOCVIEN)"],
  ['π_{A, B}(R)', 'Chiếu lên A, B (bỏ bộ trùng)', 'π_{MAHV, HO}(HOCVIEN)'],
  ['R ⋈ S', 'Kết tự nhiên trên các thuộc tính trùng tên', 'HOCVIEN ⋈ LOP'],
  ['R ⋈_{p} S', 'Kết theta', 'HOCVIEN ⋈_{HOCVIEN.MAHV = LOP.TRGLOP} LOP'],
  ['R ⋈_{A} S', 'Kết trên thuộc tính A', 'HOCVIEN ⋈_{MALOP} LOP'],
  ['R ⟕ S, ⟖, ⟗', 'Kết ngoài trái, phải, đầy đủ', 'KHOA ⟕_{TRGKHOA = MAGV} GIAOVIEN'],
  ['R ∪ S, R ∩ S, R − S', 'Hợp, giao, trừ (cùng số thuộc tính)', "π_{MAHV}(R) − π_{MAHV}(S)"],
  ['R × S', 'Tích Descartes', 'KETQUATHI × M'],
  ['R ÷ S', 'Chia: bộ của R đi với mọi bộ của S', 'π_{MAHV, MAMH}(KQ) ÷ π_{MAMH}(MH)'],
  ['G ℑ_{F(A) → T}(R)', 'Gom nhóm theo G; F là COUNT, SUM, AVG, MAX, MIN', 'MALOP ℑ_{COUNT(MAHV) → SL}(HOCVIEN)'],
  ['T ← E', 'Gán; sau đó dùng T như một bảng', 'HV2 ← HOCVIEN'],
  ['T(A, B) ← E', 'Gán và đổi tên thuộc tính', 'L(MA, SL) ← π_{MALOP, SISO}(LOP)'],
  ['ρ_{S}(R)', 'Đổi tên quan hệ', 'ρ_{X}(MONHOC)'],
];

const TYPING: [string, string][] = [
  ['←', '<-'],
  ['→', '->'],
  ['≤ ≥ ≠', '<=  >=  <> hoặc !='],
  ['∧ ∨ ¬', 'AND  OR  NOT'],
  ['σ π ρ', '\\sigma  \\pi  \\rho'],
  ['⋈ × ÷', '\\join  \\times  \\div'],
  ['∪ ∩ −', '\\cup  \\cap  -'],
];

function CheatSheet() {
  return (
    <div className="ra-cheat">
      <table>
        <tbody>
          {CHEAT.map(([sym, meaning, ex]) => (
            <tr key={sym}>
              <td className="sym">{sym}</td>
              <td>
                {meaning}
                <code>{ex}</code>
              </td>
            </tr>
          ))}
        </tbody>
      </table>

      <div className="section-title">Điều kiện</div>
      <p className="small">
        So sánh <code>= ≠ &lt; &gt; ≤ ≥</code>, nối bằng <code>∧ ∨ ¬</code>, tính toán <code>+ − * /</code>. Chuỗi trong nháy đơn{' '}
        <code>&apos;K11&apos;</code>, ngày dạng <code>&apos;20/10/2023&apos;</code>, hàm <code>YEAR MONTH DAY</code>, so với rỗng{' '}
        <code>= NULL</code>.
      </p>
      <p className="small">
        Thuộc tính có ở hai quan hệ thì ghi rõ <code>HOCVIEN.MALOP</code>. Thứ tự ưu tiên: σ π ℑ trước, rồi đến ⋈ × ÷, rồi ∩, cuối cùng ∪ −; không chắc thì thêm ngoặc.
      </p>

      <div className="section-title">Gõ nhanh</div>
      <table className="ra-typing">
        <tbody>
          {TYPING.map(([sym, keys]) => (
            <tr key={sym}>
              <td className="sym">{sym}</td>
              <td className="mono small">{keys}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="small muted">
        Chỉ số dưới viết <code>_{'{...}'}</code> hoặc <code>[...]</code>. Chú thích bắt đầu bằng <code>--</code>.{' '}
        <Link href="/problems?tag=dai-so-quan-he">Xem các bài trong trang Luyện tập</Link>
      </p>
    </div>
  );
}
