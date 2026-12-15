'use client';

/** Các thành phần nhỏ dùng chung theo hệ thiết kế cũ. */

import * as React from 'react';
import Link from 'next/link';
import { Check, Clock } from 'lucide-react';
import type { ProblemDifficulty, SqlDialect, SubmissionVerdict, Tag } from '@/types/fulgor';
import { DIALECT_LABEL, DIFFICULTY_LABEL, VERDICT_CODE, VERDICT_LABEL, formatCountdown, initials, useNow } from '@/lib/ui';

export function BrandMark({ id = 'brand-g' }: { id?: string }) {
  return (
    <svg className="brand-mark" viewBox="0 0 32 32" aria-hidden="true">
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#34d399" />
          <stop offset=".5" stopColor="#22d3ee" />
          <stop offset="1" stopColor="#a78bfa" />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="9" fill={`url(#${id})`} />
      <g fill="none" stroke="#04120c" strokeWidth="2.3" strokeLinecap="round">
        <ellipse cx="16" cy="10" rx="8" ry="3" />
        <path d="M8 10v12c0 1.7 3.6 3 8 3s8-1.3 8-3V10M8 16c0 1.7 3.6 3 8 3s8-1.3 8-3" />
      </g>
    </svg>
  );
}

export function Loading({ text = 'Đang tải…' }: { text?: string }) {
  // Server trên Render gói miễn phí ngủ sau 15 phút không dùng, lần mở đầu tiên có thể mất gần một phút.
  const [slow, setSlow] = React.useState(false);
  React.useEffect(() => {
    const id = setTimeout(() => setSlow(true), 8000);
    return () => clearTimeout(id);
  }, []);
  return (
    <div className="loading" role="status" style={slow ? { flexDirection: 'column' } : undefined}>
      <span style={{ display: 'inline-flex', alignItems: 'center', gap: '.6rem' }}>
        <span className="spinner" />
        {text}
      </span>
      {slow && <small>Server có thể đang khởi động lại sau một thời gian không dùng, chờ khoảng một phút.</small>}
    </div>
  );
}

const NETWORK_ERROR = /failed to fetch|networkerror|load failed/i;

export function LoadError({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div className="empty" role="alert">
      <h3>Không tải được dữ liệu</h3>
      <p>{NETWORK_ERROR.test(message) ? 'Không kết nối được tới server. Kiểm tra mạng rồi thử lại sau ít phút.' : message}</p>
      {onRetry && <button type="button" className="btn" onClick={onRetry}>Thử lại</button>}
    </div>
  );
}

export function Empty({ icon, title, children }: { icon?: React.ReactNode; title: string; children?: React.ReactNode }) {
  return (
    <div className="empty">
      {icon}
      <h3>{title}</h3>
      {children && <p>{children}</p>}
    </div>
  );
}

export function DifficultyBadge({ value }: { value: ProblemDifficulty }) {
  return <span className={`badge badge-${value}`}>{DIFFICULTY_LABEL[value]}</span>;
}

export function Verdict({ value, withLabel = false, hidden = false }: { value: SubmissionVerdict; withLabel?: boolean; hidden?: boolean }) {
  // Kỳ thi ẩn kết quả đến khi kết thúc: chỉ biết bài đã được nộp.
  if (hidden) {
    return (
      <>
        <span className="verdict v-PD" title="Kết quả được ẩn đến khi kỳ thi kết thúc">—</span>
        {withLabel && <span className="muted small hide-sm"> Đã nộp</span>}
      </>
    );
  }
  const code = VERDICT_CODE[value];
  return (
    <>
      <span className={`verdict v-${code}`} title={VERDICT_LABEL[value]}>{code}</span>
      {withLabel && <span className="muted small hide-sm"> {VERDICT_LABEL[value]}</span>}
    </>
  );
}

export function StatusIcon({ state }: { state: 'solved' | 'tried' | null | undefined }) {
  if (state === 'solved') {
    return <span className="status-icon solved" title="Đã giải"><Check /></span>;
  }
  if (state === 'tried') {
    return <span className="status-icon tried" title="Đã thử, chưa đúng"><Clock /></span>;
  }
  return null;
}

