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
    <div className="space-y-8">
      {/* Hero Announcement & Active Contest Banner */}
      <div className="relative overflow-hidden rounded-xl border border-zinc-200 bg-white p-6 shadow-xs dark:border-zinc-800 dark:bg-zinc-900/60">
        <div className="flex flex-col md:flex-row items-start md:items-center justify-between gap-6">
          <div className="space-y-2">
            <div className="inline-flex items-center gap-2 rounded-full bg-emerald-500/10 px-3 py-1 text-xs font-mono font-medium text-emerald-600 dark:text-emerald-400">
              <span className="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
              SQL Judge Platform • Fulgor Compiler Engine
            </div>
            <h1 className="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 sm:text-3xl">
              High-Performance Multi-Dialect SQL Arena
            </h1>
            <p className="max-w-2xl text-sm text-zinc-600 dark:text-zinc-400">
              Master relational database queries across Microsoft SQL Server, PostgreSQL, MySQL, and SQLite.
              Instant in-browser WASM firewall validation and cell-level visual result diffs.
            </p>
          </div>
          <div className="flex flex-col sm:flex-row gap-3 w-full md:w-auto">
            <Link href="/problems">
              <Button className="w-full sm:w-auto gap-2">
                <Database className="h-4 w-4" />
                Explore Problems
              </Button>
            </Link>
            <Link href={`/contests/${activeContest.slug}/standings`}>
              <Button variant="outline" className="w-full sm:w-auto gap-2">
                <Trophy className="h-4 w-4 text-amber-500" />
                Live Standings
              </Button>
            </Link>
          </div>
        </div>
      </div>

      {/* Grid: Contests & Top Elo Rankings */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Left 2 Cols: Running Contests & Problem Highlights */}
        <div className="lg:col-span-2 space-y-6">
          {/* Active Contest Card */}
          <div className="rounded-xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900/60 space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Trophy className="h-5 w-5 text-amber-500" />
                <h2 className="text-base font-semibold text-zinc-900 dark:text-zinc-100">
                  Featured Contest
                </h2>
              </div>
              <Badge variant="success" className="font-mono text-[11px]">
                ICPC Format
              </Badge>
            </div>

            <div className="border border-zinc-100 dark:border-zinc-800 rounded-lg p-4 bg-zinc-50/50 dark:bg-zinc-950/50 space-y-3">
              <div className="flex items-start justify-between gap-4">
                <div>
                  <h3 className="font-bold text-sm text-zinc-900 dark:text-zinc-100">
                    {activeContest.title}
                  </h3>
                  <p className="text-xs text-zinc-500 mt-1 line-clamp-2">
                    {activeContest.description_md}
                  </p>
                </div>
                <Link href={`/contests/${activeContest.slug}/standings`}>
                  <Button size="sm" variant="default" className="text-xs shrink-0">
                    Enter Arena
                    <ArrowRight className="h-3.5 w-3.5 ml-1" />
                  </Button>
                </Link>
              </div>

              <div className="flex flex-wrap items-center gap-4 text-xs font-mono text-zinc-500 pt-2 border-t border-zinc-200/60 dark:border-zinc-800/60">
                <span className="flex items-center gap-1">
                  <Clock className="h-3.5 w-3.5 text-zinc-400" />
                  Freeze: Last 30m
                </span>
                <span>•</span>
                <span>4 Problems (A, B, C, D)</span>
                <span>•</span>
                <span>Penalty: 20m/WA</span>
              </div>
            </div>
          </div>

          {/* Quick Problemset Access */}
          <div className="rounded-xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900/60 space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Database className="h-5 w-5 text-blue-500" />
                <h2 className="text-base font-semibold text-zinc-900 dark:text-zinc-100">
                  Featured Problemset
                </h2>
              </div>
              <Link href="/problems" className="text-xs text-zinc-500 hover:text-zinc-900 dark:hover:text-zinc-200">
                View all ({problems.length}) →
              </Link>
            </div>

            <div className="divide-y divide-zinc-200 dark:divide-zinc-800">
              {problems.slice(0, 4).map((p) => (
                <div key={p.id} className="py-3 flex items-center justify-between gap-4 first:pt-0 last:pb-0">
                  <div className="space-y-1">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs font-bold text-zinc-500">
                        {p.code}
                      </span>
                      <Link
                        href={`/workspace/${p.slug}`}
                        className="text-sm font-medium hover:underline text-zinc-900 dark:text-zinc-100"
                      >
                        {p.title}
                      </Link>
                      {p.is_solved && (
                        <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
                      )}
                    </div>
                    <div className="flex flex-wrap gap-1.5 items-center">
                      <Badge
                        variant={
                          p.difficulty === 'easy'
                            ? 'success'
                            : p.difficulty === 'medium'
                            ? 'warning'
                            : 'danger'
                        }
                        className="text-[10px] py-0 px-1.5 capitalize font-mono"
                      >
                        {p.difficulty}
                      </Badge>
                      {p.tags.map((t) => (
                        <span
                          key={t.id}
                          className="text-[10px] px-1.5 py-0.2 rounded bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400 font-mono"
                        >
                          {t.name}
                        </span>
                      ))}
                    </div>
                  </div>
                  <Link href={`/workspace/${p.slug}`}>
                    <Button size="sm" variant="outline" className="text-xs font-mono h-8">
                      Solve
                    </Button>
                  </Link>
                </div>
              ))}
            </div>
          </div>
        </div>

        {/* Right Col: Top Rated Elo Standings & Telemetry */}
        <div className="space-y-6">
          {/* Top Rated Students (VNOI / Codeforces style) */}
          <div className="rounded-xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900/60 space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="text-base font-semibold text-zinc-900 dark:text-zinc-100 flex items-center gap-2">
                <Sparkles className="h-4 w-4 text-amber-500" />
                Top Rated Elo
              </h2>
              <span className="text-xs text-zinc-400 font-mono">Grandmasters</span>
            </div>

            <div className="space-y-2.5">
              {[
                { rank: 1, name: 'Trần Đại Nghĩa', handle: 'sql_ninja', rating: 2150, color: 'text-red-500' },
                { rank: 2, name: 'Nguyễn Thị Minh Khai', handle: 'query_master', rating: 1980, color: 'text-amber-500' },
                { rank: 3, name: 'Lê Tuấn Anh', handle: 'le_tuan_anh', rating: 1820, color: 'text-purple-500' },
                { rank: 4, name: 'Võ Hoàng Yến', handle: 'hoang_yen', rating: 1670, color: 'text-blue-500' },
                { rank: 5, name: 'Phạm Đức Long', handle: 'long_pd', rating: 1540, color: 'text-emerald-500' },
              ].map((user) => (
                <div
                  key={user.rank}
                  className="flex items-center justify-between text-xs py-1.5 border-b border-zinc-100 dark:border-zinc-800/60 last:border-0"
                >
                  <div className="flex items-center gap-2.5">
                    <span className="w-4 font-mono font-bold text-zinc-400">
                      {user.rank}
                    </span>
                    <div className="flex flex-col">
                      <span className={`font-semibold ${user.color}`}>
                        {user.handle}
                      </span>
                      <span className="text-[10px] text-zinc-500">{user.name}</span>
                    </div>
                  </div>
                  <span className="font-mono font-bold text-zinc-700 dark:text-zinc-300">
                    {user.rating}
                  </span>
                </div>
              ))}
            </div>
          </div>

          {/* Recent Global Submissions Stream */}
          <div className="rounded-xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900/60 space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="text-base font-semibold text-zinc-900 dark:text-zinc-100 flex items-center gap-2">
                <Code2 className="h-4 w-4 text-emerald-500" />
                Live Submissions
              </h2>
              <Link href="/submissions" className="text-xs text-zinc-500 hover:underline font-mono">
                Feed →
              </Link>
            </div>

            <div className="space-y-2">
              {submissions.map((s) => (
                <div
                  key={s.id}
                  className="flex items-center justify-between text-xs p-2 rounded-md bg-zinc-50 dark:bg-zinc-950 border border-zinc-100 dark:border-zinc-800/60"
                >
                  <div className="flex flex-col gap-0.5">
                    <span className="font-semibold text-zinc-900 dark:text-zinc-200">
                      {s.problem_code}
                    </span>
                    <span className="text-[10px] text-zinc-500 font-mono">
                      {s.dialect.toUpperCase()} • {s.username}
                    </span>
                  </div>
                  <Badge
                    variant={s.verdict === 'Accepted' ? 'success' : 'danger'}
                    className="font-mono text-[10px] py-0"
                  >
                    {s.verdict === 'Accepted' ? 'AC' : 'WA'}
                  </Badge>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
