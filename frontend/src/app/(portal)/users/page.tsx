'use client';

import * as React from 'react';
import Link from 'next/link';
import { Award, Search } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { useAsync, useCurrentUser } from '@/lib/ui';
import { PageNav } from '@/components/PageNav';
import { Avatar, LoadError, Loading, PageIcon, Rating, ratingTier } from '@/components/ui-kit';

export default function UsersPage() {
  const provider = getDataProvider();
  const [q, setQ] = React.useState('');
  const { data, loading, error, reload } = useAsync(() => provider.getUsers(), []);
  const currentUser = useCurrentUser();
  const needle = q.trim().toLowerCase();
  const users = [...(data ?? [])]
    .sort((a, b) => b.rating - a.rating || b.solved_count - a.solved_count)
    .map((u, i) => ({ u, rank: i + 1 }))
    .filter(({ u }) => !needle || u.username.toLowerCase().includes(needle) || u.full_name.toLowerCase().includes(needle) || (u.student_code ?? '').includes(needle));

  return (
    <div className="container">
      <PageNav parent="/" />
      <div className="page-head">
        <div className="title-row">
          <PageIcon tone="pink"><Award /></PageIcon>
          <div>
            <h1>Bảng xếp hạng thành viên</h1>
            <p className="subtitle">Xếp theo điểm xếp hạng, sau đó theo số đề đã giải. Màu của điểm cho biết bậc xếp hạng.</p>
          </div>
        </div>
      </div>
      <div className="toolbar">
        <label className="search">
          <Search />
          <span className="sr-only">Tìm thành viên</span>
          <input type="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Tìm theo tên, tên đăng nhập hoặc MSSV…" />
        </label>
      </div>
      {loading ? <Loading /> : error ? <div className="card"><LoadError message={error} onRetry={reload} /></div> : (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table scoreboard">
              <thead>
                <tr><th className="rank">#</th><th className="who">Thành viên</th><th className="hide-sm">MSSV</th><th>Điểm xếp hạng</th><th>Đã giải</th><th className="hide-sm">Lần nộp</th></tr>
              </thead>
              <tbody>
                {users.map(({ u, rank }) => (
                  <tr key={u.id} className={u.username === currentUser?.username ? 'me' : undefined}>
                    <td className="rank"><span>{rank}</span></td>
                    <td className="who">
                      <div className="user-cell">
                        <Avatar name={u.full_name} />
                        <div><Link href={`/users/${u.username}`}>{u.full_name}</Link><div className="muted small">@{u.username} · <span className="tier-name" style={{ '--tint': ratingTier(u.rating).color } as React.CSSProperties}>{ratingTier(u.rating).name}</span></div></div>
                      </div>
                    </td>
                    <td className="hide-sm mono">{u.student_code ?? '–'}</td>
                    <td><Rating value={u.rating} /></td>
                    <td>{u.solved_count}</td>
                    <td className="hide-sm muted">{u.submission_count}</td>
                  </tr>
                ))}
                {users.length === 0 && <tr className="empty-row"><td colSpan={6}>Không có thành viên nào khớp.</td></tr>}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
