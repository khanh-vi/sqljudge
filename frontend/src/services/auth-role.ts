'use client';

import { UserRole } from '@/types/fulgor';

const ROLE_STORAGE_KEY = 'sqljudge_preview_role';
const JOINED_CONTESTS_KEY = 'sqljudge_joined_contests';

export function getStoredUserRole(): UserRole {
  if (typeof window === 'undefined') return 'admin';
  const stored = localStorage.getItem(ROLE_STORAGE_KEY);
  if (stored === 'member' || stored === 'subadmin' || stored === 'admin') {
    return stored;
  }
  return 'admin'; // default for rich architectural inspection
}

export function setStoredUserRole(role: UserRole): void {
  if (typeof window === 'undefined') return;
  localStorage.setItem(ROLE_STORAGE_KEY, role);
  window.dispatchEvent(new CustomEvent('auth-role-changed', { detail: role }));
}

export function isContestJoinedLocally(contestSlug: string): boolean {
  if (typeof window === 'undefined') return false;
  try {
    const raw = localStorage.getItem(JOINED_CONTESTS_KEY);
    const joined: string[] = raw ? JSON.parse(raw) : [];
    return joined.includes(contestSlug);
  } catch {
    return false;
  }
}

export function markContestJoinedLocally(contestSlug: string): void {
  if (typeof window === 'undefined') return;
  try {
    const raw = localStorage.getItem(JOINED_CONTESTS_KEY);
    const joined: string[] = raw ? JSON.parse(raw) : [];
    if (!joined.includes(contestSlug)) {
      joined.push(contestSlug);
      localStorage.setItem(JOINED_CONTESTS_KEY, JSON.stringify(joined));
      window.dispatchEvent(new CustomEvent('contest-joined', { detail: contestSlug }));
    }
  } catch (e) {
    console.error('Failed to store contest registration', e);
  }
}
