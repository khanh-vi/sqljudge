'use client';

import * as React from 'react';
import Link from 'next/link';
import { Contest, ContestStanding, ProblemStanding } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Trophy,
  Snowflake,
  Activity,
  Search,
  Clock,
  Sparkles,
  Flame,
  Radio,
} from 'lucide-react';

interface LiveScoreboardProps {
  contest: Contest;
  initialStandings: ContestStanding[];
  isFrozen?: boolean;
}

export function LiveScoreboard({
  contest,
  initialStandings,
  isFrozen = true,
}: LiveScoreboardProps) {
  const [standings, setStandings] = React.useState<ContestStanding[]>(initialStandings);
  const [search, setSearch] = React.useState('');
  const [timeRemaining, setTimeRemaining] = React.useState('01:28:44');

  // Simulated live countdown
  React.useEffect(() => {
    let secondsLeft = 5324;
    const timer = setInterval(() => {
      secondsLeft = Math.max(0, secondsLeft - 1);
      const h = String(Math.floor(secondsLeft / 3600)).padStart(2, '0');
      const m = String(Math.floor((secondsLeft % 3600) / 60)).padStart(2, '0');
      const s = String(secondsLeft % 60).padStart(2, '0');
      setTimeRemaining(`${h}:${m}:${s}`);
    }, 1000);
    return () => clearInterval(timer);
  }, []);

  // Filter standings by handle, name, or student code
  const filteredStandings = React.useMemo(() => {
    if (!search.trim()) return standings;
    const q = search.toLowerCase();
    return standings.filter(
      (s) =>
        s.username.toLowerCase().includes(q) ||
        s.full_name.toLowerCase().includes(q) ||
        s.student_code?.toLowerCase().includes(q)
    );
  }, [standings, search]);

  // Compute problem acceptance stats for footer summary
  const problemStats = React.useMemo(() => {
    const stats: Record<string, { ac: number; total: number }> = {};
    contest.problems.forEach((p) => {
      stats[p.display_label] = { ac: 0, total: 0 };
    });

    standings.forEach((s) => {
      contest.problems.forEach((p) => {
        const cell = s.problem_breakdown[p.display_label];
        if (cell && cell.status !== 'unattempted') {
          stats[p.display_label].total += cell.attempts;
          if (cell.status === 'accepted') {
            stats[p.display_label].ac += 1;
          }
        }
      });
    });

    return stats;
  }, [contest.problems, standings]);

  return (
    <div className="space-y-4">
      {/* Contest Ticker & Timer Header */}
      <div className="rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <span className="relative flex h-2.5 w-2.5">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
              <span className="relative inline-flex rounded-full h-2.5 w-2.5 bg-emerald-500" />
            </span>
            <span className="text-xs font-mono font-bold text-emerald-600 dark:text-emerald-400 uppercase tracking-wider">
              Contest In Progress
            </span>
            <span className="text-zinc-400 font-mono text-xs">•</span>
            <span className="text-xs font-mono text-zinc-500">
              {contest.rule_type.toUpperCase()} Scoring
            </span>
          </div>
          <h2 className="text-lg font-bold text-zinc-900 dark:text-zinc-100 font-mono">
            {contest.title}
          </h2>
        </div>

        {/* Live Countdown Clock */}
        <div className="flex items-center gap-4 bg-zinc-100 dark:bg-zinc-950 px-4 py-2 rounded-xl border border-zinc-200 dark:border-zinc-800">
          <Clock className="h-5 w-5 text-amber-500 animate-pulse" />
          <div className="flex flex-col">
            <span className="text-[10px] font-mono text-zinc-400 uppercase">Remaining Time</span>
            <span className="text-lg font-mono font-bold text-zinc-900 dark:text-zinc-100 tabular-nums">
              {timeRemaining}
            </span>
          </div>
        </div>
      </div>

      {/* Frozen Scoreboard Alert Banner (VNOI / LQDOJ Style) */}
      {isFrozen && (
        <div className="rounded-xl border border-blue-500/30 bg-blue-500/10 p-3.5 flex items-center justify-between text-xs text-blue-300">
          <div className="flex items-center gap-2.5">
            <div className="p-1 rounded bg-blue-500/20 text-blue-400">
              <Snowflake className="h-4 w-4 animate-spin-slow" />
            </div>
            <div>
              <span className="font-bold font-mono">Scoreboard Freeze Active:</span>
              <span className="ml-1.5 text-zinc-300">
                Scoreboard is frozen during the last 30 minutes. Submissions submitted under freeze appear as pending (❄️).
              </span>
            </div>
          </div>
          <Badge variant="outline" className="border-blue-500/40 text-blue-400 text-[10px] font-mono shrink-0">
            30m Freeze
          </Badge>
        </div>
      )}

      {/* Search & Filter Bar */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 p-3 rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs">
        <div className="relative flex-1 max-w-sm">
          <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-zinc-400" />
          <input
            type="text"
            placeholder="Search contestant handle, name, or MSSV..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-lg border border-zinc-200 bg-zinc-50 pl-9 pr-3 py-1.5 text-xs text-zinc-900 placeholder-zinc-500 focus:outline-none dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-100 font-mono"
          />
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-zinc-100 dark:bg-zinc-950 border border-zinc-200 dark:border-zinc-800 text-xs font-mono">
            <Radio className="h-3 w-3 text-emerald-500 animate-pulse" />
            <span className="text-zinc-600 dark:text-zinc-400 font-bold">
              Live SSE Feed
            </span>
          </div>

          <span className="text-xs font-mono text-zinc-500 hidden md:inline">
            Penalty: {contest.penalty_minutes}m/WA
          </span>
        </div>
      </div>

      {/* Live Matrix Scoreboard Table (Codeforces / VNOI / LQDOJ Format) */}
      <div className="rounded-xl border border-zinc-200 bg-white overflow-hidden dark:border-zinc-800 dark:bg-zinc-900/40 shadow-xs">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-mono text-xs">
            <thead>
              <tr className="bg-zinc-100/90 border-b border-zinc-200 text-zinc-600 dark:bg-zinc-900/90 dark:border-zinc-800 dark:text-zinc-400 uppercase text-[11px]">
                <th className="p-3 w-14 text-center">Rank</th>
                <th className="p-3 min-w-[220px]">Contestant</th>
                <th className="p-3 w-20 text-center font-bold">Solved</th>
                <th className="p-3 w-24 text-center text-zinc-500">Penalty</th>
                {contest.problems.map((p) => (
                  <th key={p.problem_id} className="p-3 w-24 text-center">
                    <Link
                      href={`/workspace/${p.slug}`}
                      className="hover:underline font-bold text-zinc-800 dark:text-zinc-200 block"
                      title={p.title}
                    >
                      {p.display_label}
                    </Link>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800">
              {filteredStandings.map((standing) => {
                const initials = standing.full_name
                  .split(' ')
                  .map((w) => w[0])
                  .join('')
                  .slice(-2);

                const isRank1 = standing.rank === 1;
                const isRank2 = standing.rank === 2;
                const isRank3 = standing.rank === 3;

                return (
                  <tr
                    key={standing.user_id}
                    className="hover:bg-zinc-50 dark:hover:bg-zinc-800/40 transition-colors"
                  >
                    {/* Rank with Medals */}
                    <td className="p-3 text-center font-bold text-zinc-700 dark:text-zinc-300">
                      {isRank1 ? (
                        <span className="inline-flex items-center justify-center h-7 w-7 rounded-full bg-amber-400/20 text-amber-500 font-bold border border-amber-400/30 shadow-xs" title="Rank 1 Gold">
                          🥇
                        </span>
                      ) : isRank2 ? (
                        <span className="inline-flex items-center justify-center h-7 w-7 rounded-full bg-zinc-300/30 text-zinc-400 font-bold border border-zinc-400/30" title="Rank 2 Silver">
                          🥈
                        </span>
                      ) : isRank3 ? (
                        <span className="inline-flex items-center justify-center h-7 w-7 rounded-full bg-amber-700/20 text-amber-600 font-bold border border-amber-600/30" title="Rank 3 Bronze">
                          🥉
                        </span>
                      ) : (
                        <span className="font-mono text-zinc-500 font-semibold">{standing.rank}</span>
                      )}
                    </td>

                    {/* Contestant Handle & Student ID */}
                    <td className="p-3">
                      <div className="flex items-center gap-2.5">
                        <div className="h-8 w-8 rounded-full bg-zinc-200 dark:bg-zinc-800 text-zinc-700 dark:text-zinc-300 flex items-center justify-center font-bold text-xs shrink-0 border border-zinc-300 dark:border-zinc-700">
                          {initials}
                        </div>
                        <div className="flex flex-col">
                          <span className="font-bold text-zinc-900 dark:text-zinc-100 flex items-center gap-1">
                            {standing.username}
                            {isRank1 && <Flame className="h-3 w-3 text-amber-500 fill-amber-500" />}
                          </span>
                          <span className="text-[10px] text-zinc-500">
                            {standing.full_name} {standing.student_code && `(${standing.student_code})`}
                          </span>
                        </div>
                      </div>
                    </td>

                    {/* Total Solved */}
                    <td className="p-3 text-center font-bold text-base text-zinc-900 dark:text-zinc-100 tabular-nums">
                      {standing.total_score}
                    </td>

                    {/* Total Penalty in minutes */}
                    <td className="p-3 text-center text-zinc-500 font-medium tabular-nums">
                      {standing.total_penalty_min}
                    </td>

                    {/* Matrix Cells per Problem */}
                    {contest.problems.map((prob) => {
                      const cell = standing.problem_breakdown[prob.display_label];

                      if (!cell || cell.status === 'unattempted') {
                        return (
                          <td key={prob.problem_id} className="p-2 text-center text-zinc-400 dark:text-zinc-600">
                            -
                          </td>
                        );
                      }

                      if (cell.status === 'accepted') {
                        const solvedMins = cell.solved_time_sec ? Math.floor(cell.solved_time_sec / 60) : 0;
                        return (
                          <td key={prob.problem_id} className="p-2 text-center">
                            <div
                              className={`p-1.5 rounded-lg flex flex-col items-center justify-center transition-all ${
                                cell.is_first_to_solve
                                  ? 'bg-emerald-600 text-white font-bold shadow-xs'
                                  : 'bg-emerald-500/15 border border-emerald-500/30 text-emerald-600 dark:text-emerald-400 font-semibold'
                              }`}
                              title={`Solved at minute ${solvedMins}${cell.attempts > 1 ? `, after ${cell.attempts - 1} wrong tries` : ''}${cell.is_first_to_solve ? ' (First to Solve)' : ''}`}
                            >
                              <span className="flex items-center gap-0.5 text-xs">
                                {cell.is_first_to_solve && <Sparkles className="h-3 w-3 text-amber-300 fill-amber-300" />}
                                +{cell.attempts > 1 ? cell.attempts - 1 : ''}
                              </span>
                              <span className="text-[10px] opacity-80">{solvedMins}m</span>
                            </div>
                          </td>
                        );
                      }

                      if (cell.status === 'frozen') {
                        return (
                          <td key={prob.problem_id} className="p-2 text-center">
                            <div
                              className="p-1.5 rounded-lg bg-blue-500/15 border border-blue-500/30 text-blue-500 dark:text-blue-400 flex flex-col items-center justify-center font-bold"
                              title={`${cell.attempts} attempts pending review under freeze`}
                            >
                              <span className="flex items-center gap-1 text-xs">
                                <Snowflake className="h-3 w-3 animate-spin-slow" />
                                ?{cell.attempts}
                              </span>
                            </div>
                          </td>
                        );
                      }

                      // Rejected / Wrong Answer
                      return (
                        <td key={prob.problem_id} className="p-2 text-center">
                          <div
                            className="p-1.5 rounded-lg bg-rose-500/10 border border-rose-500/20 text-rose-500 dark:text-rose-400 flex flex-col items-center justify-center font-semibold"
                            title={`${cell.attempts} rejected attempts`}
                          >
                            <span className="text-xs">−{cell.attempts}</span>
                          </div>
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>

            {/* Problem Acceptance Footer (VNOI / Codeforces Summary Row) */}
            <tfoot>
              <tr className="bg-zinc-100/90 dark:bg-zinc-900 border-t-2 border-zinc-300 dark:border-zinc-700 text-zinc-600 dark:text-zinc-300 font-bold text-[11px]">
                <td colSpan={2} className="p-3 text-right uppercase tracking-wider">
                  Total Solved / Tries:
                </td>
                <td className="p-3 text-center">
                  {standings.reduce((sum, s) => sum + s.total_score, 0)}
                </td>
                <td className="p-3 text-center">-</td>
                {contest.problems.map((p) => {
                  const stat = problemStats[p.display_label];
                  return (
                    <td key={p.problem_id} className="p-2 text-center">
                      <span className="text-emerald-500">{stat?.ac || 0}</span>
                      <span className="text-zinc-400 text-[10px]"> / {stat?.total || 0}</span>
                    </td>
                  );
                })}
              </tr>
            </tfoot>
          </table>
        </div>
      </div>
    </div>
  );
}
