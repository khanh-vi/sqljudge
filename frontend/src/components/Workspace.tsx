'use client';

import * as React from 'react';
import Link from 'next/link';
import { usePathname, useSearchParams } from 'next/navigation';
import { Clock, Code, Copy, Database, FileText, History, LogIn, PenSquare, RefreshCw, Play, Send, Table, X } from 'lucide-react';
import type { Contest, Problem, SchemaMetadata, SqlDialect, Submission, TableMetadata } from '@/types/fulgor';
import { ApiHttpError, getDataProvider } from '@/services/data-provider';
import { isLiveApiMode } from '@/services/auth-session';
import { draftKey, readDraft, writeDraft } from '@/lib/practice-draft';
import { useSqlValidator } from '@/workers/use-sql-validator';
import {
  DEFAULT_DIALECT,
  DIALECTS,
  DIALECT_LABEL,
  MODE_LABEL,
  VERDICT_CODE,
  VERDICT_LABEL,
  contestStatus,
  formatDateTime,
  formatTime,
  isOrganizer,
  useAsync,
  useAuthSession,
  useCurrentUser,
  useNow,
  useRole,
} from '@/lib/ui';
import { Countdown, DialectBadge, DifficultyBadge, Loading, TagChip, tint } from '@/components/ui-kit';
import { PageNav } from '@/components/PageNav';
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

/** Các câu khác trong kỳ thi: nút Quay lại về trang kỳ thi chứ không về câu trước. */
const OTHER_PROBLEM = /^\/problems\/(?!editor)/;

