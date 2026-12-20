'use client';

import * as React from 'react';
import Link from 'next/link';
import { User } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { DIFFICULTY_LABEL, ROLE_LABEL, formatDate, formatShort, useAsync } from '@/lib/ui';
import { PageNav } from '@/components/PageNav';
import { Avatar, Empty, Loading, Rating, Verdict, ratingTier } from '@/components/ui-kit';
import type { UserProfile } from '@/types/fulgor';

const LEVELS = [
  { key: 'easy', color: 'ok' },
  { key: 'medium', color: 'warn' },
  { key: 'hard', color: 'bad' },
] as const;
type Level = (typeof LEVELS)[number]['key'];
type Breakdown = UserProfile['solved_breakdown'];

/** Above this many problems the dial draws one arc per difficulty instead of one tick per problem. */
const MAX_TICKS = 72;
const CX = 120;
const R = 100;

function polar(deg: number, r: number): [number, number] {
  const rad = ((deg - 90) * Math.PI) / 180;
  return [CX + r * Math.cos(rad), CX + r * Math.sin(rad)];
}

function arcPath(from: number, to: number, r: number): string {
  const [x0, y0] = polar(from, r);
  const [x1, y1] = polar(to, r);
  return `M ${x0.toFixed(2)} ${y0.toFixed(2)} A ${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${x1.toFixed(2)} ${y1.toFixed(2)}`;
}

