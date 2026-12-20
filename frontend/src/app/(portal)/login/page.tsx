'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter, useSearchParams } from 'next/navigation';
import { LogIn, ShieldCheck } from 'lucide-react';
import {
  isLiveApiMode,
  loginWithApi,
  setAuthSession,
} from '@/services/auth-session';
import { safeNextPath } from '@/lib/text';

export default function LoginPage() {
  return (
    <React.Suspense fallback={<div className="auth-shell" />}>
      <LoginForm />
    </React.Suspense>
  );
}

function LoginForm() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const nextPath = safeNextPath(searchParams.get('next'));
  const [username, setUsername] = React.useState('');
  const [password, setPassword] = React.useState('');
  const [error, setError] = React.useState<string | null>(null);
  const [submitting, setSubmitting] = React.useState(false);

  const onSubmit = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    setError(null);
    const trimmed = username.trim();
    if (!trimmed || !password) {
      setError('Vui lòng nhập tên đăng nhập và mật khẩu.');
      return;
    }

    setSubmitting(true);
    try {
      if (isLiveApiMode()) {
        await loginWithApi(trimmed, password);
      } else {
        setAuthSession({
          token: 'mock-local-token',
          user: {
            id: 3,
            username: trimmed,
            email: `${trimmed}@student.uit.edu.vn`,
            full_name: trimmed === 'admin' ? 'Super Administrator' : trimmed,
            student_code: '22520001',
            organization: 'University of Information Technology (UIT)',
            role: trimmed === 'admin' ? 'admin' : trimmed.includes('instructor') ? 'subadmin' : 'member',
            rating: 1650,
            solved_count: 15,
          },
        });
      }
      router.replace(nextPath);
      router.refresh();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Đăng nhập thất bại.');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="auth-shell">
      <div className="card auth-card">
        <div className="auth-head">
          <div className="badge badge-accent" style={{ marginBottom: '.65rem' }}>
            <ShieldCheck style={{ width: 14, height: 14 }} />
            Powered by Fulgor Engine v1.0
          </div>
          <h1>Đăng nhập SQL Judge</h1>
          <p>Dùng tài khoản sinh viên hoặc giảng viên để vào hệ thống chấm bài.</p>
        </div>

        <form className="form" onSubmit={onSubmit}>
          {error && <div className="auth-error" role="alert">{error}</div>}

          <div className="field">
            <label htmlFor="login-username">Tên đăng nhập</label>
            <input
              id="login-username"
              type="text"
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              placeholder="ví dụ: sv_22520001"
              required
            />
          </div>

          <div className="field">
            <label htmlFor="login-password">Mật khẩu</label>
            <input
              id="login-password"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Nhập mật khẩu"
              required
            />
          </div>

          <button type="submit" className="btn btn-primary" disabled={submitting}>
            <LogIn />
            {submitting ? 'Đang đăng nhập…' : 'Đăng nhập'}
          </button>
        </form>

        <div className="auth-footer">
          <span>Chưa có tài khoản?</span>
          <Link href="/register">Tạo tài khoản mới</Link>
        </div>
      </div>
    </div>
  );
}
