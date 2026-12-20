'use client';

import * as React from 'react';
import type { FdExerciseKind } from '@/lib/fd';
import { getAuthSession } from '@/services/auth-session';

/*
 * Bài làm dở ở trang làm bài SQL và trang Ôn thi, lưu trên trình duyệt và tách theo tài khoản để người dùng chung máy
 * không thấy bài của nhau. `owner` là tên đăng nhập, null khi chưa đăng nhập.
 */
export type DraftOwner = string | null;

export const draftKey = (base: string, owner: DraftOwner) => (owner === null ? base : `${base}@${owner}`);

/**
 * Đọc bản nháp. Bài làm lúc chưa đăng nhập được chuyển hẳn cho tài khoản đăng nhập sau đó
 * (nếu tài khoản này chưa có bản nháp của bài đó), để viết xong mới đăng nhập cũng không mất.
 */
export function readDraft(base: string, owner: DraftOwner): string | null {
  try {
    const own = localStorage.getItem(draftKey(base, owner));
    if (own !== null || owner === null) return own;
    const guest = localStorage.getItem(base);
    if (guest !== null) {
      localStorage.setItem(draftKey(base, owner), guest);
      localStorage.removeItem(base);
    }
    return guest;
  } catch {
    return null;
  }
}

export function writeDraft(base: string, owner: DraftOwner, value: string): void {
  try {
    localStorage.setItem(draftKey(base, owner), value);
  } catch {
    /* trình duyệt chặn hoặc hết chỗ lưu thì thôi */
  }
}

/** Tài khoản đang dùng trang ôn thi. undefined khi chưa đọc xong phiên đăng nhập. */
export function useDraftOwner(): DraftOwner | undefined {
  const [owner, setOwner] = React.useState<DraftOwner | undefined>(undefined);
  React.useEffect(() => {
    const read = () => setOwner(getAuthSession()?.user.username ?? null);
    read();
    window.addEventListener('auth-session-changed', read);
    return () => window.removeEventListener('auth-session-changed', read);
  }, []);
  return owner;
}

/* ---------------- Phụ thuộc hàm ---------------- */

export const FD_WORK = 'fd-work';
const MAX_ITEMS = 200;

interface FdWorkItem {
  /** Đáp án đang gõ. */
  answer: string;
  /** Đáp án của lần bấm Kiểm tra gần nhất. */
  checked?: string;
  /** Đã từng trả lời đúng. */
  ok?: boolean;
  time: number;
}

export interface FdWork {
  last?: { kind: FdExerciseKind; seed: number };
  items: Record<string, FdWorkItem>;
}

const itemKey = (kind: FdExerciseKind, seed: number) => `${kind}:${seed}`;

export function parseFdWork(raw: string | null): FdWork {
  try {
    const value = raw ? (JSON.parse(raw) as FdWork) : null;
    if (value && typeof value === 'object' && value.items && typeof value.items === 'object') return value;
  } catch {
    /* dữ liệu hỏng thì làm lại từ đầu */
  }
  return { items: {} };
}

export const fdItem = (work: FdWork, kind: FdExerciseKind, seed: number): FdWorkItem | undefined => work.items[itemKey(kind, seed)];

/** Ghi đáp án đang gõ; có `correct` nghĩa là vừa bấm Kiểm tra. Chỉ giữ các đề làm gần đây nhất. */
export function withFdAnswer(work: FdWork, kind: FdExerciseKind, seed: number, answer: string, now: number, correct?: boolean): FdWork {
  const key = itemKey(kind, seed);
  const prev = work.items[key];
  const item: FdWorkItem =
    correct === undefined
      ? { ...prev, answer, time: prev?.time ?? now }
      : { answer, checked: answer, ok: prev?.ok || correct, time: now };
  const entries = Object.entries({ ...work.items, [key]: item });
  entries.sort((a, b) => b[1].time - a[1].time);
  return { ...work, items: Object.fromEntries(entries.slice(0, MAX_ITEMS)) };
}

export interface FdDone {
  seed: number;
  /** unsaved: làm đúng trên máy này nhưng server chưa có. */
  state: 'ok' | 'bad' | 'unsaved';
}

/**
 * Các đề đã bấm Kiểm tra của một dạng, mới nhất trước, rồi tới các đề đúng làm trên máy khác.
 * `saved` là các đề đúng server đang lưu, null khi không có (chưa đăng nhập, chưa tải được).
 */
export function fdDone(work: FdWork, kind: FdExerciseKind, saved: number[] | null): FdDone[] {
  const local = Object.entries(work.items)
    .filter(([key, item]) => key.startsWith(`${kind}:`) && item.checked !== undefined)
    .sort((a, b) => b[1].time - a[1].time)
    .map(([key, item]): FdDone => {
      const seed = Number(key.slice(kind.length + 1));
      if (saved?.includes(seed)) return { seed, state: 'ok' };
      if (!item.ok) return { seed, state: 'bad' };
      return { seed, state: saved ? 'unsaved' : 'ok' };
    });
  const seen = new Set(local.map((d) => d.seed));
  return [...local, ...(saved ?? []).filter((s) => !seen.has(s)).map((seed): FdDone => ({ seed, state: 'ok' }))];
}