/** Counts from the value currently shown to `target` (from 0 on first render). */
function useCountUp(target: number, ms = 600): number {
  const [value, setValue] = React.useState(0);
  const current = React.useRef(0);
  React.useEffect(() => {
    if (typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
      current.current = target;
      setValue(target);
      return;
    }
    const from = current.current;
    let frame = 0;
    const start = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / ms);
      const v = Math.round(from + (target - from) * (1 - (1 - t) ** 3));
      current.current = v;
      setValue(v);
      if (t < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [target, ms]);
  return value;
}

/**
 * Vòng tiến độ: mỗi vạch là một đề trên trang Luyện tập, xếp theo độ khó (Dễ → Khó), vạch sáng là
 * đề đã giải. Rê chuột vào một mức độ khó (trên vòng hoặc ở chú thích) để xem riêng mức đó.
 */
function SolveDial({ b }: { b: Breakdown }) {
  const gradId = React.useId();
  const [active, setActive] = React.useState<Level | null>(null);
  // Dữ liệu mẫu (mock) không có tổng số đề: coi như mỗi mức chỉ có những đề đã giải.
  const levels = LEVELS.map((l) => {
    const solved = b[l.key];
    const total = Math.max(b[`${l.key}_total`] ?? solved, solved);
    return { ...l, solved, total };
  });
  const total = levels.reduce((n, l) => n + l.total, 0);
  const solved = levels.reduce((n, l) => n + l.solved, 0);
  const shown = active ? levels.find((l) => l.key === active)! : null;
  const big = useCountUp(shown ? shown.solved : solved);
  const pct = total > 0 ? Math.round((solved * 100) / total) : 0;

  const groups = levels.filter((l) => l.total > 0);
  const groupGap = groups.length > 1 ? 7 : 0;
  const perProblem = total > 0 ? (360 - groupGap * groups.length) / total : 0;
  const ticks = total <= MAX_TICKS;
  const tickGap = ticks ? Math.min(2, perProblem * 0.32) : 0;

  let angle = groupGap / 2;
  let order = 0;
  const arcs = groups.map((g) => {
    const start = angle;
    angle += g.total * perProblem + groupGap;
    const parts: React.ReactNode[] = [];
    if (ticks) {
      for (let i = 0; i < g.total; i++) {
        const a = start + i * perProblem;
        const lit = i < g.solved;
        parts.push(
          <path
            key={i}
            d={arcPath(a + tickGap / 2, a + perProblem - tickGap / 2, R)}
            className={lit ? 'tick lit' : 'tick'}
            style={lit ? { animationDelay: `${order++ * 45}ms` } : undefined}
          />,
        );
      }
    } else {
      const end = start + g.total * perProblem;
      parts.push(<path key="track" d={arcPath(start, end, R)} className="tick" />);
      if (g.solved > 0) {
        parts.push(<path key="fill" d={arcPath(start, start + g.solved * perProblem, R)} className="tick lit" />);
      }
    }
    return (
      <g
        key={g.key}
        className={`dial-group d-${g.key}${active && active !== g.key ? ' dim' : ''}`}
        onMouseEnter={() => setActive(g.key)}
        onMouseLeave={() => setActive(null)}
      >
        {parts}
      </g>
    );
  });

  const innerR = 80;
  const innerLen = 2 * Math.PI * innerR;
  const innerPct = shown ? (shown.total ? shown.solved / shown.total : 0) : total ? solved / total : 0;

  return (
    <div className="solve-dial">
      <div className="dial">
        <svg viewBox="0 0 240 240" role="img" aria-label={`Đã giải ${solved} trên ${total} đề`}>
          <defs>
            <linearGradient id={gradId} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="var(--ok)" />
              <stop offset="55%" stopColor="var(--accent)" />
              <stop offset="100%" stopColor="var(--c-violet, #8b5cf6)" />
            </linearGradient>
          </defs>
          <circle className="dial-glow" cx={CX} cy={CX} r={innerR - 10} />
          <circle className="dial-inner-track" cx={CX} cy={CX} r={innerR} />
          <circle
            className="dial-inner"
            cx={CX}
            cy={CX}
            r={innerR}
            stroke={shown ? `var(--${shown.color})` : `url(#${gradId})`}
            strokeDasharray={`${innerLen * innerPct} ${innerLen}`}
            transform={`rotate(-90 ${CX} ${CX})`}
          />
          {total === 0 ? <circle className="tick" cx={CX} cy={CX} r={R} fill="none" /> : arcs}
        </svg>
        <div className="dial-center" aria-hidden="true">
          <div className="dial-num">
            <strong>{big}</strong>
            <span>/{shown ? shown.total : total}</span>
          </div>
          {shown ? (
            <div className={`dial-caption c-${shown.color}`}>{DIFFICULTY_LABEL[shown.key]}</div>
          ) : (
            <div className="dial-caption">đề đã giải</div>
          )}
          {!shown && total > 0 && <div className="dial-pct">{pct}%</div>}
        </div>
      </div>

      <div className="dial-legend">
        {levels.map((l) => (
          <button
            key={l.key}
            type="button"
            className={active === l.key ? 'active' : undefined}
            onMouseEnter={() => setActive(l.key)}
            onMouseLeave={() => setActive(null)}
            onFocus={() => setActive(l.key)}
            onBlur={() => setActive(null)}
          >
            <span className="lvl"><span className="dot" style={{ background: `var(--${l.color})` }} />{DIFFICULTY_LABEL[l.key]}</span>
            <span className={`pbar pbar-${l.color}`}><span style={{ width: `${l.total ? (l.solved * 100) / l.total : 0}%` }} /></span>
            <span className="num"><strong>{l.solved}</strong>/{l.total}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

export function ProfileView({ username }: { username: string }) {
  const provider = getDataProvider();
  const { data, loading } = useAsync(async () => {
    const [user, subs] = await Promise.all([
      provider.getUserByUsername(username),
      provider.getSubmissions(10, { user: username }),
    ]);
    return { user, subs };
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
  const skills = user.skill_competencies.filter((s) => s.total > 0);

  return (
    <div className="container">
      <PageNav parent="/users"><Link href="/users">Bảng xếp hạng thành viên</Link><span className="sep">/</span><span>{user.full_name || user.username}</span></PageNav>
      <div className="profile-cover" aria-hidden="true" />
      <div className="page-head">
        <div className="profile-head on-cover">
          <Avatar name={user.full_name || user.username} />
          <div>
            <h1>{user.full_name || user.username}</h1>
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
            <div className="eyebrow">Tiến độ luyện tập</div>
            <SolveDial b={user.solved_breakdown} />
          </div></div>

          {skills.length > 0 && (
            <div className="card"><div className="card-body">
              <div className="eyebrow" style={{ marginBottom: '.8rem' }}>Theo chủ đề</div>
              <div className="skill-list">
                {skills.map((s) => (
                  <div key={s.slug ?? s.skill}>
                    <div className="progress-label"><span>{s.skill}</span><span className="muted">{s.solved}/{s.total}</span></div>
                    <div className="progress"><span style={{ width: `${s.percentage}%`, ...(s.color_hex ? { background: s.color_hex } : {}) }} /></div>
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
                    <td><Verdict value={s.verdict} hidden={s.result_hidden} /></td>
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
