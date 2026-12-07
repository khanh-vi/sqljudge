'use client';

import * as React from 'react';
import Link from 'next/link';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import { Database, PenSquare, Plus, Search, Table, Trophy, X } from 'lucide-react';
import type { ProblemDifficulty, Tag } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { DIFFICULTY_LABEL, contestStatus, isOrganizer, useAsync, useCurrentUser, useNow, useRole } from '@/lib/ui';
import { DifficultyBadge, Loading, StatusIcon, TagChip } from '@/components/ui-kit';

const DIFFS: ProblemDifficulty[] = ['easy', 'medium', 'hard'];
const RING_R: Record<ProblemDifficulty, number> = { easy: 56, medium: 44, hard: 32 };
const RING_COLOR: Record<ProblemDifficulty, string> = { easy: 'ok', medium: 'warn', hard: 'bad' };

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
  const [search, setSearch] = React.useState(q);
  React.useEffect(() => setSearch(q), [q]);

  const { data, loading } = useAsync(async () => {
    const [problems, submissions, contests] = await Promise.all([
      provider.getProblems(),
      provider.getSubmissions(1000),
      provider.getContests(),
    ]);
    return { problems, submissions, contests };
  }, []);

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

  if (loading || !data) return <Loading />;

  const problems = data.problems;
  const tried = new Set(
    data.submissions
      .filter((s) => s.username === activeUsername)
      .map((s) => s.problem_id),
  );
  const state = (p: (typeof problems)[number]) => (p.is_solved ? 'solved' : tried.has(p.id) ? 'tried' : null);

  const needle = q.toLowerCase();
  const filtered = problems.filter((p) =>
    (!needle || p.title.toLowerCase().includes(needle) || p.code.toLowerCase().includes(needle) || p.slug.includes(needle)) &&
    (!difficulty || p.difficulty === difficulty) &&
    (!tag || p.tags.some((t) => t.slug === tag)) &&
    (!status || (status === 'solved' ? p.is_solved : !p.is_solved)),
  );
  const isFiltered = Boolean(q || difficulty || status || tag);

  const solvedCount = problems.filter((p) => p.is_solved).length;
  const byDiff = DIFFS.map((d) => {
    const total = problems.filter((p) => p.difficulty === d).length;
    const solved = problems.filter((p) => p.difficulty === d && p.is_solved).length;
    const r = RING_R[d];
    const circ = 2 * Math.PI * r;
    return { d, total, solved, r, circ, dash: total ? (circ * solved) / total : 0 };
  });
  const tagMap = new Map<string, Tag & { n: number }>();
  for (const p of problems) {
    for (const t of p.tags) {
      const existing = tagMap.get(t.slug);
      if (existing) existing.n += 1;
      else tagMap.set(t.slug, { ...t, n: 1 });
    }
  }
  const tagCounts = Array.from(tagMap.values());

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
            <select value={difficulty} onChange={(e) => setParam('difficulty', e.target.value)} aria-label="Độ khó">
              <option value="">Mọi độ khó</option>
              {DIFFS.map((d) => <option key={d} value={d}>{DIFFICULTY_LABEL[d]}</option>)}
            </select>
            <select value={status} onChange={(e) => setParam('status', e.target.value)} aria-label="Trạng thái">
              <option value="">Tất cả</option>
              <option value="todo">Chưa giải</option>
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
                  {filtered.map((p) => (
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
            <div className="rings">
              <div className="rings-center">
                <svg viewBox="0 0 128 128" aria-hidden="true">
                  {byDiff.map((b) => (
                    <React.Fragment key={b.d}>
                      <circle className="track" cx="64" cy="64" r={b.r} />
                      {b.solved > 0 && <circle className={`r-${b.d}`} cx="64" cy="64" r={b.r} strokeDasharray={`${b.dash} ${b.circ}`} />}
                    </React.Fragment>
                  ))}
                </svg>
                <div className="label"><div><strong>{solvedCount}</strong><span className="muted small">/{problems.length} đề</span></div></div>
              </div>
              <div className="rings-legend">
                {byDiff.map((b) => (
                  <button key={b.d} type="button" onClick={() => setParam('difficulty', b.d)}>
                    <span><span className="dot" style={{ background: `var(--${RING_COLOR[b.d]})` }} />{DIFFICULTY_LABEL[b.d]}</span>
                    <span className="muted">{b.solved}/{b.total}</span>
                  </button>
                ))}
              </div>
            </div>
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
