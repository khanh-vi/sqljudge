'use client';

import * as React from 'react';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Inbox } from 'lucide-react';
import { formatDateTimeSec, useAsync, useCurrentUser } from '@/lib/ui';
import { DialectBadge, Loading, PageIcon, Verdict } from '@/components/ui-kit';

export default function SubmissionsPage() {
  const provider = getDataProvider();
  const activeUsername = useCurrentUser()?.username ?? null;
  const [scope, setScope] = React.useState<'mine' | 'all'>('mine');
  const { data, loading } = useAsync(
    () => provider.getSubmissions(200, { mine: scope === 'mine' }),
    [scope, activeUsername],
  );
  const list = data ?? [];
  const needLogin = scope === 'mine' && !activeUsername;

  return (
    <div className="container">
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

      {loading ? <Loading /> : (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table">
              <thead>
                <tr>
                  <th>#</th><th>Đề bài</th>{scope === 'all' && <th>Người nộp</th>}<th>Kết quả</th>
                  <th className="num">Điểm</th><th className="num hide-sm">Thời gian</th><th className="hide-sm">Nộp lúc</th>
                </tr>
              </thead>
              <tbody>
                {list.map((s) => (
                  <tr key={s.id}>
                    <td><Link className="mono" href={`/submissions/${s.id}`}>#{s.id}</Link></td>
                    <td className="title-cell">
                      <Link href={`/submissions/${s.id}`}>{s.problem_title}</Link>
                      <div className="muted small" style={{ display: 'flex', gap: '.4rem', alignItems: 'center', marginTop: '.15rem' }}><span className="mono">{s.problem_code}</span><DialectBadge dialect={s.dialect} /></div>
                    </td>
                    {scope === 'all' && <td><Link href={`/users/${s.username}`}>{s.username}</Link></td>}
                    <td><Verdict value={s.verdict} withLabel hidden={s.result_hidden} /></td>
                    <td className="num">{s.score}</td>
                    <td className="num hide-sm">{s.execution_time_ms != null ? `${s.execution_time_ms} ms` : ''}</td>
                    <td className="hide-sm muted nowrap">{formatDateTimeSec(s.created_at)}</td>
                  </tr>
                ))}
                {list.length === 0 && (
                  <tr className="empty-row"><td colSpan={7}>
                    {needLogin
                      ? <><Link href="/login">Đăng nhập</Link> để xem bài nộp của bạn.</>
                      : scope === 'mine'
                        ? <>Bạn chưa nộp bài nào. <Link href="/problems">Chọn một đề để bắt đầu →</Link></>
                        : 'Chưa có bài nộp nào.'}
                  </td></tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
