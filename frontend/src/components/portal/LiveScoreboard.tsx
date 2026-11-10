'use client';

import * as React from 'react';
import Link from 'next/link';
import { Contest, ContestStanding, UserRole } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { ContestGateBanner } from '@/components/portal/ContestGateBanner';
import {
  getStoredUserRole,
  isContestJoinedLocally,
  markContestJoinedLocally,
} from '@/services/auth-role';
import {
  Trophy,
  Snowflake,
  Search,
  Clock,
  Sparkles,
  Flame,
  Radio,
  Lock,
  Unlock,
  ShieldCheck,
  Eye,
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
  const [role, setRole] = React.useState<UserRole>('admin');
  const [isJoined, setIsJoined] = React.useState(false);
  const [showUnmaskedView, setShowUnmaskedView] = React.useState(false);

  const hasFreezeConfigured = Boolean(contest.freeze_time) && contest.is_freeze_enabled !== false;
  React.useEffect(() => {
    setRole(getStoredUserRole());
    setIsJoined(isContestJoinedLocally(contest.slug));

    const handleRole = (e: Event) => {
      const customEvent = e as CustomEvent<UserRole>;
      if (customEvent.detail) setRole(customEvent.detail);
    };

    const handleJoined = (e: Event) => {
      const customEvent = e as CustomEvent<string>;
      if (customEvent.detail === contest.slug) setIsJoined(true);
    };

    window.addEventListener('auth-role-changed', handleRole);
    window.addEventListener('contest-joined', handleJoined);
    return () => {
      window.removeEventListener('auth-role-changed', handleRole);
      window.removeEventListener('contest-joined', handleJoined);
    };
  }, [contest.slug]);

  const isPrivileged = role === 'subadmin' || role === 'admin';
  const canView = isPrivileged || isJoined;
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
      {/* Registration Gate Banner */}
      <ContestGateBanner
        contestSlug={contest.slug}
        contestTitle={contest.title}
        onJoined={() => setIsJoined(true)}
      />

      {/* Contest Ticker & Timer Header */}
      <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.07] bg-white dark:bg-[#121215] p-4 shadow-sm dark:shadow-xl flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 transition-colors">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <span className="relative flex h-2.5 w-2.5">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
              <span className="relative inline-flex rounded-full h-2.5 w-2.5 bg-emerald-500" />
            </span>
            <span className="text-xs font-mono font-bold text-emerald-600 dark:text-emerald-400 uppercase tracking-wider">
              Contest In Progress
            </span>
            <span className="text-slate-300 dark:text-zinc-600 font-mono text-xs">•</span>
            <span className="text-xs font-mono text-slate-500 dark:text-zinc-400">
              {contest.rule_type.toUpperCase()} Scoring
            </span>
            {isPrivileged && (
              <span className="inline-flex items-center gap-1 text-[10px] text-amber-700 dark:text-amber-400 bg-amber-500/10 border border-amber-500/20 px-2 py-0.5 rounded font-mono font-bold">
                <ShieldCheck className="h-3 w-3" />
                Unmasked God View ({role.toUpperCase()})
              </span>
            )}
          </div>
          <h2 className="text-lg font-bold text-slate-900 dark:text-zinc-100 font-mono">
            {contest.title}
          </h2>
        </div>

        {/* Live Countdown Clock */}
        <div className="flex items-center gap-3 bg-slate-50 dark:bg-zinc-950 px-3.5 py-1.5 rounded-lg border border-slate-200 dark:border-white/[0.08]">
          <Clock className="h-4 w-4 text-amber-500 animate-pulse" />
          <div className="flex flex-col text-right">
            <span className="text-[9px] font-mono text-slate-400 dark:text-zinc-500 uppercase">Remaining</span>
            <span className="text-base font-mono font-bold text-slate-900 dark:text-zinc-100 tabular-nums">
              {timeRemaining}
            </span>
          </div>
        </div>
      </div>

      {/* Frozen Scoreboard Alert Banner (Frosted glass backdrop-blur overlay) */}
      {/* Frozen Scoreboard Alert Banner (With Subadmin Override View) */}
      {hasFreezeConfigured && (
        isPrivileged && showUnmaskedView ? (
          <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 backdrop-blur-md p-3 flex items-center justify-between text-xs text-amber-700 dark:text-amber-300">
            <div className="flex items-center gap-2.5">
              <div className="p-1 rounded bg-amber-500/20 text-amber-600 dark:text-amber-400">
                <Eye className="h-4 w-4" />
              </div>
              <div>
                <span className="font-bold font-mono">Bảng điểm Thật (Subadmin / Creator Override):</span>
                <span className="ml-1.5 text-slate-700 dark:text-zinc-300 text-[11px]">
                  Thí sinh đang thấy bảng đóng băng (❄️). Bạn (người tạo kỳ thi / subadmin) đang xem kết quả thật đã được giải mã.
                </span>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setShowUnmaskedView(false)}
              className="text-[11px] font-mono px-2.5 py-1 rounded-md bg-amber-500/20 hover:bg-amber-500/30 text-amber-700 dark:text-amber-300 font-bold cursor-pointer transition-colors"
            >
              Xem góc nhìn Thí sinh
            </button>
          </div>
        ) : (
          <div className="rounded-lg border border-blue-500/25 bg-blue-500/10 backdrop-blur-md p-3 flex items-center justify-between text-xs text-blue-700 dark:text-blue-300">
            <div className="flex items-center gap-2.5">
              <div className="p-1 rounded bg-blue-500/20 text-blue-600 dark:text-blue-400">
                <Snowflake className="h-4 w-4" />
              </div>
              <div>
                <span className="font-bold font-mono">Bảng xếp hạng đang Đóng băng:</span>
                <span className="ml-1.5 text-slate-700 dark:text-zinc-300 text-[11px]">
                  Kết quả nộp bài trong {contest.freeze_minutes_before_end || 30} phút cuối được che tạm thời (❄️ ?k).
                </span>
              </div>
            </div>
            <div className="flex items-center gap-2">
              {isPrivileged && (
                <button
                  type="button"
                  onClick={() => setShowUnmaskedView(true)}
                  className="text-[11px] font-mono px-2 py-0.5 rounded bg-blue-500/20 hover:bg-blue-500/30 text-[#005baa] dark:text-blue-300 font-bold cursor-pointer flex items-center gap-1 transition-colors"
                  title="Subadmin có quyền xem bảng điểm thật trong thời gian đóng băng"
                >
                  <Eye className="h-3 w-3" />
                  <span>Bảng thật (Subadmin)</span>
                </button>
              )}
              <Badge variant="outline" className="border-blue-500/40 text-[#005baa] dark:text-blue-400 text-[10px] font-mono shrink-0">
                Frozen Mode
              </Badge>
            </div>
          </div>
        )
      )}

      {/* Search & Stream Controls */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 p-2.5 rounded-lg border border-slate-200/90 dark:border-white/[0.07] bg-white dark:bg-[#121215] shadow-xs">
        <div className="relative flex-1 max-w-sm">
          <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-slate-400 dark:text-zinc-500" />
          <input
            type="text"
            placeholder="Search contestant handle, name, or MSSV..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-slate-200 dark:border-white/[0.08] bg-slate-50 dark:bg-[#16161a] pl-9 pr-3 py-1 text-xs text-slate-900 dark:text-zinc-200 placeholder-slate-400 dark:placeholder-zinc-500 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono transition-colors"
          />
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-slate-50 dark:bg-[#16161a] border border-slate-200 dark:border-white/[0.08] text-xs font-mono">
            <Radio className="h-3 w-3 text-emerald-500 animate-pulse" />
            <span className="text-slate-700 dark:text-zinc-300 font-bold text-[11px]">
              Live SSE Feed
            </span>
          </div>

          <span className="text-xs font-mono text-slate-500 dark:text-zinc-500 hidden md:inline">
            Penalty: {contest.penalty_minutes}m/WA
          </span>
        </div>
      </div>

      {/* Live Matrix Scoreboard Table (Sticky Rank & User Columns + Compact Square Cells w-16 h-12) */}
      <div className="relative rounded-xl border border-slate-200/90 dark:border-white/[0.07] bg-white dark:bg-[#121215] overflow-hidden shadow-sm dark:shadow-2xl">
        {!canView && (
          <div className="absolute inset-0 z-30 bg-white/75 dark:bg-zinc-950/80 backdrop-blur-xs flex flex-col items-center justify-center p-6 text-center space-y-3 font-mono">
            <div className="p-3 rounded-full bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/20">
              <Lock className="h-6 w-6" />
            </div>
            <h3 className="text-base font-bold text-zinc-900 dark:text-zinc-100">
              Scoreboard Access Locked (Registration Gate)
            </h3>
            <p className="text-xs text-zinc-600 dark:text-zinc-400 max-w-md font-sans">
              As a <strong>Member</strong> contestant, you must register and join <em>{contest.title}</em> before the live rankings are unveiled.
            </p>
            <Button
              onClick={() => {
                markContestJoinedLocally(contest.slug);
                setIsJoined(true);
              }}
              className="bg-amber-600 hover:bg-amber-500 text-white font-mono text-xs font-bold gap-1.5 cursor-pointer shadow-md"
            >
              <Unlock className="h-3.5 w-3.5" />
              <span>Join Contest to Unlock Scoreboard</span>
            </Button>
          </div>
        )}
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-mono text-xs">
            <thead>
              <tr className="bg-slate-50 dark:bg-[#16161a] border-b border-slate-200 dark:border-white/[0.08] text-slate-600 dark:text-zinc-400 uppercase text-[11px]">
                {/* Sticky Rank Column */}
                <th className="sticky left-0 z-20 bg-slate-50 dark:bg-[#16161a] p-2.5 w-12 text-center border-r border-slate-200 dark:border-white/[0.06]">
                  #
                </th>
                {/* Sticky Contestant Column */}
                <th className="sticky left-12 z-20 bg-slate-50 dark:bg-[#16161a] p-2.5 min-w-[200px] border-r border-slate-200 dark:border-white/[0.08]">
                  Contestant
                </th>
                <th className="p-2.5 w-16 text-center font-bold text-slate-800 dark:text-zinc-200">
                  Solved
                </th>
                <th className="p-2.5 w-20 text-center text-slate-500 dark:text-zinc-400 border-r border-slate-200 dark:border-white/[0.08]">
                  Penalty
                </th>
                {contest.problems.map((p) => (
                  <th key={p.problem_id} className="p-2.5 text-center min-w-[92px] w-24 border-r border-slate-200 dark:border-white/[0.05] last:border-0">
                    <Link
                      href={`/workspace/${p.slug}`}
                      className="hover:underline font-bold text-slate-800 dark:text-zinc-200 block text-xs"
                      title={p.title}
                    >
                      {p.display_label}
                    </Link>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 dark:divide-white/[0.04]">
              {filteredStandings.map((standing) => {
                const isRank1 = standing.rank === 1;
                const isRank2 = standing.rank === 2;
                const isRank3 = standing.rank === 3;

                return (
                  <tr
                    key={standing.user_id}
                    className="hover:bg-blue-50/40 dark:hover:bg-zinc-800/30 transition-colors h-12"
                  >
                    {/* Sticky Rank Column */}
                    <td className="sticky left-0 z-10 bg-white dark:bg-[#121215] p-2.5 text-center font-bold text-slate-700 dark:text-zinc-300 border-r border-slate-200 dark:border-white/[0.06]">
                      {isRank1 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-400/20 text-amber-600 dark:text-amber-400 font-bold border border-amber-400/30">
                          1
                        </span>
                      ) : isRank2 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-slate-200 dark:bg-zinc-300/20 text-slate-600 dark:text-zinc-300 font-bold border border-slate-300 dark:border-zinc-400/30">
                          2
                        </span>
                      ) : isRank3 ? (
                        <span className="inline-flex items-center justify-center h-6 w-6 rounded-full bg-amber-700/20 text-amber-700 dark:text-amber-500 font-bold border border-amber-600/30">
                          3
                        </span>
                      ) : (
                        <span className="text-slate-500 dark:text-zinc-500">{standing.rank}</span>
                      )}
                    </td>

                    {/* Sticky Contestant Column */}
                    <td className="sticky left-12 z-10 bg-white dark:bg-[#121215] p-2.5 border-r border-slate-200 dark:border-white/[0.08]">
                      <div className="flex items-center gap-2">
                        <div className="h-6 w-6 rounded bg-slate-100 dark:bg-[#16161a] border border-slate-200 dark:border-white/10 text-slate-700 dark:text-zinc-300 flex items-center justify-center font-bold text-[10px] shrink-0">
                          {standing.username.slice(0, 2).toUpperCase()}
                        </div>
                        <div className="flex flex-col truncate">
                          <span className="font-bold text-[13.5px] text-slate-900 dark:text-zinc-100 flex items-center gap-1 truncate">
                            {standing.username}
                            {isRank1 && <Flame className="h-3 w-3 text-amber-500 fill-amber-500" />}
                          </span>
                          <span className="text-[10px] text-slate-500 dark:text-zinc-500 truncate">
                            {standing.full_name} {standing.student_code && `(${standing.student_code})`}
                          </span>
                        </div>
                      </div>
                    </td>

                    {/* Total Solved */}
                    <td className="p-2.5 text-center font-bold text-sm text-slate-900 dark:text-zinc-100 tabular-nums">
                      {standing.total_score}
                    </td>

                    {/* Total Penalty */}
                    <td className="p-2.5 text-center text-slate-500 dark:text-zinc-400 font-medium tabular-nums border-r border-slate-200 dark:border-white/[0.08]">
                      {standing.total_penalty_min}
                    </td>

                    {/* Matrix Cells per Problem (Compact Square Cells w-16 h-12) */}
                    {contest.problems.map((prob) => {
                      const cell = standing.problem_breakdown[prob.display_label];

                      if (!cell || cell.status === 'unattempted') {
                        return (
                          <td key={prob.problem_id} className="p-1 text-center min-w-[92px] w-24 h-12 border-r border-slate-100 dark:border-white/[0.04] last:border-0">
                            <span className="text-slate-300 dark:text-zinc-700">-</span>
                          </td>
                        );
                      }

                      if (cell.status === 'accepted') {
                        const solvedMins = cell.solved_time_sec ? Math.floor(cell.solved_time_sec / 60) : 0;
                        return (
                          <td key={prob.problem_id} className="p-1 text-center min-w-[92px] w-24 h-12 border-r border-slate-100 dark:border-white/[0.04] last:border-0">
                            <div
                              className={`w-full h-10 rounded flex flex-col items-center justify-center transition-all ${
                                cell.is_first_to_solve
                                  ? 'bg-emerald-600 text-white font-bold shadow-xs'
                                  : 'bg-emerald-50 text-emerald-700 border border-emerald-200 dark:bg-emerald-500/15 dark:text-emerald-400 dark:border-emerald-500/30 font-semibold'
                              }`}
                              title={`Solved at minute ${solvedMins}${cell.attempts > 1 ? `, after ${cell.attempts - 1} wrong tries` : ''}${cell.is_first_to_solve ? ' (First to Solve)' : ''}`}
                            >
                              <span className="flex items-center gap-0.5 text-xs">
                                {cell.is_first_to_solve && <Sparkles className="h-2.5 w-2.5 text-amber-300 fill-amber-300" />}
                                +{cell.attempts > 1 ? cell.attempts - 1 : ''}
                              </span>
                              <span className="text-[9px] opacity-80">{solvedMins}m</span>
                            </div>
                          </td>
                        );
                      }

                      if (cell.status === 'frozen') {
                        if (isPrivileged && showUnmaskedView) {
                          return (
                            <td key={prob.problem_id} className="p-1 text-center min-w-[92px] w-24 h-12 border-r border-slate-100 dark:border-white/[0.04] last:border-0">
                              <div
                                className="w-full h-10 rounded bg-emerald-600 text-white font-bold shadow-xs flex flex-col items-center justify-center border border-amber-400"
                                title="Đúng (Đã giải mã bảng thật cho Subadmin)"
                              >
                                <span className="flex items-center gap-0.5 text-xs">
                                  <Eye className="h-2.5 w-2.5 text-amber-300" />
                                  +{cell.attempts}
                                </span>
                                <span className="text-[9px] opacity-80">142m</span>
                              </div>
                            </td>
                          );
                        }
                        return (
                          <td key={prob.problem_id} className="p-1 text-center min-w-[92px] w-24 h-12 border-r border-slate-100 dark:border-white/[0.04] last:border-0">
                            <div
                              className="w-full h-10 rounded bg-blue-50 text-blue-700 border border-blue-200 dark:bg-blue-500/15 dark:border-blue-500/30 dark:text-blue-400 flex flex-col items-center justify-center font-bold"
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
                        <td key={prob.problem_id} className="p-1 text-center min-w-[92px] w-24 h-12 border-r border-slate-100 dark:border-white/[0.04] last:border-0">
                          <div
                            className="w-full h-10 rounded bg-rose-50 text-rose-700 border border-rose-200 dark:bg-rose-500/15 dark:text-rose-400 dark:border-rose-500/20 flex flex-col items-center justify-center font-semibold"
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
              <tr className="bg-slate-50 dark:bg-[#16161a] border-t border-slate-200 dark:border-white/10 text-slate-600 dark:text-zinc-400 font-bold text-[11px]">
                <td colSpan={2} className="sticky left-0 bg-slate-50 dark:bg-[#16161a] p-2 text-right uppercase tracking-wider border-r border-slate-200 dark:border-white/[0.08]">
                  Total Solved:
                </td>
                <td className="p-2 text-center text-slate-900 dark:text-zinc-100">
                  {standings.reduce((sum, s) => sum + s.total_score, 0)}
                </td>
                <td className="p-2 text-center border-r border-slate-200 dark:border-white/[0.08]">-</td>
                {contest.problems.map((p) => {
                  const stat = problemStats[p.display_label];
                  return (
                    <td key={p.problem_id} className="p-2 text-center w-16 border-r border-slate-100 dark:border-white/[0.04] last:border-0">
                      <span className="text-emerald-600 dark:text-emerald-400">{stat?.ac || 0}</span>
                      <span className="text-slate-400 dark:text-zinc-600 text-[10px]">/{stat?.total || 0}</span>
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
