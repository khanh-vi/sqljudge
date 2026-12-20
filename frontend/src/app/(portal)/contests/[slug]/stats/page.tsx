'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { ShieldAlert } from 'lucide-react';
import type { ContestProblemStats, ContestVerdictCount } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { isOrganizer, useAsync, useRole } from '@/lib/ui';
import { PageNav } from '@/components/PageNav';
import { Empty, LoadError, Loading } from '@/components/ui-kit';

const VERDICT_LABEL: Record<string, string> = {
  Accepted: 'Đúng',
  PartialAccepted: 'Đúng một phần',
  WrongAnswer: 'Sai kết quả',
  TimeLimitExceeded: 'Quá thời gian',
  MemoryLimitExceeded: 'Quá giới hạn',
  RuntimeError: 'Lỗi khi chạy',
  SyntaxError: 'Sai cú pháp',
  SecurityViolation: 'Vi phạm an toàn',
  SystemError: 'Lỗi hệ thống',
  Pending: 'Đang chờ chấm',
  Judging: 'Đang chấm',
};

const STATUS_NOTE: Record<string, string> = {
  UPCOMING: 'Kỳ thi chưa bắt đầu, chưa có số liệu.',
  RUNNING: 'Kỳ thi đang diễn ra, số liệu sẽ còn thay đổi.',
  FROZEN: 'Kỳ thi đang đóng băng, số liệu sẽ còn thay đổi.',
};

function pct(value: number): string {
  return `${Math.round(value * 100)}%`;
}

function minutes(value: number | null): string {
  if (value === null) return '–';
  if (value < 60) return `${value} phút`;
  return `${Math.floor(value / 60)} giờ ${value % 60} phút`;
}

function verdictText(v: string): string {
  return VERDICT_LABEL[v] ?? v;
}

function Verdicts({ items }: { items: ContestVerdictCount[] }) {
  if (items.length === 0) return <span className="muted">–</span>;
  return (
    <span className="small">
      {items.map((v, i) => (
        <React.Fragment key={v.verdict}>
          {i > 0 && ' · '}
          {verdictText(v.verdict)} {v.count}
        </React.Fragment>
      ))}
    </span>
  );
}

function Tile({ label, value, note }: { label: string; value: React.ReactNode; note?: string }) {
  return (
    <div className="card card-body">
      <div className="muted small">{label}</div>
      <div style={{ fontSize: '1.8rem', fontWeight: 800, lineHeight: 1.2 }}>{value}</div>
      {note && <div className="muted small">{note}</div>}
    </div>
  );
}

function ProblemRow({ p }: { p: ContestProblemStats }) {
  return (
    <tr>
      <td><span className="problem-label">{p.label}</span></td>
      <td>{p.title}</td>
      <td style={{ minWidth: '9rem' }}>
        <div className="progress" role="img" aria-label={`Tỉ lệ giải được ${pct(p.solve_rate)}`}>
          <span style={{ width: pct(p.solve_rate) }} />
        </div>
        <div className="small muted">{p.solvers} thí sinh · {pct(p.solve_rate)}</div>
      </td>
      <td className="num">{p.attempted_by}</td>
      <td className="num">{p.submissions}</td>
      <td className="num">{p.avg_attempts_to_solve === null ? '–' : p.avg_attempts_to_solve.toFixed(1)}</td>
      <td className="num">{minutes(p.median_solve_minutes)}</td>
      <td className="num">{minutes(p.fastest_solve_minutes)}</td>
      <td><Verdicts items={p.verdicts} /></td>
    </tr>
  );
}

