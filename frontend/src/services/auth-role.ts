'use client';

import { UserRole } from '@/types/fulgor';

const ROLE_STORAGE_KEY = 'sqljudge_preview_role';
const JOINED_CONTESTS_KEY = 'sqljudge_joined_contests';

/** Vai trò đang xem thử. Mặc định là học sinh, giống trải nghiệm của người dùng bình thường. */
export function getStoredUserRole(): UserRole {
  if (typeof window === 'undefined') return 'member';
  try {
    const stored = localStorage.getItem(ROLE_STORAGE_KEY);
    if (stored === 'member' || stored === 'subadmin' || stored === 'admin') {
      return stored;
    }
  } catch {
    /* trình duyệt chặn localStorage */
  }
  return 'member';
}

export function setStoredUserRole(role: UserRole): void {
  if (typeof window === 'undefined') return;
  try {
    localStorage.setItem(ROLE_STORAGE_KEY, role);
  } catch {
    /* bỏ qua */
  }
  window.dispatchEvent(new CustomEvent('auth-role-changed', { detail: role }));
}

function readJoined(): string[] {
  try {
    const raw = localStorage.getItem(JOINED_CONTESTS_KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

export function isContestJoinedLocally(contestSlug: string): boolean {
  if (typeof window === 'undefined') return false;
  return readJoined().includes(contestSlug);
}

export function markContestJoinedLocally(contestSlug: string): void {
  if (typeof window === 'undefined') return;
  const joined = readJoined();
  if (joined.includes(contestSlug)) return;
  joined.push(contestSlug);
  try {
    localStorage.setItem(JOINED_CONTESTS_KEY, JSON.stringify(joined));
  } catch {
    /* bỏ qua */
  }
  window.dispatchEvent(new CustomEvent('contest-joined', { detail: contestSlug }));
}
