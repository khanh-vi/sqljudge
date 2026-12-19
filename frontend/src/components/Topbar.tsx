'use client';

import * as React from 'react';
import Link from 'next/link';
import { usePathname, useRouter } from 'next/navigation';
import { Inbox, Library, List, LogIn, LogOut, Moon, Plus, Settings, Sun, Trophy, User, UserPlus, Users, Award, GraduationCap } from 'lucide-react';
import type { UserRole } from '@/types/fulgor';
import { setStoredUserRole } from '@/services/auth-role';
import { clearAuthSession, isLiveApiMode } from '@/services/auth-session';
import { CURRENT_USERNAME, ROLE_LABEL, isOrganizer, useAuthSession, useRole } from '@/lib/ui';
import { Avatar, BrandMark } from '@/components/ui-kit';

const THEME_KEY = 'sqljudge-theme';

function toggleTheme() {
  const root = document.documentElement;
  const next = root.dataset.theme === 'dark' ? 'light' : 'dark';
  if (next === 'dark') root.dataset.theme = 'dark';
  else delete root.dataset.theme;
  try {
    localStorage.setItem(THEME_KEY, next);
  } catch {
    /* ignore */
  }
  document.dispatchEvent(new CustomEvent('themechange', { detail: next }));
}

const NAV = [
  { href: '/problems', label: 'Luyện tập', icon: List, tone: 'emerald' },
  { href: '/contests', label: 'Kỳ thi', icon: Trophy, tone: 'amber' },
  { href: '/classes', label: 'Lớp học', icon: Users, tone: 'blue' },
  { href: '/on-thi', label: 'Ôn thi', icon: GraduationCap, tone: 'violet' },
];

const BANK_NAV = { href: '/ngan-hang-de', label: 'Ngân hàng đề', icon: Library, tone: 'cyan' };

const PREVIEW_ROLES: UserRole[] = ['member', 'subadmin', 'admin'];

export function Topbar() {
  const pathname = usePathname();
  const router = useRouter();
  const role = useRole();
  const session = useAuthSession();
  const liveMode = isLiveApiMode();
  const menuRef = React.useRef<HTMLDetailsElement>(null);
  // Đề mở từ trang kỳ thi (?contest=...) nằm ở /problems nhưng thuộc mục Kỳ thi.
  const [inContest, setInContest] = React.useState(false);
  React.useEffect(() => {
    setInContest(new URLSearchParams(window.location.search).has('contest'));
  }, [pathname]);
  const isActive = (href: string) => {
    // Trang soạn đề thuộc Ngân hàng đề dù đường dẫn nằm dưới /problems.
    if (pathname.startsWith('/problems/editor')) return href === BANK_NAV.href;
    if (pathname.startsWith('/problems') && inContest) return href === '/contests';
    return pathname.startsWith(href);
  };

  const effectiveUsername = session?.user.username ?? CURRENT_USERNAME;
  const displayName = session?.user.full_name ?? effectiveUsername;
  const effectiveRole: UserRole = session?.user.role ?? role ?? 'member';

  React.useEffect(() => {
    const onClick = (e: MouseEvent) => {
      const d = menuRef.current;
      if (d?.open && !d.contains(e.target as Node)) d.open = false;
    };
    document.addEventListener('click', onClick);
    return () => document.removeEventListener('click', onClick);
  }, []);
  React.useEffect(() => {
    if (menuRef.current) menuRef.current.open = false;
  }, [pathname]);

  const handleLogout = () => {
    clearAuthSession();
    if (menuRef.current) menuRef.current.open = false;
    router.push('/login');
  };

  return (
    <header className="topbar">
      <Link className="brand" href="/" aria-label="SQL Judge trang chủ">
        <BrandMark />
        <span className="brand-name">SQL<span>Judge</span></span>
      </Link>

      <nav className="nav" aria-label="Điều hướng chính">
        {(isOrganizer(effectiveRole) ? [...NAV, BANK_NAV] : NAV).map(({ href, label, icon: Icon, tone }) => (
          <Link key={href} data-tone={tone} className={`nav-link${isActive(href) ? ' active' : ''}`} href={href}>
            <Icon />
            {label}
          </Link>
        ))}
      </nav>

      <div className="topbar-right">
        <button
          type="button"
          className="icon-btn theme-toggle"
          onClick={toggleTheme}
          title="Đổi giao diện sáng/tối"
          aria-label="Đổi giao diện sáng/tối"
        >
          <Sun className="icon-sun" />
          <Moon className="icon-moon" />
        </button>

        {liveMode && !session ? (
          <div style={{ display: 'flex', alignItems: 'center', gap: '.5rem' }}>
            <Link className="btn btn-sm" href="/login">
              <LogIn />
              Đăng nhập
            </Link>
            <Link className="btn btn-sm btn-primary" href="/register">
              <UserPlus />
              Đăng ký
            </Link>
          </div>
        ) : (
          <details className="user-menu" ref={menuRef}>
            <summary aria-label="Menu tài khoản">
              <Avatar name={displayName} />
              <span className="username">{displayName}</span>
            </summary>
            <div className="menu">
              <div className="muted small" style={{ padding: '.4rem .65rem' }}>
                Đăng nhập: <strong>{effectiveUsername}</strong>
                {effectiveRole && <> · {ROLE_LABEL[effectiveRole]}</>}
              </div>
              <div className="menu-sep" />
              <Link href="/profile"><User />Trang cá nhân</Link>
              <Link href="/submissions"><Inbox />Bài nộp của tôi</Link>
              <Link href="/classes"><Users />Lớp học</Link>
              <Link href="/users"><Award />Bảng xếp hạng thành viên</Link>
              {isOrganizer(effectiveRole) && <Link href="/contests/create"><Plus />Tạo kỳ thi</Link>}
              {effectiveRole === 'admin' && <Link href="/admin/users"><Settings />Quản lý người dùng</Link>}
              <div className="menu-sep" />
              {session ? (
                <button type="button" onClick={handleLogout}>
                  <LogOut style={{ width: 15, height: 15, marginRight: '.35rem' }} />
                  Đăng xuất
                </button>
              ) : (
                <>
                  <div className="menu-label">Xem thử với vai trò</div>
                  {PREVIEW_ROLES.map((r) => (
                    <button
                      key={r}
                      type="button"
                      className={role === r ? 'on' : undefined}
                      onClick={() => setStoredUserRole(r)}
                    >
                      {ROLE_LABEL[r]}
                    </button>
                  ))}
                  <div className="menu-sep" />
                  <Link href="/login"><LogIn />Đăng nhập tài khoản</Link>
                </>
              )}
            </div>
          </details>
        )}
      </div>
    </header>
  );
}

export function Footer() {
  return (
    <footer className="footer">
      <span className="brand-inline">
        <strong>SQL Judge</strong> · Powered by Fulgor Engine v1.0
      </span>
      <span className="muted">Cổng chấm bài SQL Server (T-SQL) tự động</span>
    </footer>
  );
}
