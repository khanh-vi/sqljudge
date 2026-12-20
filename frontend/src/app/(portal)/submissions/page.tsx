'use client';

import * as React from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { getDataProvider } from '@/services/data-provider';
import { Inbox } from 'lucide-react';
import type { Submission } from '@/types/fulgor';
import { formatDateTimeSec, useAsync, useCurrentUser } from '@/lib/ui';
import { withOrigin } from '@/lib/nav';
import { useUrlState } from '@/lib/useUrlState';
import { PageNav } from '@/components/PageNav';
import { DialectBadge, LoadError, Loading, PageIcon, Verdict } from '@/components/ui-kit';

export default function SubmissionsPage() {
  return (
    <React.Suspense fallback={<div className="container"><Loading /></div>}>
      <Submissions />
    </React.Suspense>
  );
}

function Submissions() {
  const params = useSearchParams();
  const user = params.get('user');
  // Mở từ bảng điểm lớp (?user=…&problem=…&class=…): chỉ xem bài của một sinh viên.
  return user
    ? <StudentSubmissions key={params.toString()} user={user} problem={params.get('problem')} classCode={params.get('class')} />
    : <MySubmissions />;
}

function StudentSubmissions({ user, problem, classCode }: { user: string; problem: string | null; classCode: string | null }) {
  const provider = getDataProvider();
  const activeUsername = useCurrentUser()?.username ?? null;
  const { data, loading, error } = useAsync(
    () => Promise.all([
      provider.getSubmissions(200, { user, problem: problem ?? undefined }),
      provider.getUserByUsername(user).catch(() => null),
    ]),
    [user, problem, activeUsername],
  );
  const [list, profile] = data ?? [[], null];
  const allHref = `/submissions?${new URLSearchParams({ user, ...(classCode ? { class: classCode } : {}) }).toString()}`;

  return (
    <div className="container">
      <PageNav parent={classCode ? `/classes/${encodeURIComponent(classCode)}` : '/submissions'}>
        {classCode ? (
          <>
            <Link href="/classes">Lớp học</Link><span className="sep">/</span>
            <Link className="mono" href={`/classes/${encodeURIComponent(classCode)}`}>{classCode}</Link>
          </>
        ) : <Link href="/submissions">Bài nộp</Link>}
        <span className="sep">/</span><span>{profile?.full_name || user}</span>
      </PageNav>
      <div className="page-head">
        <div className="title-row">
          <PageIcon tone="violet"><Inbox /></PageIcon>
          <div>
            <h1>Bài nộp của {profile?.full_name || user}</h1>
            <p className="subtitle">
              {problem
                ? <>Các lần nộp ở phần luyện tập cho đề <strong>{list[0]?.problem_title ?? problem}</strong>.</>
                : 'Tất cả đề, gồm cả bài nộp trong kỳ thi (200 bài gần nhất).'}
            </p>
          </div>
        </div>
        {problem && <div className="page-actions"><Link className="btn" href={allHref}>Xem mọi đề</Link></div>}
      </div>
      {loading ? <Loading /> : error ? <div className="msg msg-error">{error}</div> : (
        <SubmissionTable
          list={list}
          classCode={classCode}
          empty={problem ? 'Sinh viên chưa nộp bài nào cho đề này.' : 'Sinh viên chưa nộp bài nào.'}
        />
      )}
    </div>
  );
}

function SubmissionTable({ list, showUser = false, classCode, empty }: { list: Submission[]; showUser?: boolean; classCode?: string | null; empty: React.ReactNode }) {
  const hrefOf = (s: Submission) => withOrigin(`/submissions/${s.id}`, { class: classCode });
  return (
    <div className="table-card">
      <div className="table-scroll">
        <table className="table">
          <thead>
            <tr>
              <th>#</th><th>Đề bài</th>{showUser && <th>Người nộp</th>}<th>Kết quả</th>
              <th className="num">Điểm</th><th className="num hide-sm">Thời gian</th><th className="hide-sm">Nộp lúc</th>
            </tr>
          </thead>
          <tbody>
            {list.map((s) => (
              <tr key={s.id}>
                <td><Link className="mono" href={hrefOf(s)}>#{s.id}</Link></td>
                <td className="title-cell">
                  <Link href={hrefOf(s)}>{s.problem_title}</Link>
                  <div className="muted small" style={{ display: 'flex', gap: '.4rem', alignItems: 'center', marginTop: '.15rem' }}><span className="mono">{s.problem_code}</span><DialectBadge dialect={s.dialect} /></div>
                </td>
                {showUser && <td><Link href={`/users/${s.username}`}>{s.username}</Link></td>}
                <td><Verdict value={s.verdict} withLabel hidden={s.result_hidden} /></td>
                <td className="num">{s.score}</td>
                <td className="num hide-sm">{s.execution_time_ms != null ? `${s.execution_time_ms} ms` : ''}</td>
                <td className="hide-sm muted nowrap">{formatDateTimeSec(s.created_at)}</td>
              </tr>
            ))}
            {list.length === 0 && <tr className="empty-row"><td colSpan={7}>{empty}</td></tr>}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function MySubmissions() {
  const provider = getDataProvider();
  const activeUsername = useCurrentUser()?.username ?? null;
  const [scope, setScope] = useUrlState<'mine' | 'all'>('xem', 'mine');
  const { data, loading, error, reload } = useAsync(
    () => provider.getSubmissions(200, { mine: scope === 'mine' }),
    [scope, activeUsername],
  );
  const list = data ?? [];
  const needLogin = scope === 'mine' && !activeUsername;

  return (
    <div className="container">
      <PageNav parent="/problems" />
      <div className="page-head">
        <div className="title-row">
          <PageIcon tone="violet"><Inbox /></PageIcon>
          <div>
            <h1>{scope === 'mine' ? 'Bài nộp của tôi' : 'Tất cả bài nộp'}</h1>
            <p className="subtitle">Lịch sử nộp bài (không gồm các lần chạy thử).</p>
          </div>
        </div>
        <div className="chips">
          <button type="button" className={`chip${scope === 'mine' ? ' active' : ''}`} onClick={() => setScope('mine')}>Của tôi</button>
          <button type="button" className={`chip${scope === 'all' ? ' active' : ''}`} onClick={() => setScope('all')}>Tất cả</button>
        </div>
      </div>

      {loading ? <Loading /> : error && !needLogin ? <div className="card"><LoadError message={error} onRetry={reload} /></div> : (
        <SubmissionTable
          list={list}
          showUser={scope === 'all'}
          empty={needLogin
            ? <><Link href="/login">Đăng nhập</Link> để xem bài nộp của bạn.</>
            : scope === 'mine'
              ? <>Bạn chưa nộp bài nào. <Link href="/problems">Chọn một đề để bắt đầu →</Link></>
              : 'Chưa có bài nộp nào.'}
        />
      )}
    </div>
  );
}
