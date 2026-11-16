'use client';

import * as React from 'react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { Inbox, List, Moon, Plus, Settings, Sun, Trophy, User, Users, Award } from 'lucide-react';
import type { UserRole } from '@/types/fulgor';
import { mockUsers } from '@/fixtures/users.fixture';
import { setStoredUserRole } from '@/services/auth-role';
import { CURRENT_USERNAME, ROLE_LABEL, isOrganizer, useRole } from '@/lib/ui';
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
    /* bỏ qua */
  }
  document.dispatchEvent(new CustomEvent('themechange', { detail: next }));
}

const NAV = [
  { href: '/problems', label: 'Luyện tập', icon: List, tone: 'emerald' },
  { href: '/contests', label: 'Kỳ thi', icon: Trophy, tone: 'amber' },
  { href: '/classes', label: 'Lớp học', icon: Users, tone: 'blue' },
];

const PREVIEW_ROLES: UserRole[] = ['member', 'subadmin', 'admin'];

export function Topbar() {
  const pathname = usePathname();
  const role = useRole();
  const menuRef = React.useRef<HTMLDetailsElement>(null);
  const me = mockUsers.find((u) => u.username === CURRENT_USERNAME);
  const displayName = me?.full_name ?? CURRENT_USERNAME;

  // Đóng menu khi bấm ra ngoài hoặc khi chuyển trang.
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

  return (
    <header className="topbar">
      <Link className="brand" href="/" aria-label="SQL Judge – trang chủ">
        <BrandMark />
        <span className="brand-name">SQL<span>Judge</span></span>
      </Link>

      <nav className="nav" aria-label="Điều hướng chính">
        {NAV.map(({ href, label, icon: Icon, tone }) => (
          <Link key={href} data-tone={tone} className={`nav-link${pathname.startsWith(href) ? ' active' : ''}`} href={href}>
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

        <details className="user-menu" ref={menuRef}>
          <summary aria-label="Menu tài khoản">
            <Avatar name={displayName} />
            <span className="username">{displayName}</span>
          </summary>
          <div className="menu">
            <div className="muted small" style={{ padding: '.4rem .65rem' }}>
              Đăng nhập: <strong>{CURRENT_USERNAME}</strong>
              {role && <> · {ROLE_LABEL[role]}</>}
            </div>
            <div className="menu-sep" />
            <Link href="/profile"><User />Trang cá nhân</Link>
            <Link href="/submissions"><Inbox />Bài nộp của tôi</Link>
            <Link href="/classes"><Users />Lớp học</Link>
            <Link href="/users"><Award />Bảng xếp hạng thành viên</Link>
            {isOrganizer(role) && <Link href="/contests/create"><Plus />Tạo kỳ thi</Link>}
            {role === 'admin' && <Link href="/admin/users"><Settings />Quản lý người dùng</Link>}
            <div className="menu-sep" />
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
          </div>
        </details>
      </div>
    </header>
  );
}

export function Footer() {
  const pathname = usePathname();
  // Trang làm bài chiếm trọn màn hình, không có chân trang (giống giao diện cũ).
  if (/^\/problems\/[^/]+/.test(pathname)) return null;
  return (
    <footer className="footer">
      <span>SQL Judge – luyện SQL, chấm tự động.</span>
      <span>
        <Link href="/problems">Luyện tập</Link> · <Link href="/contests">Kỳ thi</Link> · <Link href="/classes">Lớp học</Link>
      </span>
    </footer>
  );
}
