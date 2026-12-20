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
      setError('Mật khẩu phải có ít nhất 6 ký tự.');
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
      router.replace('/problems');
      router.refresh();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Đăng ký tài khoản thất bại.');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="auth-shell">
      <div className="card auth-card">
        <div className="auth-head">
          <h1>Đăng ký tài khoản</h1>
          <p>Tạo tài khoản SQL Judge để luyện tập và tham gia kỳ thi.</p>
        </div>

        <form className="form" onSubmit={onSubmit}>
          {error && <div className="auth-error" role="alert">{error}</div>}

          <div className="field">
            <label htmlFor="reg-username">Tên đăng nhập</label>
            <input
              id="reg-username"
              type="text"
              autoComplete="username"
              minLength={3}
              maxLength={50}
              pattern="[A-Za-z0-9_.\-]+"
              title="Chỉ dùng chữ không dấu, số và các ký tự . _ -"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              placeholder="ví dụ: sv_22520001"
              required
            />
          </div>

          <div className="field">
            <label htmlFor="reg-email">Email</label>
            <input
              id="reg-email"
              type="email"
              autoComplete="email"
              maxLength={120}
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="22520001@gm.uit.edu.vn"
              required
            />
          </div>

          <div className="form-row">
            <div className="field">
              <label htmlFor="reg-fullname">Họ và tên</label>
              <input
                id="reg-fullname"
                type="text"
                autoComplete="name"
                maxLength={120}
                value={fullName}
                onChange={(e) => setFullName(e.target.value)}
                placeholder="Nguyễn Văn A"
                required
              />
            </div>

            <div className="field">
              <label htmlFor="reg-mssv">MSSV (không bắt buộc)</label>
              <input
                id="reg-mssv"
                type="text"
                maxLength={30}
                value={studentCode}
                onChange={(e) => setStudentCode(e.target.value)}
                placeholder="22520001"
              />
            </div>
          </div>

          <div className="field">
            <label htmlFor="reg-password">Mật khẩu</label>
            <input
              id="reg-password"
              type="password"
              autoComplete="new-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Tối thiểu 6 ký tự"
              minLength={6}
              required
            />
          </div>

          <button type="submit" className="btn btn-primary" disabled={submitting}>
            <UserPlus />
            {submitting ? 'Đang tạo tài khoản…' : 'Đăng ký'}
          </button>
        </form>

        <div className="auth-footer">
          <span>Đã có tài khoản?</span>
          <Link href="/login">Đăng nhập ngay</Link>
        </div>
      </div>
    </div>
  );
}
