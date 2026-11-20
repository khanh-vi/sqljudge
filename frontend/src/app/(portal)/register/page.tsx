'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { UserPlus } from 'lucide-react';
import {
  isLiveApiMode,
  registerWithApi,
  setAuthSession,
} from '@/services/auth-session';

export default function RegisterPage() {
  const router = useRouter();
  const [username, setUsername] = React.useState('');
  const [email, setEmail] = React.useState('');
  const [fullName, setFullName] = React.useState('');
  const [studentCode, setStudentCode] = React.useState('');
  const [password, setPassword] = React.useState('');
  const [error, setError] = React.useState<string | null>(null);
  const [submitting, setSubmitting] = React.useState(false);

  const onSubmit = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    setError(null);
    if (password.length < 6) {
      setError('Mat khau phai co it nhat 6 ky tu.');
      return;
    }

    setSubmitting(true);
    try {
      if (isLiveApiMode()) {
        await registerWithApi({
          username: username.trim(),
          email: email.trim(),
          password,
          full_name: fullName.trim(),
          student_code: studentCode.trim() || undefined,
        });
      } else {
        setAuthSession({
          token: 'mock-local-token',
          user: {
            id: 99,
            username: username.trim(),
            email: email.trim(),
            full_name: fullName.trim(),
            student_code: studentCode.trim() || null,
            organization: 'University of Information Technology (UIT)',
            role: 'member',
            rating: 1500,
            solved_count: 0,
          },
        });
      }
      router.push('/problems');
      router.refresh();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Dang ky tai khoan that bai.');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="auth-shell">
      <div className="card auth-card">
        <div className="auth-head">
          <h1>Dang ky tai khoan</h1>
          <p>Tao tai khoan hoc vien SQL Judge de luyen tap va tham gia ky thi.</p>
        </div>

        <form className="form" onSubmit={onSubmit}>
          {error && <div className="auth-error" role="alert">{error}</div>}

          <div className="field">
            <label htmlFor="reg-username">Ten dang nhap</label>
            <input
              id="reg-username"
              type="text"
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              placeholder="vi du: sv_22520001"
              required
            />
          </div>

          <div className="field">
            <label htmlFor="reg-email">Email</label>
            <input
              id="reg-email"
              type="email"
              autoComplete="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="22520001@gm.uit.edu.vn"
              required
            />
          </div>

          <div className="form-row">
            <div className="field">
              <label htmlFor="reg-fullname">Ho va ten</label>
              <input
                id="reg-fullname"
                type="text"
                autoComplete="name"
                value={fullName}
                onChange={(e) => setFullName(e.target.value)}
                placeholder="Nguyen Van A"
                required
              />
            </div>

            <div className="field">
              <label htmlFor="reg-mssv">MSSV (khong bat buoc)</label>
              <input
                id="reg-mssv"
                type="text"
                value={studentCode}
                onChange={(e) => setStudentCode(e.target.value)}
                placeholder="22520001"
              />
            </div>
          </div>

          <div className="field">
            <label htmlFor="reg-password">Mat khau</label>
            <input
              id="reg-password"
              type="password"
              autoComplete="new-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Toi thieu 6 ky tu"
              minLength={6}
              required
            />
          </div>

          <button type="submit" className="btn btn-primary" disabled={submitting}>
            <UserPlus />
            {submitting ? 'Dang tao tai khoan...' : 'Dang ky'}
          </button>
        </form>

        <div className="auth-footer">
          <span>Da co tai khoan?</span>
          <Link href="/login">Dang nhap ngay</Link>
        </div>
      </div>
    </div>
  );
}
