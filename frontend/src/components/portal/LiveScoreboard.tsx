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
  Radio,
  Search,
  CheckCircle2,
  XCircle,
  Clock,
  Sparkles,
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
  const [isLiveActive, setIsLiveActive] = React.useState(true);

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

  return (
    <div className="space-y-4">
      {/* Frozen Scoreboard Alert Banner (VNOI / LQDOJ Style) */}
      {isFrozen && (
        <div className="rounded-xl border border-blue-500/30 bg-blue-500/10 p-3.5 flex items-center justify-between text-xs text-blue-300">
          <div className="flex items-center gap-2.5">
            <div className="p-1 rounded bg-blue-500/20 text-blue-400">
              <Snowflake className="h-4 w-4 animate-spin-slow" />
            </div>
            <div>
              <span className="font-bold font-mono">Frozen Scoreboard Active:</span>
              <span className="ml-1.5 text-zinc-300">
                Scoreboard froze 30 minutes before contest end. Submissions during freeze are shown as pending (❄️).
              </span>
            </div>
          </div>
          <Badge variant="outline" className="border-blue-500/40 text-blue-400 text-[10px] font-mono">
            30m Freeze
          </Badge>
        </div>
      )}

      {/* Top Controls: Search, Live Indicator, Summary */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 p-3 rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs">
        <div className="relative flex-1 max-w-sm">
          <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-zinc-400" />
          <input
            type="text"
            placeholder="Search contestant or student ID (MSSV)..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-zinc-200 bg-zinc-50 pl-9 pr-3 py-1.5 text-xs text-zinc-900 placeholder-zinc-500 focus:outline-none dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-100 font-mono"
          />
        </div>

        <div className="flex items-center gap-3">
          {/* Live SSE Stream Pulse */}
          <div className="flex items-center gap-2 px-3 py-1 rounded-md bg-zinc-100 dark:bg-zinc-950 border border-zinc-200 dark:border-zinc-800 text-xs font-mono">
            <span className="relative flex h-2 w-2">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
              <span className="relative inline-flex rounded-full h-2 w-2 bg-emerald-500" />
            </span>
            <span className="text-zinc-600 dark:text-zinc-400 font-semibold">
              Live Stream (SSE)
            </span>
          </div>

          <span className="text-xs font-mono text-zinc-500 hidden md:inline">
            Rule: {contest.rule_type.toUpperCase()} • Penalty: {contest.penalty_minutes}m
          </span>
        </div>
      </div>

      {/* Live Matrix Scoreboard Table (DMOJ / VNOI / LQDOJ Format) */}
      <div className="rounded-xl border border-zinc-200 bg-white overflow-hidden dark:border-zinc-800 dark:bg-zinc-900/40 shadow-xs">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-mono text-xs">
            <thead>
              <tr className="bg-zinc-100/80 border-b border-zinc-200 text-zinc-600 dark:bg-zinc-900/90 dark:border-zinc-800 dark:text-zinc-400 uppercase text-[11px]">
                <th className="p-3 w-12 text-center">#</th>
                <th className="p-3 min-w-[200px]">Contestant</th>
                <th className="p-3 w-20 text-center font-bold">Solved</th>
                <th className="p-3 w-20 text-center text-zinc-500">Penalty</th>
                {contest.problems.map((p) => (
                  <th key={p.problem_id} className="p-3 w-24 text-center">
                    <Link
                      href={`/workspace/${p.slug}`}
                      className="hover:underline font-bold text-zinc-800 dark:text-zinc-200"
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

                return (
                  <tr
                    key={standing.user_id}
                    className="hover:bg-zinc-50 dark:hover:bg-zinc-800/40 transition-colors"
                  >
                    {/* Rank */}
                    <td className="p-3 text-center font-bold text-zinc-700 dark:text-zinc-300">
                      {standing.rank === 1 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-400/20 text-amber-500 font-bold">
                          1
                        </span>
                      ) : standing.rank === 2 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-zinc-300/30 text-zinc-400 font-bold">
                          2
                        </span>
                      ) : standing.rank === 3 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-700/20 text-amber-600 font-bold">
                          3
                        </span>
                      ) : (
                        standing.rank
                      )}
                    </td>

                    {/* Contestant Handle & Name */}
                    <td className="p-3">
                      <div className="flex items-center gap-2.5">
                        <div className="h-7 w-7 rounded-full bg-zinc-200 dark:bg-zinc-800 text-zinc-700 dark:text-zinc-300 flex items-center justify-center font-bold text-[10px] shrink-0 border border-zinc-300 dark:border-zinc-700">
                          {initials}
                        </div>
                        <div className="flex flex-col">
                          <span className="font-bold text-zinc-900 dark:text-zinc-100">
                            {standing.username}
                          </span>
                          <span className="text-[10px] text-zinc-500">
                            {standing.full_name} {standing.student_code && `(${standing.student_code})`}
                          </span>
                        </div>
                      </div>
                    </td>

                    {/* Total Solved */}
                    <td className="p-3 text-center font-bold text-sm text-zinc-900 dark:text-zinc-100">
                      {standing.total_score}
                    </td>

                    {/* Penalty Minutes */}
                    <td className="p-3 text-center text-zinc-500 font-medium">
                      {standing.total_penalty_min}
                    </td>

                    {/* Matrix Cells per Problem */}
                    {contest.problems.map((prob) => {
                      const cell = standing.problem_breakdown[prob.display_label];

                      if (!cell || cell.status === 'unattempted') {
                        return (
                          <td key={prob.problem_id} className="p-2 text-center text-zinc-600">
                            -
                          </td>
                        );
                      }

                      if (cell.status === 'accepted') {
                        const solvedMins = cell.solved_time_sec ? Math.floor(cell.solved_time_sec / 60) : 0;
                        return (
                          <td key={prob.problem_id} className="p-2 text-center">
                            <div
                              className={`p-1 rounded flex flex-col items-center justify-center ${
                                cell.is_first_to_solve
                                  ? 'bg-emerald-600 text-white font-bold shadow-xs'
                                  : 'bg-emerald-500/15 border border-emerald-500/30 text-emerald-600 dark:text-emerald-400 font-semibold'
                              }`}
                              title={`Solved at minute ${solvedMins}${cell.attempts > 1 ? `, after ${cell.attempts - 1} wrong tries` : ''}${cell.is_first_to_solve ? ' (First to Solve)' : ''}`}
                            >
                              <span className="flex items-center gap-0.5 text-xs">
                                {cell.is_first_to_solve && <Sparkles className="h-2.5 w-2.5" />}
                                +{cell.attempts > 1 ? cell.attempts - 1 : ''}
                              </span>
                              <span className="text-[10px] opacity-80">{solvedMins}</span>
                            </div>
                          </td>
                        );
                      }

                      if (cell.status === 'frozen') {
                        return (
                          <td key={prob.problem_id} className="p-2 text-center">
                            <div
                              className="p-1 rounded bg-blue-500/15 border border-blue-500/30 text-blue-500 dark:text-blue-400 flex flex-col items-center justify-center font-bold"
                              title={`${cell.attempts} attempts pending review under freeze`}
                            >
                              <span className="flex items-center gap-0.5 text-xs">
                                <Snowflake className="h-3 w-3" />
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
                            className="p-1 rounded bg-rose-500/10 border border-rose-500/20 text-rose-500 dark:text-rose-400 flex flex-col items-center justify-center font-semibold"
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
          </table>
        </div>
      </div>
    </div>
  );
}
