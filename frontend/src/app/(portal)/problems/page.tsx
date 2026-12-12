'use client';

import * as React from 'react';
import Link from 'next/link';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import { ChevronDown, Database, PenSquare, Plus, Search, Table, Trophy, X } from 'lucide-react';
import type { Problem, ProblemDifficulty, Tag } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { DIFFICULTY_LABEL, contestStatus, isOrganizer, useAsync, useCurrentUser, useNow, useRole } from '@/lib/ui';
import { normalizeVietnamese } from '@/lib/text';
import { DifficultyBadge, LoadError, Loading, StatusIcon, TagChip } from '@/components/ui-kit';

const DIFFS: ProblemDifficulty[] = ['easy', 'medium', 'hard'];
const DIFF_COLOR: Record<ProblemDifficulty, string> = { easy: 'ok', medium: 'warn', hard: 'bad' };

const pct = (part: number, total: number) => `${total ? Math.round((part * 100) / total) : 0}%`;

/** Một bộ đề = các đề dùng chung một môi trường dữ liệu (QLBH, QLGV…). */
interface ProblemSet {
  code: string;
  name: string;
  total: number;
  solved: number;
}

export default function ProblemsPage() {
  return (
    <div className="container">
      <React.Suspense fallback={<Loading />}>
        <ProblemList />
      </React.Suspense>
    </div>
  );
}