// ---------------------------------------------------------------------------
// Màu sắc có ý nghĩa: mỗi người, mỗi bảng, mỗi lớp một màu cố định; loại SQL theo màu thương hiệu;
// điểm xếp hạng theo bậc (giống Codeforces / VNOJ).
// ---------------------------------------------------------------------------

const AVATAR_GRADIENTS = [
  ['#34d399', '#0891b2'], ['#60a5fa', '#7c3aed'], ['#fbbf24', '#f97316'], ['#f472b6', '#e11d48'],
  ['#a78bfa', '#db2777'], ['#22d3ee', '#2563eb'], ['#4ade80', '#16a34a'], ['#fb923c', '#dc2626'],
];
const PALETTE = ['#059669', '#2563eb', '#d97706', '#db2777', '#7c3aed', '#0891b2', '#e11d48', '#4f46e5'];

function hash(text: string): number {
  let h = 0;
  for (const ch of text) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return h;
}

/** Màu cố định theo tên (dùng cho lớp học, bảng CSDL…). */
export function colorFor(name: string): string {
  return PALETTE[hash(name) % PALETTE.length];
}

/** Biến CSS để tô màu một phần tử theo tên: style={tint('HOCVIEN')}. */
export function tint(name: string): React.CSSProperties {
  return { '--tint': colorFor(name) } as React.CSSProperties;
}

export function Avatar({ name }: { name?: string | null }) {
  const n = name || '?';
  const [a, b] = AVATAR_GRADIENTS[hash(n) % AVATAR_GRADIENTS.length];
  return (
    <span className="avatar" style={{ background: `linear-gradient(135deg, ${a}, ${b})` }}>{initials(n)}</span>
  );
}

/** Nhãn chủ đề tô theo màu riêng của chủ đề (color_hex trong dữ liệu đề). */
export function TagChip({ tag, href }: { tag: Tag; href?: string }) {
  const style = { '--tint': tag.color_hex } as React.CSSProperties;
  return href
    ? <Link className="tag tinted" style={style} href={href}>{tag.name}</Link>
    : <span className="tag tinted" style={style}>{tag.name}</span>;
}

const DIALECT_COLORS: Record<SqlDialect, string> = {
  sqlite: '#0f80cc',
  mssql: '#cc2927',
  postgres: '#4169a8',
  mysql: '#e48e00',
};

export function DialectBadge({ dialect, icon }: { dialect: SqlDialect; icon?: React.ReactNode }) {
  return (
    <span className="badge tinted" style={{ '--tint': DIALECT_COLORS[dialect] } as React.CSSProperties}>
      {icon}{DIALECT_LABEL[dialect]}
    </span>
  );
}

/** Bậc xếp hạng theo điểm, mỗi bậc một màu. */
export function ratingTier(rating: number): { name: string; color: string } {
  if (rating >= 2400) return { name: 'Đại kiện tướng', color: '#e5484d' };
  if (rating >= 2100) return { name: 'Kiện tướng', color: '#f08c00' };
  if (rating >= 1900) return { name: 'Chuyên gia', color: '#9c36b5' };
  if (rating >= 1600) return { name: 'Thành thạo', color: '#2563eb' };
  if (rating >= 1400) return { name: 'Khá', color: '#0891b2' };
  if (rating >= 1200) return { name: 'Tập sự', color: '#059669' };
  return { name: 'Mới', color: '#6a7387' };
}

export function Rating({ value }: { value: number }) {
  const t = ratingTier(value);
  return <strong className="rating" style={{ '--tint': t.color } as React.CSSProperties} title={t.name}>{value}</strong>;
}

/** Ô icon màu ở đầu trang, mỗi khu vực một màu. */
export function PageIcon({ tone, children }: { tone: 'emerald' | 'amber' | 'blue' | 'violet' | 'pink' | 'cyan'; children: React.ReactNode }) {
  return <span className={`page-icon tone-${tone}`} aria-hidden="true">{children}</span>;
}

/** Đồng hồ đếm ngược tới `target` (ISO). Hiện "…" trước khi chạy trên trình duyệt. */
export function Countdown({ target, className = 'countdown' }: { target: string; className?: string }) {
  const now = useNow();
  return <span className={className}>{now === null ? '…' : formatCountdown(Date.parse(target) - now)}</span>;
}