export default function ContestStatsPage() {
  const { slug } = useParams<{ slug: string }>();
  const provider = getDataProvider();
  const role = useRole();
  const organizer = isOrganizer(role);
  const { data, error, loading, reload } = useAsync(
    async () => (organizer ? provider.getContestStats(slug) : null),
    [slug, organizer],
  );

  if (role === null || loading) return <div className="container wide"><Loading /></div>;
  if (!organizer) {
    return (
      <div className="container">
        <div className="card">
          <Empty icon={<ShieldAlert />} title="Chỉ ban tổ chức xem được trang này">
            <Link href={`/contests/${slug}`}>Quay lại kỳ thi →</Link>
          </Empty>
        </div>
      </div>
    );
  }
  if (error || !data) {
    return <div className="container"><div className="card"><LoadError message={error ?? 'Không có dữ liệu'} onRetry={reload} /></div></div>;
  }

  const note = STATUS_NOTE[data.status];
  const acRate = data.total_submissions === 0 ? 0 : data.accepted_submissions / data.total_submissions;
  const biggest = Math.max(1, ...data.solved_distribution.map((b) => b.students));
  const label = (l: string | null) => data.problems.find((p) => p.label === l);

  return (
    <div className="container wide">
      <PageNav parent={`/contests/${data.contest_slug}`}>
        <Link href="/contests">Kỳ thi</Link><span className="sep">/</span>
        <Link href={`/contests/${data.contest_slug}`}>{slug}</Link><span className="sep">/</span>
        <span>Thống kê</span>
      </PageNav>
      <div className="card-head" style={{ padding: 0, border: 0, marginBottom: '1rem' }}>
        <h1 style={{ margin: 0 }}>Thống kê sau thi</h1>
        <button type="button" className="btn btn-sm" onClick={reload}>Tải lại</button>
      </div>
      {note && <div className="msg" style={{ marginBottom: '1rem' }}>{note}</div>}

      <div className="cards" style={{ marginBottom: '1.2rem' }}>
        <Tile label="Thí sinh đăng ký" value={data.participants} note={`${data.active_participants} người đã nộp bài`} />
        <Tile label="Bài nộp" value={data.total_submissions} note={`${data.accepted_submissions} bài đúng (${pct(acRate)})`} />
        <Tile
          label="Đề dễ nhất"
          value={data.easiest_label ?? '–'}
          note={label(data.easiest_label) ? `${pct(label(data.easiest_label)!.solve_rate)} thí sinh giải được` : 'Cần ít nhất hai đề có bài nộp'}
        />
        <Tile
          label="Đề khó nhất"
          value={data.hardest_label ?? '–'}
          note={label(data.hardest_label) ? `${pct(label(data.hardest_label)!.solve_rate)} thí sinh giải được` : 'Cần ít nhất hai đề có bài nộp'}
        />
      </div>

      <div className="table-card" style={{ marginBottom: '1.2rem' }}>
        <div className="card-head"><h2>Từng đề</h2></div>
        <div className="table-scroll">
          <table className="table">
            <thead>
              <tr>
                <th>Đề</th>
                <th>Tên đề</th>
                <th>Đã giải</th>
                <th className="num">Thử</th>
                <th className="num">Bài nộp</th>
                <th className="num" title="Số lần nộp trung bình tính đến bài đúng đầu tiên">Lần nộp TB</th>
                <th className="num" title="Trung vị thời gian từ lúc bắt đầu đến bài đúng đầu tiên của mỗi thí sinh">Giải sau (trung vị)</th>
                <th className="num">Nhanh nhất</th>
                <th>Kết quả chấm</th>
              </tr>
            </thead>
            <tbody>
              {data.problems.map((p) => <ProblemRow key={p.problem_id} p={p} />)}
            </tbody>
          </table>
        </div>
      </div>

      <div className="two-col" style={{ gridTemplateColumns: 'minmax(0, 1fr) minmax(0, 1fr)' }}>
        <div className="card">
          <div className="card-head"><h2>Số đề mỗi thí sinh giải được</h2></div>
          <div className="card-body" style={{ display: 'grid', gap: '.5rem' }}>
            {data.solved_distribution.map((b) => (
              <div key={b.solved} style={{ display: 'grid', gridTemplateColumns: '4.5rem 1fr 3rem', alignItems: 'center', gap: '.7rem' }}>
                <span className="small">{b.solved} đề</span>
                <div className="progress"><span style={{ width: `${(b.students / biggest) * 100}%` }} /></div>
                <span className="small num">{b.students}</span>
              </div>
            ))}
          </div>
        </div>
        <div className="card">
          <div className="card-head"><h2>Kết quả chấm toàn kỳ thi</h2></div>
          <div className="card-body" style={{ display: 'grid', gap: '.5rem' }}>
            {data.verdicts.length === 0 && <p className="muted small">Chưa có bài nộp nào.</p>}
            {data.verdicts.map((v) => (
              <div key={v.verdict} style={{ display: 'grid', gridTemplateColumns: '8rem 1fr 3rem', alignItems: 'center', gap: '.7rem' }}>
                <span className="small">{verdictText(v.verdict)}</span>
                <div className="progress">
                  <span style={{ width: `${data.total_submissions === 0 ? 0 : (v.count / data.total_submissions) * 100}%` }} />
                </div>
                <span className="small num">{v.count}</span>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
