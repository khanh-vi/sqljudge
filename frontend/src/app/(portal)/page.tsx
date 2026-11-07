import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Trophy,
  Database,
  ArrowRight,
  Sparkles,
  CheckCircle2,
  Clock,
  Code2,
  Flame,
} from 'lucide-react';

export default async function PortalDashboardPage() {
  const provider = getDataProvider();
  const [problems, contests, submissions] = await Promise.all([
    provider.getProblems(),
    provider.getContests(),
    provider.getSubmissions(5),
  ]);

  const activeContest = contests[0];

  return (
    <div className="space-y-6 font-sans">
      {/* 1. Hero Announcement & Active Contest Banner */}
      <div className="relative overflow-hidden rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-6 sm:p-8 shadow-sm dark:shadow-xl transition-colors">
        <div className="flex flex-col md:flex-row items-start md:items-center justify-between gap-6">
          <div className="space-y-2">
            <div className="inline-flex items-center gap-2 rounded-full bg-blue-50 dark:bg-amber-500/10 border border-blue-200 dark:border-amber-500/20 px-3 py-1 text-xs font-mono font-medium text-[#005baa] dark:text-amber-400">
              <span className="h-1.5 w-1.5 rounded-full bg-[#005baa] dark:bg-amber-400 animate-pulse" />
              SQL Judge Platform • Fulgor Engine v1.0
            </div>
            <h1 className="text-2xl font-bold tracking-tight text-slate-900 dark:text-zinc-100 sm:text-3xl font-mono">
              High-Performance Multi-Dialect SQL Arena
            </h1>
            <p className="max-w-2xl text-xs sm:text-sm text-slate-600 dark:text-zinc-400 leading-relaxed font-sans">
              Master relational database queries across Microsoft SQL Server (T-SQL), PostgreSQL, MySQL, and SQLite.
              Zero-allocation SIMD xxHash3 streaming diff with client-side WebAssembly firewall.
            </p>
          </div>
          <div className="flex flex-col sm:flex-row gap-2.5 w-full md:w-auto font-mono text-xs">
            <Link href="/problems">
              <Button className="w-full sm:w-auto gap-2 bg-[#005baa] hover:bg-[#0047b3] dark:bg-amber-500 dark:hover:bg-amber-400 text-white dark:text-black font-bold h-9 shadow-xs">
                <Database className="h-4 w-4" />
                Problem Bank
              </Button>
            </Link>
            <Link href={`/contests/${activeContest.slug}/standings`}>
              <Button variant="outline" className="w-full sm:w-auto gap-2 border-slate-200 dark:border-white/10 bg-white dark:bg-zinc-900/80 hover:bg-slate-50 dark:hover:bg-zinc-800 text-slate-700 dark:text-zinc-200 h-9">
                <Trophy className="h-4 w-4 text-amber-500" />
                Scoreboard
              </Button>
            </Link>
          </div>
        </div>
      </div>

      {/* 2. Grid: Contests & Top Elo Rankings */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        {/* Left 2 Cols: Running Contests & Problem Highlights */}
        <div className="lg:col-span-2 space-y-5">
          {/* Featured Contest Card */}
          <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-sm dark:shadow-xl space-y-3.5 transition-colors">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Trophy className="h-4 w-4 text-amber-500" />
                <h2 className="text-sm font-bold text-slate-900 dark:text-zinc-100 font-mono">
                  Featured Contest
                </h2>
              </div>
              <span className="font-mono text-[10px] font-bold uppercase text-emerald-600 dark:text-emerald-400 bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/20 px-2 py-0.5 rounded">
                Live ICPC Format
              </span>
            </div>

            <div className="border border-slate-200/80 dark:border-white/[0.06] rounded-lg p-4 bg-slate-50 dark:bg-zinc-950/60 space-y-3">
              <div className="flex items-start justify-between gap-4">
                <div className="space-y-1">
                  <h3 className="font-bold text-sm text-slate-900 dark:text-zinc-100 font-mono">
                    {activeContest.title}
                  </h3>
                  <p className="text-xs text-slate-600 dark:text-zinc-400 line-clamp-2 leading-relaxed">
                    {activeContest.description_md}
                  </p>
                </div>
                <Link href={`/contests/${activeContest.slug}/standings`}>
                  <Button size="sm" variant="default" className="text-xs font-mono font-bold shrink-0 bg-emerald-600 hover:bg-emerald-500 text-white h-8 shadow-xs">
                    Arena
                    <ArrowRight className="h-3 w-3 ml-1" />
                  </Button>
                </Link>
              </div>

              {/* Specs Metric Row */}
              <div className="grid grid-cols-3 gap-2 pt-1 border-t border-slate-200/60 dark:border-white/[0.05] font-mono text-[11px] text-slate-500 dark:text-zinc-400 text-center">
                <div>
                  <span className="text-[10px] text-slate-400 dark:text-zinc-500 block uppercase">Duration</span>
                  <span className="text-slate-800 dark:text-zinc-200 font-bold">5 Hours</span>
                </div>
                <div className="border-x border-slate-200/60 dark:border-white/[0.06]">
                  <span className="text-[10px] text-slate-400 dark:text-zinc-500 block uppercase">Freeze</span>
                  <span className="text-[#005baa] dark:text-blue-400 font-bold">Last 30m</span>
                </div>
                <div>
                  <span className="text-[10px] text-slate-400 dark:text-zinc-500 block uppercase">Penalty</span>
                  <span className="text-slate-800 dark:text-zinc-200 font-bold">20 min/WA</span>
                </div>
              </div>
            </div>
          </div>

          {/* Quick Problemset Access */}
          <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-sm dark:shadow-xl space-y-3 transition-colors">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Database className="h-4 w-4 text-[#005baa] dark:text-amber-500" />
                <h2 className="text-sm font-bold text-slate-900 dark:text-zinc-100 font-mono">
                  Curated SQL Challenges
                </h2>
              </div>
              <Link href="/problems" className="text-xs font-mono text-[#005baa] dark:text-amber-400 hover:underline">
                View all ({problems.length}) →
              </Link>
            </div>

            <div className="divide-y divide-slate-200 dark:divide-white/[0.04] border border-slate-200/80 dark:border-white/[0.06] rounded-lg overflow-hidden bg-slate-50/50 dark:bg-zinc-950/40">
              {problems.slice(0, 4).map((p) => (
                <Link
                  key={p.id}
                  href={`/workspace/${p.slug}`}
                  className="p-3 flex items-center justify-between gap-4 hover:bg-blue-50/50 dark:hover:bg-zinc-800/40 transition-colors group block"
                >
                  <div className="space-y-1">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs font-bold text-[#005baa] dark:text-amber-400">
                        {p.code}
                      </span>
                      <span className="text-xs sm:text-sm font-medium group-hover:underline text-slate-900 dark:text-zinc-200 group-hover:text-[#005baa] dark:group-hover:text-amber-300 transition-colors">
                        {p.title}
                      </span>
                      {p.is_solved && (
                        <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
                      )}
                    </div>
                    <div className="flex flex-wrap gap-1 items-center">
                      <span
                        className={`text-[10px] font-mono font-bold uppercase px-1.5 py-0.2 rounded ${
                          p.difficulty === 'easy'
                            ? 'text-emerald-700 bg-emerald-50 dark:text-emerald-400 dark:bg-emerald-500/10'
                            : p.difficulty === 'medium'
                            ? 'text-amber-700 bg-amber-50 dark:text-amber-400 dark:bg-amber-500/10'
                            : 'text-rose-700 bg-rose-50 dark:text-rose-400 dark:bg-rose-500/10'
                        }`}
                      >
                        {p.difficulty}
                      </span>
                      {p.tags.slice(0, 2).map((t) => (
                        <span
                          key={t.id}
                          className="text-[10px] px-1.5 py-0.2 rounded bg-white dark:bg-zinc-800 text-slate-600 dark:text-zinc-400 font-mono border border-slate-200 dark:border-white/5"
                        >
                          {t.name}
                        </span>
                      ))}
                    </div>
                  </div>

                  <span className="text-xs font-mono text-slate-500 group-hover:text-[#005baa] dark:text-zinc-400 dark:group-hover:text-amber-400 flex items-center gap-1 shrink-0">
                    Solve →
                  </span>
                </Link>
              ))}
            </div>
          </div>
        </div>

        {/* Right Col: Top Rated Elo Standings & Telemetry */}
        <div className="space-y-5">
          {/* Top Rated Students */}
          <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-sm dark:shadow-xl space-y-3 transition-colors">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold text-slate-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                <Sparkles className="h-4 w-4 text-amber-500" />
                Grandmaster Elo
              </h2>
              <span className="text-[11px] text-slate-400 dark:text-zinc-500 font-mono">Rating</span>
            </div>

            <div className="space-y-1 divide-y divide-slate-100 dark:divide-white/[0.04]">
              {[
                { rank: 1, name: 'Trần Đại Nghĩa', handle: 'sql_ninja', rating: 2150, color: 'text-rose-600 dark:text-rose-400' },
                { rank: 2, name: 'Nguyễn Thị Minh Khai', handle: 'query_master', rating: 1980, color: 'text-amber-600 dark:text-amber-400' },
                { rank: 3, name: 'Lê Tuấn Anh', handle: 'le_tuan_anh', rating: 1820, color: 'text-purple-600 dark:text-purple-400' },
                { rank: 4, name: 'Võ Hoàng Yến', handle: 'hoang_yen', rating: 1670, color: 'text-[#005baa] dark:text-blue-400' },
                { rank: 5, name: 'Phạm Đức Long', handle: 'long_pd', rating: 1540, color: 'text-emerald-600 dark:text-emerald-400' },
              ].map((user) => (
                <div
                  key={user.rank}
                  className="flex items-center justify-between text-xs py-2 pt-2"
                >
                  <div className="flex items-center gap-2.5">
                    <span className="w-4 font-mono font-bold text-slate-400 dark:text-zinc-500 text-center">
                      {user.rank}
                    </span>
                    <div className="flex flex-col">
                      <span className={`font-mono font-bold ${user.color} flex items-center gap-1`}>
                        {user.handle}
                        {user.rank === 1 && <Flame className="h-3 w-3 fill-amber-500 text-amber-500" />}
                      </span>
                      <span className="text-[10px] text-slate-500 dark:text-zinc-500">{user.name}</span>
                    </div>
                  </div>
                  <span className="font-mono font-bold text-slate-800 dark:text-zinc-300 tabular-nums">
                    {user.rating}
                  </span>
                </div>
              ))}
            </div>
          </div>

          {/* Live Submissions Feed */}
          <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-sm dark:shadow-xl space-y-3 transition-colors">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold text-slate-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                <Code2 className="h-4 w-4 text-emerald-500" />
                Live Submissions
              </h2>
              <Link href="/submissions" className="text-xs text-slate-500 hover:text-slate-800 dark:text-zinc-400 dark:hover:text-zinc-200 font-mono">
                All →
              </Link>
            </div>

            <div className="space-y-1.5">
              {submissions.map((s) => (
                <div
                  key={s.id}
                  className="flex items-center justify-between text-xs p-2.5 rounded-md bg-slate-50 dark:bg-zinc-950/60 border border-slate-200/80 dark:border-white/[0.05]"
                >
                  <div className="flex flex-col gap-0.5 truncate pr-2">
                    <span className="font-mono font-bold text-slate-800 dark:text-zinc-200 truncate">
                      {s.problem_code} • {s.problem_title}
                    </span>
                    <span className="text-[10px] text-slate-500 dark:text-zinc-500 font-mono">
                      {s.dialect.toUpperCase()} • {s.username}
                    </span>
                  </div>
                  <span
                    className={`font-mono text-[10px] font-bold px-1.5 py-0.2 rounded uppercase shrink-0 ${
                      s.verdict === 'Accepted'
                        ? 'text-emerald-700 bg-emerald-50 dark:text-emerald-400 dark:bg-emerald-500/10'
                        : 'text-rose-700 bg-rose-50 dark:text-rose-400 dark:bg-rose-500/10'
                    }`}
                  >
                    {s.verdict === 'Accepted' ? 'AC' : 'WA'}
                  </span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
