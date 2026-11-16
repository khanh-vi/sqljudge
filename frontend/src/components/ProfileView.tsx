'use client';

import * as React from 'react';
import Link from 'next/link';
import { User } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { DIFFICULTY_LABEL, ROLE_LABEL, formatDate, formatShort, useAsync } from '@/lib/ui';
import { Avatar, Empty, Loading, Rating, Verdict, ratingTier } from '@/components/ui-kit';

const RING = [
  { key: 'easy', r: 56, color: 'ok' },
  { key: 'medium', r: 44, color: 'warn' },
  { key: 'hard', r: 32, color: 'bad' },
] as const;

export function ProfileView({ username }: { username: string }) {
  const provider = getDataProvider();
  const { data, loading } = useAsync(async () => {
    const [user, subs] = await Promise.all([provider.getUserByUsername(username), provider.getSubmissions(1000)]);
    return { user, subs: subs.filter((s) => s.username.toLowerCase() === username.toLowerCase()).slice(0, 10) };
  }, [username]);

  if (loading) return <div className="container"><Loading /></div>;
  const user = data?.user;
  if (!user) {
    return (
      <div className="container">
        <div className="card"><Empty icon={<User />} title="Không tìm thấy người dùng"><Link href="/users">Xem bảng xếp hạng thành viên →</Link></Empty></div>
      </div>
    );
  }
  const b = user.solved_breakdown;
  const totalSolved = b.easy + b.medium + b.hard;

  return (
    <div className="container">
      <div className="profile-cover" aria-hidden="true" />
      <div className="page-head">
        <div className="profile-head on-cover">
          <Avatar name={user.full_name || user.username} />
          <div>
            <h1>{user.full_name}</h1>
            <p className="subtitle">
              <span className="mono">@{user.username}</span>
              {user.student_code && <> · MSSV {user.student_code}</>} · {ROLE_LABEL[user.role]} · <span className="tier-name" style={{ '--tint': ratingTier(user.rating).color, color: 'var(--tint)', fontWeight: 600 } as React.CSSProperties}>{ratingTier(user.rating).name}</span>
            </p>
          </div>
        </div>
      </div>

      <div className="two-col">
        <div>
          <div className="card"><div className="card-body">
            <div className="eyebrow">Đề đã giải</div>
            <div className="rings">
              <div className="rings-center">
                <svg viewBox="0 0 128 128" aria-hidden="true">
                  {RING.map(({ key, r }) => {
                    const circ = 2 * Math.PI * r;
                    const n = b[key];
                    return (
                      <g key={key}>
                        <circle className="track" cx="64" cy="64" r={r} />
                        {n > 0 && <circle className={`r-${key}`} cx="64" cy="64" r={r} strokeDasharray={`${(circ * n) / Math.max(totalSolved, 1)} ${circ}`} />}
                      </g>
                    );
                  })}
                </svg>
                <div className="label"><div><strong>{user.solved_count}</strong><span className="muted small">đề</span></div></div>
              </div>
              <div className="rings-legend">
                {RING.map(({ key, color }) => (
                  <div key={key}>
                    <span><span className="dot" style={{ background: `var(--${color})` }} />{DIFFICULTY_LABEL[key]}</span>
                    <span className="muted">{b[key]}</span>
                  </div>
                ))}
              </div>
            </div>
          </div></div>

          {user.skill_competencies.length > 0 && (
            <div className="card"><div className="card-body">
              <div className="eyebrow" style={{ marginBottom: '.8rem' }}>Theo chủ đề</div>
              <div className="skill-list">
                {user.skill_competencies.map((s) => (
                  <div key={s.skill}>
                    <div className="progress-label"><span>{s.skill}</span><span className="muted">{s.solved}/{s.total}</span></div>
                    <div className="progress"><span style={{ width: `${s.percentage}%` }} /></div>
                  </div>
                ))}
              </div>
            </div></div>
          )}

          <h2>Bài nộp gần đây</h2>
          <div className="table-card">
            <table className="table">
              <thead><tr><th>#</th><th>Đề bài</th><th>Kết quả</th><th className="hide-sm">Nộp lúc</th></tr></thead>
              <tbody>
                {data.subs.map((s) => (
                  <tr key={s.id}>
                    <td><Link className="mono" href={`/submissions/${s.id}`}>#{s.id}</Link></td>
                    <td className="title-cell"><Link href={`/submissions/${s.id}`}>{s.problem_title}</Link></td>
                    <td><Verdict value={s.verdict} /></td>
                    <td className="hide-sm muted nowrap">{formatShort(s.created_at)}</td>
                  </tr>
                ))}
                {data.subs.length === 0 && <tr className="empty-row"><td colSpan={4}>Chưa có bài nộp.</td></tr>}
              </tbody>
            </table>
          </div>
        </div>

        <aside className="card side"><div className="card-body">
          <dl className="facts-list">
            <div><dt>Đơn vị</dt><dd>{user.organization}</dd></div>
            <div><dt>Điểm xếp hạng</dt><dd><Rating value={user.rating} /></dd></div>
            <div><dt>Cao nhất</dt><dd><Rating value={user.max_rating} /></dd></div>
            <div><dt>Đã giải</dt><dd>{user.solved_count} đề</dd></div>
            <div><dt>Số lần nộp</dt><dd>{user.submission_count}</dd></div>
            <div><dt>Tham gia</dt><dd>{formatDate(user.join_date)}</dd></div>
          </dl>
        </div></aside>
      </div>
    </div>
  );
}
