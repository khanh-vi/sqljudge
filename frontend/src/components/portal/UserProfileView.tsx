'use client';

import * as React from 'react';
import Link from 'next/link';
import { UserProfile, Submission } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Trophy,
  Flame,
  Award,
  CheckCircle2,
  Calendar,
  School,
  Code2,
  Activity,
  Layers,
  ArrowRight,
  User,
  Zap,
} from 'lucide-react';

interface UserProfileViewProps {
  user: UserProfile;
  recentSubmissions: Submission[];
}

function getRankBadge(rating: number, rankTitle: string) {
  if (rating >= 2100) {
    return (
      <span className="font-mono text-xs font-bold px-2.5 py-0.5 rounded-full text-rose-500 bg-rose-500/10 border border-rose-500/30 flex items-center gap-1">
        <Flame className="h-3.5 w-3.5 fill-rose-500" />
        {rankTitle}
      </span>
    );
  }
  if (rating >= 1900) {
    return (
      <span className="font-mono text-xs font-bold px-2.5 py-0.5 rounded-full text-amber-500 bg-amber-500/10 border border-amber-500/30 flex items-center gap-1">
        <Trophy className="h-3.5 w-3.5 text-amber-500" />
        {rankTitle}
      </span>
    );
  }
  if (rating >= 1800) {
    return (
      <span className="font-mono text-xs font-bold px-2.5 py-0.5 rounded-full text-purple-500 bg-purple-500/10 border border-purple-500/30">
        {rankTitle}
      </span>
    );
  }
  return (
    <span className="font-mono text-xs font-bold px-2.5 py-0.5 rounded-full text-emerald-500 bg-emerald-500/10 border border-emerald-500/30">
      {rankTitle}
    </span>
  );
}

