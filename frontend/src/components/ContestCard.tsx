'use client';

import Link from 'next/link';
import { Calendar, Clock } from 'lucide-react';
import type { Contest } from '@/types/fulgor';
import { contestStatus, formatDateTime, formatDuration } from '@/lib/ui';
import { Countdown } from '@/components/ui-kit';

export function ContestStatusBadge({ status }: { status: ReturnType<typeof contestStatus> }) {
  if (status === 'running') return <span className="badge badge-ok badge-dot live-dot">Đang diễn ra</span>;
  if (status === 'upcoming') return <span className="badge badge-accent badge-dot">Sắp diễn ra</span>;
  return <span className="badge">Đã kết thúc</span>;
}

export function ContestCard({ contest: c, now, joined }: { contest: Contest; now: number; joined?: boolean }) {
  const status = contestStatus(c, now);
  return (
    <Link className={`card contest-card ${status}`} href={`/contests/${c.slug}`}>
      <div className="card-body">
        <div className="meta" style={{ margin: 0 }}>
          <ContestStatusBadge status={status} />
          <span className={`badge rule-${c.rule_type}`}>{c.rule_type.toUpperCase()}</span>
          {c.privacy_mode === 'classroom' && <span className="badge badge-info">Lớp học</span>}
          {c.privacy_mode === 'password' && <span className="badge badge-info">Có mật khẩu</span>}
          {!c.is_published && <span className="badge badge-warn">Ẩn</span>}
          {joined && <span className="badge badge-ok">✓ Đã đăng ký</span>}
        </div>
        <h3>{c.title}</h3>
        <div className="when">
          <span><Calendar /> {formatDateTime(c.start_time)}</span>
          <span><Clock /> {formatDuration(Date.parse(c.end_time) - Date.parse(c.start_time))}</span>
        </div>
        {status === 'running' && (
          <div className="small">Còn lại <Countdown target={c.end_time} className="countdown text-ok" /></div>
        )}
        {status === 'upcoming' && (
          <div className="small">Bắt đầu sau <Countdown target={c.start_time} /></div>
        )}
      </div>
    </Link>
  );
}
