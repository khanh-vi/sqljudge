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
  Sparkles,
  ChevronRight,
  Flame,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { cn } from '@/lib/utils';

export function Navbar() {
  const pathname = usePathname();
  const { theme, setTheme } = useTheme();
  const [mounted, setMounted] = React.useState(false);

  React.useEffect(() => {
    setMounted(true);
  }, []);

  const navLinks = [
    { href: '/problems', label: 'Problems', icon: Database },
    { href: '/contests', label: 'Contests', icon: Trophy },
    { href: '/contests/fulgor-national-sql-cup-2026/standings', label: 'Scoreboard', icon: Activity },
    { href: '/submissions', label: 'Submissions', icon: Code2 },
    { href: '/classes', label: 'Classes & Labs', icon: BookOpen },
  ];

  return (
    <header className="sticky top-0 z-40 w-full border-b border-zinc-200/80 bg-white/95 backdrop-blur-md dark:border-zinc-800/80 dark:bg-zinc-950/95 transition-colors">
      <div className="max-w-7xl mx-auto flex h-14 items-center justify-between px-4 sm:px-6 lg:px-8">
        {/* Brand & Compiler Engine badge */}
        <div className="flex items-center gap-6">
          <Link href="/" className="flex items-center gap-2.5 group">
            <div className="h-8 w-8 rounded-lg bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900 flex items-center justify-center font-black tracking-tighter text-sm group-hover:scale-105 transition-all shadow-xs">
              SJ
            </div>
            <div className="flex flex-col">
              <span className="font-bold text-sm tracking-tight text-zinc-900 dark:text-zinc-100 flex items-center gap-1.5">
                SQL Judge
                <span className="text-[10px] font-mono px-1.5 py-0.2 rounded bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border border-emerald-500/20 font-semibold">
                  Fulgor Core
                </span>
              </span>
              <span className="text-[10px] text-zinc-500 font-mono">
                Multi-Dialect Arena
              </span>
            </div>
          </Link>

          {/* Navigation Items (VNOI / LQDOJ Style) */}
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
                    'flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md transition-all',
                    isActive
                      ? 'bg-zinc-100 text-zinc-900 font-semibold dark:bg-zinc-800 dark:text-zinc-50 shadow-xs'
                      : 'text-zinc-600 hover:text-zinc-900 hover:bg-zinc-100/70 dark:text-zinc-400 dark:hover:text-zinc-100 dark:hover:bg-zinc-900/70'
                  )}
                >
                  <Icon className="h-3.5 w-3.5" />
                  {item.label}
                </Link>
              );
            })}
          </nav>
        </div>

        {/* Right side controls: Live contest ticker, Theme toggle, Profile */}
        <div className="flex items-center gap-3">
          {/* Active ICPC contest banner chip with live heartbeat */}
          <Link
            href="/contests/fulgor-national-sql-cup-2026/standings"
            className="hidden lg:flex items-center gap-2 px-3 py-1 rounded-full bg-emerald-500/10 border border-emerald-500/20 text-emerald-600 dark:text-emerald-400 text-xs font-mono hover:bg-emerald-500/15 transition-all"
          >
            <span className="relative flex h-2 w-2">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
              <span className="relative inline-flex rounded-full h-2 w-2 bg-emerald-500" />
            </span>
            <span className="font-semibold">ICPC National Cup:</span>
            <span className="text-zinc-500 dark:text-zinc-400">Live Standings</span>
            <ChevronRight className="h-3 w-3 opacity-60" />
          </Link>

          {/* Light / Dark Mode Toggle */}
          {mounted && (
            <Button
              variant="outline"
              size="icon"
              className="h-8 w-8 rounded-lg border-zinc-200 dark:border-zinc-800 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer"
              onClick={() => setTheme(theme === 'dark' ? 'light' : 'dark')}
              aria-label="Toggle theme"
            >
              {theme === 'dark' ? (
                <Sun className="h-4 w-4 text-amber-400" />
              ) : (
                <Moon className="h-4 w-4 text-zinc-700" />
              )}
            </Button>
          )}

          {/* User Profile Chip (Codeforces / VNOI Master Styling) */}
          <div className="flex items-center gap-2.5 pl-2.5 border-l border-zinc-200 dark:border-zinc-800">
            <div className="flex flex-col text-right hidden sm:flex">
              <span className="text-xs font-bold text-amber-600 dark:text-amber-400 font-mono flex items-center justify-end gap-1">
                sql_ninja
                <Flame className="h-3 w-3 fill-amber-500 text-amber-500" />
              </span>
              <span className="text-[10px] text-zinc-500 font-mono">
                1580 Elo (Master)
              </span>
            </div>
            <div className="h-7 w-7 rounded-full bg-amber-500/20 border border-amber-500/40 text-amber-500 flex items-center justify-center font-bold text-xs font-mono">
              N
            </div>
          </div>
        </div>
      </div>
    </header>
  );
}
