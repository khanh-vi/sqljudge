'use client';

/**
 * Tiện ích hiển thị dùng chung cho giao diện (nhãn tiếng Việt, ngày giờ, trạng thái kỳ thi, vai trò).
 */

import * as React from 'react';
import type {
  Contest,
  ProblemDifficulty,
  ProblemMode,
  SqlDialect,
  SubmissionVerdict,
  UserRole,
} from '@/types/fulgor';
import { getStoredUserRole } from '@/services/auth-role';
import { getAuthSession, isLiveApiMode, type AuthSession } from '@/services/auth-session';
import { mockUsers } from '@/fixtures/users.fixture';

export const DIFFICULTY_LABEL: Record<ProblemDifficulty, string> = {
  easy: 'Dễ',
  medium: 'Trung bình',
  hard: 'Khó',
};

export const MODE_LABEL: Record<ProblemMode, string> = {
  query_only: 'Truy vấn (SELECT)',
  dml_mutation: 'Thay đổi dữ liệu (DML)',
};

export const DIALECT_LABEL: Record<SqlDialect, string> = {
  sqlite: 'SQLite',
  mssql: 'SQL Server (T-SQL)',
  postgres: 'PostgreSQL',
  mysql: 'MySQL',
};

/**
 * Loại SQL cho chọn khi làm bài. SQL Server (T-SQL) là mặc định vì môn học dạy trên SSMS;
 * SQLite giữ làm phương án dự phòng. MySQL/PostgreSQL chưa có bộ chấm thật nên không hiển thị.
 */
export const DIALECTS: SqlDialect[] = ['sqlite', 'postgres', 'mssql'];
export const DEFAULT_DIALECT: SqlDialect = 'sqlite';

/** Mã ngắn của kết quả chấm, giống giao diện cũ (AC, WA, TLE…). */
export const VERDICT_CODE: Record<SubmissionVerdict, string> = {
  Pending: 'PD',
  Judging: 'JG',
  Accepted: 'AC',
  PartialAccepted: 'PA',
  WrongAnswer: 'WA',
  TimeLimitExceeded: 'TLE',
  MemoryLimitExceeded: 'MLE',
  RuntimeError: 'RE',
  SyntaxError: 'CE',
  SecurityViolation: 'SV',
  SystemError: 'IE',
};

export const VERDICT_LABEL: Record<SubmissionVerdict, string> = {
  Pending: 'Đang chờ',
  Judging: 'Đang chấm',
  Accepted: 'Chính xác',
  PartialAccepted: 'Đúng một phần',
  WrongAnswer: 'Sai kết quả',
  TimeLimitExceeded: 'Quá thời gian',
  MemoryLimitExceeded: 'Quá bộ nhớ',
  RuntimeError: 'Lỗi khi chạy',
  SyntaxError: 'Lỗi cú pháp',
  SecurityViolation: 'Câu lệnh bị chặn',
  SystemError: 'Lỗi hệ thống',
};

export const ROLE_LABEL: Record<UserRole, string> = {
  member: 'Sinh viên',
  student: 'Sinh viên',
  subadmin: 'Giảng viên',
  instructor: 'Giảng viên',
  admin: 'Quản trị',
};

// Múi giờ cố định để server và trình duyệt định dạng giống nhau (tránh lỗi hydration).
const TZ = 'Asia/Ho_Chi_Minh';
const dtf = (opts: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat('vi-VN', { timeZone: TZ, ...opts });
const fmtTime = dtf({ hour: '2-digit', minute: '2-digit', hour12: false });
const fmtTimeSec = dtf({ hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false });
const fmtDate = dtf({ day: '2-digit', month: '2-digit', year: 'numeric' });
const fmtDayMonth = dtf({ day: '2-digit', month: '2-digit' });

/** "08:00 07/11/2026" */
export function formatDateTime(iso?: string | null): string {
  if (!iso) return '–';
  const d = new Date(iso);
  return `${fmtTime.format(d)} ${fmtDate.format(d)}`;
}
/** "08:00:12 07/11/2026" */
export function formatDateTimeSec(iso?: string | null): string {
  if (!iso) return '–';
  const d = new Date(iso);
  return `${fmtTimeSec.format(d)} ${fmtDate.format(d)}`;
}
/** "08:00 07/11" */
export function formatShort(iso?: string | null): string {
  if (!iso) return '–';
  const d = new Date(iso);
  return `${fmtTime.format(d)} ${fmtDayMonth.format(d)}`;
}
export function formatDate(iso?: string | null): string {
  if (!iso) return '–';
  return fmtDate.format(new Date(iso));
}
export function formatTime(iso?: string | null): string {
  if (!iso) return '–';
  return fmtTime.format(new Date(iso));
}

/** "2 giờ 30 phút" */
export function formatDuration(ms: number): string {
  const totalMin = Math.max(0, Math.round(ms / 60000));
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  if (h >= 24) {
    const d = Math.floor(h / 24);
    const rh = h % 24;
    return rh ? `${d} ngày ${rh} giờ` : `${d} ngày`;
  }
  if (h && m) return `${h} giờ ${m} phút`;
  if (h) return `${h} giờ`;
  return `${m} phút`;
}

/** Đồng hồ đếm ngược "1 ngày 02:03:04" / "02:03:04". */
export function formatCountdown(ms: number): string {
  if (ms <= 0) return '00:00:00';
  const s = Math.floor(ms / 1000);
  const days = Math.floor(s / 86400);
  const hh = String(Math.floor((s % 86400) / 3600)).padStart(2, '0');
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, '0');
  const ss = String(s % 60).padStart(2, '0');
  return `${days ? `${days} ngày ` : ''}${hh}:${mm}:${ss}`;
}

