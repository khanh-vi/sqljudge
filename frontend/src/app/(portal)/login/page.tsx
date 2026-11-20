'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { LogIn, ShieldCheck } from 'lucide-react';
import {
  isLiveApiMode,
  loginWithApi,
  setAuthSession,
} from '@/services/auth-session';

export default function LoginPage() {
  const router = useRouter();
  const [username, setUsername] = React.useState('');
  const [password, setPassword] = React.useState('');
  const [error, setError] = React.useState<string | null>(null);
  const [submitting, setSubmitting] = React.useState(false);

  const onSubmit = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    setError(null);
    const trimmed = username.trim();
    if (!trimmed || !password) {
      setError('Vui long nhap ten dang nhap va mat khau.');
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
      router.push('/problems');
      router.refresh();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Dang nhap that bai.');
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
          <h1>Dang nhap SQL Judge</h1>
          <p>Su dung tai khoan sinh vien hoac giang vien de truy cap he thong cham bai.</p>
        </div>

        <form className="form" onSubmit={onSubmit}>
          {error && <div className="auth-error" role="alert">{error}</div>}

          <div className="field">
            <label htmlFor="login-username">Ten dang nhap</label>
            <input
              id="login-username"
              type="text"
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              placeholder="vi du: student_baryuh"
              required
            />
          </div>

          <div className="field">
            <label htmlFor="login-password">Mat khau</label>
            <input
              id="login-password"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Nhap mat khau"
              required
            />
          </div>

          <button type="submit" className="btn btn-primary" disabled={submitting}>
            <LogIn />
            {submitting ? 'Dang xac thuc...' : 'Dang nhap'}
          </button>
        </form>

        <div className="auth-footer">
          <span>Chua co tai khoan?</span>
          <Link href="/register">Tao tai khoan moi</Link>
        </div>
      </div>
    </div>
  );
}
