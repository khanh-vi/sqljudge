'use client';

import * as React from 'react';
import Link from 'next/link';
import { UserProfile } from '@/types/fulgor';
import { mockUsers } from '@/fixtures/users.fixture';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Search, Trophy, Flame, Sparkles, User, School, ArrowRight, ShieldAlert } from 'lucide-react';

function getRankColor(rating: number): { text: string; bg: string; border: string } {
  if (rating >= 2100) return { text: 'text-rose-500 dark:text-rose-400', bg: 'bg-rose-500/10', border: 'border-rose-500/20' };
  if (rating >= 1900) return { text: 'text-amber-500 dark:text-amber-400', bg: 'bg-amber-500/10', border: 'border-amber-500/20' };
  if (rating >= 1800) return { text: 'text-purple-600 dark:text-purple-400', bg: 'bg-purple-500/10', border: 'border-purple-500/20' };
  if (rating >= 1600) return { text: 'text-blue-600 dark:text-blue-400', bg: 'bg-blue-500/10', border: 'border-blue-500/20' };
  if (rating >= 1400) return { text: 'text-teal-600 dark:text-teal-400', bg: 'bg-teal-500/10', border: 'border-teal-500/20' };
  return { text: 'text-emerald-600 dark:text-emerald-400', bg: 'bg-emerald-500/10', border: 'border-emerald-500/20' };
}

