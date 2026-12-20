'use client';

import { UserRole } from '@/types/fulgor';

const ROLE_STORAGE_KEY = 'sqljudge_preview_role';

/** Vai trò đang xem thử. Mặc định là sinh viên, giống trải nghiệm của người dùng bình thường. */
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
