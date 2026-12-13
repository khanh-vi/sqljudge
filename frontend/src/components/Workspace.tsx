'use client';

import * as React from 'react';
import Link from 'next/link';
import { usePathname, useSearchParams } from 'next/navigation';
import { Clock, Code, Database, FileText, LogIn, RefreshCw, Play, Send, Table } from 'lucide-react';
import type { Contest, Problem, SchemaMetadata, SqlDialect, TableMetadata } from '@/types/fulgor';
import { ApiHttpError, getDataProvider } from '@/services/data-provider';
import { isLiveApiMode } from '@/services/auth-session';
import { useSqlValidator } from '@/workers/use-sql-validator';
import { DEFAULT_DIALECT, DIALECTS, DIALECT_LABEL, MODE_LABEL, contestStatus, useAuthSession, useNow } from '@/lib/ui';
import { Countdown, DialectBadge, DifficultyBadge, TagChip, tint } from '@/components/ui-kit';
import { Markdown } from '@/components/Markdown';
import { SqlEditor } from '@/components/SqlEditor';
import { ResultPanel, type ResultState } from '@/components/ResultPanel';
import { Splitter, useStoredSize } from '@/components/Splitter';

// Khoá mới (v2) để ai từng chọn SQLite trước đây cũng bắt đầu lại với SQL Server.
const DIALECT_KEY = 'sqljudge-dialect-v2';

function readStorage(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}
function writeStorage(key: string, value: string) {
  try { localStorage.setItem(key, value); } catch { /* bỏ qua */ }
}

/** Câu CREATE TABLE dựng lại từ mô tả cấu trúc bảng. */
function createTableSql(t: TableMetadata): string {
  const cols = t.columns.map((c) => `  ${c.name} ${c.type}${c.nullable || c.is_pk ? '' : ' NOT NULL'}`);
  const pk = t.columns.filter((c) => c.is_pk).map((c) => c.name);
  if (pk.length) cols.push(`  PRIMARY KEY (${pk.join(', ')})`);
  for (const c of t.columns) {
    if (c.fk_ref) cols.push(`  FOREIGN KEY (${c.name}) REFERENCES ${c.fk_ref.table}(${c.fk_ref.column})`);
  }
  return `CREATE TABLE ${t.name} (\n${cols.join(',\n')}\n);`;
}

function workspaceError(error: unknown, fallback: string): string {
  if (!(error instanceof ApiHttpError)) return fallback;
  if (error.status === 401) return 'Bạn cần đăng nhập hoặc phiên đăng nhập đã hết hạn.';
  if (error.code === 'ACTIVE_JUDGING_IN_PROGRESS') return 'Bài nộp trước vẫn đang được chấm. Vui lòng đợi kết quả.';
  if (error.code === 'RATE_LIMIT_EXCEEDED' || error.code === 'DRY_RUN_RATE_LIMIT_EXCEEDED' || error.code === 'SUBNET_RATE_LIMIT_EXCEEDED') {
    const seconds = error.message.match(/(\d+)\s*s(?:econds?)?/i)?.[1];
    return seconds ? `Bạn thao tác quá nhanh. Vui lòng thử lại sau ${seconds} giây.` : 'Bạn thao tác quá nhanh. Vui lòng thử lại sau.';
  }
  if (error.code === 'AST_VALIDATION_ERROR' || error.code === 'AST_FIREWALL_VIOLATION') {
    if (/empty submission/i.test(error.message)) return 'Bạn chưa viết câu SQL nào.';
    if (/security policy violation/i.test(error.message)) return 'Câu SQL vi phạm chính sách bảo mật. Vui lòng kiểm tra lại câu lệnh.';
    return 'Câu SQL không hợp lệ. Vui lòng kiểm tra cú pháp và yêu cầu của đề.';
  }
  return /[^\x00-\x7F]/.test(error.message) ? error.message : fallback;
}