export default function UsersLeaderboardPage() {
  const [search, setSearch] = React.useState('');
  const [selectedTier, setSelectedTier] = React.useState('all');

  const filteredUsers = React.useMemo(() => {
    return mockUsers.filter((u) => {
      if (selectedTier !== 'all') {
        if (selectedTier === 'gm' && u.rating < 2100) return false;
        if (selectedTier === 'master' && (u.rating < 1900 || u.rating >= 2100)) return false;
        if (selectedTier === 'cm' && (u.rating < 1800 || u.rating >= 1900)) return false;
        if (selectedTier === 'expert' && (u.rating < 1600 || u.rating >= 1800)) return false;
        if (selectedTier === 'specialist' && (u.rating < 1400 || u.rating >= 1600)) return false;
        if (selectedTier === 'pupil' && u.rating >= 1400) return false;
      }
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          u.username.toLowerCase().includes(q) ||
          u.full_name.toLowerCase().includes(q) ||
          u.student_code?.toLowerCase().includes(q) ||
          u.organization.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [search, selectedTier]);

  return (
    <div className="space-y-5 font-sans">
      {/* Header Bar */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2 border-b border-zinc-200/80 dark:border-white/[0.07]">
        <div className="space-y-0.5">
          <h1 className="text-xl font-bold tracking-tight text-zinc-900 dark:text-zinc-100 font-mono">
            Community Leaderboard
          </h1>
          <p className="text-xs text-zinc-500 dark:text-zinc-400 font-sans">
            Global Elo ratings of competitive SQL developers and university database students.
          </p>
        </div>

        {/* Quick Stats Pill */}
        <div className="flex items-center gap-3">
          <Link href="/admin/users">
            <Button
              size="sm"
              variant="outline"
              className="h-8 gap-1.5 font-mono text-xs border-amber-300 dark:border-amber-500/30 text-amber-700 dark:text-amber-400 hover:bg-amber-50 dark:hover:bg-amber-950/30 shadow-xs cursor-pointer"
              title="Admin role promotion console"
            >
              <ShieldAlert className="h-3.5 w-3.5" />
              <span>Role Console</span>
            </Button>
          </Link>

          <div className="flex items-center gap-3 bg-white dark:bg-zinc-900/60 border border-zinc-200 dark:border-white/[0.08] px-3.5 py-1.5 rounded-lg text-xs font-mono shrink-0 select-none shadow-xs">
            <div>
              <span className="text-zinc-500 mr-1.5">Members:</span>
              <span className="text-zinc-900 dark:text-zinc-100 font-bold">{mockUsers.length}</span>
            </div>
            <span className="text-zinc-300 dark:text-zinc-700">•</span>
            <div>
              <span className="text-zinc-500 mr-1.5">Top Rating:</span>
              <span className="text-rose-500 font-bold">2150</span>
            </div>
            <span className="text-zinc-300 dark:text-zinc-700">•</span>
            <div>
              <span className="text-zinc-500 mr-1.5">Affiliation:</span>
              <span className="text-[#005baa] dark:text-amber-400 font-bold">UIT</span>
            </div>
          </div>
        </div>
      </div>

      {/* Search & Tier Filter Bar */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-2.5 p-2.5 rounded-lg border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm shadow-xs">
        <div className="relative flex-1 max-w-md">
          <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-zinc-400" />
          <input
            type="text"
            placeholder="Search member handle, full name, or MSSV..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 pl-9 pr-3 py-1 text-xs text-zinc-900 dark:text-zinc-200 placeholder-zinc-400 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono transition-colors"
          />
        </div>

        <div className="flex items-center gap-2">
          <select
            value={selectedTier}
            onChange={(e) => setSelectedTier(e.target.value)}
            className="h-7 rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-2.5 text-xs text-zinc-700 dark:text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Elo Tiers</option>
            <option value="gm">Grandmaster (&ge; 2100)</option>
            <option value="master">Master (1900 - 2099)</option>
            <option value="cm">Candidate Master (1800 - 1899)</option>
            <option value="expert">Expert (1600 - 1799)</option>
            <option value="specialist">Specialist (1400 - 1599)</option>
            <option value="pupil">Pupil (&lt; 1400)</option>
          </select>
        </div>
      </div>

      {/* Leaderboard Table (VNOI / LQDOJ Format) */}
      <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm overflow-hidden shadow-xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse text-xs font-sans">
            <thead>
              <tr className="h-10 bg-zinc-50 dark:bg-zinc-900/50 border-b border-zinc-200/80 dark:border-white/[0.08] text-zinc-500 uppercase font-mono text-[11px] tracking-wider">
                <th className="px-3 py-2 w-14 text-center">Rank</th>
                <th className="px-3 py-2 min-w-[220px]">Member</th>
                <th className="px-3 py-2 min-w-[180px]">Organization</th>
                <th className="px-3 py-2 w-28 text-center">Rating</th>
                <th className="px-3 py-2 w-36 text-center">Solved Tasks</th>
                <th className="px-3 py-2 w-24 text-center">Submissions</th>
                <th className="px-3 py-2 w-20 text-right pr-4">Profile</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-200/60 dark:divide-white/[0.04]">
              {filteredUsers.map((u, idx) => {
                const rank = idx + 1;
                const colors = getRankColor(u.rating);
                const initials = u.full_name
                  .split(' ')
                  .map((w) => w[0])
                  .join('')
                  .slice(-2);

                return (
                  <tr
                    key={u.id}
                    className="hover:bg-blue-50/40 dark:hover:bg-zinc-800/40 transition-colors h-12"
                  >
                    {/* Rank */}
                    <td className="px-3 py-1 text-center font-bold font-mono">
                      {rank === 1 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-400/20 text-amber-500 font-bold border border-amber-400/30">
                          🥇
                        </span>
                      ) : rank === 2 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-zinc-300/30 text-zinc-400 font-bold border border-zinc-400/30">
                          🥈
                        </span>
                      ) : rank === 3 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-700/20 text-amber-600 font-bold border border-amber-600/30">
                          🥉
                        </span>
                      ) : (
                        <span className="text-zinc-500">{rank}</span>
                      )}
                    </td>

                    {/* Member */}
                    <td className="px-3 py-1">
                      <div className="flex items-center gap-2.5">
                        <div className="h-7 w-7 rounded-full bg-zinc-100 dark:bg-zinc-800 border border-zinc-300 dark:border-zinc-700 text-zinc-700 dark:text-zinc-300 flex items-center justify-center font-bold font-mono text-[10px] shrink-0">
                          {initials}
                        </div>
                        <div className="flex flex-col truncate">
                          <Link
                            href={`/users/${u.username}`}
                            className={`font-mono font-bold text-[13.5px] hover:underline flex items-center gap-1 truncate ${colors.text}`}
                          >
                            <span>{u.username}</span>
                            {rank === 1 && <Flame className="h-3 w-3 fill-amber-500 text-amber-500" />}
                          </Link>
                          <span className="text-[10px] text-zinc-500 truncate">
                            {u.full_name} {u.student_code && `(${u.student_code})`}
                          </span>
                        </div>
                      </div>
                    </td>

                    {/* Affiliation / School */}
                    <td className="px-3 py-1 text-slate-700 dark:text-zinc-300 text-[13.5px] font-medium truncate max-w-[260px]">
                      <span className="inline-flex items-center gap-1">
                        <School className="h-3 w-3 text-zinc-400 shrink-0" />
                        <span className="truncate">{u.organization}</span>
                      </span>
                    </td>

                    {/* Rating & Tier Badge */}
                    <td className="px-3 py-1 text-center font-mono">
                      <div className="flex flex-col items-center">
                        <span className={`font-bold text-xs ${colors.text}`}>
                          {u.rating}
                        </span>
                        <span className="text-[9px] text-zinc-400 uppercase tracking-tighter">
                          {u.rank_title}
                        </span>
                      </div>
                    </td>

                    {/* Solved Tasks */}
                    <td className="px-3 py-1 text-center font-mono text-xs">
                      <div className="flex items-center justify-center gap-2">
                        <span className="font-bold text-zinc-800 dark:text-zinc-200 w-6 text-right">
                          {u.solved_count}
                        </span>
                        <div className="w-16 h-1.5 bg-zinc-200 dark:bg-zinc-800 rounded-full overflow-hidden">
                          <div
                            className="h-full bg-emerald-500 rounded-full"
                            style={{ width: `${Math.min(100, Math.round((u.solved_count / 60) * 100))}%` }}
                          />
                        </div>
                      </div>
                    </td>

                    {/* Submissions */}
                    <td className="px-3 py-1 text-center font-mono text-zinc-500 text-xs tabular-nums">
                      {u.submission_count}
                    </td>

                    {/* Action */}
                    <td className="px-3 py-1 text-right pr-4">
                      <Link href={`/users/${u.username}`}>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-7 text-xs font-mono text-zinc-500 hover:text-[#005baa] dark:hover:text-amber-400 hover:bg-zinc-100 dark:hover:bg-zinc-800"
                        >
                          View →
                        </Button>
                      </Link>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
