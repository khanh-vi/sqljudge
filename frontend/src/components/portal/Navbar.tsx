'use client';

import * as React from 'react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { useTheme } from 'next-themes';
import {
  Database,
  Trophy,
  BookOpen,
  Code2,
  Activity,
  Sun,
  Moon,
  Users,
  User,
  Plus,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { RolePreviewSwitcher } from '@/components/portal/RolePreviewSwitcher';
import { getStoredUserRole } from '@/services/auth-role';
import { UserRole } from '@/types/fulgor';

export function Navbar() {
  const pathname = usePathname();
  const { resolvedTheme, setTheme } = useTheme();
  const [mounted, setMounted] = React.useState(false);
  const [currentRole, setCurrentRole] = React.useState<UserRole>('admin');

  React.useEffect(() => {
    setMounted(true);
    setCurrentRole(getStoredUserRole());

    const handleRoleChange = (e: Event) => {
      const customEvent = e as CustomEvent<UserRole>;
      if (customEvent.detail) {
        setCurrentRole(customEvent.detail);
      }
    };

    window.addEventListener('auth-role-changed', handleRoleChange);
    return () => window.removeEventListener('auth-role-changed', handleRoleChange);
  }, []);

  const navLinks = [
    { href: '/problems', label: 'Problems', icon: Database },
    { href: '/contests', label: 'Contests', icon: Trophy, liveBadge: '1 Live' },
    { href: '/contests/fulgor-national-sql-cup-2026/standings', label: 'Scoreboard', icon: Activity },
    { href: '/users', label: 'Members', icon: Users },
    { href: '/classes', label: 'Classes', icon: BookOpen },
    { href: '/submissions', label: 'Submissions', icon: Code2 },
  ];

  return (
    <header className="sticky top-0 z-40 w-full border-b border-zinc-200/90 dark:border-white/[0.07] bg-white/95 dark:bg-zinc-950/80 backdrop-blur-md transition-colors select-none">
      <div className="w-full max-w-[1600px] mx-auto flex h-14 items-center justify-between px-4 sm:px-6 lg:px-10">
        {/* Brand: Fulgor + v1.0 badge + UIT Accent */}
        <div className="flex items-center gap-6">
          <Link href="/" className="flex items-center gap-2 group whitespace-nowrap">
            <span className="font-bold text-base tracking-tight text-[#005baa] dark:text-zinc-100 font-mono">
              SQL Judge
            </span>
            <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-blue-50 dark:bg-zinc-900 text-[#005baa] dark:text-zinc-400 border border-blue-200 dark:border-white/10 font-semibold">
              Powered by Fulgor Engine v1.0
            </span>
          </Link>

          {/* Navigation Links (Strictly whitespace-nowrap) */}
          <nav className="hidden md:flex items-center space-x-1">
            {navLinks.map((item) => {
              const Icon = item.icon;
              const isActive =
                pathname === item.href ||
                (item.href !== '/' && pathname.startsWith(item.href) && item.href !== '/contests');
              return (
                <Link
                  key={item.href}
                  href={item.href}
                  className={cn(
                    'inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-mono font-medium rounded-md whitespace-nowrap transition-all',
                    isActive
                      ? 'bg-blue-50 text-[#005baa] dark:bg-zinc-800 dark:text-zinc-100 font-bold shadow-xs border border-blue-200/80 dark:border-white/5'
                      : 'text-zinc-600 hover:text-zinc-900 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:text-zinc-100 dark:hover:bg-zinc-900/60'
                  )}
                >
                  <Icon className="h-3.5 w-3.5 shrink-0" />
                  <span>{item.label}</span>
                  {item.liveBadge && (
                    <span className="inline-flex items-center gap-1 text-[10px] text-emerald-600 dark:text-emerald-400 bg-emerald-500/10 border border-emerald-500/20 px-1.5 py-0.2 rounded font-mono ml-0.5 whitespace-nowrap">
                      <span className="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
                      {item.liveBadge}
                    </span>
                  )}
                </Link>
              );
            })}
          </nav>
        </div>

        {/* Right Controls: Compact Host Icon, Theme Toggle & Single-Line Profile */}
        {/* Right Controls: Role Preview Switcher, Host Icon (Subadmin/Admin only), Theme Toggle & Profile */}
        <div className="flex items-center gap-2.5">
          {/* RBAC Role Switcher */}
          {mounted && <RolePreviewSwitcher />}

          {/* Host Contest Shortcut — Visible only to Subadmin and Admin */}
          {currentRole !== 'member' && (
            <Link href="/contests/create" className="hidden sm:inline-flex">
              <Button
                size="sm"
                variant="outline"
                className="h-8 px-2.5 gap-1 text-xs font-mono border-zinc-200 dark:border-white/10 bg-white dark:bg-zinc-900 hover:bg-zinc-100 dark:hover:bg-zinc-800 text-zinc-700 dark:text-zinc-300 whitespace-nowrap"
                title="Host or configure a contest"
              >
                <Plus className="h-3.5 w-3.5 text-amber-500 shrink-0" />
                <span>Host</span>
              </Button>
            </Link>
          )}
          {/* Theme Toggle Button */}
          {mounted && (
            <Button
              variant="outline"
              size="icon"
              className="h-8 w-8 rounded-md border-zinc-200 dark:border-white/10 bg-white dark:bg-zinc-900/60 hover:bg-zinc-100 dark:hover:bg-zinc-800 text-zinc-700 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 cursor-pointer shadow-xs shrink-0"
              onClick={() => setTheme(resolvedTheme === 'dark' ? 'light' : 'dark')}
              aria-label="Toggle theme"
            >
              {resolvedTheme === 'dark' ? (
                <Sun className="h-3.5 w-3.5 text-amber-400" />
              ) : (
                <Moon className="h-3.5 w-3.5 text-[#005baa]" />
              )}
            </Button>
          )}

          {/* User Profile Pill - Guaranteed Single Horizontal Line */}
          <Link
            href="/profile"
            className="inline-flex items-center gap-2 whitespace-nowrap border border-zinc-200 dark:border-white/10 bg-zinc-50 dark:bg-zinc-900/60 hover:bg-blue-50/50 dark:hover:bg-zinc-800/80 px-2.5 py-1 rounded-md text-xs font-mono text-zinc-700 dark:text-zinc-300 transition-all cursor-pointer shadow-xs shrink-0"
            title="View personal profile"
          >
            <User className="h-3 w-3 text-[#005baa] dark:text-zinc-400 shrink-0" />
            <span className="font-semibold text-zinc-900 dark:text-zinc-200">sql_ninja</span>
            <span className="text-zinc-400 dark:text-zinc-600">·</span>
            <span className="text-emerald-600 dark:text-emerald-400 font-bold">1580 Elo</span>
          </Link>
        </div>
      </div>
    </header>
  );
}
