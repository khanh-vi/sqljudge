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
  ArrowRight,
  User,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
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
    <div className="w-full">
      {/* 1. Optional Slim Global Top Banner */}
      <div className="h-8 bg-emerald-500/10 border-b border-emerald-500/20 text-emerald-400 text-xs flex items-center justify-center gap-2 font-mono px-4 select-none">
        <span className="relative flex h-2 w-2">
          <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
          <span className="relative inline-flex rounded-full h-2 w-2 bg-emerald-500" />
        </span>
        <span className="font-semibold truncate">
          Fulgor National SQL Cup 2026 is currently Live!
        </span>
        <Link
          href="/contests/fulgor-national-sql-cup-2026/standings"
          className="underline hover:text-emerald-300 flex items-center gap-1 font-bold ml-1"
        >
          View Live Scoreboard
          <ArrowRight className="h-3 w-3" />
        </Link>
      </div>

      {/* 2. Top Navigation Bar */}
      <header className="sticky top-0 z-40 w-full border-b border-white/[0.07] bg-zinc-950/80 backdrop-blur-md transition-colors">
        <div className="max-w-7xl mx-auto flex h-14 items-center justify-between px-4 sm:px-6 lg:px-8">
          {/* Brand: Fulgor + v1.0 badge */}
          <div className="flex items-center gap-6">
            <Link href="/" className="flex items-center gap-2 group">
              <span className="font-bold text-base tracking-tight text-zinc-100 font-mono">
                Fulgor
              </span>
              <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-zinc-900 text-zinc-400 border border-white/10 font-medium">
                v1.0
              </span>
            </Link>

            {/* Navigation Links */}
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
                      'flex items-center gap-1.5 px-3 py-1.5 text-xs font-mono font-medium rounded-md transition-all',
                      isActive
                        ? 'bg-zinc-800 text-zinc-100 font-bold shadow-xs border border-white/5'
                        : 'text-zinc-400 hover:text-zinc-100 hover:bg-zinc-900/60'
                    )}
                  >
                    <Icon className="h-3.5 w-3.5" />
                    {item.label}
                  </Link>
                );
              })}
            </nav>
          </div>

          {/* Right Controls: Theme Toggle & Streamlined User Profile */}
          <div className="flex items-center gap-3">
            {/* Theme Toggle Button */}
            {mounted && (
              <Button
                variant="outline"
                size="icon"
                className="h-8 w-8 rounded-md border-white/10 bg-zinc-900/60 hover:bg-zinc-800 text-zinc-400 hover:text-zinc-100 cursor-pointer"
                onClick={() => setTheme(theme === 'dark' ? 'light' : 'dark')}
                aria-label="Toggle theme"
              >
                {theme === 'dark' ? (
                  <Sun className="h-3.5 w-3.5 text-amber-400" />
                ) : (
                  <Moon className="h-3.5 w-3.5 text-zinc-400" />
                )}
              </Button>
            )}

            {/* Streamlined Muted User Profile Pill */}
            <div className="border border-white/10 bg-zinc-900/60 px-3 py-1 rounded-md text-xs font-mono text-zinc-300 flex items-center gap-2">
              <User className="h-3 w-3 text-zinc-400" />
              <span className="font-semibold text-zinc-200">sql_ninja</span>
              <span className="text-zinc-600">·</span>
              <span className="text-zinc-400">1580 Elo</span>
            </div>
          </div>
        </div>
      </header>
    </div>
  );
}