export function Workspace({ problem, schema, contest }: { problem: Problem; schema: SchemaMetadata | null; contest?: Contest | null }) {
  const provider = getDataProvider();
  const pathname = usePathname();
  const searchParams = useSearchParams();
  const session = useAuthSession();
  const currentUser = useCurrentUser();
  const activeUsername = currentUser?.username ?? null;
  const now = useNow();
  const needsLogin = isLiveApiMode() && session === null;
  const currentQuery = searchParams.toString();
  const currentPath = currentQuery ? `${pathname}?${currentQuery}` : pathname;
  // Đề mở từ lớp học hoặc Ngân hàng đề thì đường dẫn trên trang dẫn về đúng nơi đó.
  const classCode = searchParams.get('class');
  const organizer = isOrganizer(useRole());
  const fromBank = organizer && searchParams.get('from') === 'bank';
  const origin = classCode
    ? { href: `/classes/${encodeURIComponent(classCode)}`, label: `Lớp ${classCode}` }
    : fromBank ? { href: '/ngan-hang-de', label: 'Ngân hàng đề' } : { href: '/problems', label: 'Luyện tập' };
  const { data: canEdit } = useAsync(
    async () => fromBank && (await provider.getEditableProblems()).some((p) => p.slug === problem.slug && !p.is_bank),
    [fromBank, problem.slug, activeUsername],
  );
  const loginHref = `/login?next=${encodeURIComponent(currentPath)}`;
  const [tab, setTab] = React.useState<'statement' | 'samples' | 'submissions'>('statement');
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

  // Lịch sử bài đã nộp của người xem cho đề này (#58)
  const [mySubmissions, setMySubmissions] = React.useState<Submission[]>([]);
  const [loadingSubs, setLoadingSubs] = React.useState(false);
  const [subsLoaded, setSubsLoaded] = React.useState(false);
  const [subsError, setSubsError] = React.useState<string | null>(null);
  const [subsReloadKey, setSubsReloadKey] = React.useState(0);
  const [selectedSubId, setSelectedSubId] = React.useState<number | null>(null);
  const [restoredNotice, setRestoredNotice] = React.useState<string | null>(null);
  const userEditedRef = React.useRef(false);
  const autoRestoredKeyRef = React.useRef<string | null>(null);

  const draft = `draft:${contest ? `c-${contest.slug}:` : ''}${problem.slug}:${dialect}`;
  const draftId = draftKey(draft, activeUsername);
  const starter = problem.starter_queries[dialect] ?? '';

  // Bản nháp chỉ lưu trên trình duyệt này, mỗi tài khoản, mỗi đề và mỗi loại SQL một bản.
  React.useEffect(() => {
    const saved = readStorage(DIALECT_KEY) as SqlDialect | null;
    if (saved && DIALECTS.includes(saved)) setPreferredDialect(saved);
    setReady(true);
  }, []);
  React.useEffect(() => {
    if (!ready) return;
    userEditedRef.current = false;
    autoRestoredKeyRef.current = null;
    setRestoredNotice(null);
    setCode(readDraft(draft, activeUsername) ?? starter);
    setCodeVersion((n) => n + 1);
  }, [ready, draft, activeUsername, starter]);

  // Nạp lịch sử bài đã nộp cho đúng đề (và kỳ thi nếu có) từ server (#58).
  React.useEffect(() => {
    if (!activeUsername) {
      setMySubmissions([]);
      setSubsLoaded(true);
      setLoadingSubs(false);
      setSubsError(null);
      return;
    }
    let alive = true;
    setLoadingSubs(true);
    setSubsError(null);
    provider
      .getSubmissions(50, {
        mine: true,
        problem: problem.slug,
        contest: contest?.slug,
      })
      .then((list) => {
        if (!alive) return;
        setMySubmissions(list);
        setSubsLoaded(true);
      })
      .catch((err) => {
        if (!alive) return;
        setSubsError(err instanceof Error ? err.message : 'Không thể tải danh sách bài đã nộp.');
        setSubsLoaded(true);
      })
      .finally(() => {
        if (alive) setLoadingSubs(false);
      });
    return () => {
      alive = false;
    };
  }, [provider, problem.slug, contest?.slug, activeUsername, subsReloadKey]);

  // Khi mở đề chưa có bản nháp trên máy: tự nạp bài Accepted gần nhất, hoặc bài nộp gần nhất (#58).
  React.useEffect(() => {
    if (!ready || !subsLoaded || userEditedRef.current) return;
    if (autoRestoredKeyRef.current === draftId) return;
    if (readDraft(draft, activeUsername) !== null) {
      autoRestoredKeyRef.current = draftId;
      return;
    }
    const withCode = mySubmissions.filter((s) => s.source_code && s.source_code.trim().length > 0);
    if (withCode.length === 0) return;

    const picked =
      withCode.find((s) => s.verdict === 'Accepted' && s.dialect === dialect) ??
      withCode.find((s) => s.verdict === 'Accepted') ??
      withCode.find((s) => s.dialect === dialect) ??
      withCode[0];

    autoRestoredKeyRef.current = draftId;
    setCode(picked.source_code);
    setCodeVersion((n) => n + 1);
    const timeStr = formatTime(picked.created_at);
    const label = VERDICT_LABEL[picked.verdict] ?? picked.verdict;
    setRestoredNotice(
      picked.verdict === 'Accepted'
        ? `Đã nạp bài nộp đúng gần nhất lúc ${timeStr}.`
        : `Đã nạp bài nộp lúc ${timeStr} (${label}).`
    );
  }, [ready, subsLoaded, mySubmissions, draft, draftId, activeUsername, dialect]);

  const updateCode = (v: string) => {
    userEditedRef.current = true;
    setCode(v);
    writeDraft(draft, activeUsername, v);
  };
  const copySubmissionToEditor = (sub: Submission) => {
    if (!sub.source_code) return;
    if (
      code.trim() &&
      code !== sub.source_code &&
      !window.confirm('Ghi đè nội dung hiện tại trong ô soạn bằng mã nguồn của bài nộp này?')
    ) {
      return;
    }
    updateCode(sub.source_code);
    setCodeVersion((n) => n + 1);
    const label = VERDICT_LABEL[sub.verdict] ?? sub.verdict;
    setRestoredNotice(`Đã chép bài nộp #${sub.id} lúc ${formatTime(sub.created_at)} (${label}) vào ô soạn.`);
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
  // Sau khi kỳ thi kết thúc, server không nhận bài nộp mang contest_id nữa (403 CONTEST_ENDED),
  // nên nộp như luyện tập thường, đúng với dòng chữ "không tính điểm".
  const contestEnded = contestState === 'ended';

  // Hộp thoại hết giờ: chỉ hiện khi kỳ thi kết thúc ngay lúc trang đang mở
  // (vào trang khi kỳ thi đã kết thúc từ trước thì chỉ có dòng chữ ở thanh trên).
  const prevContestState = React.useRef<typeof contestState>(null);
  const [endedDialog, setEndedDialog] = React.useState(false);
  React.useEffect(() => {
    if (prevContestState.current === 'running' && contestState === 'ended') setEndedDialog(true);
    prevContestState.current = contestState;
  }, [contestState]);

  // Lưu bản nháp ngay khi biết người dùng phải đăng nhập lại: localStorage có thể vừa bị xoá,
  // và sang /login rồi quay lại thì đoạn SQL đang gõ sẽ mất (#111).
  // Câu gợi ý chưa sửa gì thì không lưu: đăng nhập xong nó sẽ thay chỗ bài đã nộp gần nhất.
  const keepDraft = React.useCallback(() => {
    if (code.trim() && code !== starter) writeDraft(draft, activeUsername, code);
  }, [code, starter, draft, activeUsername]);
  // Khi phiên đăng nhập mất giữa chừng, nút Nộp/Chạy thử đổi thành liên kết "Đăng nhập": bấm nó
  // không qua run() hay submit(), nên lưu nháp ngay lúc đó.
  React.useEffect(() => {
    if (ready && needsLogin) keepDraft();
  }, [ready, needsLogin, keepDraft]);

  const run = async () => {
    if (busy) return;
    if (needsLogin) {
      keepDraft();
      setResult({ kind: 'error', message: 'Bạn cần đăng nhập để chạy thử và nộp bài.', loginHref });
      return;
    }
    if (!code.replace(/\/\*[\s\S]*?\*\//g, '').replace(/--[^\r\n]*/g, '').trim()) { setResult({ kind: 'error', message: 'Bạn chưa viết câu SQL nào.' }); return; }
    setResult({ kind: 'running', mode: 'run' });
    try {
      const diff = await provider.runQuery(problem.slug, dialect, code, contest && !contestEnded ? contest.id : undefined);
      setResult({ kind: 'run', diff });
    } catch (e) {
      const isAuthErr = e instanceof ApiHttpError && e.status === 401;
      if (isAuthErr) keepDraft();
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
      keepDraft();
      setResult({ kind: 'error', message: 'Bạn cần đăng nhập để chạy thử và nộp bài.', loginHref });
      return;
    }
    if (!code.replace(/\/\*[\s\S]*?\*\//g, '').replace(/--[^\r\n]*/g, '').trim()) { setResult({ kind: 'error', message: 'Bạn chưa viết câu SQL nào.' }); return; }
    setResult({ kind: 'running', mode: 'submit' });
    try {
      const { submissionId } = await provider.submitQuery(problem.id, dialect, code, contestEnded ? undefined : contest?.id);
      unsubscribeRef.current?.();
      unsubscribeRef.current = provider.subscribeSubmissionProgress(submissionId, (ev) => {
        if (ev.result_hidden) {
          // Kỳ thi ẩn kết quả: chỉ báo đã nộp, không có đúng/sai.
          setResult({ kind: 'submitted', submissionId });
          setSubsReloadKey((k) => k + 1);
          unsubscribeRef.current?.();
          unsubscribeRef.current = null;
          return;
        }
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
        setSubsReloadKey((k) => k + 1);
        unsubscribeRef.current?.();
        unsubscribeRef.current = null;
      });
    } catch (e) {
      const isAuthErr = e instanceof ApiHttpError && e.status === 401;
      if (isAuthErr) keepDraft();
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
      {endedDialog && contest && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="contest-ended-title"
          style={{ position: 'fixed', inset: 0, zIndex: 100, display: 'grid', placeItems: 'center', background: 'rgba(13,17,28,.55)' }}
        >
          <div style={{ background: 'var(--surface)', color: 'var(--text)', border: '1px solid var(--border)', borderRadius: 14, boxShadow: 'var(--shadow)', padding: '1.5rem', maxWidth: 420, width: 'calc(100% - 2rem)' }}>
            <h2 id="contest-ended-title" style={{ margin: '0 0 .5rem', fontSize: '1.15rem' }}>Đã hết thời gian làm bài</h2>
            <p className="muted" style={{ margin: '0 0 1.1rem' }}>
              Kỳ thi <strong>{contest.title}</strong> đã kết thúc. Bạn có thể tiếp tục làm để ôn tập, nhưng các bài nộp từ giờ sẽ không được tính điểm.
            </p>
            <div style={{ display: 'flex', gap: '.6rem', justifyContent: 'flex-end', flexWrap: 'wrap' }}>
              <button type="button" className="btn" onClick={() => setEndedDialog(false)}>Tiếp tục (không tính điểm)</button>
              <Link
                className="btn"
                href={`/problems/${problem.slug}`}
                // Chuyển đoạn SQL đang gõ sang bản nháp của trang Luyện tập (khoá nháp không có tiền tố kỳ thi).
                onClick={() => { if (code.trim()) writeStorage(`draft:${problem.slug}:${dialect}`, code); }}
              >
                Làm tiếp ở Luyện tập
              </Link>
              <Link className="btn btn-primary" href={`/contests/${contest.slug}/standings`}>Xem bảng xếp hạng</Link>
            </div>
          </div>
        </div>
      )}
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
            <button type="button" role="tab" aria-selected={tab === 'submissions'} className={`tab${tab === 'submissions' ? ' active' : ''}`} onClick={() => setTab('submissions')}>
              <History />Bài đã nộp{mySubmissions.length > 0 ? ` (${mySubmissions.length})` : ''}
            </button>
          </div>
        </div>

        <div className="pane-body">
          {contest ? (
            <PageNav parent={`/contests/${contest.slug}`} skip={OTHER_PROBLEM}>
              <Link href={`/contests/${contest.slug}`}>{contest.title}</Link><span className="sep">/</span>
              <Link href={`/contests/${contest.slug}/standings`}>Bảng xếp hạng</Link>
            </PageNav>
          ) : (
            <PageNav parent={origin.href}>
              <Link href={origin.href}>{origin.label}</Link><span className="sep">/</span><span className="mono">{problem.code}</span>
              {canEdit && (
                <Link className="btn btn-sm" href={`/problems/editor?slug=${encodeURIComponent(problem.slug)}`}><PenSquare />Sửa đề</Link>
              )}
            </PageNav>
          )}

          {contest && <ContestProblemNav contest={contest} currentId={problem.id} />}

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
          ) : tab === 'samples' ? (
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
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '.75rem' }}>
              <p className="muted small" style={{ margin: 0 }}>
                {contest
                  ? `Các lần nộp của bạn cho đề này trong kỳ thi "${contest.title}".`
                  : 'Các lần nộp luyện tập của bạn cho đề này (mới nhất trước).'}
              </p>
              {!activeUsername ? (
                <div className="msg" style={{ margin: 0 }}>
                  Bạn cần <Link href="/login">đăng nhập</Link> để xem lại các bài đã nộp.
                </div>
              ) : loadingSubs ? (
                <Loading text="Đang tải bài đã nộp…" />
              ) : subsError ? (
                <div className="msg msg-error" style={{ margin: 0 }}>{subsError}</div>
              ) : mySubmissions.length === 0 ? (
                <p className="muted small" style={{ margin: '.5rem 0' }}>
                  Bạn chưa có bài nộp nào cho đề này.
                </p>
              ) : (
                mySubmissions.map((s) => {
                  const vCode = s.result_hidden ? 'PD' : (VERDICT_CODE[s.verdict] ?? 'RE');
                  const vLabel = s.result_hidden ? 'Đã nộp' : (VERDICT_LABEL[s.verdict] ?? s.verdict);
                  const isOpen = selectedSubId === s.id;
                  return (
                    <div
                      key={s.id}
                      style={{
                        border: '1px solid var(--border)',
                        borderRadius: 'var(--radius-sm)',
                        background: 'var(--surface-2)',
                        overflow: 'hidden',
                      }}
                    >
                      <button
                        type="button"
                        onClick={() => setSelectedSubId(isOpen ? null : s.id)}
                        style={{
                          width: '100%',
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: '.6rem',
                          flexWrap: 'wrap',
                          padding: '.65rem .8rem',
                          background: 'transparent',
                          border: 0,
                          color: 'inherit',
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span style={{ display: 'flex', alignItems: 'center', gap: '.45rem', flexWrap: 'wrap' }}>
                          <span className={`verdict v-${vCode}`}>{s.result_hidden ? '—' : vCode}</span>
                          <strong style={{ fontSize: '.9rem' }}>{vLabel}</strong>
                          {!s.result_hidden && (
                            <span className="muted small">
                              {s.score} điểm · {s.passed_test_count}/{s.total_test_count} test
                            </span>
                          )}
                        </span>
                        <span className="muted small nowrap">
                          {DIALECT_LABEL[s.dialect] ?? s.dialect} · {formatDateTime(s.created_at)}
                        </span>
                      </button>

                      {isOpen && (
                        <div style={{ borderTop: '1px solid var(--border)', padding: '.75rem .8rem', background: 'var(--surface)' }}>
                          {s.source_code ? (
                            <pre
                              className="mono small"
                              style={{
                                margin: 0,
                                padding: '.65rem .75rem',
                                borderRadius: 'var(--radius-sm)',
                                background: 'var(--surface-2)',
                                overflowX: 'auto',
                                whiteSpace: 'pre-wrap',
                                wordBreak: 'break-word',
                              }}
                            >
                              {s.source_code}
                            </pre>
                          ) : (
                            <p className="muted small" style={{ margin: 0 }}>Không có mã nguồn cho bài nộp này.</p>
                          )}
                          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '.6rem', flexWrap: 'wrap', marginTop: '.65rem' }}>
                            {s.source_code && (
                              <button
                                type="button"
                                className="btn btn-primary btn-sm"
                                onClick={() => copySubmissionToEditor(s)}
                              >
                                <Copy style={{ width: 13, height: 13 }} /> Chép vào ô soạn
                              </button>
                            )}
                            <Link href={`/submissions/${s.id}`} className="small">
                              Xem chi tiết bài nộp →
                            </Link>
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })
              )}
            </div>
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
          {contest && contest.hide_verdict && contestState === 'running' && !contest.can_manage && (
            <div className="deadline-bar" title="Kết quả chấm sẽ hiện khi kỳ thi kết thúc">
              Ẩn kết quả đến hết giờ
            </div>
          )}
          {contest && contestState === 'ended' && (
            <div className="deadline-bar">Kỳ thi đã kết thúc · không tính điểm</div>
          )}
          <button type="button" className="btn btn-ghost btn-sm" onClick={reset} title="Trở về câu lệnh gợi ý ban đầu">
            <RefreshCw />Làm lại
          </button>
        </div>

        {restoredNotice && (
          <div
            className="small"
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: '.5rem',
              padding: '.4rem .85rem',
              borderBottom: '1px solid var(--border)',
              background: 'color-mix(in srgb, var(--accent) 10%, var(--surface))',
              color: 'var(--text)',
            }}
          >
            <span>{restoredNotice}</span>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              style={{ padding: '.15rem .35rem', minHeight: 0, height: 'auto' }}
              onClick={() => setRestoredNotice(null)}
              aria-label="Đóng thông báo"
            >
              <X style={{ width: 13, height: 13 }} />
            </button>
          </div>
        )}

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

/** Thanh chuyển đề A, B, C... khi đang làm bài trong một kỳ thi. */
function ContestProblemNav({ contest, currentId }: { contest: Contest; currentId: number }) {
  const items = [...contest.problems].sort((a, b) => a.sort_order - b.sort_order);
  if (items.length < 2) return null;
  const idx = items.findIndex((p) => p.problem_id === currentId);
  const href = (slug: string) => `/problems/${slug}?contest=${contest.slug}`;
  const prev = idx > 0 ? items[idx - 1] : null;
  const next = idx >= 0 && idx < items.length - 1 ? items[idx + 1] : null;
  return (
    <nav aria-label="Chuyển đề trong kỳ thi" style={{ display: 'flex', flexWrap: 'wrap', gap: '.4rem', alignItems: 'center', margin: '.25rem 0 .75rem' }}>
      {prev && <Link className="btn btn-sm" href={href(prev.slug)} aria-label={`Đề trước: ${prev.display_label}`}>←</Link>}
      {items.map((p) => (
        <Link
          key={p.problem_id}
          className={`btn btn-sm${p.problem_id === currentId ? ' btn-primary' : ''}`}
          href={href(p.slug)}
          title={p.title}
          aria-current={p.problem_id === currentId ? 'page' : undefined}
        >
          {p.display_label}
        </Link>
      ))}
      {next && <Link className="btn btn-sm" href={href(next.slug)}>Đề tiếp theo {next.display_label} →</Link>}
    </nav>
  );
}
