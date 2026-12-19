import { apiFetch } from './api-fetch';
import type { UserRole } from '../types/fulgor';
import { setStoredUserRole } from './auth-role';

export interface AuthSessionUser {
  id: number;
  username: string;
  email: string;
  full_name: string;
  student_code?: string | null;
  organization: string;
  role: UserRole;
  rating: number;
  solved_count: number;
}

export interface AuthSession {
  token: string;
  user: AuthSessionUser;
}

export interface RegisterPayload {
  username: string;
  email: string;
  password: string;
  full_name: string;
  student_code?: string;
}

const SESSION_STORAGE_KEY = 'sqljudge_auth_session';

export function isLiveApiMode(): boolean {
  return process.env.NEXT_PUBLIC_API_MODE === 'live';
}

export function getApiBaseUrl(): string {
  return (
    process.env.NEXT_PUBLIC_API_URL ||
    process.env.NEXT_PUBLIC_AXUM_URL ||
    'http://localhost:8080'
  ).replace(/\/$/, '');
}

export function getAuthSession(): AuthSession | null {
  if (typeof window === 'undefined') return null;
  try {
    const raw = window.localStorage.getItem(SESSION_STORAGE_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (
      typeof parsed === 'object' &&
      parsed !== null &&
      'token' in parsed &&
      'user' in parsed &&
      typeof (parsed as AuthSession).token === 'string' &&
      typeof (parsed as AuthSession).user?.username === 'string'
    ) {
      return parsed as AuthSession;
    }
  } catch {
    /* ignore storage restrictions */
  }
  return null;
}

export function getAuthToken(): string | null {
  return getAuthSession()?.token ?? null;
}

export function setAuthSession(session: AuthSession): void {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(session));
  } catch {
    /* ignore storage restrictions */
  }
  setStoredUserRole(session.user.role);
  window.dispatchEvent(new CustomEvent('auth-session-changed', { detail: session }));
}

export function clearAuthSession(): void {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.removeItem(SESSION_STORAGE_KEY);
  } catch {
    /* ignore storage restrictions */
  }
  setStoredUserRole('member');
  window.dispatchEvent(new CustomEvent('auth-session-changed', { detail: null }));
}

interface ApiErrorShape {
  message?: string;
  error_code?: string;
}

async function parseErrorMessage(res: Response, fallback: string): Promise<string> {
  try {
    const body = (await res.json()) as ApiErrorShape;
    if (body?.message) return body.message;
  } catch {
    /* non-JSON body */
  }
  return `${fallback} (HTTP ${res.status})`;
}

export async function loginWithApi(username: string, password: string): Promise<AuthSession> {
  const res = await apiFetch(`${getApiBaseUrl()}/api/v1/auth/login`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ username, password }),
  });

  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Đăng nhập thất bại'));
  }

  const session = (await res.json()) as AuthSession;
  setAuthSession(session);
  return session;
}

export async function registerWithApi(payload: RegisterPayload): Promise<AuthSession> {
  const res = await apiFetch(`${getApiBaseUrl()}/api/v1/auth/register`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      ...payload,
      student_code: payload.student_code?.trim() ? payload.student_code.trim() : null,
    }),
  });

  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Đăng ký thất bại'));
  }

  const session = (await res.json()) as AuthSession;
  setAuthSession(session);
  return session;
}

export async function fetchCurrentUser(): Promise<AuthSessionUser | null> {
  const session = getAuthSession();
  if (!session) return null;

  const res = await apiFetch(`${getApiBaseUrl()}/api/v1/auth/me`, {
    headers: { Authorization: `Bearer ${session.token}` },
  });

  if (!res.ok) {
    if (res.status === 401) {
      clearAuthSession();
    }
    return null;
  }

  const user = (await res.json()) as AuthSessionUser;
  setAuthSession({ token: session.token, user });
  return user;
}