export function UserProfileView({ user, recentSubmissions }: UserProfileViewProps) {
  const initials = user.full_name
    .split(' ')
    .map((w) => w[0])
    .join('')
    .slice(-2);

  return (
    <div className="space-y-6 font-sans">
      {/* 1. Profile Header Card */}
      <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-6 shadow-xl space-y-4">
        <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-5">
          <div className="flex items-center gap-4">
            {/* Big Avatar */}
            <div className="h-16 w-16 rounded-xl bg-gradient-to-br from-blue-500 to-indigo-600 dark:from-zinc-800 dark:to-zinc-900 text-white flex items-center justify-center font-mono font-bold text-xl shadow-md border-2 border-white dark:border-zinc-700">
              {initials}
            </div>

            <div className="space-y-1">
              <div className="flex items-center gap-2 flex-wrap">
                <h1 className="text-xl font-bold font-mono tracking-tight text-zinc-900 dark:text-zinc-100">
                  {user.username}
                </h1>
                {getRankBadge(user.rating, user.rank_title)}
                <span className="text-xs font-mono px-2 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-600 dark:text-zinc-400 border border-zinc-200 dark:border-white/5 uppercase">
                  {user.role}
                </span>
              </div>

              <div className="text-sm font-semibold text-zinc-700 dark:text-zinc-300">
                {user.full_name} {user.student_code && <span className="font-mono text-zinc-500">({user.student_code})</span>}
              </div>

              <div className="flex flex-wrap items-center gap-3 text-xs text-zinc-500 font-mono">
                <span className="flex items-center gap-1 text-[#005baa] dark:text-blue-400 font-medium">
                  <School className="h-3.5 w-3.5" />
                  {user.organization}
                </span>
                <span>•</span>
                <span className="flex items-center gap-1">
                  <Calendar className="h-3.5 w-3.5" />
                  Joined {new Date(user.join_date).toLocaleDateString([], { month: 'short', year: 'numeric' })}
                </span>
              </div>
            </div>
          </div>

          {/* Rating Tile */}
          <div className="flex items-center gap-4 bg-zinc-50 dark:bg-zinc-950/80 border border-zinc-200 dark:border-white/[0.08] px-5 py-3 rounded-xl font-mono text-center shrink-0">
            <div>
              <span className="text-[10px] text-zinc-500 uppercase block">Current Rating</span>
              <span className="text-2xl font-bold text-rose-500 dark:text-rose-400 tabular-nums">
                {user.rating}
              </span>
            </div>
            <div className="border-l border-zinc-200 dark:border-white/[0.08] pl-4">
              <span className="text-[10px] text-zinc-500 uppercase block">Max Rating</span>
              <span className="text-lg font-bold text-zinc-700 dark:text-zinc-300 tabular-nums">
                {user.max_rating}
              </span>
            </div>
          </div>
        </div>
      </div>

      {/* 2. Grid: Problem Solved Breakdown & Skill Competency Matrix */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        {/* Left Column: Solved Difficulty Breakdown */}
        <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-xl space-y-4">
          <div className="flex items-center justify-between pb-2 border-b border-zinc-100 dark:border-white/[0.06]">
            <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-1.5">
              <CheckCircle2 className="h-4 w-4 text-emerald-500" />
              Problems Solved
            </h2>
            <span className="text-base font-bold font-mono text-zinc-900 dark:text-zinc-100">
              {user.solved_count}
            </span>
          </div>

          <div className="space-y-3 font-mono text-xs">
            {/* Easy */}
            <div className="space-y-1">
              <div className="flex justify-between">
                <span className="text-emerald-600 dark:text-emerald-400 font-semibold">Easy</span>
                <span className="text-zinc-700 dark:text-zinc-300 font-bold">{user.solved_breakdown.easy} / 25</span>
              </div>
              <div className="w-full h-2 bg-zinc-100 dark:bg-zinc-800 rounded-full overflow-hidden">
                <div
                  className="h-full bg-emerald-500 rounded-full"
                  style={{ width: `${(user.solved_breakdown.easy / 25) * 100}%` }}
                />
              </div>
            </div>

            {/* Medium */}
            <div className="space-y-1">
              <div className="flex justify-between">
                <span className="text-amber-600 dark:text-amber-400 font-semibold">Medium</span>
                <span className="text-zinc-700 dark:text-zinc-300 font-bold">{user.solved_breakdown.medium} / 25</span>
              </div>
              <div className="w-full h-2 bg-zinc-100 dark:bg-zinc-800 rounded-full overflow-hidden">
                <div
                  className="h-full bg-amber-500 rounded-full"
                  style={{ width: `${(user.solved_breakdown.medium / 25) * 100}%` }}
                />
              </div>
            </div>

            {/* Hard */}
            <div className="space-y-1">
              <div className="flex justify-between">
                <span className="text-rose-600 dark:text-rose-400 font-semibold">Hard</span>
                <span className="text-zinc-700 dark:text-zinc-300 font-bold">{user.solved_breakdown.hard} / 10</span>
              </div>
              <div className="w-full h-2 bg-zinc-100 dark:bg-zinc-800 rounded-full overflow-hidden">
                <div
                  className="h-full bg-rose-500 rounded-full"
                  style={{ width: `${(user.solved_breakdown.hard / 10) * 100}%` }}
                />
              </div>
            </div>
          </div>

          {/* Submissions Count Tile */}
          <div className="pt-3 border-t border-zinc-100 dark:border-white/[0.06] flex items-center justify-between text-xs font-mono text-zinc-500">
            <span>Total Submissions:</span>
            <span className="text-zinc-900 dark:text-zinc-200 font-bold">{user.submission_count}</span>
          </div>
        </div>

        {/* Right 2 Columns: SQL Skill Competency Matrix */}
        <div className="lg:col-span-2 rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-xl space-y-4">
          <div className="flex items-center justify-between pb-2 border-b border-zinc-100 dark:border-white/[0.06]">
            <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-1.5">
              <Layers className="h-4 w-4 text-amber-500" />
              SQL Competency Matrix
            </h2>
            <span className="text-xs font-mono text-zinc-400">Mastery Level</span>
          </div>

          <div className="space-y-3 font-mono text-xs">
            {user.skill_competencies.map((skill) => (
              <div key={skill.skill} className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="text-zinc-700 dark:text-zinc-300 font-medium">{skill.skill}</span>
                  <div className="flex items-center gap-2">
                    <span className="text-zinc-500 text-[11px]">{skill.solved}/{skill.total}</span>
                    <span className="text-amber-500 font-bold w-9 text-right">{skill.percentage}%</span>
                  </div>
                </div>
                <div className="w-full h-1.5 bg-zinc-100 dark:bg-zinc-800 rounded-full overflow-hidden">
                  <div
                    className="h-full bg-amber-500 rounded-full transition-all"
                    style={{ width: `${skill.percentage}%` }}
                  />
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* 3. Recent Submissions Feed */}
      <div className="space-y-3">
        <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-1.5">
          <Code2 className="h-4 w-4 text-emerald-500" />
          Recent Activity & Submissions
        </h2>

        <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm overflow-hidden shadow-xl">
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse font-mono text-xs">
              <thead>
                <tr className="h-10 bg-zinc-50 dark:bg-zinc-900/50 border-b border-zinc-200/80 dark:border-white/[0.08] text-zinc-500 uppercase text-[11px] tracking-wider">
                  <th className="px-3 py-2 w-20 text-center">ID</th>
                  <th className="px-3 py-2">Problem</th>
                  <th className="px-3 py-2 w-24 text-center">Dialect</th>
                  <th className="px-3 py-2 w-32 text-center">Verdict</th>
                  <th className="px-3 py-2 w-20 text-center">Tests</th>
                  <th className="px-3 py-2 w-24 text-center">Runtime</th>
                  <th className="px-3 py-2 w-28 text-right pr-4">Timestamp</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-200/60 dark:divide-white/[0.04]">
                {recentSubmissions.slice(0, 6).map((s) => (
                  <tr key={s.id} className="hover:bg-zinc-50 dark:hover:bg-zinc-800/30 transition-colors h-10">
                    <td className="px-3 py-1 text-center text-zinc-500 font-bold">#{s.id}</td>
                    <td className="px-3 py-1">
                      <Link
                        href={`/workspace/${s.problem_code.toLowerCase()}`}
                        className="hover:underline flex items-center gap-1.5 truncate max-w-md group"
                      >
                        <span className="font-bold text-amber-500 group-hover:text-amber-400">
                          {s.problem_code}
                        </span>
                        <span className="text-zinc-800 dark:text-zinc-300 group-hover:text-white truncate">
                          {s.problem_title}
                        </span>
                      </Link>
                    </td>
                    <td className="px-3 py-1 text-center uppercase font-bold text-zinc-500">
                      <span className="px-1.5 py-0.5 rounded bg-zinc-100 dark:bg-zinc-950 border border-zinc-200 dark:border-white/5 text-[10px]">
                        {s.dialect === 'mssql' ? 'T-SQL' : s.dialect}
                      </span>
                    </td>
                    <td className="px-3 py-1 text-center">
                      <span
                        className={`font-mono text-[10px] font-bold px-2 py-0.5 rounded uppercase ${
                          s.verdict === 'Accepted'
                            ? 'text-emerald-500 bg-emerald-500/10 border border-emerald-500/20'
                            : 'text-rose-500 bg-rose-500/10 border border-rose-500/20'
                        }`}
                      >
                        {s.verdict === 'Accepted' ? 'Accepted' : 'Wrong Answer'}
                      </span>
                    </td>
                    <td className="px-3 py-1 text-center text-zinc-500 tabular-nums">
                      {s.passed_test_count}/{s.total_test_count}
                    </td>
                    <td className="px-3 py-1 text-center text-zinc-500 tabular-nums">
                      {s.execution_time_ms ? `${s.execution_time_ms}ms` : '0ms'}
                    </td>
                    <td className="px-3 py-1 text-right pr-4 text-zinc-400 text-[11px] tabular-nums">
                      {new Date(s.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  );
}
