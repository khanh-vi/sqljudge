'use client';

/** Các thành phần nhỏ dùng chung theo hệ thiết kế cũ. */

import * as React from 'react';
import { Check, Clock } from 'lucide-react';
import type { ProblemDifficulty, SubmissionVerdict } from '@/types/fulgor';
import { DIFFICULTY_LABEL, VERDICT_CODE, VERDICT_LABEL, formatCountdown, initials, useNow } from '@/lib/ui';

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
  return (
    <div className="loading" role="status">
      <span className="spinner" />
      {text}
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

export function Verdict({ value, withLabel = false }: { value: SubmissionVerdict; withLabel?: boolean }) {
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

export function Avatar({ name }: { name?: string | null }) {
  return <span className="avatar">{initials(name)}</span>;
}

/** Đồng hồ đếm ngược tới `target` (ISO). Hiện "…" trước khi chạy trên trình duyệt. */
export function Countdown({ target, className = 'countdown' }: { target: string; className?: string }) {
  const now = useNow();
  return <span className={className}>{now === null ? '…' : formatCountdown(Date.parse(target) - now)}</span>;
}