export function Workspace({ problem, schema, contest }: { problem: Problem; schema: SchemaMetadata | null; contest?: Contest | null }) {
  const provider = getDataProvider();
  const pathname = usePathname();
  const searchParams = useSearchParams();
  const session = useAuthSession();
  const now = useNow();
  const needsLogin = isLiveApiMode() && session === null;
  const currentQuery = searchParams.toString();
  const currentPath = currentQuery ? `${pathname}?${currentQuery}` : pathname;
  const loginHref = `/login?next=${encodeURIComponent(currentPath)}`;
  const [tab, setTab] = React.useState<'statement' | 'samples'>('statement');
  // Chỉ cho chọn loại SQL mà đề có dữ liệu chấm (đề T-SQL trong problem-bank chỉ có SQL Server).
  const dialects = React.useMemo(() => {
    const supported = problem.supported_dialects;
    const list = supported?.length ? DIALECTS.filter((d) => supported.includes(d)) : DIALECTS;
    return list.length ? list : DIALECTS;
  }, [problem.supported_dialects]);
  const [preferredDialect, setPreferredDialect] = React.useState<SqlDialect>(DEFAULT_DIALECT);
  const dialect: SqlDialect = dialects.includes(preferredDialect)
    ? preferredDialect
    : dialects.includes(DEFAULT_DIALECT) ? DEFAULT_DIALECT : dialects[0];
  const [code, setCode] = React.useState('');
  const [codeVersion, setCodeVersion] = React.useState(0);
  const [ready, setReady] = React.useState(false);
  const [result, setResult] = React.useState<ResultState>({ kind: 'idle' });
  const [solvedNow, setSolvedNow] = React.useState(false);
  const [leftW, setLeftW] = useStoredSize('lam-bai-rong-trai');
  const [editorH, setEditorH] = useStoredSize('lam-bai-cao-editor');
  const busy = result.kind === 'running';

  const draftKey = `draft:${contest ? `c-${contest.slug}:` : ''}${problem.slug}:${dialect}`;
  const starter = problem.starter_queries[dialect] ?? '';

  // Bản nháp chỉ lưu trên trình duyệt này, mỗi đề và mỗi loại SQL một bản.
  React.useEffect(() => {
    const saved = readStorage(DIALECT_KEY) as SqlDialect | null;
    if (saved && DIALECTS.includes(saved)) setPreferredDialect(saved);
    setReady(true);
  }, []);
  React.useEffect(() => {
    if (!ready) return;
    setCode(readStorage(draftKey) ?? starter);
    setCodeVersion((n) => n + 1);
  }, [ready, draftKey, starter]);

  const updateCode = (v: string) => {
    setCode(v);
    writeStorage(draftKey, v);
  };
  const changeDialect = (d: SqlDialect) => {
    setPreferredDialect(d);
    writeStorage(DIALECT_KEY, d);
  };
  const reset = () => {
    if (code.trim() && code !== starter && !window.confirm('Xoá nội dung trong editor và trở về câu lệnh gợi ý ban đầu?')) return;
    updateCode(starter);
    setCodeVersion((n) => n + 1);
  };

  const { markers, summary } = useSqlValidator({
    sql: code,
    dialect,
    mode: problem.mode,
    allowedTables: problem.allowed_tables,
    forbiddenKeywords: problem.forbidden_ast_keywords,
  });

  const contestState = contest && now !== null ? contestStatus(contest, now) : null;

  const run = async () => {
    if (busy) return;
    if (needsLogin) {
      setResult({ kind: 'error', message: 'Bạn cần đăng nhập để chạy thử và nộp bài.', loginHref });
      return;
    }
    if (!code.replace(/\/\*[\s\S]*?\*\//g, '').replace(/--[^\r\n]*/g, '').trim()) { setResult({ kind: 'error', message: 'Bạn chưa viết câu SQL nào.' }); return; }
    setResult({ kind: 'running', mode: 'run' });
    try {
      const diff = await provider.runQuery(problem.slug, dialect, code);
      setResult({ kind: 'run', diff });
    } catch (e) {
      const isAuthErr = e instanceof ApiHttpError && e.status === 401;
      setResult({
        kind: 'error',
        message: workspaceError(e, 'Chạy thử thất bại. Vui lòng kiểm tra câu SQL và thử lại.'),
        loginHref: isAuthErr ? loginHref : undefined,
      });
    }
  };

  const unsubscribeRef = React.useRef<(() => void) | null>(null);
  React.useEffect(() => () => unsubscribeRef.current?.(), []);

  const submit = async () => {
    if (busy) return;
    if (needsLogin) {
      setResult({ kind: 'error', message: 'Bạn cần đăng nhập để chạy thử và nộp bài.', loginHref });
      return;
    }
    if (!code.replace(/\/\*[\s\S]*?\*\//g, '').replace(/--[^\r\n]*/g, '').trim()) { setResult({ kind: 'error', message: 'Bạn chưa viết câu SQL nào.' }); return; }
    setResult({ kind: 'running', mode: 'submit' });
    try {
      const { submissionId } = await provider.submitQuery(problem.id, dialect, code, contest?.id);
      unsubscribeRef.current?.();
      unsubscribeRef.current = provider.subscribeSubmissionProgress(submissionId, (ev) => {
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
          score: ev.score ?? 0,
          diff: ev.diff,
        });
        if (ok) setSolvedNow(true);
        unsubscribeRef.current?.();
        unsubscribeRef.current = null;
      });
    } catch (e) {
      const isAuthErr = e instanceof ApiHttpError && e.status === 401;
      setResult({
        kind: 'error',
        message: workspaceError(e, 'Nộp bài thất bại. Vui lòng kiểm tra câu SQL và thử lại.'),
        loginHref: isAuthErr ? loginHref : undefined,
      });
    }
  };

  const tables = schema?.tables ?? [];
  const allowed = new Set(problem.allowed_tables.map((t) => t.toUpperCase()));
  const shownTables = allowed.size ? tables.filter((t) => allowed.has(t.name.toUpperCase())) : tables;
  const visibleTables = shownTables.length ? shownTables : tables;
  const label = contest?.problems.find((p) => p.problem_id === problem.id)?.display_label;
  const lintError = markers.find((m) => m.severity === 'error');

  return (
    <div className="workspace" style={{ '--ws-left': leftW ? `${leftW}px` : undefined } as React.CSSProperties}>
      {/* ---------------- Bên trái: đề bài ---------------- */}
      <section className="pane" aria-label="Đề bài">
        <div className="pane-head">
          <div className="tabs" role="tablist">
            <button type="button" role="tab" aria-selected={tab === 'statement'} className={`tab${tab === 'statement' ? ' active' : ''}`} onClick={() => setTab('statement')}>
              <FileText />Đề bài
            </button>
            <button type="button" role="tab" aria-selected={tab === 'samples'} className={`tab${tab === 'samples' ? ' active' : ''}`} onClick={() => setTab('samples')}>
              <Table />Dữ liệu mẫu
            </button>
          </div>
        </div>

        <div className="pane-body">
          {contest ? (
            <nav className="breadcrumb">
              <Link href={`/contests/${contest.slug}`}>{contest.title}</Link><span className="sep">/</span>
              <Link href={`/contests/${contest.slug}/standings`}>Bảng xếp hạng</Link>
            </nav>
          ) : (
            <nav className="breadcrumb"><Link href="/problems">Luyện tập</Link><span className="sep">/</span><span className="mono">{problem.code}</span></nav>
          )}

          <h1 className="problem-title">{label && <span className="label">{label}.</span>}{problem.title}</h1>
          <div className="meta">
            <DifficultyBadge value={problem.difficulty} />
            <span className="badge">{MODE_LABEL[problem.mode]}</span>
            <DialectBadge dialect={dialect} icon={<Database />} />
            <span className="badge"><Clock /> {problem.time_limit_ms} ms</span>
            {problem.strict_order && <span className="badge badge-warn">Xét thứ tự dòng</span>}
            {problem.tags.map((t) => <TagChip key={t.slug} tag={t} href={`/problems?tag=${t.slug}`} />)}
          </div>

          {tab === 'statement' ? (
            <>
              <Markdown source={problem.statement_md} />
              {problem.tags.some((t) => t.slug === 'dai-so-quan-he') && (
                <p className="small">
                  <Link href={`/on-thi?de=${problem.slug}`}>Làm đề này bằng đại số quan hệ ở trang Ôn thi →</Link>
                </p>
              )}
              {problem.forbidden_ast_keywords.length > 0 && (
                <p className="small muted">Không được dùng: {problem.forbidden_ast_keywords.map((k) => <code key={k} style={{ marginRight: '.3rem' }}>{k}</code>)}</p>
              )}

              {problem.hint_md && (
                <details className="reveal">
                  <summary>Xem gợi ý</summary>
                  <Markdown source={problem.hint_md} />
                </details>
              )}
              {problem.editorial_md && (
                (problem.is_solved || solvedNow) ? (
                  <details className="reveal">
                    <summary>Xem lời giải</summary>
                    <Markdown source={problem.editorial_md} />
                  </details>
                ) : (
                  <p className="small muted" style={{ marginTop: '.8rem' }}>Lời giải sẽ hiện sau khi bạn giải đúng đề này.</p>
                )
              )}

              <div className="section-title">Cấu trúc CSDL</div>
              {visibleTables.length === 0 ? (
                <p className="muted">Không có thông tin cấu trúc bảng.</p>
              ) : (
                <>
                  <div className="schema">
                    {visibleTables.map((t) => (
                      <div className="schema-table" key={t.name} style={tint(t.name)}>
                        <header><Table />{t.name}</header>
                        <ul>
                          {t.columns.map((c) => (
                            <li key={c.name}>
                              <span>
                                {c.is_pk ? <span className="key key-pk" title="Khoá chính">PK</span>
                                  : c.is_fk ? <span className="key key-fk" title="Khoá ngoại">FK</span> : null}
                              </span>
                              <span>{c.name}</span>
                              <span className="type">{c.type.toLowerCase()}{!c.nullable && !c.is_pk ? ' · not null' : ''}</span>
                              {c.fk_ref && <span className="fk-ref">→ {c.fk_ref.table}.{c.fk_ref.column}</span>}
                            </li>
                          ))}
                        </ul>
                      </div>
                    ))}
                  </div>
                  <details className="raw-sql">
                    <summary>Xem câu lệnh CREATE TABLE</summary>
                    <pre>{visibleTables.map(createTableSql).join('\n\n')}</pre>
                  </details>
                </>
              )}
            </>
          ) : (
            <>
              <p className="muted small">
                Dữ liệu của test mẫu. Nút <strong>Chạy thử</strong> chạy câu SQL của bạn trên đúng dữ liệu này.
                Khi <strong>Nộp bài</strong>, hệ thống chấm thêm trên các bộ dữ liệu ẩn.
              </p>
              {visibleTables.map((t) => (
                <div className="sample-table" key={t.name}>
                  <h4 style={tint(t.name)}><Table />{t.name} <span className="muted">· {t.sample_rows?.length ?? 0} dòng</span></h4>
                  <div className="data-wrap">
                    <table className="data-table">
                      <thead><tr>{t.columns.map((c) => <th key={c.name}>{c.name}</th>)}</tr></thead>
                      <tbody>
                        {(t.sample_rows ?? []).map((row, i) => (
                          <tr key={i}>
                            {row.map((v, j) => (
                              <td key={j} className={typeof v === 'number' ? 'n' : undefined}>
                                {v === null ? <span className="null">NULL</span> : String(v)}
                              </td>
                            ))}
                          </tr>
                        ))}
                        {!t.sample_rows?.length && <tr><td colSpan={t.columns.length} className="muted">(bảng rỗng)</td></tr>}
                      </tbody>
                    </table>
                  </div>
                </div>
              ))}
              {visibleTables.length === 0 && <p className="muted">Đề chưa có test mẫu.</p>}
            </>
          )}
        </div>
      </section>

      <Splitter target="prev" size={leftW} onResize={setLeftW} min={300} maxRatio={0.7} label="Đổi độ rộng khung đề" />

      {/* ---------------- Bên phải: editor + kết quả ---------------- */}
      <section className="pane editor-pane">
        <div className="pane-head">
          <div className="editor-title">
            <Code />SQL
            <select
              value={dialect}
              onChange={(e) => changeDialect(e.target.value as SqlDialect)}
              disabled={dialects.length < 2}
              title={dialects.length < 2 ? `Đề này chỉ làm bằng ${DIALECT_LABEL[dialect]}` : undefined}
              aria-label="Loại SQL"
            >
              {dialects.map((d) => <option key={d} value={d}>{DIALECT_LABEL[d]}</option>)}
            </select>
          </div>
          {contest && contestState === 'running' && (
            <div className="deadline-bar"><Clock /> Còn lại <strong><Countdown target={contest.end_time} /></strong></div>
          )}
          {contest && contestState === 'ended' && (
            <div className="deadline-bar">Kỳ thi đã kết thúc · không tính điểm</div>
          )}
          <button type="button" className="btn btn-ghost btn-sm" onClick={reset} title="Trở về câu lệnh gợi ý ban đầu">
            <RefreshCw />Làm lại
          </button>
        </div>

        <div className="editor-wrap" style={editorH ? { flex: `0 0 ${editorH}px` } : undefined}>
          <div className="editor">
            {ready && (
              <SqlEditor value={code} version={codeVersion} onChange={updateCode} schema={schema} markers={markers} onRun={run} onSubmit={submit} />
            )}
          </div>
        </div>
        <Splitter axis="y" target="prev" size={editorH} onResize={setEditorH} min={120} maxRatio={0.8} label="Đổi chiều cao ô soạn" />

        <div className="action-bar">
          {code.trim() && (lintError || !summary.isValid
            ? <span className="lint bad small" title={lintError?.message ?? summary.error}>{lintError?.message ?? summary.error ?? 'Câu lệnh có lỗi'}</span>
            : <span className="lint ok hide-sm">Cú pháp hợp lệ</span>)}
          <span className="muted small hide-sm"><span className="kbd">Ctrl</span> + <span className="kbd">Enter</span> chạy thử</span>
          <span className="spacer" />
          {needsLogin ? (
            <Link href={loginHref} className="btn btn-primary">
              <LogIn />Đăng nhập để chạy thử và nộp bài
            </Link>
          ) : (
            <>
              <button type="button" className="btn" onClick={run} disabled={busy}><Play />Chạy thử</button>
              <button type="button" className="btn btn-success" onClick={submit} disabled={busy}><Send />Nộp bài</button>
            </>
          )}
        </div>

        <div className="result-panel" aria-live="polite">
          <ResultPanel state={result} />
        </div>
      </section>
    </div>
  );
}
