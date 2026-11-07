'use client';

import * as React from 'react';
import Link from 'next/link';
import { Contest, ContestStanding } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import {
  Trophy,
  Snowflake,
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
      <div className="rounded-lg border border-white/[0.07] bg-[#121215] p-3.5 shadow-xl flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <span className="relative flex h-2 w-2">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
              <span className="relative inline-flex rounded-full h-2 w-2 bg-emerald-500" />
            </span>
            <span className="text-[11px] font-mono font-bold text-emerald-400 uppercase tracking-wider">
              Live Contest Scoreboard
            </span>
            <span className="text-zinc-600 font-mono text-xs">•</span>
            <span className="text-xs font-mono text-zinc-400">
              {contest.rule_type.toUpperCase()} Scoring
            </span>
          </div>
          <h2 className="text-base font-bold text-zinc-100 font-mono tracking-tight">
            {contest.title}
          </h2>
        </div>

        {/* Live Countdown Clock */}
        <div className="flex items-center gap-3 bg-[#16161a] px-3 py-1.5 rounded-md border border-white/[0.08]">
          <Clock className="h-4 w-4 text-amber-500 animate-pulse" />
          <div className="flex flex-col text-right">
            <span className="text-[9px] font-mono text-zinc-400 uppercase">Remaining</span>
            <span className="text-sm font-mono font-bold text-zinc-100 tabular-nums">
              {timeRemaining}
            </span>
          </div>
        </div>
      </div>

      {/* Frozen Scoreboard Alert Banner (Frosted glass backdrop-blur overlay) */}
      {isFrozen && (
        <div className="rounded-lg border border-blue-500/25 bg-blue-500/10 backdrop-blur-md p-3 flex items-center justify-between text-xs text-blue-300">
          <div className="flex items-center gap-2.5">
            <div className="p-1 rounded bg-blue-500/20 text-blue-400">
              <Snowflake className="h-4 w-4" />
            </div>
            <div>
              <span className="font-bold font-mono">Scoreboard Frozen:</span>
              <span className="ml-1.5 text-zinc-300 text-[11px]">
                Submissions made during the final 30 minutes are masked with a frost indicator (❄️).
              </span>
            </div>
          </div>
          <Badge variant="outline" className="border-blue-500/40 text-blue-400 text-[10px] font-mono shrink-0">
            Frozen Mode
          </Badge>
        </div>
      )}

      {/* Search & Stream Controls */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 p-2.5 rounded-lg border border-white/[0.07] bg-[#121215] shadow-xs">
        <div className="relative flex-1 max-w-sm">
          <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-zinc-500" />
          <input
            type="text"
            placeholder="Search contestant handle, name, or MSSV..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-white/[0.08] bg-[#16161a] pl-9 pr-3 py-1 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-amber-500/50 font-mono transition-colors"
          />
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-[#16161a] border border-white/[0.08] text-xs font-mono">
            <Radio className="h-3 w-3 text-emerald-400 animate-pulse" />
            <span className="text-zinc-300 font-bold text-[11px]">
              Live Stream (SSE)
            </span>
          </div>

          <span className="text-xs font-mono text-zinc-500 hidden md:inline">
            Penalty: {contest.penalty_minutes}m/WA
          </span>
        </div>
      </div>

      {/* Live Matrix Scoreboard Table (Sticky Rank & User Columns + Compact Square Cells w-16 h-12) */}
      <div className="rounded-lg border border-white/[0.07] bg-[#121215] overflow-hidden shadow-2xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-mono text-xs">
            <thead>
              <tr className="bg-[#16161a] border-b border-white/[0.08] text-zinc-400 uppercase text-[11px]">
                {/* Sticky Rank Column */}
                <th className="sticky left-0 z-20 bg-[#16161a] p-2.5 w-12 text-center border-r border-white/[0.06]">
                  #
                </th>
                {/* Sticky Contestant Column */}
                <th className="sticky left-12 z-20 bg-[#16161a] p-2.5 min-w-[200px] border-r border-white/[0.08]">
                  Contestant
                </th>
                <th className="p-2.5 w-16 text-center font-bold text-zinc-200">
                  Solved
                </th>
                <th className="p-2.5 w-20 text-center text-zinc-400 border-r border-white/[0.08]">
                  Penalty
                </th>
                {contest.problems.map((p) => (
                  <th key={p.problem_id} className="p-2 text-center w-16 border-r border-white/[0.05] last:border-0">
                    <Link
                      href={`/workspace/${p.slug}`}
                      className="hover:underline font-bold text-zinc-200 block"
                      title={p.title}
                    >
                      {p.display_label}
                    </Link>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.04]">
              {filteredStandings.map((standing) => {
                const isRank1 = standing.rank === 1;
                const isRank2 = standing.rank === 2;
                const isRank3 = standing.rank === 3;

                return (
                  <tr
                    key={standing.user_id}
                    className="hover:bg-zinc-800/30 transition-colors"
                  >
                    {/* Sticky Rank Column */}
                    <td className="sticky left-0 z-10 bg-[#121215] p-2.5 text-center font-bold text-zinc-300 border-r border-white/[0.06]">
                      {isRank1 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-400/20 text-amber-400 font-bold border border-amber-400/30">
                          1
                        </span>
                      ) : isRank2 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-zinc-300/20 text-zinc-300 font-bold border border-zinc-400/30">
                          2
                        </span>
                      ) : isRank3 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-700/20 text-amber-500 font-bold border border-amber-600/30">
                          3
                        </span>
                      ) : (
                        <span className="text-zinc-500">{standing.rank}</span>
                      )}
                    </td>

                    {/* Sticky Contestant Column */}
                    <td className="sticky left-12 z-10 bg-[#121215] p-2.5 border-r border-white/[0.08]">
                      <div className="flex items-center gap-2">
                        <div className="h-6 w-6 rounded bg-[#16161a] border border-white/10 text-zinc-300 flex items-center justify-center font-bold text-[10px] shrink-0">
                          {standing.username.slice(0, 2).toUpperCase()}
                        </div>
                        <div className="flex flex-col truncate">
                          <span className="font-bold text-zinc-100 flex items-center gap-1 truncate">
                            {standing.username}
                            {isRank1 && <Flame className="h-3 w-3 text-amber-500 fill-amber-500" />}
                          </span>
                          <span className="text-[10px] text-zinc-500 truncate">
                            {standing.full_name} {standing.student_code && `(${standing.student_code})`}
                          </span>
                        </div>
                      </div>
                    </td>

                    {/* Total Solved */}
                    <td className="p-2.5 text-center font-bold text-sm text-zinc-100 tabular-nums">
                      {standing.total_score}
                    </td>

                    {/* Total Penalty */}
                    <td className="p-2.5 text-center text-zinc-400 font-medium tabular-nums border-r border-white/[0.08]">
                      {standing.total_penalty_min}
                    </td>

                    {/* Matrix Cells per Problem (Compact Square Cells w-16 h-12) */}
                    {contest.problems.map((prob) => {
                      const cell = standing.problem_breakdown[prob.display_label];

                      if (!cell || cell.status === 'unattempted') {
                        return (
                          <td key={prob.problem_id} className="p-1 text-center w-16 h-12 border-r border-white/[0.04] last:border-0">
                            <span className="text-zinc-700">-</span>
                          </td>
                        );
                      }

                      if (cell.status === 'accepted') {
                        const solvedMins = cell.solved_time_sec ? Math.floor(cell.solved_time_sec / 60) : 0;
                        return (
                          <td key={prob.problem_id} className="p-1 text-center w-16 h-12 border-r border-white/[0.04] last:border-0">
                            <div
                              className={`w-full h-full rounded flex flex-col items-center justify-center transition-all ${
                                cell.is_first_to_solve
                                  ? 'bg-emerald-500/30 text-emerald-300 ring-1 ring-emerald-400 font-bold'
                                  : 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 font-semibold'
                              }`}
                              title={`Solved at minute ${solvedMins}${cell.attempts > 1 ? `, after ${cell.attempts - 1} wrong tries` : ''}${cell.is_first_to_solve ? ' (First to Solve)' : ''}`}
                            >
                              <span className="flex items-center gap-0.5 text-xs">
                                {cell.is_first_to_solve && <Sparkles className="h-2.5 w-2.5 text-amber-400 fill-amber-400" />}
                                +{cell.attempts > 1 ? cell.attempts - 1 : ''}
                              </span>
                              <span className="text-[9px] opacity-80">{solvedMins}m</span>
                            </div>
                          </td>
                        );
                      }

                      if (cell.status === 'frozen') {
                        return (
                          <td key={prob.problem_id} className="p-1 text-center w-16 h-12 border-r border-white/[0.04] last:border-0">
                            <div
                              className="w-full h-full rounded bg-blue-500/15 border border-blue-500/30 text-blue-400 flex flex-col items-center justify-center font-bold"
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

                      // Rejected
                      return (
                        <td key={prob.problem_id} className="p-1 text-center w-16 h-12 border-r border-white/[0.04] last:border-0">
                          <div
                            className="w-full h-full rounded bg-rose-500/15 text-rose-400 border border-rose-500/20 flex flex-col items-center justify-center font-semibold"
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

            {/* Problem Acceptance Footer */}
            <tfoot>
              <tr className="bg-[#16161a] border-t border-white/10 text-zinc-400 font-bold text-[11px]">
                <td colSpan={2} className="sticky left-0 bg-[#16161a] p-2 text-right uppercase tracking-wider border-r border-white/[0.08]">
                  Total Solved:
                </td>
                <td className="p-2 text-center text-zinc-100">
                  {standings.reduce((sum, s) => sum + s.total_score, 0)}
                </td>
                <td className="p-2 text-center border-r border-white/[0.08]">-</td>
                {contest.problems.map((p) => {
                  const stat = problemStats[p.display_label];
                  return (
                    <td key={p.problem_id} className="p-2 text-center w-16 border-r border-white/[0.04] last:border-0">
                      <span className="text-emerald-400">{stat?.ac || 0}</span>
                      <span className="text-zinc-600 text-[10px]">/{stat?.total || 0}</span>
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