function ProblemList() {
  const provider = getDataProvider();
  const router = useRouter();
  const pathname = usePathname();
  const params = useSearchParams();
  const now = useNow(60000);
  const role = useRole();
  const teacher = isOrganizer(role);
  const activeUsername = useCurrentUser()?.username ?? null;

  const q = params.get('q') ?? '';
  const difficulty = params.get('difficulty') ?? '';
  const status = params.get('status') ?? '';
  const tag = params.get('tag') ?? '';
  const set = params.get('set') ?? '';
  const [search, setSearch] = React.useState(q);
  const [collapsed, setCollapsed] = React.useState<Set<string>>(() => new Set());
  const toggleSet = (key: string) => setCollapsed((prev) => {
    const next = new Set(prev);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    return next;
  });
  React.useEffect(() => setSearch(q), [q]);

  // Server trả is_solved / is_attempted theo người đang đăng nhập, nên tải lại khi đổi tài khoản.
  const { data, loading, error, reload } = useAsync(async () => {
    // Chỉ danh sách đề là bắt buộc; kỳ thi lỗi thì vẫn hiện đề.
    const [problems, contests] = await Promise.all([
      provider.getProblems(),
      provider.getContests().catch(() => []),
    ]);
    return { problems, contests };
  }, [activeUsername]);

  const setParam = (key: string, value: string) => {
    const next = new URLSearchParams(params.toString());
    if (value) next.set(key, value);
    else next.delete(key);
    const qs = next.toString();
    router.replace(qs ? `${pathname}?${qs}` : pathname, { scroll: false });
  };

  // Gõ tới đâu lọc tới đó (đợi 250 ms sau lần gõ cuối).
  React.useEffect(() => {
    if (search === q) return;
    const id = setTimeout(() => setParam('q', search.trim()), 250);
    return () => clearTimeout(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search]);

  if (error) return <LoadError message={error} onRetry={reload} />;
  if (loading || !data) return <Loading />;

  const problems = data.problems;
  const state = (p: Problem) => (p.is_solved ? 'solved' : p.is_attempted ? 'tried' : null);
  const matchesStatus = (p: Problem) =>
    status === 'solved' ? Boolean(p.is_solved)
      : status === 'tried' ? Boolean(p.is_attempted && !p.is_solved)
        : !p.is_solved;

  const needle = normalizeVietnamese(q.trim());
  const filtered = problems.filter((p) =>
    (!needle
      || normalizeVietnamese(p.title).includes(needle)
      || normalizeVietnamese(p.code).includes(needle)
      || normalizeVietnamese(p.slug).includes(needle)) &&
    (!difficulty || p.difficulty === difficulty) &&
    (!tag || p.tags.some((t) => t.slug === tag)) &&
    (!status || matchesStatus(p)) &&
    (!set || p.environment_slug === set),
  );
  const isFiltered = Boolean(q || difficulty || status || tag || set);

  const sets = new Map<string, ProblemSet>();
  for (const p of problems) {
    const g = sets.get(p.environment_slug);
    if (g) {
      g.total += 1;
      if (p.is_solved) g.solved += 1;
    } else {
      sets.set(p.environment_slug, {
        // "QLBH-01" → "QLBH", "QLGV00" → "QLGV"
        code: p.code.replace(/[-_]?\d+$/, '').toUpperCase(),
        name: p.environment_name ?? p.environment_slug,
        total: 1,
        solved: p.is_solved ? 1 : 0,
      });
    }
  }
  const setOrder = Array.from(sets.entries())
    .sort(([, a], [, b]) => b.total - a.total || a.name.localeCompare(b.name, 'vi'))
    .map(([key]) => key);
  const byCode = (a: Problem, b: Problem) => a.code.localeCompare(b.code, 'en', { numeric: true });

  const solvedCount = problems.filter((p) => p.is_solved).length;
  const attemptedCount = problems.filter((p) => p.is_attempted && !p.is_solved).length;
  const byDiff = DIFFS.map((d) => ({
    d,
    total: problems.filter((p) => p.difficulty === d).length,
    solved: problems.filter((p) => p.difficulty === d && p.is_solved).length,
  }));
  const tagMap = new Map<string, Tag & { n: number }>();
  for (const p of problems) {
    for (const t of p.tags) {
      const existing = tagMap.get(t.slug);
      if (existing) existing.n += 1;
      else tagMap.set(t.slug, { ...t, n: 1 });
    }
  }
  const tagCounts = Array.from(tagMap.values()).sort((a, b) => a.id - b.id);

  const liveContest = now === null ? undefined : data.contests
    .filter((c) => contestStatus(c, now) !== 'ended')
    .sort((a, b) => Date.parse(a.start_time) - Date.parse(b.start_time))[0];

  return (
    <>
      <div className="page-hero" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-end', gap: '1rem', flexWrap: 'wrap' }}>
        <div>
          <span className="kicker">{'//'} luyện tập</span>
          <h1>Luyện SQL qua <span className="grad-text">{problems.length} đề</span> có chấm tự động</h1>
          <p className="subtitle muted" style={{ margin: 0 }}>Chọn một đề, viết câu SQL và nộp để chấm trên các bộ test ẩn.</p>
        </div>
        {teacher && (
          <Link href="/problems/editor" className="btn btn-primary">
            <Plus /> Soạn đề &amp; Testcase
          </Link>
        )}
      </div>

      <div className="banners">
        <Link className="banner banner-1" href="/problems?difficulty=easy">
          <div><div className="t">Khởi động với các đề Dễ</div></div>
          <div className="s">SELECT · WHERE · ORDER BY →</div>
          <Database className="bg" />
        </Link>
        {liveContest && now !== null ? (
          <Link className="banner banner-2" href={`/contests/${liveContest.slug}`}>
            <div><div className="t">{liveContest.title}</div></div>
            <div className="s">{contestStatus(liveContest, now) === 'running' ? 'Đang diễn ra – vào thi ngay →' : 'Sắp bắt đầu – đăng ký →'}</div>
            <Trophy className="bg" />
          </Link>
        ) : (
          <Link className="banner banner-2" href="/contests">
            <div><div className="t">Thi đấu với bảng xếp hạng trực tiếp</div></div>
            <div className="s">Xem các kỳ thi →</div>
            <Trophy className="bg" />
          </Link>
        )}
        <Link className="banner banner-3" href="/problems?tag=join">
          <div><div className="t">Chinh phục JOIN &amp; GROUP BY</div></div>
          <div className="s">Kết bảng, gom nhóm, đếm →</div>
          <Table className="bg" />
        </Link>
      </div>

      <div className="list-layout">
        <div>
          <form className="toolbar" role="search" onSubmit={(e) => { e.preventDefault(); setParam('q', search.trim()); }}>
            <label className="search">
              <Search />
              <span className="sr-only">Tìm đề</span>
              <input type="search" value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Tìm theo tên hoặc mã đề…" />
            </label>
            <select value={set} onChange={(e) => setParam('set', e.target.value)} aria-label="Bộ đề">
              <option value="">Mọi bộ đề</option>
              {setOrder.map((key) => {
                const g = sets.get(key);
                return g && <option key={key} value={key}>{g.name}</option>;
              })}
            </select>
            <select value={difficulty} onChange={(e) => setParam('difficulty', e.target.value)} aria-label="Độ khó">
              <option value="">Mọi độ khó</option>
              {DIFFS.map((d) => <option key={d} value={d}>{DIFFICULTY_LABEL[d]}</option>)}
            </select>
            <select value={status} onChange={(e) => setParam('status', e.target.value)} aria-label="Trạng thái">
              <option value="">Tất cả</option>
              <option value="todo">Chưa giải</option>
              <option value="tried">Đã thử, chưa đúng</option>
              <option value="solved">Đã giải</option>
            </select>
            {isFiltered && (
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => { setSearch(''); router.replace(pathname, { scroll: false }); }}>
                <X /> Xoá lọc
              </button>
            )}
          </form>

          <div className="table-card">
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th style={{ width: 44 }} />
                    <th>Đề bài</th>
                    <th className="hide-sm">Chủ đề</th>
                    <th>Độ khó</th>
                    <th className="num hide-sm">Tỉ lệ AC</th>
                  </tr>
                </thead>
                <tbody>
                  {setOrder.map((key) => {
                    const g = sets.get(key);
                    const rows = filtered.filter((p) => p.environment_slug === key).sort(byCode);
                    if (!g || rows.length === 0) return null;
                    const open = !collapsed.has(key);
                    return (
                      <React.Fragment key={key}>
                        <tr className="group-row">
                          <td colSpan={5}>
                            <button type="button" className="group-head" aria-expanded={open} onClick={() => toggleSet(key)}>
                              <ChevronDown className={`chev${open ? '' : ' closed'}`} />
                              <span className="group-code">{g.code}</span>
                              <span className="group-name">{g.name}</span>
                              <span className="group-count muted">{rows.length < g.total ? `${rows.length}/${g.total} đề` : `${g.total} đề`}</span>
                              {activeUsername && (
                                <span className="group-progress" title={`Đã giải ${g.solved}/${g.total} đề`}>
                                  <span className="pbar pbar-ok"><span style={{ width: pct(g.solved, g.total) }} /></span>
                                  <span className="small muted">{g.solved}/{g.total}</span>
                                </span>
                              )}
                            </button>
                          </td>
                        </tr>
                        {open && rows.map((p) => (
                          <tr key={p.id} className={p.is_solved ? 'is-solved' : undefined}>
                            <td><StatusIcon state={state(p)} /></td>
                            <td className="title-cell">
                              <Link href={`/problems/${p.slug}`}>{p.title}</Link>
                              <div className="small pcode">{p.code}</div>
                            </td>
                            <td className="hide-sm">
                              {p.tags.map((t) => (
                                <TagChip key={t.slug} tag={t} href={`/problems?tag=${encodeURIComponent(t.slug)}`} />
                        ))}
                      </td>
                      <td><DifficultyBadge value={p.difficulty} /></td>
                      <td className="num hide-sm ac-rate">
                        {p.submission_count ? `${Math.round((p.accepted_count / p.submission_count) * 100)}%` : <span className="muted">–</span>}
                        {teacher && !p.is_bank && (
                          <Link
                            href={`/problems/editor?slug=${encodeURIComponent(p.slug)}`}
                            className="btn btn-ghost btn-sm"
                            style={{ marginLeft: '.5rem' }}
                            title="Mở trong trang soạn đề"
                          >
                            <PenSquare />
                          </Link>
                        )}
                      </td>
                    </tr>
                        ))}
                      </React.Fragment>
                    );
                  })}
                  {filtered.length === 0 && (
                    <tr className="empty-row"><td colSpan={5}>
                      {isFiltered
                        ? <>Không có đề nào khớp bộ lọc. <button type="button" className="link" onClick={() => router.replace(pathname)}>Xoá lọc</button></>
                        : 'Chưa có đề nào.'}
                    </td></tr>
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>

        <aside className="side">
          <div className="card"><div className="card-body">
            <div className="eyebrow">Tiến độ của bạn</div>
            <div className="progress-total">
              <strong>{solvedCount}</strong>
              <span className="muted">/ {problems.length} đề đã giải</span>
              <span className="progress-pct">{pct(solvedCount, problems.length)}</span>
            </div>
            <span className="pbar pbar-lg"><span style={{ width: pct(solvedCount, problems.length) }} /></span>
            {attemptedCount > 0 && (
              <p className="small muted progress-note">
                Đang làm dở {attemptedCount} đề · <button type="button" className="link" onClick={() => setParam('status', 'tried')}>Xem</button>
              </p>
            )}
            <div className="progress-diff">
              {byDiff.map((b) => (
                <button
                  key={b.d}
                  type="button"
                  className={difficulty === b.d ? 'active' : undefined}
                  onClick={() => setParam('difficulty', difficulty === b.d ? '' : b.d)}
                >
                  <span>{DIFFICULTY_LABEL[b.d]}</span>
                  <span className={`pbar pbar-${DIFF_COLOR[b.d]}`}><span style={{ width: pct(b.solved, b.total) }} /></span>
                  <span className="num">{b.solved}/{b.total}</span>
                </button>
              ))}
            </div>
            {!activeUsername && (
              <p className="small muted" style={{ margin: '.8rem 0 0' }}>
                <Link href="/login">Đăng nhập</Link> để lưu và xem tiến độ của bạn.
              </p>
            )}
          </div></div>

          {tagCounts.length > 0 && (
            <div className="card"><div className="card-body">
              <div className="eyebrow">Chủ đề</div>
              <div className="chips">
                {tagCounts.map((t) => (
                  <button
                    key={t.slug}
                    type="button"
                    className={`chip${tag === t.slug ? ' active' : ''}`}
                    style={{ '--tint': t.color_hex } as React.CSSProperties}
                    onClick={() => setParam('tag', tag === t.slug ? '' : t.slug)}
                  >
                    <span className="dot" />{t.name} <span className="count">{t.n}</span>
                  </button>
                ))}
              </div>
            </div></div>
          )}
        </aside>
      </div>
    </>
  );
}
