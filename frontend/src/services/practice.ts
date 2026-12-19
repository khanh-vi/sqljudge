/**
 * Lưu kết quả ôn thi và bộ đề cố định theo lớp. Server tự chấm; chế độ mock không lưu gì.
 */
import type { ErModel } from '@/lib/er';
import type { FdExerciseKind } from '@/lib/fd';
import { apiFetch } from './api-fetch';
import { getApiBaseUrl, getAuthToken, isLiveApiMode } from './auth-session';

export interface FdItem {
  kind: FdExerciseKind;
  seed: number;
}

export interface PracticeProgress {
  fd: FdItem[];
  er: string[];
}

export interface ClassPractice {
  can_manage: boolean;
  sets: { id: number; title: string; items: (FdItem & { solved: boolean })[] }[];
  students: { username: string; full_name: string; fd_solved: number; er_solved: number; sets: number[] }[];
}

/** Chỉ gọi được khi chạy với server thật và đã đăng nhập. */
export const canSavePractice = () => isLiveApiMode() && getAuthToken() !== null;

async function call<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
  const headers: Record<string, string> = { Authorization: `Bearer ${getAuthToken() ?? ''}` };
  if (body !== undefined) headers['Content-Type'] = 'application/json';
  const res = await apiFetch(`${getApiBaseUrl().replace(/\/$/, '')}/api/v1${path}`, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!res.ok) {
    const error = (await res.json().catch(() => null)) as { message?: string } | null;
    throw new Error(error?.message ?? 'Không tải được dữ liệu ôn thi.');
  }
  return (res.status === 204 ? undefined : await res.json()) as T;
}

export const saveFdAnswer = (kind: FdExerciseKind, seed: number, answer: string) =>
  call<{ correct: boolean }>('/practice/fd', 'POST', { kind, seed, answer });
export const getPracticeProgress = () => call<PracticeProgress>('/practice/results');
export const getErDiagram = (slug: string) =>
  call<{ diagram: ErModel | null }>(`/practice/er/${encodeURIComponent(slug)}`);
export const getClassPractice = (code: string) =>
  call<ClassPractice>(`/classes/${encodeURIComponent(code)}/practice`);
export const createPracticeSet = (code: string, title: string, items: FdItem[]) =>
  call<unknown>(`/classes/${encodeURIComponent(code)}/practice`, 'POST', { title, items });
export const deletePracticeSet = (code: string, id: number) =>
  call<void>(`/classes/${encodeURIComponent(code)}/practice/${id}`, 'DELETE');