export type ContestStatus = 'running' | 'upcoming' | 'ended';

export function contestStatus(c: Pick<Contest, 'start_time' | 'end_time'>, now: number): ContestStatus {
  if (now < Date.parse(c.start_time)) return 'upcoming';
  if (now < Date.parse(c.end_time)) return 'running';
  return 'ended';
}

/** Thời điểm đóng băng của kỳ thi (nếu có). */
export function contestFreezeAt(c: Contest): number | null {
  if (c.freeze_time) return Date.parse(c.freeze_time);
  if (c.is_freeze_enabled && c.freeze_minutes_before_end) {
    return Date.parse(c.end_time) - c.freeze_minutes_before_end * 60000;
  }
  return null;
}

export function initials(name?: string | null): string {
  const n = (name || '?').trim();
  const parts = n.split(/\s+/);
  return (parts[parts.length - 1] || n).slice(0, 1).toUpperCase();
}

export function slugify(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/đ/g, 'd')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/(^-|-$)+/g, '');
}

/** Thời gian hiện tại, cập nhật mỗi `intervalMs`. Trả về null cho tới khi chạy trên trình duyệt. */
export function useNow(intervalMs = 1000): number | null {
  const [now, setNow] = React.useState<number | null>(null);
  React.useEffect(() => {
    setNow(Date.now());
    const id = setInterval(() => setNow(Date.now()), intervalMs);
    return () => clearInterval(id);
  }, [intervalMs]);
  return now;
}

/** Vai trò đang xem thử (lưu trên trình duyệt). Trả về null cho tới khi đọc xong. */
export function useRole(): UserRole | null {
  const [role, setRole] = React.useState<UserRole | null>(null);
  React.useEffect(() => {
    setRole(getStoredUserRole());
    const onChange = (e: Event) => {
      const detail = (e as CustomEvent<UserRole>).detail;
      if (detail) setRole(detail);
    };
    window.addEventListener('auth-role-changed', onChange);
    return () => window.removeEventListener('auth-role-changed', onChange);
  }, []);
  return role;
}

/** Phiên đăng nhập JWT lưu cục bộ trên trình duyệt. Trả về null khi chưa đăng nhập hoặc đang SSR. */
export function useAuthSession(): AuthSession | null {
  const [session, setSession] = React.useState<AuthSession | null>(null);
  React.useEffect(() => {
    setSession(getAuthSession());
    const onChange = (e: Event) => {
      const detail = (e as CustomEvent<AuthSession | null>).detail;
      setSession(detail ?? getAuthSession());
    };
    window.addEventListener('auth-session-changed', onChange);
    return () => window.removeEventListener('auth-session-changed', onChange);
  }, []);
  return session;
}

export const isOrganizer = (role: UserRole | null) => role === 'subadmin' || role === 'admin' || role === 'instructor';

/** Tài khoản đang đăng nhập ở chế độ dữ liệu mẫu. */
export const CURRENT_USERNAME = 'sql_ninja';

export interface CurrentUser {
  username: string;
  studentCode: string | null;
}

/**
 * Người đang dùng trang: tài khoản đăng nhập nếu có. Chưa đăng nhập thì chế độ dữ liệu mẫu dùng
 * tài khoản mẫu `sql_ninja`, còn chế độ `live` trả về null.
 */
export function useCurrentUser(): CurrentUser | null {
  const session = useAuthSession();
  if (session) {
    return { username: session.user.username, studentCode: session.user.student_code ?? null };
  }
  if (isLiveApiMode()) return null;
  const mock = mockUsers.find((u) => u.username === CURRENT_USERNAME);
  return { username: CURRENT_USERNAME, studentCode: mock?.student_code ?? null };
}

/** Tải dữ liệu bất đồng bộ trong component (chỉ chạy trên trình duyệt). */
export function useAsync<T>(load: () => Promise<T>, deps: React.DependencyList): {
  data: T | undefined;
  error: string | null;
  loading: boolean;
  setData: React.Dispatch<React.SetStateAction<T | undefined>>;
  reload: () => void;
} {
  const [data, setData] = React.useState<T | undefined>(undefined);
  const [error, setError] = React.useState<string | null>(null);
  const [loading, setLoading] = React.useState(true);
  const [attempt, setAttempt] = React.useState(0);
  React.useEffect(() => {
    let alive = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    setLoading(true);
    setError(null);
    // fetch() ném TypeError khi không tới được server: mất mạng, hoặc server Render gói miễn phí
    // đang khởi động lại sau khi ngủ (trả 502 không kèm header CORS). Thử lại sau 3, 6, 12, 24 giây.
    const run = (retriesLeft: number, delayMs: number) => {
      load()
        .then((d) => {
          if (!alive) return;
          setData(d);
          setLoading(false);
        })
        .catch((e: unknown) => {
          if (!alive) return;
          if (e instanceof TypeError && retriesLeft > 0) {
            timer = setTimeout(() => run(retriesLeft - 1, delayMs * 2), delayMs);
            return;
          }
          setError(e instanceof Error ? e.message : String(e));
          setLoading(false);
        });
    };
    run(4, 3000);
    return () => {
      alive = false;
      if (timer) clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, attempt]);
  const reload = React.useCallback(() => setAttempt((n) => n + 1), []);
  return { data, error, loading, setData, reload };
}

/** Lưu một tệp server trả về xuống máy người dùng. */
export function downloadBlob(filename: string, blob: Blob): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}
